//! SD images: folder entries as FAT drivers expect them, the repair of folders made by
//! earlier versions, big multi-file operations, loops in corrupt folders.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use zxsn_core::sd::{self, create_image, list, probe, repair_dots, SdLayout, SdWriter};
use zxsn_core::Error;

fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_794_661_543)
}

fn new_img(d: &tempfile::TempDir, name: &str, mb: u32) -> PathBuf {
    let img = d.path().join(name);
    create_image(&img, mb).unwrap();
    img
}

/// The volume as raw bytes: boot sector values, clusters, FAT entries.
struct Raw {
    f: File,
    start: u64,
    bps: u64,
    cluster: u64,
    fat_at: u64,
    data_at: u64,
    root_at: u64,
    fat32: bool,
    root_cluster: u32,
}

impl Raw {
    fn open(img: &Path) -> Raw {
        let SdLayout { start, .. } = probe(img).unwrap();
        let mut f = OpenOptions::new().read(true).write(true).open(img).unwrap();
        let mut b = [0u8; 512];
        f.seek(SeekFrom::Start(start)).unwrap();
        f.read_exact(&mut b).unwrap();
        let u16_at = |o: usize| u64::from(u16::from_le_bytes([b[o], b[o + 1]]));
        let u32_at = |o: usize| u64::from(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
        let (bps, spc, reserved, fats, root_entries) = (u16_at(11), u64::from(b[13]), u16_at(14), u64::from(b[16]), u16_at(17));
        let fat32 = u16_at(22) == 0;
        let fat_sectors = if fat32 { u32_at(36) } else { u16_at(22) };
        let root_at = (reserved + fats * fat_sectors) * bps;
        let data_at = root_at + (root_entries * 32).div_ceil(bps) * bps;
        Raw {
            f,
            start,
            bps,
            cluster: spc * bps,
            fat_at: reserved * bps,
            data_at,
            root_at,
            fat32,
            root_cluster: u32_at(44) as u32,
        }
    }

    fn read(&mut self, at: u64, n: usize) -> Vec<u8> {
        let mut v = vec![0u8; n];
        self.f.seek(SeekFrom::Start(self.start + at)).unwrap();
        self.f.read_exact(&mut v).unwrap();
        v
    }

    fn write(&mut self, at: u64, data: &[u8]) {
        self.f.seek(SeekFrom::Start(self.start + at)).unwrap();
        self.f.write_all(data).unwrap();
    }

    fn cluster_at(&self, c: u32) -> u64 {
        self.data_at + u64::from(c - 2) * self.cluster
    }

    /// The first bytes of folder `c` (0: the FAT12/16 root).
    fn folder(&mut self, c: u32) -> Vec<u8> {
        let at = if c == 0 { self.root_at } else { self.cluster_at(c) };
        let n = self.cluster.max(512) as usize;
        self.read(at, n)
    }

    /// First cluster of the entry with 8.3 name `sfn` (11 bytes) in folder `c`.
    fn find(&mut self, c: u32, sfn: &[u8; 11]) -> u32 {
        let raw = self.folder(c);
        let e = raw.chunks(32).find(|e| &e[..11] == sfn && e[11] != 0x0F).expect("entry");
        let hi = if self.fat32 { u32::from(u16::from_le_bytes([e[20], e[21]])) << 16 } else { 0 };
        hi | u32::from(u16::from_le_bytes([e[26], e[27]]))
    }

    fn root(&self) -> u32 {
        if self.fat32 {
            self.root_cluster
        } else {
            0
        }
    }

    fn set_fat(&mut self, c: u32, v: u32) {
        if self.fat32 {
            self.write(self.fat_at + u64::from(c) * 4, &v.to_le_bytes());
        } else {
            self.write(self.fat_at + u64::from(c) * 2, &(v as u16).to_le_bytes());
        }
    }
}

fn cluster_of(e: &[u8]) -> u32 {
    u32::from(u16::from_le_bytes([e[20], e[21]])) << 16 | u32::from(u16::from_le_bytes([e[26], e[27]]))
}

/// Asserts folder `c` starts with `.` (itself) and `..` (`parent`, 0 for the root).
fn assert_dots(raw: &mut Raw, c: u32, parent: u32) {
    let f = raw.folder(c);
    assert_eq!(&f[..11], b".          ", "first entry of folder {c}");
    assert_eq!(f[11] & 0x10, 0x10);
    assert_eq!(cluster_of(&f[..32]), c);
    assert_eq!(&f[32..43], b"..         ", "second entry of folder {c}");
    assert_eq!(cluster_of(&f[32..64]), parent, "`..` of folder {c}");
}

/// A partition window for fatfs itself (the crate's `PartIo` is private).
struct Slice {
    f: File,
    start: u64,
    len: u64,
    pos: u64,
}

impl Read for Slice {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = (self.len.saturating_sub(self.pos)).min(buf.len() as u64) as usize;
        self.f.seek(SeekFrom::Start(self.start + self.pos))?;
        let n = self.f.read(&mut buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Write for Slice {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = (self.len.saturating_sub(self.pos)).min(buf.len() as u64) as usize;
        self.f.seek(SeekFrom::Start(self.start + self.pos))?;
        let n = self.f.write(&buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.f.flush()
    }
}

impl Seek for Slice {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.pos = match p {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(d) => (self.pos as i64 + d) as u64,
            SeekFrom::End(d) => (self.len as i64 + d) as u64,
        };
        Ok(self.pos)
    }
}

/// Folders made by plain fatfs =0.3.6, as earlier versions of sn made them.
fn plain_fatfs_mkdirs(img: &Path, dirs: &[&str]) {
    let SdLayout { start, len } = probe(img).unwrap();
    let f = OpenOptions::new().read(true).write(true).open(img).unwrap();
    let fs = fatfs::FileSystem::new(Slice { f, start, len, pos: 0 }, fatfs::FsOptions::new()).unwrap();
    for d in dirs {
        fs.root_dir().create_dir(d).unwrap();
    }
    fs.root_dir().create_file("soft/games/a.tap").unwrap().write_all(b"tape").unwrap();
    fs.unmount().unwrap();
}

#[test]
fn new_folders_have_dot_entries_first() {
    let d = tempfile::tempdir().unwrap();
    for (name, mb) in [("fat32.img", 512), ("fat16.img", 64)] {
        let img = new_img(&d, name, mb);
        let mut w = SdWriter::open(&img, None).unwrap();
        w.mkdir_all("soft/Games").unwrap();
        // The folder is used at once: its entries go after `.` and `..`.
        w.write_new("soft/Games/a.tap", b"tape", t0()).unwrap();
        w.mkdir_all("soft/Demos").unwrap();
        w.mkdir_all("other").unwrap();
        w.rename("soft/Demos", "other/Demos").unwrap();
        w.close().unwrap();
        let mut raw = Raw::open(&img);
        let root = raw.root();
        let soft = raw.find(root, b"SOFT       ");
        assert_dots(&mut raw, soft, 0);
        let games = raw.find(soft, b"GAMES      ");
        assert_dots(&mut raw, games, soft);
        let other = raw.find(root, b"OTHER      ");
        let demos = raw.find(other, b"DEMOS      ");
        assert_dots(&mut raw, demos, other);
        drop(raw);
        assert_eq!(sd::read_file(&img, "soft/Games/a.tap", 100).unwrap(), b"tape", "{name}");
        let names: Vec<String> = list(&img, "soft/Games/").unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["a.tap"]);
        // Nothing left to repair.
        assert_eq!(repair_dots(&img, None).unwrap(), 0, "{name}");
    }
}

#[test]
fn repair_puts_dot_entries_first() {
    let d = tempfile::tempdir().unwrap();
    for (name, mb) in [("fat32.img", 512), ("fat16.img", 64)] {
        let img = new_img(&d, name, mb);
        plain_fatfs_mkdirs(&img, &["soft", "soft/games", "soft/games/a", "x"]);
        let mut raw = Raw::open(&img);
        let soft = raw.find(raw.root(), b"SOFT       ");
        let f = raw.folder(soft);
        assert_eq!((f[0], f[11], &f[32..43]), (0x41, 0x0F, &b".          "[..]), "fatfs 0.3.6 as it is");
        drop(raw);
        assert_eq!(repair_dots(&img, None).unwrap(), 4, "{name}");
        let mut raw = Raw::open(&img);
        let root = raw.root();
        let soft = raw.find(root, b"SOFT       ");
        assert_dots(&mut raw, soft, 0);
        let games = raw.find(soft, b"GAMES      ");
        assert_dots(&mut raw, games, soft);
        let a = raw.find(games, b"A          ");
        assert_dots(&mut raw, a, games);
        let x = raw.find(root, b"X          ");
        assert_dots(&mut raw, x, 0);
        // The freed slots are deleted entries: the file after them is still listed.
        assert_eq!(raw.folder(games)[64], 0xE5);
        drop(raw);
        let names: Vec<String> = list(&img, "soft/games/").unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["a", "a.tap"]);
        assert_eq!(sd::read_file(&img, "soft/games/a.tap", 100).unwrap(), b"tape");
        assert_eq!(repair_dots(&img, None).unwrap(), 0);
        // Still writable as usual.
        let mut w = SdWriter::open(&img, None).unwrap();
        w.write_new("soft/games/b.tap", b"b", t0()).unwrap();
        w.remove_all("soft").unwrap();
        w.close().unwrap();
        assert_eq!(list(&img, "").unwrap().len(), 1);
    }
}

#[test]
fn repair_refuses_a_changed_image() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "a.img", 32);
    let mut st = sd::stamp(&img).unwrap();
    st.len += 1;
    assert!(matches!(repair_dots(&img, Some(&st)), Err(Error::Changed)));
}

/// Thousands of small files in one folder, then the folder moved to another parent and
/// removed, each one operation: never "too many reads" (it was: every entry moved or
/// removed scanned the folder again within one budget).
#[test]
fn big_folder_operations_fit_the_read_budget() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "big.img", 512);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("soft/ZX Spectrum/Games").unwrap();
    let n = 600;
    for i in 0..n {
        let name = format!("soft/ZX Spectrum/Games/Some Long Game Title {i:04} (1986)(Publisher).tap");
        w.write_new(&name, &[i as u8; 300], t0()).unwrap();
    }
    w.mkdir_all("soft/Archive").unwrap();
    w.rename("soft/ZX Spectrum/Games", "soft/Archive/Games").unwrap();
    w.close().unwrap();
    assert_eq!(list(&img, "soft/Archive/Games/").unwrap().len(), n);
    assert!(list(&img, "soft/ZX Spectrum/").unwrap().is_empty());
    let mut w = SdWriter::open(&img, None).unwrap();
    w.rename("soft/Archive/Games", "soft/ZX Spectrum/Games").unwrap();
    w.remove_all("soft/ZX Spectrum").unwrap();
    w.close().unwrap();
    let names: Vec<String> = list(&img, "soft/").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["Archive"]);
}

/// A folder whose cluster chain loops: listing stops at the entry limit, a write into it
/// at the read budget, quickly and without a hang.
#[test]
fn folder_cluster_loop_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "loop.img", 32);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("loop").unwrap();
    // Enough long names for the folder to take more than one cluster.
    for i in 0..200 {
        w.write_new(&format!("loop/a long file name number {i}.bin"), b"x", t0()).unwrap();
    }
    w.close().unwrap();
    let mut raw = Raw::open(&img);
    let first = raw.find(raw.root(), b"LOOP       ");
    // Its first cluster (full: no end mark) leads back to itself.
    raw.set_fat(first, first);
    let _ = raw.bps;
    drop(raw);
    let start = std::time::Instant::now();
    assert!(list(&img, "loop/").is_err());
    let mut w = SdWriter::open(&img, None).unwrap();
    let r = w.write_new("loop/new.bin", b"x", t0());
    assert!(matches!(&r, Err(Error::Io(e)) if e.to_string().contains("too many reads")) || matches!(&r, Err(Error::Format(_))), "{r:?}");
    drop(w);
    assert!(start.elapsed() < Duration::from_secs(60), "{:?}", start.elapsed());
}
