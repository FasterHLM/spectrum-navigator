//! +3e IDEDOS hard disks in an HDF image, read only: the partition table and the +3DOS
//! partitions (CP/M 2.2 file systems of 512-byte sectors), partitions shown as folders.
//!
//! The format, as the +3e documentation, ResiDOS' `idedos.h` and the idedosfs sources give it:
//!
//! - The system partition starts at cylinder 0, head 0 (or head 1, to leave an MBR at sector 0), sector 1;
//!   its first sectors are the partition table: 64-byte entries, the first being the system
//!   partition itself, named `PLUSIDEDOS` (space padded) with type 1.
//! - An entry: `0x00` name (16), `0x10` type, `0x11` start cylinder (word), `0x13` start head,
//!   `0x14` end cylinder (word), `0x16` end head, `0x17` largest logical sector (long),
//!   `0x20` 32 bytes of type-specific data.
//! - The system partition's data: cylinders (word, `0x20`), heads (`0x22`), sectors per track
//!   (`0x23`), sectors per cylinder (word, `0x24`), largest partition number (word, `0x26`).
//! - A partition starts at sector `(cylinder * heads + head) * sectors per track` of the disk.
//! - A +3DOS partition (type 3) holds the CP/M disk parameter block at `0x20`: SPT (word, in
//!   128-byte records per track), BSH, BLM, EXM, DSM (word), DRM (word), AL0, AL1, CKS (word),
//!   OFF (word, reserved tracks), PSH, PHM. The reserved tracks come first, then the blocks;
//!   the directory takes the first blocks (the leading ones in AL0/AL1).
//! - Directory entries are CP/M's: user, name, extension, extent, S1, S2, record count and 16
//!   one-byte (or, from 256 blocks, 8 two-byte) block numbers.
//!
//! An HDF with the "halved" flag (8-bit interface) keeps 256 bytes per sector and the
//! partitions' sectors are 256 bytes (as idedosfs reads them); a disk written by an 8-bit
//! interface without the flag has every byte followed by a zero byte ("interleaved"), and is
//! read that way when its table is not found in plain bytes.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::bsdos::Loc;
use crate::hdf::HdfHeader;
use crate::plus3::{amsdos, header, Plus3Entry, Plus3File};
use crate::{Error, Result};

const SYSTEM_NAME: &[u8; 16] = b"PLUSIDEDOS      ";
const ENTRY: usize = 64;
const TYPE_SYSTEM: u8 = 1;
const TYPE_PLUS3DOS: u8 = 3;
/// Sectors scanned for the system partition (LBA 0, or head 1 behind an MBR).
const SCAN_SECTORS: u64 = 64;
/// Partition table entries read at most.
const MAX_PARTS: usize = 4096;
const DIR_ENTRY: usize = 32;
const HEADER_LEN: usize = 128;
/// Directory entries read at most (a damaged XDPB cannot make this big).
const MAX_DIR_ENTRIES: usize = 8192;

fn bad(msg: &str) -> Error {
    Error::Format(format!("IDEDOS: {msg}"))
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// Where the disk's bytes are.
#[derive(Debug)]
enum Src {
    Bytes(Vec<u8>),
    File(PathBuf),
}

/// Disk bytes: where they are and how the file stores them.
#[derive(Debug)]
struct Disk {
    src: Src,
    data_offset: u64,
    /// Every byte is followed by a zero byte in the file.
    interleaved: bool,
    /// Bytes of a sector as IDEDOS counts them: 512, or 256 for an 8-bit disk.
    sector: u64,
}

impl Disk {
    /// Bytes of the disk the file holds.
    fn len(&self) -> u64 {
        let raw = match &self.src {
            Src::Bytes(b) => b.len() as u64,
            Src::File(p) => std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
        };
        let n = raw.saturating_sub(self.data_offset);
        if self.interleaved {
            n / 2
        } else {
            n
        }
    }

    fn read(&self, at: u64, buf: &mut [u8]) -> Result<()> {
        at.checked_add(buf.len() as u64).filter(|&e| e <= self.len()).ok_or_else(|| bad("data lies outside the image"))?;
        let (from, n) = if self.interleaved { (self.data_offset + at * 2, buf.len() * 2) } else { (self.data_offset + at, buf.len()) };
        let mut raw = vec![0u8; n];
        match &self.src {
            Src::Bytes(b) => raw.copy_from_slice(&b[from as usize..from as usize + n]),
            Src::File(p) => {
                let mut f = File::open(p)?;
                f.seek(SeekFrom::Start(from))?;
                f.read_exact(&mut raw)?;
            }
        }
        if self.interleaved {
            for (d, s) in buf.iter_mut().zip(raw.iter().step_by(2)) {
                *d = *s;
            }
        } else {
            buf.copy_from_slice(&raw);
        }
        Ok(())
    }

    fn read_vec(&self, at: u64, n: usize) -> Result<Vec<u8>> {
        let mut v = vec![0u8; n];
        self.read(at, &mut v)?;
        Ok(v)
    }
}

/// Geometry from the system partition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub cylinders: u16,
    pub heads: u8,
    pub sectors: u8,
}

/// The CP/M disk parameter block of a +3DOS partition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Xdpb {
    spt: u16,
    bsh: u8,
    exm: u8,
    dsm: u16,
    drm: u16,
    al: u16,
    off: u16,
}

impl Xdpb {
    fn parse(x: &[u8]) -> Result<Xdpb> {
        let x = Xdpb { spt: word(x, 0), bsh: x[2], exm: x[4], dsm: word(x, 5), drm: word(x, 7), al: u16::from_be_bytes([x[9], x[10]]), off: word(x, 13) };
        if !(3..=7).contains(&x.bsh) || x.spt == 0 || x.dir_blocks() == 0 {
            return Err(bad("the partition has no usable +3DOS parameters (not formatted?)"));
        }
        if u32::from(x.drm) + 1 > x.dir_blocks() * x.block_size() as u32 / DIR_ENTRY as u32 || u32::from(x.dsm) < x.dir_blocks() {
            return Err(bad("the partition's +3DOS parameters are inconsistent"));
        }
        Ok(x)
    }

    fn block_size(&self) -> usize {
        128 << self.bsh
    }

    /// Directory blocks: the leading bits of AL0/AL1.
    fn dir_blocks(&self) -> u32 {
        self.al.leading_ones()
    }

    /// Bytes before block 0: the reserved tracks.
    fn base(&self) -> u64 {
        u64::from(self.off) * u64::from(self.spt) * 128
    }

    fn blocks(&self) -> usize {
        usize::from(self.dsm) + 1
    }
}

/// A partition table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    /// Place in the table (0 is the system partition).
    pub index: usize,
    pub name: String,
    pub typ: u8,
    /// First byte of the partition on the disk.
    pub start: u64,
    /// Bytes from the start to the end cylinder and head.
    pub len: u64,
    xdpb: Option<Xdpb>,
}

impl Partition {
    pub fn type_name(&self) -> &'static str {
        match self.typ {
            1 => "System",
            2 => "Swap",
            3 => "+3DOS",
            4 => "CP/M",
            5 => "Boot",
            0x0F => "Movie",
            0x10 => "FAT16",
            0x20 => "UZIX",
            0x30 => "TR-DOS",
            0x31 => "+D",
            0x32 => "MB-02",
            0x33 => "TOS A.2",
            0x40 => "+3 disks",
            0x41 => "Elwro 800",
            0x48 => "CPC/PCW",
            _ => "Other",
        }
    }

    /// A +3DOS partition with readable parameters: a folder.
    pub fn is_folder(&self) -> bool {
        self.typ == TYPE_PLUS3DOS && self.xdpb.is_some()
    }
}

/// A file of an open +3DOS partition.
#[derive(Debug, Clone)]
struct VolFile {
    entry: Plus3Entry,
    blocks: Vec<u16>,
}

/// A +3DOS partition read.
#[derive(Debug)]
struct Volume {
    part: usize,
    files: Vec<VolFile>,
    free_blocks: usize,
    block_size: usize,
    /// Files left out: a block number outside the partition, a damaged entry.
    skipped: usize,
}

/// A +3e IDEDOS disk in an HDF: the partitions, and the files of the one the panel is in.
#[derive(Debug)]
pub struct Idedos {
    disk: Disk,
    header: HdfHeader,
    pub geometry: Geometry,
    parts: Vec<Partition>,
    vol: Option<Volume>,
    /// The system partition starts on head 1 (an MBR in sector 0, "extended IDEDOS").
    pub shared_mbr: bool,
}

impl Idedos {
    /// An HDF in memory (a gzip-free file of at most `MAX_IMAGE_BYTES`).
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Idedos> {
        let header = HdfHeader::parse(&bytes, bytes.len() as u64)?;
        Idedos::open_with(header, Src::Bytes(bytes))
    }

    /// An HDF read where it lies (a large disk is not copied).
    pub fn open_file(path: &Path) -> Result<Idedos> {
        let mut f = File::open(path)?;
        let len = f.metadata()?.len();
        let mut head = [0u8; crate::hdf::HEADER_LEN];
        f.read_exact(&mut head).map_err(|_| bad("not an HDF image"))?;
        let header = HdfHeader::parse(&head, len)?;
        Idedos::open_with(header, Src::File(path.to_path_buf()))
    }

    fn open_with(header: HdfHeader, src: Src) -> Result<Idedos> {
        let mut found = None;
        for interleaved in [false, true] {
            // `halved` files keep 256 bytes per sector; so does a plain 8-bit (interleaved) disk.
            let disk = Disk { src: clone_src(&src), data_offset: header.data_offset, interleaved, sector: if header.halved || interleaved { 256 } else { 512 } };
            if interleaved && header.halved {
                break;
            }
            if let Some(sys) = find_system(&disk)? {
                found = Some((disk, sys));
                break;
            }
        }
        let Some((disk, sys)) = found else {
            return Err(bad("no PLUSIDEDOS partition table"));
        };
        let geometry = sys.geometry;
        let shared_mbr = sys.lba != 0;
        let parts = read_table(&disk, &sys)?;
        Ok(Idedos { disk, header, geometry, parts, vol: None, shared_mbr })
    }

    pub fn header(&self) -> &HdfHeader {
        &self.header
    }

    pub fn partitions(&self) -> &[Partition] {
        &self.parts
    }

    /// True if the disk's bytes are stored as an 8-bit interface wrote them.
    pub fn eight_bit(&self) -> bool {
        self.disk.sector == 256
    }

    /// Bytes in the disk data.
    pub fn disk_bytes(&self) -> u64 {
        self.disk.len()
    }

    /// Lines for F3.
    pub fn info_lines(&self, file_len: u64) -> Vec<String> {
        let mut out = self.header.info_lines(file_len);
        out.push(format!(
            "IDEDOS: {} cylinders, {} heads, {} sectors per track, {} partitions{}",
            self.geometry.cylinders,
            self.geometry.heads,
            self.geometry.sectors,
            self.parts.len().saturating_sub(1),
            if self.shared_mbr { ", MBR in sector 0" } else { "" }
        ));
        if self.disk.interleaved {
            out.push("Bytes are stored every other byte (8-bit interface)".to_string());
        }
        out
    }

    /// One line per partition: name, type, size.
    pub fn partition_lines(&self) -> Vec<String> {
        self.top_rows().iter().map(|p| format!("{:<16} {:<8} {:>9}K", p.name, p.type_name(), p.len / 1024)).collect()
    }

    /// The folder (partition) the panel is in.
    pub fn folder(&self) -> Option<Loc> {
        self.vol.as_ref().map(|v| Loc { disk: v.part, dir: 0 })
    }

    pub fn set_folder(&mut self, f: Option<Loc>) -> Result<()> {
        match f {
            None => {
                self.vol = None;
                Ok(())
            }
            Some(l) => self.open_partition(l.disk),
        }
    }

    pub fn sub_folder(&self, idx: usize) -> Option<Loc> {
        if self.vol.is_some() {
            return None;
        }
        let rows = self.top_rows();
        let p = rows.get(idx)?;
        p.is_folder().then_some(Loc { disk: p.index, dir: 0 })
    }

    pub fn enter(&mut self, idx: usize) -> Result<bool> {
        match self.sub_folder(idx) {
            Some(l) => self.open_partition(l.disk).map(|_| true),
            None => Ok(false),
        }
    }

    pub fn up_folder(&self) -> Option<Option<Loc>> {
        self.vol.as_ref().map(|_| None)
    }

    pub fn path_text(&self) -> String {
        match &self.vol {
            Some(v) => format!("{}/", self.parts[v.part].name),
            None => String::new(),
        }
    }

    /// Partitions listed at the top of the disk: every one but free and unused entries and
    /// the system partition's own row.
    pub fn top_rows(&self) -> Vec<&Partition> {
        self.parts.iter().filter(|p| p.typ != 0 && p.typ < 0xFE && p.typ != TYPE_SYSTEM).collect()
    }

    /// Files of the partition the panel is in.
    pub fn files(&self) -> Vec<&Plus3Entry> {
        self.vol.as_ref().map(|v| v.files.iter().map(|f| &f.entry).collect()).unwrap_or_default()
    }

    pub fn in_partition(&self) -> bool {
        self.vol.is_some()
    }

    /// Rows at this level.
    pub fn row_count(&self) -> usize {
        match &self.vol {
            Some(v) => v.files.len(),
            None => self.top_rows().len(),
        }
    }

    /// Free kilobytes of the open partition.
    pub fn free_kb(&self) -> Option<u32> {
        self.vol.as_ref().map(|v| (v.free_blocks * v.block_size / 1024) as u32)
    }

    /// Files a damaged partition left out of the listing.
    pub fn skipped(&self) -> usize {
        self.vol.as_ref().map_or(0, |v| v.skipped)
    }

    /// Bytes of partition `idx` (`index` of a [`Partition`]) on the disk, e.g. to copy it.
    pub fn read_partition(&self, index: usize, limit: u64) -> Result<Vec<u8>> {
        let p = self.parts.iter().find(|p| p.index == index).ok_or_else(|| bad("no such partition"))?;
        if p.len > limit {
            return Err(Error::TooLarge);
        }
        self.disk.read_vec(p.start, p.len as usize)
    }

    fn open_partition(&mut self, index: usize) -> Result<()> {
        let p = self.parts.iter().find(|p| p.index == index).ok_or_else(|| bad("no such partition"))?;
        if p.typ != TYPE_PLUS3DOS {
            return Err(bad(&format!("{} partition ({}): not a +3DOS file system", p.type_name(), p.name)));
        }
        let x = p.xdpb.ok_or_else(|| bad("the partition has no usable +3DOS parameters (not formatted?)"))?;
        let vol = read_volume(&self.disk, p, &x)?;
        self.vol = Some(vol);
        Ok(())
    }

    /// File `idx` of the open partition.
    pub fn load(&self, idx: usize) -> Result<Plus3File> {
        let v = self.vol.as_ref().ok_or_else(|| bad("not inside a partition"))?;
        let f = v.files.get(idx).ok_or_else(|| bad("no such file"))?;
        let p = &self.parts[v.part];
        let x = p.xdpb.ok_or_else(|| bad("no parameters"))?;
        let skip = if f.entry.header.is_some() { HEADER_LEN } else { 0 };
        let want = skip + f.entry.size as usize;
        let bs = x.block_size();
        let mut raw = Vec::with_capacity(want);
        for &b in &f.blocks {
            if raw.len() >= want {
                break;
            }
            let at = p.start + x.base() + u64::from(b) * bs as u64;
            raw.extend(self.disk.read_vec(at, bs)?);
        }
        if raw.len() < want {
            return Err(bad("file data truncated"));
        }
        Ok(Plus3File {
            name: f.entry.name,
            ext: f.entry.ext,
            user: f.entry.user,
            header: f.entry.header,
            data: raw[skip..want].to_vec(),
        })
    }

    /// The bytes of the disk file when it is kept in memory (empty for one read in place).
    pub fn to_bytes(&self) -> Vec<u8> {
        match &self.disk.src {
            Src::Bytes(b) => b.clone(),
            Src::File(_) => Vec::new(),
        }
    }
}

fn clone_src(s: &Src) -> Src {
    match s {
        Src::Bytes(b) => Src::Bytes(b.clone()),
        Src::File(p) => Src::File(p.clone()),
    }
}

/// The system partition's place and the geometry in it.
struct SystemPart {
    /// Sector of the table.
    lba: u64,
    geometry: Geometry,
    max_part: u16,
    /// Largest logical sector of the system partition: the table is that many sectors.
    last: u32,
}

fn find_system(d: &Disk) -> Result<Option<SystemPart>> {
    let sectors = (d.len() / d.sector).min(SCAN_SECTORS);
    for lba in 0..sectors {
        let mut e = [0u8; ENTRY];
        d.read(lba * d.sector, &mut e)?;
        if &e[..16] != SYSTEM_NAME || e[0x10] != TYPE_SYSTEM {
            continue;
        }
        let geometry = Geometry { cylinders: word(&e, 0x20), heads: e[0x22], sectors: e[0x23] };
        if geometry.heads == 0 || geometry.sectors == 0 {
            return Err(bad("the system partition has no disk geometry"));
        }
        let last = u32::from_le_bytes([e[0x17], e[0x18], e[0x19], e[0x1A]]);
        return Ok(Some(SystemPart { lba, geometry, max_part: word(&e, 0x26), last }));
    }
    Ok(None)
}

fn read_table(d: &Disk, sys: &SystemPart) -> Result<Vec<Partition>> {
    let g = sys.geometry;
    let table_bytes = (u64::from(sys.last) + 1).saturating_mul(d.sector);
    let max = (usize::from(sys.max_part) + 1).min((table_bytes / ENTRY as u64) as usize).min(MAX_PARTS);
    let n = max.max(1);
    let start = sys.lba * d.sector;
    let bytes = d.read_vec(start, (n * ENTRY).min((d.len().saturating_sub(start)) as usize))?;
    let mut out = Vec::new();
    for (i, e) in bytes.as_chunks::<ENTRY>().0.iter().enumerate() {
        let typ = e[0x10];
        if typ == 0 {
            continue;
        }
        let name: String = e[..16].iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '_' }).collect();
        let first = u64::from(word(e, 0x11)) * u64::from(g.heads) + u64::from(e[0x13]);
        let last = u64::from(word(e, 0x14)) * u64::from(g.heads) + u64::from(e[0x16]);
        let start_sec = first * u64::from(g.sectors);
        let len_sec = (last + 1).saturating_sub(first) * u64::from(g.sectors);
        let xdpb = (typ == TYPE_PLUS3DOS).then(|| Xdpb::parse(&e[0x20..0x3C]).ok()).flatten();
        out.push(Partition { index: i, name: name.trim_end().to_string(), typ, start: start_sec * d.sector, len: len_sec * d.sector, xdpb });
    }
    Ok(out)
}

fn read_volume(d: &Disk, p: &Partition, x: &Xdpb) -> Result<Volume> {
    let bs = x.block_size();
    let blocks = x.blocks();
    if x.base() + (blocks * bs) as u64 > p.len || p.start + p.len > d.len() {
        return Err(bad("the partition's file system is larger than the partition (damaged table?)"));
    }
    let entries = (usize::from(x.drm) + 1).min(MAX_DIR_ENTRIES);
    let dir = d.read_vec(p.start + x.base(), entries * DIR_ENTRY)?;
    let wide = blocks > 255;
    let dir_blocks = x.dir_blocks() as usize;

    struct Ext {
        user: u8,
        name: [u8; 8],
        ext: [u8; 3],
        xn: u16,
        rc: u8,
        blocks: Vec<u16>,
    }
    let mut exts: Vec<Ext> = Vec::new();
    for e in dir.as_chunks::<DIR_ENTRY>().0.iter() {
        if e[0] > 15 {
            continue;
        }
        let mut name = [0u8; 8];
        let mut ext = [0u8; 3];
        for (d, s) in name.iter_mut().zip(&e[1..9]) {
            *d = s & 0x7F;
        }
        for (d, s) in ext.iter_mut().zip(&e[9..12]) {
            *d = s & 0x7F;
        }
        let ptrs: Vec<u16> = if wide {
            e[16..32].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect()
        } else {
            e[16..32].iter().map(|&b| u16::from(b)).collect()
        };
        exts.push(Ext {
            user: e[0],
            name,
            ext,
            xn: u16::from(e[12] & 0x1F) | (u16::from(e[14] & 0x3F) << 5),
            rc: e[15],
            blocks: ptrs.into_iter().filter(|&b| b != 0).collect(),
        });
    }
    let mut used = vec![false; blocks];
    for u in used.iter_mut().take(dir_blocks) {
        *u = true;
    }
    // Files in order of first appearance; an extent past the end of the disk drops its file.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, e) in exts.iter().enumerate() {
        match groups.iter_mut().find(|g| {
            let f = &exts[g[0]];
            (f.user, f.name, f.ext) == (e.user, e.name, e.ext)
        }) {
            Some(g) => g.push(i),
            None => groups.push(vec![i]),
        }
    }
    let mut files = Vec::new();
    let mut skipped = 0;
    for mut g in groups {
        g.sort_by_key(|&i| exts[i].xn);
        let all: Vec<u16> = g.iter().flat_map(|&i| exts[i].blocks.iter().copied()).collect();
        if all.iter().any(|&b| usize::from(b) >= blocks || usize::from(b) < dir_blocks) {
            skipped += 1;
            continue;
        }
        let first = &exts[g[0]];
        let last = &exts[g[g.len() - 1]];
        // The records of the last extent count from logical extent 0 of the file.
        let records = u64::from(last.xn) * 128 + u64::from(last.rc.min(128));
        let avail = (all.len() * bs) as u64;
        let rec_size = (records * 128).min(avail);
        let head = match all.first() {
            Some(&b) if first.xn / (u16::from(x.exm) + 1) == 0 => d.read_vec(p.start + x.base() + u64::from(b) * bs as u64, HEADER_LEN.min(bs)).ok(),
            _ => None,
        };
        let hdr = head.as_deref().and_then(header::parse).filter(|&(_, total)| total as usize >= HEADER_LEN);
        let (hd, size) = match hdr {
            Some((h, total)) => (Some(h), u64::from(total).min(avail) - HEADER_LEN as u64),
            None => (None, rec_size),
        };
        let ams = if hd.is_none() { head.as_deref().and_then(amsdos::parse) } else { None };
        for &b in &all {
            used[usize::from(b)] = true;
        }
        files.push(VolFile {
            entry: Plus3Entry { name: first.name, ext: first.ext, user: first.user, header: hd, amsdos: ams, size: size.min(u64::from(u32::MAX)) as u32 },
            blocks: all,
        });
    }
    let free_blocks = used.iter().filter(|&&u| !u).count();
    Ok(Volume { part: p.index, files, free_blocks, block_size: bs, skipped })
}
