//! SD card images: a FAT volume in the first FAT partition of an MBR, or over the whole
//! file ("superfloppy"), e.g. the ZX Next / CSpect `tbblue-sd.img`. Read side: probe,
//! create, list a directory, volume info, read a file; write side: [`SdWriter`]. The
//! image is never read whole: fatfs works through [`part::PartIo`], which touches only
//! the sectors it is asked for.
//!
//! FAT times are taken as UTC, the same as every other time zxsn shows (`date_time` in
//! the TUI formats UTC): local time would need a platform API (`unsafe`) or a crate that
//! brings in `windows-*` with raw-dylib.

mod oem;
mod part;
mod repair;

pub use repair::repair_dots;

use std::cell::{Cell, RefCell};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fatfs::{DirEntry, FatType, FileSystem, FormatVolumeOptions, FsOptions, ReadWriteSeek};

use crate::image::atomic_write_with;
use crate::{Error, Result};
use part::PartIo;

/// MBR partition types taken as FAT.
const FAT_TYPES: [u8; 6] = [0x01, 0x04, 0x06, 0x0B, 0x0C, 0x0E];
/// Start of the partition in a new image: sector 63, as on the ZX Next distribution
/// card (NextZXOS does not find drive C: on a partition starting at 2048).
const CREATE_LBA: u64 = 63;
/// Entries a FAT directory can hold; more means a cluster loop.
const MAX_DIR_ENTRIES: usize = 65_536;
/// Block loads (see `part`) one operation may make beyond [`load_budget`]'s share of the
/// partition: directory scans, FAT scans for free clusters.
const LOAD_MARGIN: u64 = 1 << 18;

/// Block loads from the image one operation may make; more means a loop in corrupt
/// metadata. A legitimate operation reads at most the whole partition about twice: a
/// file's clusters (with a FAT lookup between two of them, both loads when a cluster
/// is smaller than a block), a FAT scan for free clusters that wraps around once.
/// `cluster`: the cluster size, or 0 before the volume is mounted (512-byte clusters
/// assumed). Multi-entry operations (a folder removed or moved) refill it per entry.
fn load_budget(len: u64, cluster: u32) -> u64 {
    let unit = u64::from(cluster).clamp(512, part::BLOCK as u64);
    3 * (len / unit) + LOAD_MARGIN
}

/// Bytes of the FAT volume inside the image file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdLayout {
    pub start: u64,
    pub len: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdInfo {
    pub label: String,
    /// `"FAT12"`, `"FAT16"` or `"FAT32"`.
    pub fat: &'static str,
    pub total: u64,
    pub free: u64,
}

/// Size and modification time of the image file, to notice changes made by others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdStamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

/// `.img`, `.mmc`, `.sd` or `.hdf` (an HDF with a FAT volume), any case.
pub fn is_sd_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    !stem.is_empty() && ["img", "mmc", "sd", "hdf"].iter().any(|e| ext.eq_ignore_ascii_case(e))
}

pub fn stamp(path: &Path) -> Result<SdStamp> {
    let m = std::fs::metadata(path)?;
    Ok(SdStamp { len: m.len(), modified: m.modified().ok() })
}

/// Where the FAT volume of an SD image is: the first FAT-typed MBR partition whose
/// boot sector is FAT, else a FAT volume from sector 0, else `None`.
pub fn probe(path: &Path) -> Option<SdLayout> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    probe_file(&mut f, len).map(|(l, _)| l)
}

/// The volume, and whether all of it lies inside the file: the MBR partition and the
/// sectors its boot sector claims (a truncated image still lists, but is not written).
fn probe_file(f: &mut File, file_len: u64) -> Option<(SdLayout, bool)> {
    // An HDF image (RS-IDE header, whole sectors) holds the disk from its data offset; the
    // layout is in file bytes. A halved (8-bit) HDF has no FAT volume this reads.
    let base = match crate::hdf::HdfHeader::read(f) {
        Some(h) if h.halved => return None,
        Some(h) => h.data_offset,
        None => 0,
    };
    let s0 = read_sector(f, base)?;
    if s0[510..512] == [0x55, 0xAA] {
        for e in s0[0x1BE..0x1FE].as_chunks::<16>().0 {
            if !FAT_TYPES.contains(&e[4]) {
                continue;
            }
            let lba = u64::from(u32::from_le_bytes([e[8], e[9], e[10], e[11]]));
            let count = u64::from(u32::from_le_bytes([e[12], e[13], e[14], e[15]]));
            let start = base + lba * 512;
            if lba == 0 || count == 0 || start >= file_len {
                continue;
            }
            let len = (count * 512).min(file_len - start);
            if let Some(b) = read_sector(f, start).filter(|b| fat_boot_ok(b, len)) {
                let whole = start + count * 512 <= file_len && bpb_bytes(&b) <= len;
                return Some((SdLayout { start, len }, whole));
            }
        }
    }
    let len = file_len.checked_sub(base)?;
    fat_boot_ok(&s0, len).then_some((SdLayout { start: base, len }, bpb_bytes(&s0) <= len))
}

/// Bytes of the volume by its boot sector.
fn bpb_bytes(b: &[u8; 512]) -> u64 {
    let u16_at = |o: usize| u64::from(u16::from_le_bytes([b[o], b[o + 1]]));
    let total32 = u64::from(u32::from_le_bytes([b[32], b[33], b[34], b[35]]));
    u16_at(19).max(total32) * u16_at(11)
}

fn read_sector(f: &mut File, at: u64) -> Option<[u8; 512]> {
    let mut b = [0u8; 512];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// A FAT boot sector whose BPB fatfs can mount without its arithmetic overflowing, with
/// the FATs and root directory inside `avail` bytes.
fn fat_boot_ok(b: &[u8; 512], avail: u64) -> bool {
    let u16_at = |o: usize| u64::from(u16::from_le_bytes([b[o], b[o + 1]]));
    let u32_at = |o: usize| u64::from(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
    if b[510..512] != [0x55, 0xAA] {
        return false;
    }
    let bps = u16_at(11);
    let spc = u64::from(b[13]);
    let reserved = u16_at(14);
    let fats = u64::from(b[16]);
    let root_entries = u16_at(17);
    let (total16, total32) = (u16_at(19), u32_at(32));
    let spf16 = u16_at(22);
    if !(512..=4096).contains(&bps) || !bps.is_power_of_two() || !(1..=128).contains(&spc) || !spc.is_power_of_two() {
        return false;
    }
    if reserved == 0 || !(1..=4).contains(&fats) || (total16 == 0) == (total32 == 0) {
        return false;
    }
    let fat32 = spf16 == 0;
    let spf = if fat32 { u32_at(36) } else { spf16 };
    if spf == 0 || spf * bps * 8 > u64::from(u32::MAX) {
        return false;
    }
    if fat32 && (root_entries != 0 || total16 != 0 || u16_at(42) != 0 || u16_at(48) >= reserved || u16_at(50) >= reserved)
    {
        return false;
    }
    if !fat32 && root_entries == 0 {
        return false;
    }
    let total = total16.max(total32);
    let first_data = reserved + fats * spf + (root_entries * 32).div_ceil(bps);
    first_data < total && first_data * bps < avail
}

/// A new image of `size_mb` MB (32-32768): an MBR with one partition from LBA 63 (CREATE_LBA) to the end, FAT32
/// (type `0x0C`) from 512 MB, else FAT16 (`0x0E`), label `ZXNEXT`. Written to a temp
/// file next to `path` and renamed over it, so an existing file is replaced only on success.
pub fn create_image(path: &Path, size_mb: u32) -> Result<()> {
    create_image_with(path, size_mb, &mut |_, _| true)
}

/// [`create_image`], calling `tick(done, total)` as the volume is written: `done` bytes
/// so far of about `total` (an estimate: the FATs and root folder that formatting
/// writes; `done` may pass it a little). `false` from `tick` stops it: `Cancelled`,
/// the temp file is removed and `path` stays as it was.
pub fn create_image_with(path: &Path, size_mb: u32, tick: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
    create_with(path, size_mb, false, tick)
}

/// [`create_image_with`] for an HDF (RS-IDE, revision 1.1, whole sectors): the 0x80-byte header,
/// then the same disk as an SD image of `size_mb` MB.
pub fn create_hdf_with(path: &Path, size_mb: u32, tick: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
    create_with(path, size_mb, true, tick)
}

fn create_with(path: &Path, size_mb: u32, hdf: bool, tick: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
    if !(32..=32768).contains(&size_mb) {
        return Err(Error::Format("Size must be 32-32768 MB".into()));
    }
    // The disk, and where it starts in the file.
    let total = u64::from(size_mb) << 20;
    let base = if hdf { crate::hdf::HEADER_LEN as u64 } else { 0 };
    let start = base + CREATE_LBA * 512;
    let sectors = total / 512 - CREATE_LBA;
    let (fat_type, part_type) = if size_mb >= 512 { (FatType::Fat32, 0x0C) } else { (FatType::Fat16, 0x0E) };
    let estimate = format_estimate(sectors * 512, fat_type);
    let stopped = Cell::new(false);
    let r = atomic_write_with(path, |f| {
        if !tick(0, estimate) {
            stopped.set(true);
            return Err(Error::Cancelled);
        }
        f.set_len(base + total)?;
        if hdf {
            f.write_all(&crate::hdf::HdfHeader::new_bytes(total / 512))?;
        }
        let mut mbr = [0u8; 512];
        let e = &mut mbr[0x1BE..0x1CE];
        // CHS: start at cylinder 0, head 1, sector 1 (= LBA 63); the end says "use LBA".
        e[1..4].copy_from_slice(&[0x01, 0x01, 0x00]);
        e[4] = part_type;
        e[5..8].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
        e[8..12].copy_from_slice(&(CREATE_LBA as u32).to_le_bytes());
        e[12..16].copy_from_slice(&(sectors as u32).to_le_bytes());
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        f.seek(SeekFrom::Start(base))?;
        f.write_all(&mbr)?;
        let mut counted = Ticking { inner: &mut *f, done: 0, told: 0, total: estimate, tick: &mut *tick, stopped: &stopped };
        let mut part = PartIo::new(&mut counted, start, sectors * 512, true);
        let opts = FormatVolumeOptions::new().fat_type(fat_type).volume_label(*b"ZXNEXT     ");
        guard(|| Ok(fatfs::format_volume(&mut part, opts)?))?;
        part.flush()?;
        drop(part);
        let done = counted.done;
        if !tick(done, estimate.max(done)) {
            stopped.set(true);
            return Err(Error::Cancelled);
        }
        // fatfs leaves "hidden sectors" (the partition's offset) at 0; simple FAT
        // readers such as the ZX Next firmware use it, so it must say where the
        // partition starts. Geometry as on real cards: 63 sectors, 255 heads.
        let mut boots = vec![start];
        if fat_type == FatType::Fat32 {
            boots.push(start + 6 * 512); // the backup boot sector
        }
        for at in boots {
            let mut bs = [0u8; 512];
            f.seek(SeekFrom::Start(at))?;
            f.read_exact(&mut bs)?;
            bs[0x18..0x1A].copy_from_slice(&63u16.to_le_bytes());
            bs[0x1A..0x1C].copy_from_slice(&255u16.to_le_bytes());
            bs[0x1C..0x20].copy_from_slice(&(CREATE_LBA as u32).to_le_bytes());
            f.seek(SeekFrom::Start(at))?;
            f.write_all(&bs)?;
        }
        Ok(())
    });
    match r {
        Err(_) if stopped.get() => Err(Error::Cancelled),
        r => r,
    }
}

/// Bytes formatting a volume of `bytes` writes, about (reserved sectors, the two FATs,
/// the root folder), with the cluster sizes fatfs picks.
fn format_estimate(bytes: u64, fat_type: FatType) -> u64 {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    let (cluster, entry, root) = match fat_type {
        FatType::Fat32 => {
            let c = if bytes <= 260 * MB {
                512
            } else if bytes <= 8 * GB {
                4 * KB
            } else {
                bytes.next_power_of_two() / (2 * GB) * KB
            };
            (c.clamp(512, 32 * KB), 4, c.clamp(512, 32 * KB))
        }
        _ => {
            let c = if bytes <= 16 * MB {
                KB
            } else if bytes <= 128 * MB {
                2 * KB
            } else {
                bytes.next_power_of_two() / (64 * MB) * KB
            };
            (c.clamp(512, 32 * KB), 2, 512 * 32)
        }
    };
    let fat = ((bytes / cluster + 2) * entry).div_ceil(512) * 512;
    32 * 512 + 2 * fat + root
}

/// How often (bytes written) [`Ticking`] calls its callback.
const TICK_BYTES: u64 = 64 * 1024;

/// A file that counts the bytes written to it and reports them every [`TICK_BYTES`];
/// a `false` from the callback fails the write (and is noted in `stopped`).
struct Ticking<'a> {
    inner: &'a mut File,
    done: u64,
    told: u64,
    total: u64,
    tick: &'a mut dyn FnMut(u64, u64) -> bool,
    stopped: &'a Cell<bool>,
}

impl Write for Ticking<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.stopped.get() {
            return Err(io::Error::other("Cancelled"));
        }
        let n = self.inner.write(buf)?;
        self.done += n as u64;
        if self.done - self.told >= TICK_BYTES {
            self.told = self.done;
            if !(self.tick)(self.done, self.total.max(self.done)) {
                self.stopped.set(true);
                return Err(io::Error::other("Cancelled"));
            }
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Read for Ticking<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Seek for Ticking<'_> {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.inner.seek(p)
    }
}

/// Entries of `dir` (`""` for the root, or `"a/b/"`), without `.` and `..`.
pub fn list(img: &Path, dir: &str) -> Result<Vec<SdEntry>> {
    with_fs(img, |fs| {
        let root = fs.root_dir();
        let path = dir.trim_matches('/');
        let d = if path.is_empty() { root } else { root.open_dir(path)? };
        let mut out = Vec::new();
        for (i, e) in d.iter().enumerate() {
            if i >= MAX_DIR_ENTRIES {
                return Err(corrupt());
            }
            let e = e?;
            let name = e.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let is_dir = e.is_dir();
            out.push(SdEntry { name, is_dir, size: if is_dir { 0 } else { e.len() }, modified: fat_time(e.modified()) });
        }
        Ok(out)
    })
}

/// Label (the root directory's, else the boot sector's), FAT type, size and free space.
pub fn info(img: &Path) -> Result<SdInfo> {
    with_fs(img, |fs| {
        let fat = match fs.fat_type() {
            FatType::Fat12 => "FAT12",
            FatType::Fat16 => "FAT16",
            FatType::Fat32 => "FAT32",
        };
        let label = fs.read_volume_label_from_root_dir()?.unwrap_or_else(|| fs.volume_label());
        let st = fs.stats()?;
        let cluster = u64::from(st.cluster_size());
        Ok(SdInfo {
            label: label.trim_end().to_string(),
            fat,
            total: u64::from(st.total_clusters()) * cluster,
            free: u64::from(st.free_clusters()) * cluster,
        })
    })
}

/// The bytes of file `path` (`"a/b/name"`, any case), at most `limit` (more: `TooLarge`),
/// without opening the image for writing.
pub fn read_file(img: &Path, path: &str, limit: u64) -> Result<Vec<u8>> {
    let parts = split_path(path)?;
    with_fs(img, |fs| read_in(fs, &parts, limit))
}

/// Writes the bytes of file `path` to `out` as they are read (any size, never held
/// whole), without opening the image for writing. Returns the number of bytes.
pub fn read_to(img: &Path, path: &str, out: &mut dyn io::Write) -> Result<u64> {
    let parts = split_path(path)?;
    with_fs(img, |fs| {
        let e = find(fs, &parts)?.ok_or_else(not_found)?;
        if e.is_dir() {
            return Err(Error::Format("Is a directory".into()));
        }
        let size = e.len();
        let n = io::copy(&mut e.to_file().take(size), out)?;
        Ok(n)
    })
}

/// Runs `f` with a reader of file `path` and its size (read as `f` asks, never held
/// whole), without opening the image for writing.
///
/// A read that panics in fatfs (corrupt metadata) is an I/O error to `f`, so a writer
/// it feeds (often another SD image) cleans up as for any failing source; the result is
/// then "SD image NAME is corrupt", naming `img`.
pub fn read_with<T>(img: &Path, path: &str, f: impl FnOnce(&mut dyn Read, u64) -> Result<T>) -> Result<T> {
    let parts = split_path(path)?;
    let broke = Cell::new(false);
    let r = with_fs(img, |fs| {
        let e = find(fs, &parts)?.ok_or_else(not_found)?;
        if e.is_dir() {
            return Err(Error::Format("Is a directory".into()));
        }
        let size = e.len();
        f(&mut Guarded { inner: e.to_file().take(size), broke: &broke }, size)
    });
    if broke.get() {
        let name = img.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
        return Err(Error::Format(format!("SD image {name} is corrupt")));
    }
    r
}

/// A reader whose panics are I/O errors (and noted in `broke`).
struct Guarded<'a, R> {
    inner: R,
    broke: &'a Cell<bool>,
}

impl<R: Read> Read for Guarded<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.broke.get() {
            return Err(io::Error::other("SD image is corrupt"));
        }
        catch_unwind(AssertUnwindSafe(|| self.inner.read(buf))).unwrap_or_else(|_| {
            self.broke.set(true);
            Err(io::Error::other("SD image is corrupt"))
        })
    }
}

/// The first `limit` bytes of file `path` (all of a shorter one) and its size, for a
/// viewer, without opening the image for writing.
pub fn read_head(img: &Path, path: &str, limit: u64) -> Result<(Vec<u8>, u64)> {
    let parts = split_path(path)?;
    with_fs(img, |fs| {
        let e = find(fs, &parts)?.ok_or_else(not_found)?;
        if e.is_dir() {
            return Err(Error::Format("Is a directory".into()));
        }
        let size = e.len();
        let mut out = Vec::with_capacity(size.min(limit) as usize);
        e.to_file().take(size.min(limit)).read_to_end(&mut out)?;
        Ok((out, size))
    })
}

/// `name` as a FAT long name fatfs accepts: `"*/:<>?\|`, control characters and
/// characters outside the BMP become `_`, trailing dots and spaces go, an empty name is
/// `_`, and a name over 255 bytes is cut before its extension.
pub fn fat_name(name: &str) -> String {
    let bad = |c: char| c < ' ' || c == '\u{7f}' || c > '\u{FFFF}' || "\"*/:<>?\\|".contains(c);
    let clean: String = name.chars().map(|c| if bad(c) { '_' } else { c }).collect();
    let trim = |s: &str| s.trim_end_matches(['.', ' ']).to_string();
    let mut out = trim(&clean);
    if out.len() > MAX_NAME {
        let (stem, ext) = match out.rfind('.') {
            Some(i) if out.len() - i < MAX_NAME / 2 => out.split_at(i),
            _ => (out.as_str(), ""),
        };
        let mut cut = MAX_NAME - ext.len();
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        out = trim(&format!("{}{ext}", trim(&stem[..cut])));
    }
    if out.is_empty() {
        out.push('_');
    }
    out
}

/// Windows `FILE_SHARE_READ`.
#[cfg(windows)]
const FILE_SHARE_READ: u32 = 1;
/// Bytes of a FAT long name fatfs takes (it counts UTF-8 bytes).
const MAX_NAME: usize = 255;
/// Folder nesting `remove_all` and folder moves follow; deeper means a directory loop.
const MAX_DEPTH: usize = 64;

type WriteFs = FileSystem<PartIo<ImgFile>>;

/// An SD image open for writing, for the length of one operation. Every change goes
/// through fatfs (data clusters first, then the directory entry and FAT); `close`
/// flushes and syncs the file. Paths are `"a/b/name"`, names compared without case.
///
/// Times: fatfs stamps what it creates (created/accessed dates, new folders) from the
/// UTC clock; the modification time of a written file is the one given, set on the
/// entry after its data (`File::set_modified`), UTC like every FAT time here.
pub struct SdWriter {
    fs: WriteFs,
    file: Rc<ImgShared>,
    budget: Budget,
}

/// The block loads left to the writer's `PartIo` and the amount one operation gets.
/// An operation on a whole folder (remove, move) gets it anew for every entry, and
/// may touch at most `max_entries` of them (more than the volume can hold: a loop).
struct Budget {
    left: Rc<Cell<u64>>,
    full: u64,
    entries: Cell<u64>,
    max_entries: u64,
    /// Puts `.` and `..` first in each new folder (see `part::DotFix`).
    dots: Rc<part::DotFix>,
}

impl Budget {
    fn new(left: Rc<Cell<u64>>, dots: Rc<part::DotFix>, len: u64, cluster: u32) -> Budget {
        // A directory entry takes 32 bytes.
        Budget { left, full: load_budget(len, cluster), entries: Cell::new(0), max_entries: len / 32, dots }
    }

    fn refill(&self) {
        self.left.set(self.full);
    }

    /// The next entry of a folder operation: a fresh budget.
    fn next_entry(&self) -> Result<()> {
        let n = self.entries.get() + 1;
        if n > self.max_entries {
            return Err(corrupt());
        }
        self.entries.set(n);
        self.refill();
        Ok(())
    }
}

impl SdWriter {
    /// Opens `img` for writing. `expect`: the stamp the caller listed it with; a
    /// different size or time is `Changed`. A file another program holds open is `Busy`
    /// (Windows); a volume reaching past the end of the file is refused as corrupt.
    pub fn open(img: &Path, expect: Option<&SdStamp>) -> Result<SdWriter> {
        let (mut file, SdLayout { start, len }) = open_rw(img, expect)?;
        // The FAT32 root folder's cluster (BPB offset 44), for `..` of folders in it.
        let mut root = [0u8; 4];
        file.seek(SeekFrom::Start(start + 44))?;
        file.read_exact(&mut root)?;
        let file = Rc::new(ImgShared { file, error: RefCell::new(None) });
        let left = Rc::new(Cell::new(load_budget(len, 0)));
        let dots = Rc::new(part::DotFix::default());
        let io = PartIo::new(ImgFile(file.clone()), start, len, true)
            .with_shared_budget(left.clone())
            .with_dot_fix(dots.clone());
        let opts = FsOptions::new().oem_cp_converter(&oem::CP866).time_provider(&UTC_CLOCK);
        let fs = guard(|| Ok(FileSystem::new(io, opts)?)).map_err(fs_error)?;
        if fs.fat_type() == FatType::Fat32 {
            dots.root.set(Some(u32::from_le_bytes(root)));
        }
        let budget = Budget::new(left, dots, len, fs.cluster_size());
        Ok(SdWriter { fs, file, budget })
    }

    /// Unmounts (FSInfo, clean flag), writes the cached block, syncs the file.
    pub fn close(self) -> Result<()> {
        let SdWriter { fs, file, budget } = self;
        budget.refill();
        // Dropping the file system drops its `PartIo`, which writes its last block.
        guard(|| Ok(fs.unmount()?)).map_err(fs_error)?;
        if let Some(e) = file.error.borrow_mut().take() {
            return Err(io_error(e));
        }
        file.file.sync_all().map_err(io_error)
    }

    /// `Some(is_dir)` when `path` exists (`""` is the root folder).
    pub fn exists(&self, path: &str) -> Option<bool> {
        let parts = split_path(path).ok()?;
        if parts.is_empty() {
            return Some(true);
        }
        self.run(|fs| Ok(find(fs, &parts)?.map(|e| e.is_dir()))).ok().flatten()
    }

    /// The bytes of file `path`, at most `limit` (more: `TooLarge`).
    pub fn read(&self, path: &str, limit: u64) -> Result<Vec<u8>> {
        let parts = split_path(path)?;
        self.run(|fs| read_in(fs, &parts, limit))
    }

    /// A new file `path` in an existing folder; a name already there is
    /// `Exists`. Out of space: what was written is removed, `DiskFull`.
    pub fn write_new(&mut self, path: &str, data: &[u8], modified: SystemTime) -> Result<()> {
        self.write_new_from(path, &mut &data[..], data.len() as u64, modified)
    }

    /// [`write_new`](Self::write_new) with the `len` bytes read from `src` as they are
    /// written (never held whole). A source shorter than `len` or failing to read: the
    /// file is removed again, an error.
    pub fn write_new_from(&mut self, path: &str, src: &mut dyn Read, len: u64, modified: SystemTime) -> Result<()> {
        let parts = named_path(path)?;
        check_size(len)?;
        self.run(|fs| {
            if find(fs, &parts)?.is_some() {
                return Err(exists());
            }
            write_file(fs, &parts.join("/"), src, len, modified)
        })
    }

    /// Writes `path` anew: the data goes to `~zxsn<N>.tmp` in the same folder, then the old
    /// file is removed and the new one takes its name. Out of space: the old file is
    /// intact, the temp file removed, `DiskFull`. A missing file is just written.
    pub fn replace(&mut self, path: &str, data: &[u8], modified: SystemTime) -> Result<()> {
        self.replace_from(path, &mut &data[..], data.len() as u64, modified)
    }

    /// [`replace`](Self::replace) with the `len` bytes read from `src` as they are written;
    /// a source that fails leaves the old file intact.
    pub fn replace_from(&mut self, path: &str, src: &mut dyn Read, len: u64, modified: SystemTime) -> Result<()> {
        let parts = named_path(path)?;
        check_size(len)?;
        self.run(|fs| {
            let Some(old) = find(fs, &parts)? else {
                return write_file(fs, &parts.join("/"), src, len, modified);
            };
            if old.is_dir() {
                return Err(exists());
            }
            let name = old.file_name();
            let (_, dir) = parts.split_last().expect("named");
            let tmp = temp_name(fs, dir)?;
            write_file(fs, &tmp, src, len, modified)?;
            let root = fs.root_dir();
            root.remove(&parts.join("/"))?;
            root.rename(&tmp, &root, &join(dir, &name))?;
            Ok(())
        })
    }

    /// Creates folder `dir` and its missing parents; an existing folder is fine.
    pub fn mkdir_all(&mut self, dir: &str) -> Result<()> {
        let parts = split_path(dir)?;
        self.run(|fs| {
            for i in 1..=parts.len() {
                new_dir(fs, &self.budget, &parts[..i].join("/"))?;
            }
            Ok(())
        })
    }

    /// Removes file or folder `path`, a folder with everything in it.
    pub fn remove_all(&mut self, path: &str) -> Result<()> {
        self.remove_all_with(path, &mut |_, _| true)
    }

    /// [`remove_all`](Self::remove_all) telling `each` about every file and folder
    /// (deepest first, `path` itself last): `each(path, false)` just before it is
    /// removed — `false` back stops with `Cancelled`, nothing more removed — and
    /// `each(path, true)` once it is gone (the answer is ignored).
    pub fn remove_all_with(&mut self, path: &str, each: &mut dyn FnMut(&str, bool) -> bool) -> Result<()> {
        let parts = named_path(path)?;
        self.run(|fs| {
            let e = find(fs, &parts)?.ok_or_else(not_found)?;
            remove_tree(fs, &self.budget, &parts.join("/"), e.is_dir(), 0, each)
        })
    }

    /// Files and folders `path` holds, itself included (1 for a file): what
    /// [`remove_all_with`](Self::remove_all_with) reports one by one.
    pub fn count_all(&mut self, path: &str) -> Result<usize> {
        let parts = named_path(path)?;
        self.run(|fs| {
            let e = find(fs, &parts)?.ok_or_else(not_found)?;
            count_tree(fs, &self.budget, &parts.join("/"), e.is_dir(), 0)
        })
    }

    /// Renames or moves `from` to `to` (folders too, anywhere in this image); an existing
    /// `to` is `Exists`, except a change of case of the same name.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        let (src, dst) = (named_path(from)?, named_path(to)?);
        self.run(|fs| {
            // Real long names, so an 8.3 alias (`LONGDI~1`) cannot hide that `to` is
            // inside `from`, or that both name the same entry.
            let src_c = canonical(fs, &src)?.ok_or_else(not_found)?;
            let (name, dst_dir) = dst.split_last().expect("named");
            let dst_dir_c = canonical(fs, dst_dir)?.ok_or_else(not_found)?;
            let src_s = src_c.join("/");
            let dst_s = join(&dst_dir_c.iter().map(String::as_str).collect::<Vec<_>>(), name);
            if upper(&dst_s).starts_with(&format!("{}/", upper(&src_s))) {
                return Err(Error::Format("Cannot move a folder into itself".into()));
            }
            let root = fs.root_dir();
            if let Some(there) = find(fs, &dst)? {
                let mut dst_c = dst_dir_c.clone();
                dst_c.push(there.file_name());
                if upper(&dst_c.join("/")) != upper(&src_s) {
                    return Err(exists());
                }
                // The same entry. A change of case of its long name goes through a temp
                // name (fatfs takes it as "already there"); its 8.3 alias is a no-op.
                let long = src_c.last().expect("named");
                if long.as_str() != *name && upper(long) == upper(name) {
                    let dir: Vec<&str> = src_c[..src_c.len() - 1].iter().map(String::as_str).collect();
                    let tmp = temp_name(fs, &dir)?;
                    root.rename(&src_s, &root, &tmp)?;
                    root.rename(&tmp, &root, &dst_s)?;
                }
                return Ok(());
            }
            let e = find(fs, &src)?.ok_or_else(not_found)?;
            let src_parent = upper(&src_c[..src_c.len() - 1].join("/"));
            if e.is_dir() && src_parent != upper(&dst_dir_c.join("/")) {
                // fatfs moves the entry but leaves `..` pointing at the old parent.
                move_dir(fs, &self.budget, &src_s, &dst_s, 0)
            } else {
                Ok(root.rename(&src_s, &root, &dst_s)?)
            }
        })
    }

    /// Runs one operation: a fresh read budget, panics as errors, fatfs errors mapped.
    fn run<T>(&self, f: impl FnOnce(&WriteFs) -> Result<T>) -> Result<T> {
        self.budget.refill();
        self.budget.entries.set(0);
        guard(|| f(&self.fs)).map_err(fs_error)
    }
}

/// The image file, shared by the `PartIo` inside fatfs and the `SdWriter` that syncs it.
struct ImgShared {
    file: File,
    /// The first failed write, kept because the last block is written when fatfs drops
    /// its disk and that error would be lost.
    error: RefCell<Option<io::Error>>,
}

struct ImgFile(Rc<ImgShared>);

impl Read for ImgFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&self.0.file).read(buf)
    }
}

impl Write for ImgFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&self.0.file).write(buf).inspect_err(|e| {
            let mut slot = self.0.error.borrow_mut();
            if slot.is_none() {
                *slot = Some(match e.raw_os_error() {
                    Some(code) => io::Error::from_raw_os_error(code),
                    None => io::Error::new(e.kind(), e.to_string()),
                });
            }
        })
    }
    fn flush(&mut self) -> io::Result<()> {
        (&self.0.file).flush()
    }
}

impl Seek for ImgFile {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        (&self.0.file).seek(p)
    }
}

/// `"a/b/c"` (slashes at the ends and doubled ones ignored) as its names; `""` is the root.
fn split_path(path: &str) -> Result<Vec<&str>> {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| *p == "." || *p == "..") {
        return Err(Error::Format(format!("Bad path: {path}")));
    }
    Ok(parts)
}

/// A path that names something (not the root).
fn named_path(path: &str) -> Result<Vec<&str>> {
    let parts = split_path(path)?;
    if parts.is_empty() {
        return Err(Error::Format(format!("Bad path: {path}")));
    }
    Ok(parts)
}

fn join(dir: &[&str], name: &str) -> String {
    dir.iter().copied().chain([name]).collect::<Vec<_>>().join("/")
}

fn upper(s: &str) -> String {
    s.chars().flat_map(char::to_uppercase).collect()
}

fn check_size(len: u64) -> Result<()> {
    if len > u64::from(u32::MAX) {
        return Err(Error::TooLarge);
    }
    Ok(())
}

fn exists() -> Error {
    Error::Exists
}

fn not_found() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "No such file or directory")
}

/// The entry `parts` names, compared as fatfs does (long or short name, any case);
/// `None` when it or its folder is missing.
fn find<'a, T: ReadWriteSeek>(fs: &'a FileSystem<T>, parts: &[&str]) -> Result<Option<DirEntry<'a, T>>> {
    let Some((name, dir)) = parts.split_last() else { return Ok(None) };
    let root = fs.root_dir();
    let d = if dir.is_empty() {
        root
    } else {
        match root.open_dir(&dir.join("/")) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        }
    };
    let want = upper(name);
    for (i, e) in d.iter().enumerate() {
        if i >= MAX_DIR_ENTRIES {
            return Err(corrupt());
        }
        let e = e?;
        if upper(&e.file_name()) == want || upper(&e.short_file_name()) == want {
            return Ok(Some(e));
        }
    }
    Ok(None)
}

/// The real long names along `parts` (an 8.3 alias resolves to its entry's long name);
/// `None` when one is missing.
fn canonical<T: ReadWriteSeek>(fs: &FileSystem<T>, parts: &[&str]) -> Result<Option<Vec<String>>> {
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        let path: Vec<&str> = out.iter().map(String::as_str).chain([*p]).collect();
        match find(fs, &path)? {
            Some(e) => out.push(e.file_name()),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// Names and kinds of the entries of folder `dir`, without `.` and `..`.
fn children<T: ReadWriteSeek>(fs: &FileSystem<T>, dir: &str) -> Result<Vec<(String, bool)>> {
    let mut out = Vec::new();
    for (i, e) in fs.root_dir().open_dir(dir)?.iter().enumerate() {
        if i >= MAX_DIR_ENTRIES {
            return Err(corrupt());
        }
        let e = e?;
        let name = e.file_name();
        if name != "." && name != ".." {
            out.push((name, e.is_dir()));
        }
    }
    Ok(out)
}

fn read_in<T: ReadWriteSeek>(fs: &FileSystem<T>, parts: &[&str], limit: u64) -> Result<Vec<u8>> {
    let e = find(fs, parts)?.ok_or_else(not_found)?;
    if e.is_dir() {
        return Err(Error::Format("Is a directory".into()));
    }
    let size = e.len();
    if size > limit {
        return Err(Error::TooLarge);
    }
    let mut out = alloc(size)?;
    e.to_file().take(size).read_to_end(&mut out)?;
    Ok(out)
}

/// An empty buffer with room for `size` bytes; memory that cannot be had is `TooLarge`
/// (not an abort with an image open for writing).
fn alloc(size: u64) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let size = usize::try_from(size).map_err(|_| Error::TooLarge)?;
    out.try_reserve_exact(size).map_err(|_| Error::TooLarge)?;
    Ok(out)
}

/// Creates file `path` with the `len` bytes of `src` and modification time `modified`;
/// on a failed write or read (or a short source) the file is removed again.
fn write_file<T: ReadWriteSeek>(
    fs: &FileSystem<T>,
    path: &str,
    src: &mut dyn Read,
    len: u64,
    modified: SystemTime,
) -> Result<()> {
    let root = fs.root_dir();
    let mut f = root.create_file(path)?;
    let written = io::copy(&mut src.take(len), &mut f).and_then(|n| {
        if n < len {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Source file changed"));
        }
        // Every write stamps "now"; the given time goes on last.
        // Relies on fatfs =0.3.6 (deprecated there, may change on an upgrade).
        #[allow(deprecated)]
        f.set_modified(system_to_fat(modified));
        f.flush()
    });
    drop(f);
    if let Err(e) = written {
        let _ = root.remove(path);
        return Err(e.into());
    }
    Ok(())
}

/// A `~zxsn<N>.tmp` name not used in folder `dir`, as a path.
fn temp_name<T: ReadWriteSeek>(fs: &FileSystem<T>, dir: &[&str]) -> Result<String> {
    for n in 0..1000 {
        let name = format!("~zxsn{n}.tmp");
        let path: Vec<&str> = dir.iter().copied().chain([name.as_str()]).collect();
        if find(fs, &path)?.is_none() {
            return Ok(path.join("/"));
        }
    }
    Err(Error::Format("No free temporary name".into()))
}

/// `img` opened for writing, with its FAT volume (see [`SdWriter::open`]).
fn open_rw(img: &Path, expect: Option<&SdStamp>) -> Result<(File, SdLayout)> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(true);
    // Others may read while we write, not write or delete: an emulator holding the
    // image open for writing makes this open fail with a sharing violation (`Busy`).
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut opts, FILE_SHARE_READ);
    let mut file = opts.open(img).map_err(io_error)?;
    let meta = file.metadata()?;
    if expect.is_some_and(|e| *e != SdStamp { len: meta.len(), modified: meta.modified().ok() }) {
        return Err(Error::Changed);
    }
    let (layout, whole) = probe_file(&mut file, meta.len()).ok_or_else(not_sd)?;
    if !whole {
        return Err(corrupt());
    }
    Ok((file, layout))
}

/// Creates folder `path` (an existing one is fine) with `.` and `..` as its first
/// entries (fatfs =0.3.6 puts a long-name entry before each).
fn new_dir<T: ReadWriteSeek>(fs: &FileSystem<T>, budget: &Budget, path: &str) -> Result<()> {
    fs.root_dir().create_dir(path)?;
    // The next disk access (by fatfs or the unmount) moves them.
    budget.dots.arm();
    Ok(())
}

fn remove_tree<T: ReadWriteSeek>(
    fs: &FileSystem<T>,
    budget: &Budget,
    path: &str,
    is_dir: bool,
    depth: usize,
    each: &mut dyn FnMut(&str, bool) -> bool,
) -> Result<()> {
    budget.next_entry()?;
    if is_dir {
        if depth >= MAX_DEPTH {
            return Err(corrupt());
        }
        for (name, sub) in children(fs, path)? {
            remove_tree(fs, budget, &format!("{path}/{name}"), sub, depth + 1, each)?;
        }
    }
    if !each(path, false) {
        return Err(Error::Cancelled);
    }
    fs.root_dir().remove(path)?;
    each(path, true);
    Ok(())
}

/// Entries of the tree at `path`, itself included.
fn count_tree<T: ReadWriteSeek>(fs: &FileSystem<T>, budget: &Budget, path: &str, is_dir: bool, depth: usize) -> Result<usize> {
    budget.next_entry()?;
    let mut n = 1;
    if is_dir {
        if depth >= MAX_DEPTH {
            return Err(corrupt());
        }
        for (name, sub) in children(fs, path)? {
            n += count_tree(fs, budget, &format!("{path}/{name}"), sub, depth + 1)?;
        }
    }
    Ok(n)
}

/// Moves folder `from` to a new `to` in another folder: a new folder (with a correct
/// `..`), its entries moved into it, the old one removed.
fn move_dir<T: ReadWriteSeek>(fs: &FileSystem<T>, budget: &Budget, from: &str, to: &str, depth: usize) -> Result<()> {
    budget.next_entry()?;
    if depth >= MAX_DEPTH {
        return Err(corrupt());
    }
    let root = fs.root_dir();
    new_dir(fs, budget, to)?;
    for (name, is_dir) in children(fs, from)? {
        let (src, dst) = (format!("{from}/{name}"), format!("{to}/{name}"));
        if is_dir {
            move_dir(fs, budget, &src, &dst, depth + 1)?;
        } else {
            budget.next_entry()?;
            root.rename(&src, &root, &dst)?;
        }
    }
    Ok(root.remove(from)?)
}

/// fatfs's "No space left on device" is `DiskFull`; a Windows sharing or lock
/// violation is `Busy`.
fn fs_error(e: Error) -> Error {
    match e {
        Error::Io(e) => io_error(e),
        e => e,
    }
}

fn io_error(e: io::Error) -> Error {
    // fatfs =0.3.6 reports a full volume only by this message (ErrorKind::Other).
    if e.kind() == io::ErrorKind::StorageFull || e.to_string() == "No space left on device" {
        return Error::DiskFull;
    }
    // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return Error::Busy;
    }
    Error::Io(e)
}

/// Bytes the SD readers on this thread have read from image files (for tests).
#[doc(hidden)]
pub fn bytes_read() -> u64 {
    part::bytes_read()
}

#[doc(hidden)]
pub fn reset_bytes_read() {
    part::reset_bytes_read()
}

type ReadFs = FileSystem<PartIo<File>>;

/// Mounts `img` read-only and runs `f` on it.
fn with_fs<T>(img: &Path, f: impl FnOnce(&ReadFs) -> Result<T>) -> Result<T> {
    let mut file = File::open(img)?;
    let file_len = file.metadata()?.len();
    let (SdLayout { start, len }, _) = probe_file(&mut file, file_len).ok_or_else(not_sd)?;
    let opts = FsOptions::new().oem_cp_converter(&oem::CP866).time_provider(&UTC_CLOCK);
    let io = PartIo::new(file, start, len, false).with_shared_budget(Rc::new(Cell::new(load_budget(len, 0))));
    guard(|| {
        let fs = FileSystem::new(io, opts)?;
        f(&fs)
    })
}

/// Runs fatfs code; a panic inside it (corrupt metadata it does not check) is an error.
fn guard<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(corrupt()))
}

fn not_sd() -> Error {
    Error::Format("Not an SD card image".into())
}

fn corrupt() -> Error {
    Error::Format("SD image is corrupt".into())
}

/// "Now" for the timestamps fatfs writes, in UTC.
#[derive(Debug)]
struct UtcClock;

static UTC_CLOCK: UtcClock = UtcClock;

impl fatfs::TimeProvider for UtcClock {
    fn get_current_date(&self) -> fatfs::Date {
        system_to_fat(SystemTime::now()).date
    }
    fn get_current_date_time(&self) -> fatfs::DateTime {
        system_to_fat(SystemTime::now())
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, u16, u16) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m as u16, d as u16)
}

/// A FAT time (taken as UTC) as a `SystemTime`; `None` for impossible dates and times.
pub(crate) fn fat_time(t: fatfs::DateTime) -> Option<SystemTime> {
    let (date, time) = (t.date, t.time);
    let (y, m, d) = (i64::from(date.year), i64::from(date.month), i64::from(date.day));
    if !(1..=12).contains(&m) || d < 1 || time.hour > 23 || time.min > 59 || time.sec > 59 || time.millis > 999 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    // Day 31 of a 30-day month (and so on) rolls into the next month: impossible.
    if civil_from_days(days) != (y, m as u16, d as u16) {
        return None;
    }
    let secs = days * 86_400 + i64::from(time.hour) * 3600 + i64::from(time.min) * 60 + i64::from(time.sec);
    let secs = u64::try_from(secs).ok()?;
    Some(UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_millis(u64::from(time.millis)))
}

/// `t` as a FAT time (UTC), clamped to 1980-01-01..=2107-12-31.
pub(crate) fn system_to_fat(t: SystemTime) -> fatfs::DateTime {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let (min_secs, max_secs) = (days_from_civil(1980, 1, 1) * 86_400, days_from_civil(2108, 1, 1) * 86_400 - 1);
    let secs = (d.as_secs().min(i64::MAX as u64) as i64).clamp(min_secs, max_secs);
    let millis = if secs == d.as_secs() as i64 { d.subsec_millis() as u16 } else { 0 };
    let (y, month, day) = civil_from_days(secs.div_euclid(86_400));
    let sod = secs.rem_euclid(86_400);
    fatfs::DateTime {
        date: fatfs::Date { year: y as u16, month, day },
        time: fatfs::Time { hour: (sod / 3600) as u16, min: (sod / 60 % 60) as u16, sec: (sod % 60) as u16, millis },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(year: u16, month: u16, day: u16, hour: u16, min: u16, sec: u16) -> fatfs::DateTime {
        fatfs::DateTime { date: fatfs::Date { year, month, day }, time: fatfs::Time { hour, min, sec, millis: 0 } }
    }

    #[test]
    fn fat_time_round_trip() {
        let t = fat_time(dt(2026, 11, 14, 13, 5, 42)).unwrap();
        assert_eq!(t.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_794_661_542);
        assert_eq!(system_to_fat(t), dt(2026, 11, 14, 13, 5, 42));
        assert!(fat_time(dt(1980, 1, 1, 0, 0, 0)).is_some());
        assert!(fat_time(dt(2024, 2, 29, 0, 0, 0)).is_some());
    }

    #[test]
    fn impossible_fat_times_are_none() {
        assert_eq!(fat_time(dt(1980, 0, 0, 0, 0, 0)), None);
        assert_eq!(fat_time(dt(2023, 2, 29, 0, 0, 0)), None);
        assert_eq!(fat_time(dt(2023, 4, 31, 0, 0, 0)), None);
        assert_eq!(fat_time(dt(2023, 13, 1, 0, 0, 0)), None);
        assert_eq!(fat_time(dt(2023, 1, 1, 24, 0, 0)), None);
        assert_eq!(fat_time(dt(2023, 1, 1, 0, 60, 0)), None);
        assert_eq!(fat_time(dt(2023, 1, 1, 0, 0, 62)), None);
    }

    #[test]
    fn system_to_fat_clamps() {
        assert_eq!(system_to_fat(UNIX_EPOCH), dt(1980, 1, 1, 0, 0, 0));
        let far = UNIX_EPOCH + Duration::from_secs(10_000_000_000);
        assert_eq!(system_to_fat(far), dt(2107, 12, 31, 23, 59, 59));
    }
}
