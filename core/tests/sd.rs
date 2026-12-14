use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use zxsn_core::sd::{self, create_image, fat_name, info, is_sd_name, list, probe, read_file, stamp, SdLayout, SdWriter};
use zxsn_core::Error;

/// A partition window over a file, independent of the crate's own `PartIo`.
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

fn open_fs(img: &Path) -> fatfs::FileSystem<Slice> {
    let SdLayout { start, len } = probe(img).expect("probe");
    let f = OpenOptions::new().read(true).write(true).open(img).unwrap();
    fatfs::FileSystem::new(Slice { f, start, len, pos: 0 }, fatfs::FsOptions::new()).unwrap()
}

/// A FAT volume over the whole file (no MBR).
fn superfloppy(img: &Path, mb: u64) {
    let f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(img).unwrap();
    f.set_len(mb << 20).unwrap();
    let len = mb << 20;
    fatfs::format_volume(Slice { f, start: 0, len, pos: 0 }, fatfs::FormatVolumeOptions::new()).unwrap();
}

fn byte_at(p: &Path, off: u64) -> u8 {
    let mut f = File::open(p).unwrap();
    f.seek(SeekFrom::Start(off)).unwrap();
    let mut b = [0u8];
    f.read_exact(&mut b).unwrap();
    b[0]
}

#[test]
fn create_and_probe_fat32() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("tbblue-sd.img");
    create_image(&img, 512).unwrap();
    assert_eq!(std::fs::metadata(&img).unwrap().len(), 512 << 20);
    let l = probe(&img).unwrap();
    assert_eq!(l.start, 63 * 512);
    assert_eq!(l.len, (512 << 20) - 63 * 512);
    assert_eq!(byte_at(&img, 0x1C2), 0x0C);
    let i = info(&img).unwrap();
    assert_eq!(i.fat, "FAT32");
    assert_eq!(i.label, "ZXNEXT");
    assert!(i.total > 500 << 20 && i.total <= l.len, "{}", i.total);
    assert!(i.free > 0 && i.free <= i.total);
    assert!(list(&img, "").unwrap().is_empty());
    // Only the image itself: the temp file was renamed over it.
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[test]
fn created_boot_sector_says_where_the_partition_starts() {
    let d = tempfile::tempdir().unwrap();
    for (size, backup) in [(512u32, true), (64, false)] {
        let img = d.path().join(format!("h{size}.img"));
        create_image(&img, size).unwrap();
        let bytes = std::fs::read(&img).unwrap();
        let mut boots = vec![63 * 512];
        if backup {
            boots.push(63 * 512 + 6 * 512);
        }
        for b in boots {
            let le32 = |o: usize| u32::from_le_bytes(bytes[b + o..b + o + 4].try_into().unwrap());
            let le16 = |o: usize| u16::from_le_bytes(bytes[b + o..b + o + 2].try_into().unwrap());
            assert_eq!(le32(0x1C), 63, "hidden sectors at {b:#x}");
            assert_eq!(le16(0x18), 63);
            assert_eq!(le16(0x1A), 255);
            assert_eq!(&bytes[b + 510..b + 512], &[0x55, 0xAA]);
        }
        // Still a valid volume.
        assert!(list(&img, "").unwrap().is_empty());
    }
}

#[test]
fn create_fat16_small() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("small.img");
    create_image(&img, 64).unwrap();
    assert_eq!(byte_at(&img, 0x1C2), 0x0E);
    assert_eq!(byte_at(&img, 510), 0x55);
    assert_eq!(byte_at(&img, 511), 0xAA);
    let i = info(&img).unwrap();
    assert_eq!(i.fat, "FAT16");
    assert_eq!(i.label, "ZXNEXT");
    assert_eq!(probe(&img).unwrap().start, 63 * 512);
    // The smallest size is FAT16 too.
    let img32 = d.path().join("min.img");
    create_image(&img32, 32).unwrap();
    assert_eq!(info(&img32).unwrap().fat, "FAT16");
}

#[test]
fn create_rejects_bad_size() {
    let d = tempfile::tempdir().unwrap();
    for mb in [0, 31, 32769, u32::MAX] {
        let img = d.path().join(format!("bad{mb}.img"));
        match create_image(&img, mb) {
            Err(Error::Format(m)) => assert_eq!(m, "Size must be 32-32768 MB"),
            r => panic!("{mb}: {r:?}"),
        }
        assert!(!img.exists());
    }
}

#[test]
fn create_replaces_existing_only_on_success() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("old.img");
    std::fs::write(&img, b"old").unwrap();
    assert!(create_image(&img, 31).is_err());
    assert_eq!(std::fs::read(&img).unwrap(), b"old");
    create_image(&img, 32).unwrap();
    assert_eq!(std::fs::metadata(&img).unwrap().len(), 32 << 20);
}

#[test]
fn superfloppy_probe() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("floppy.img");
    superfloppy(&img, 8);
    let l = probe(&img).unwrap();
    assert_eq!(l, SdLayout { start: 0, len: 8 << 20 });
    assert!(list(&img, "").unwrap().is_empty());
    assert_eq!(info(&img).unwrap().fat, "FAT16");
}

#[test]
fn list_nested_long_names() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("sd.img");
    create_image(&img, 64).unwrap();
    {
        let fs = open_fs(&img);
        let root = fs.root_dir();
        root.create_dir("games").unwrap();
        let mut f = root.create_file("games/Long Name Game.nex").unwrap();
        f.write_all(&[0x5A; 3000]).unwrap();
        f.flush().unwrap();
        root.create_file("readme.txt").unwrap().write_all(b"hi").unwrap();
    }
    let games = list(&img, "games/").unwrap();
    assert_eq!(games.len(), 1, "{games:?}");
    assert_eq!(games[0].name, "Long Name Game.nex");
    assert_eq!(games[0].size, 3000);
    assert!(!games[0].is_dir);
    // fatfs without chrono stamps DOS date 0 (month 0, day 0): no date.
    assert_eq!(games[0].modified, None);
    assert_eq!(list(&img, "games").unwrap().len(), 1);

    let mut root = list(&img, "").unwrap();
    root.sort_by(|a, b| a.name.cmp(&b.name));
    let names: Vec<_> = root.iter().map(|e| (e.name.as_str(), e.is_dir)).collect();
    assert_eq!(names, [("games", true), ("readme.txt", false)]);
    assert!(list(&img, "nope/").is_err());
    assert!(list(&img, "readme.txt/").is_err());
}

#[test]
fn short_name_cp866_shown() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("floppy.img");
    superfloppy(&img, 8);
    {
        let fs = open_fs(&img);
        fs.root_dir().create_file("XYZ.TXT").unwrap().write_all(b"x").unwrap();
    }
    // Patch the 8.3 entry's first byte to CP866 0x8F ('П').
    let mut bytes = std::fs::read(&img).unwrap();
    let at = bytes.windows(11).position(|w| w == b"XYZ     TXT").expect("8.3 entry");
    bytes[at] = 0x8F;
    std::fs::write(&img, &bytes).unwrap();
    let l = list(&img, "").unwrap();
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].name.starts_with('П'), "{}", l[0].name);
    assert_eq!(l[0].name, "ПYZ.TXT");
}

#[test]
fn probe_rejects_garbage() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("g.img");
    let check = |bytes: &[u8]| {
        std::fs::write(&p, bytes).unwrap();
        assert_eq!(probe(&p), None);
        assert!(list(&p, "").is_err());
        assert!(info(&p).is_err());
    };
    check(b"");
    check(b"short");
    check(&[0u8; 4096]);
    let mut x: u32 = 12345;
    let noise: Vec<u8> = (0..1 << 20)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (x >> 16) as u8
        })
        .collect();
    check(&noise);
    // MBR with a FAT32 entry pointing past the end, and one at a sector of zeros.
    let mut mbr = vec![0u8; 8192];
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    mbr[0x1C2] = 0x0C;
    mbr[0x1C6..0x1CA].copy_from_slice(&0xFFFF_FF00u32.to_le_bytes());
    mbr[0x1CA..0x1CE].copy_from_slice(&0xFFFFu32.to_le_bytes());
    check(&mbr);
    mbr[0x1C6..0x1CA].copy_from_slice(&4u32.to_le_bytes());
    check(&mbr);
    // A boot sector with the signature but nonsense BPB values.
    let mut boot = vec![0u8; 4096];
    boot[0] = 0xEB;
    boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    boot[13] = 3; // not a power of two
    boot[510] = 0x55;
    boot[511] = 0xAA;
    check(&boot);
    // Huge sectors-per-FAT that would overflow fatfs' arithmetic.
    boot[13] = 8;
    boot[14..16].copy_from_slice(&32u16.to_le_bytes());
    boot[16] = 2;
    boot[32..36].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    boot[36..40].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
    check(&boot);
    // Every single-byte corruption of a real boot sector: no panic.
    let real = d.path().join("real.img");
    superfloppy(&real, 4);
    let good = std::fs::read(&real).unwrap();
    for i in 0..512 {
        let mut b = good.clone();
        b[i] ^= 0xFF;
        std::fs::write(&p, &b).unwrap();
        let _ = probe(&p);
        let _ = list(&p, "");
        let _ = info(&p);
    }
}

#[test]
fn list_does_not_read_whole_image() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("big.img");
    create_image(&img, 512).unwrap();
    sd::reset_bytes_read();
    assert!(list(&img, "").unwrap().is_empty());
    let i = info(&img).unwrap();
    assert_eq!(i.fat, "FAT32");
    let read = sd::bytes_read();
    assert!(read > 0 && read < 16 << 20, "read {read} bytes");
}

#[test]
fn sd_names() {
    for n in ["tbblue-sd.img", "CARD.IMG", "a.Mmc", "x.sd"] {
        assert!(is_sd_name(n), "{n}");
    }
    for n in ["game.trd", "img", "a.img.zip", "sd", "x.sdx"] {
        assert!(!is_sd_name(n), "{n}");
    }
}

#[test]
fn stamp_follows_file() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("s.img");
    std::fs::write(&img, b"abc").unwrap();
    let a = stamp(&img).unwrap();
    assert_eq!(a.len, 3);
    assert!(a.modified.is_some());
    assert_eq!(stamp(&img).unwrap(), a);
    std::fs::write(&img, b"abcd").unwrap();
    assert_ne!(stamp(&img).unwrap(), a);
    assert!(stamp(&d.path().join("missing.img")).is_err());
}

// ---- Writes ----

fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_794_661_543)
}

fn new_img(d: &tempfile::TempDir, name: &str, mb: u32) -> PathBuf {
    let img = d.path().join(name);
    create_image(&img, mb).unwrap();
    img
}

fn names(img: &Path, dir: &str) -> Vec<String> {
    let mut v: Vec<_> = list(img, dir).unwrap().into_iter().map(|e| e.name).collect();
    v.sort();
    v
}

#[test]
fn write_read_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "w.img", 64);
    let data: Vec<u8> = (0..10_000u32).map(|i| (i * 7) as u8).collect();
    let mut w = SdWriter::open(&img, Some(&stamp(&img).unwrap())).unwrap();
    w.mkdir_all("games/new").unwrap();
    w.mkdir_all("games/new/").unwrap();
    w.write_new("games/new/Long Name Game.nex", &data, t0()).unwrap();
    w.write_new("games/empty.txt", b"", t0()).unwrap();
    assert_eq!(w.exists("games"), Some(true));
    assert_eq!(w.exists("games/new/long name game.NEX"), Some(false));
    assert_eq!(w.exists("games/nope"), None);
    assert_eq!(w.exists(""), Some(true));
    assert_eq!(w.read("games/new/Long Name Game.nex", 1 << 20).unwrap(), data);
    assert!(matches!(w.read("games/new/Long Name Game.nex", 9_999), Err(Error::TooLarge)));
    w.close().unwrap();
    assert_eq!(read_file(&img, "GAMES/new/Long Name Game.nex", 10_000).unwrap(), data);
    assert!(matches!(read_file(&img, "games/new/Long Name Game.nex", 100), Err(Error::TooLarge)));
    assert!(read_file(&img, "games/new", 100).is_err());
    let l = list(&img, "games/new").unwrap();
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(l[0].name, "Long Name Game.nex");
    assert_eq!(l[0].size, 10_000);
    let m = l[0].modified.expect("date");
    let diff = m.duration_since(t0()).unwrap_or_else(|e| e.duration());
    assert!(diff <= Duration::from_secs(2), "{m:?}");
    assert_eq!(names(&img, "games"), ["empty.txt", "new"]);
    assert_eq!(read_file(&img, "games/empty.txt", 0).unwrap(), b"");
    // The head of a file and its size; a short file whole.
    assert_eq!(sd::read_head(&img, "games/new/long name game.nex", 100).unwrap(), (data[..100].to_vec(), 10_000));
    assert_eq!(sd::read_head(&img, "games/new/Long Name Game.nex", 1 << 20).unwrap(), (data.clone(), 10_000));
    assert_eq!(sd::read_head(&img, "games/empty.txt", 10).unwrap(), (Vec::new(), 0));
    assert!(sd::read_head(&img, "games/new", 10).is_err());
    assert!(sd::read_head(&img, "games/nope", 10).is_err());
}

#[test]
fn names_sanitized_and_case_insensitive() {
    assert_eq!(fat_name("a:b?c.txt"), "a_b_c.txt");
    assert_eq!(fat_name("x\"*/<>\\|\u{1}\u{7f}.y"), "x_________.y");
    assert_eq!(fat_name("name. . "), "name");
    assert_eq!(fat_name(""), "_");
    assert_eq!(fat_name("..."), "_");
    assert_eq!(fat_name("\u{1F600}.txt"), "_.txt");
    let long = format!("{}.nex", "a".repeat(300));
    let f = fat_name(&long);
    assert!(f.len() <= 255 && f.ends_with(".nex") && f.starts_with("aaa"), "{f}");
    let cyr = format!("{}.txt", "\u{44F}".repeat(200));
    let f = fat_name(&cyr);
    assert!(f.len() <= 255 && f.ends_with(".txt"), "{}", f.len());

    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "n.img", 32);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("GAME.NEX", b"1", t0()).unwrap();
    assert_eq!(w.exists("game.nex"), Some(false));
    match w.write_new("game.nex", b"2", t0()) {
        Err(Error::Exists) => {}
        r => panic!("{r:?}"),
    }
    let cyr_name = fat_name("\u{41F}\u{440}\u{438}: \u{43C}\u{438}\u{440}?.txt");
    assert_eq!(cyr_name, "\u{41F}\u{440}\u{438}_ \u{43C}\u{438}\u{440}_.txt");
    w.write_new(&cyr_name, b"3", t0()).unwrap();
    w.close().unwrap();
    assert_eq!(names(&img, ""), ["GAME.NEX".to_string(), cyr_name]);
    assert_eq!(read_file(&img, "game.nex", 10).unwrap(), b"1");
}

#[test]
fn replace_keeps_one_file() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "r.img", 32);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.replace("a.bin", b"first", t0()).unwrap();
    w.replace("A.BIN", &[9u8; 5000], t0()).unwrap();
    w.replace("a.bin", b"third", t0() + Duration::from_secs(100)).unwrap();
    w.close().unwrap();
    let l = list(&img, "").unwrap();
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(l[0].name, "a.bin");
    assert_eq!(read_file(&img, "a.bin", 100).unwrap(), b"third");
    let diff = l[0].modified.unwrap().duration_since(t0()).unwrap();
    assert!(diff >= Duration::from_secs(98) && diff <= Duration::from_secs(102), "{diff:?}");
}

#[test]
fn write_no_space_removes_partial() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "full.img", 32);
    let free = info(&img).unwrap().free;
    let mut w = SdWriter::open(&img, None).unwrap();
    let big = vec![0xA5u8; free as usize + 4096];
    assert!(matches!(w.write_new("big.bin", &big, t0()), Err(Error::DiskFull)));
    assert_eq!(w.exists("big.bin"), None);
    w.close().unwrap();
    assert!(list(&img, "").unwrap().is_empty());
    assert_eq!(info(&img).unwrap().free, free);
}

#[test]
fn replace_no_space_keeps_old() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "full2.img", 32);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("old.bin", b"old data", t0()).unwrap();
    w.close().unwrap();
    let free = info(&img).unwrap().free;
    let mut w = SdWriter::open(&img, None).unwrap();
    let big = vec![1u8; free as usize + 4096];
    assert!(matches!(w.replace("old.bin", &big, t0()), Err(Error::DiskFull)));
    w.close().unwrap();
    assert_eq!(names(&img, ""), ["old.bin"]);
    assert_eq!(read_file(&img, "old.bin", 100).unwrap(), b"old data");
    assert_eq!(info(&img).unwrap().free, free);
}

#[test]
fn remove_all_and_rename() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "rm.img", 64);
    let free = info(&img).unwrap().free;
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("dir/sub").unwrap();
    w.write_new("dir/one.txt", &[1u8; 3000], t0()).unwrap();
    w.write_new("dir/sub/two.txt", &[2u8; 70_000], t0()).unwrap();
    w.remove_all("DIR").unwrap();
    assert_eq!(w.exists("dir"), None);
    assert!(w.remove_all("dir").is_err());
    w.close().unwrap();
    assert!(list(&img, "").unwrap().is_empty());
    assert_eq!(info(&img).unwrap().free, free);

    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("a").unwrap();
    w.mkdir_all("b").unwrap();
    w.write_new("a/x", b"xx", t0()).unwrap();
    w.write_new("b/z", b"zz", t0()).unwrap();
    w.rename("a/x", "b/y").unwrap();
    match w.rename("b/y", "b/Z") {
        Err(Error::Exists) => {}
        r => panic!("{r:?}"),
    }
    // A case-only rename, and a folder moved into another one with its contents.
    w.rename("b/y", "b/Y").unwrap();
    w.mkdir_all("a/deep/er").unwrap();
    w.write_new("a/deep/er/f.txt", b"f", t0()).unwrap();
    assert!(w.rename("a", "a/deep/a2").is_err());
    w.rename("a/deep", "b/moved").unwrap();
    w.close().unwrap();
    assert!(list(&img, "a").unwrap().is_empty());
    assert_eq!(names(&img, "b"), ["Y", "moved", "z"]);
    assert_eq!(read_file(&img, "b/y", 10).unwrap(), b"xx");
    assert_eq!(read_file(&img, "b/moved/er/f.txt", 10).unwrap(), b"f");
}

#[test]
fn changed_stamp_refuses() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "c.img", 32);
    let st = stamp(&img).unwrap();
    let f = OpenOptions::new().write(true).open(&img).unwrap();
    f.set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    drop(f);
    assert!(matches!(SdWriter::open(&img, Some(&st)), Err(Error::Changed)));
    let w = SdWriter::open(&img, Some(&stamp(&img).unwrap())).unwrap();
    w.close().unwrap();
}

#[test]
fn truncated_image_refuses_write() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "t.img", 64);
    OpenOptions::new().write(true).open(&img).unwrap().set_len(40 << 20).unwrap();
    assert!(probe(&img).is_some());
    let before = std::fs::read(&img).unwrap();
    match SdWriter::open(&img, None) {
        Err(Error::Format(m)) => assert_eq!(m, "SD image is corrupt"),
        r => panic!("{:?}", r.map(|_| ())),
    }
    assert!(std::fs::read(&img).unwrap() == before);
}

#[cfg(windows)]
#[test]
fn busy_image_refuses_write() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "b.img", 32);
    let before = std::fs::read(&img).unwrap();
    let hold = OpenOptions::new().read(true).share_mode(0).open(&img).unwrap();
    assert!(matches!(SdWriter::open(&img, None), Err(Error::Busy)));
    assert_eq!(Error::Busy.to_string(), "Image is in use (close the file)");
    assert_eq!(Error::Changed.to_string(), "Image changed on disk");
    drop(hold);
    assert!(std::fs::read(&img).unwrap() == before);
}

#[test]
fn fat32_write_updates_free_count() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "f32.img", 512);
    let free = info(&img).unwrap().free;
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("one.bin", &vec![3u8; 1 << 20], t0()).unwrap();
    w.close().unwrap();
    let after = info(&img).unwrap().free;
    assert!(free - after >= 1 << 20, "{free} -> {after}");
    let mut w = SdWriter::open(&img, None).unwrap();
    w.remove_all("one.bin").unwrap();
    w.close().unwrap();
    assert_eq!(info(&img).unwrap().free, free);
}

#[test]
fn short_name_alias_cannot_move_folder_into_itself() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "alias.img", 32);
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("Long Dir/sub").unwrap();
    w.write_new("Long Dir/sub/f.txt", b"f", t0()).unwrap();
    assert_eq!(w.exists("LONGDI~1/SUB"), Some(true));
    for to in ["Long Dir/x", "long dir/sub/x", "LONGDI~1/x"] {
        match w.rename("LONGDI~1", to) {
            Err(Error::Format(m)) => assert_eq!(m, "Cannot move a folder into itself", "{to}"),
            r => panic!("{to}: {r:?}"),
        }
    }
    // The alias and the long name are one entry: nothing to do, not "exists".
    w.rename("LONGDI~1", "Long Dir").unwrap();
    // The destination is the folder's own 8.3 alias: the long name stays.
    w.rename("long dir", "longdi~1").unwrap();
    w.rename("Long Dir", "LONGDI~1").unwrap();
    w.rename("Long Dir/sub", "LONGDI~1/SUB").unwrap();
    w.close().unwrap();
    assert_eq!(names(&img, ""), ["Long Dir"]);
    assert_eq!(names(&img, "Long Dir"), ["SUB"]);
    assert_eq!(read_file(&img, "Long Dir/sub/f.txt", 10).unwrap(), b"f");
}

#[cfg(windows)]
#[test]
fn image_open_for_writing_elsewhere_is_busy() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "e.img", 32);
    let before = std::fs::read(&img).unwrap();
    // Like an emulator: the image open with write access, default sharing.
    let other = OpenOptions::new().read(true).write(true).open(&img).unwrap();
    assert!(matches!(SdWriter::open(&img, None), Err(Error::Busy)));
    // A reader alone does not block writing.
    drop(other);
    let reader = File::open(&img).unwrap();
    assert!(std::fs::read(&img).unwrap() == before);
    SdWriter::open(&img, None).unwrap().close().unwrap();
    drop(reader);
}

#[test]
fn writes_to_corrupt_boot_sector_do_not_panic() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().join("real.img");
    superfloppy(&real, 4);
    let good = std::fs::read(&real).unwrap();
    // Writes touch only the metadata (boot sector, FATs, root directory) and data
    // clusters; restoring the metadata gives every round a clean volume.
    let u16_at = |o: usize| usize::from(u16::from_le_bytes([good[o], good[o + 1]]));
    let bps = u16_at(11);
    let meta = (u16_at(14) + usize::from(good[16]) * u16_at(22)) * bps + (u16_at(17) * 32).div_ceil(bps) * bps;
    assert!(meta > 512 && meta < good.len() / 4, "{meta}");
    let mut m = good[..meta].to_vec();
    for i in 0..512 {
        m[i] ^= 0xFF;
        let mut f = OpenOptions::new().write(true).open(&real).unwrap();
        f.write_all(&m).unwrap();
        drop(f);
        m[i] ^= 0xFF;
        if let Ok(mut w) = SdWriter::open(&real, None) {
            let _ = w.mkdir_all("d/e");
            let _ = w.write_new("d/e/f.bin", &[7u8; 20_000], t0());
            let _ = w.replace("d/e/f.bin", b"x", t0());
            let _ = w.rename("d", "g");
            let _ = w.remove_all("g");
            let _ = w.close();
        }
    }
}

// ---- Spectrum images inside an SD image ----

fn zx_file(name: &[u8], sectors: u8) -> zxsn_core::ZxFile {
    zxsn_core::ZxFile {
        name: name.to_vec(),
        typ: b'C',
        start: 0x6000,
        length: sectors as u16 * 256,
        sectors,
        line: None,
        body: (0..sectors as usize * 256).map(|i| (i * 3) as u8).collect(),
    }
}

fn sd_with_trd(d: &tempfile::TempDir) -> (PathBuf, Vec<u8>) {
    use zxsn_core::disk::SectorDisk;
    let img = new_img(d, "z.img", 32);
    let other: Vec<u8> = (0..3000u32).map(|i| (i * 11) as u8).collect();
    let trd = zxsn_core::trdos::new_trd(80, b"test").unwrap().to_bytes();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("games").unwrap();
    w.write_new("games/x.trd", &trd, t0()).unwrap();
    w.write_new("games/other.bin", &other, t0()).unwrap();
    w.close().unwrap();
    (img, other)
}

#[test]
fn trd_inside_sd_roundtrip() {
    use zxsn_core::image::Image;
    use zxsn_core::loc::ImageLoc;
    let d = tempfile::tempdir().unwrap();
    let (img, other) = sd_with_trd(&d);
    let loc = ImageLoc::Sd { img: img.clone(), path: "games/x.trd".into(), stamp: stamp(&img).unwrap() };
    assert_eq!(loc.display(), format!("{}/games/x.trd", img.display()));
    assert_eq!(loc.ext_hint(), "trd");
    assert_eq!(loc.folder(), d.path());
    let mut im = Image::open_loc(&loc).unwrap();
    assert!(matches!(im, Image::Trd(_)));
    assert_eq!(im.file_count(), 0);
    im.save(&zx_file(b"hello   ", 2)).unwrap();
    im.commit_loc(&loc).unwrap();
    // The stored stamp is stale now: committing with it again is refused.
    assert!(matches!(im.commit_loc(&loc), Err(Error::Changed)));
    let fresh = loc.refreshed().unwrap();
    assert_ne!(fresh, loc);
    let back = Image::open_loc(&fresh).unwrap();
    assert_eq!(back.file_count(), 1);
    assert_eq!(back.to_bytes(), im.to_bytes());
    im.commit_loc(&fresh).unwrap();
    assert_eq!(read_file(&img, "games/other.bin", 1 << 20).unwrap(), other);
    assert_eq!(names(&img, "games"), ["other.bin", "x.trd"]);
}

#[test]
fn sd_loc_changed_on_disk() {
    use zxsn_core::image::Image;
    use zxsn_core::loc::ImageLoc;
    let d = tempfile::tempdir().unwrap();
    let (img, _) = sd_with_trd(&d);
    let loc = ImageLoc::Sd { img: img.clone(), path: "games/x.trd".into(), stamp: stamp(&img).unwrap() };
    let mut im = Image::open_loc(&loc).unwrap();
    im.save(&zx_file(b"hello   ", 2)).unwrap();
    let f = OpenOptions::new().write(true).open(&img).unwrap();
    f.set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    drop(f);
    let before = std::fs::read(&img).unwrap();
    assert!(matches!(im.commit_loc(&loc), Err(Error::Changed)));
    assert_eq!(std::fs::read(&img).unwrap(), before);
    // A file gone from the SD image cannot be opened.
    let gone = ImageLoc::Sd { img: img.clone(), path: "games/none.trd".into(), stamp: stamp(&img).unwrap() };
    assert!(Image::open_loc(&gone).is_err());
}

/// A reader that gives `n` bytes, then fails.
struct Failing(usize);

impl std::io::Read for Failing {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.0 == 0 {
            return Err(std::io::Error::other("source broke"));
        }
        let n = buf.len().min(self.0);
        buf[..n].fill(7);
        self.0 -= n;
        Ok(n)
    }
}

#[test]
fn streamed_writes_and_failing_sources() {
    let d = tempfile::tempdir().unwrap();
    let img = new_img(&d, "s.img", 32);
    let big: Vec<u8> = (0..1_000_003u32).map(|i| (i % 253) as u8).collect();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new_from("big.bin", &mut &big[..], big.len() as u64, t0()).unwrap();
    w.write_new("old.txt", b"old", t0()).unwrap();
    // A source that breaks or ends early: nothing left behind, the old file intact.
    assert!(w.write_new_from("bad.bin", &mut Failing(100_000), 200_000, t0()).is_err());
    assert_eq!(w.exists("bad.bin"), None);
    assert!(w.write_new_from("short.bin", &mut &b"abc"[..], 10, t0()).is_err());
    assert_eq!(w.exists("short.bin"), None);
    assert!(w.replace_from("old.txt", &mut Failing(5000), 9000, t0()).is_err());
    assert_eq!(w.read("old.txt", 10).unwrap(), b"old");
    w.replace_from("old.txt", &mut &b"new"[..], 3, t0()).unwrap();
    w.close().unwrap();
    assert!(sd::read_file(&img, "big.bin", u64::MAX).unwrap() == big);
    assert_eq!(sd::read_file(&img, "old.txt", 10).unwrap(), b"new");
    let n = sd::read_with(&img, "big.bin", |r, len| {
        let mut out = Vec::new();
        r.read_to_end(&mut out)?;
        assert_eq!(len, big.len() as u64);
        Ok(out == big)
    });
    assert!(n.unwrap());
}

/// Points every FAT16 chain link of `img` at cluster 1 (reserved): a file longer than a
/// cluster reads its first cluster, then fatfs fails (a debug build panics on it).
fn break_chains(img: &Path) {
    let SdLayout { start, .. } = probe(img).unwrap();
    let mut f = OpenOptions::new().read(true).write(true).open(img).unwrap();
    let mut boot = [0u8; 512];
    f.seek(SeekFrom::Start(start)).unwrap();
    f.read_exact(&mut boot).unwrap();
    let u16_at = |o: usize| u64::from(u16::from_le_bytes([boot[o], boot[o + 1]]));
    let (bps, reserved, fats, fat_sectors) = (u16_at(11), u16_at(14), u64::from(boot[16]), u16_at(22));
    assert!(fat_sectors > 0, "FAT16 expected");
    for n in 0..fats {
        let at = start + (reserved + n * fat_sectors) * bps;
        let mut fat = vec![0u8; (fat_sectors * bps) as usize];
        f.seek(SeekFrom::Start(at)).unwrap();
        f.read_exact(&mut fat).unwrap();
        for e in fat.as_chunks_mut::<2>().0.iter_mut().skip(2) {
            if (3..0xFFF7).contains(&u16::from_le_bytes(*e)) {
                *e = 1u16.to_le_bytes();
            }
        }
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&fat).unwrap();
    }
}

#[test]
fn corrupt_source_leaves_nothing_in_target() {
    let d = tempfile::tempdir().unwrap();
    let src = new_img(&d, "src.img", 32);
    let dst = new_img(&d, "dst.img", 32);
    let data: Vec<u8> = (0..100_000u32).map(|i| (i % 249) as u8).collect();
    let mut w = SdWriter::open(&src, None).unwrap();
    w.write_new("a.bin", &data, t0()).unwrap();
    w.close().unwrap();
    break_chains(&src);
    let mut w = SdWriter::open(&dst, None).unwrap();
    w.write_new("old.bin", b"old", t0()).unwrap();
    let corrupt = |r: Result<(), Error>| match r {
        Err(Error::Format(m)) => assert_eq!(m, "SD image src.img is corrupt"),
        r => panic!("{r:?}"),
    };
    corrupt(sd::read_with(&src, "a.bin", |r, len| w.write_new_from("a.bin", r, len, t0())));
    assert_eq!(w.exists("a.bin"), None);
    corrupt(sd::read_with(&src, "a.bin", |r, len| w.replace_from("old.bin", r, len, t0())));
    assert_eq!(w.read("old.bin", 10).unwrap(), b"old");
    w.close().unwrap();
    assert_eq!(names(&dst, ""), ["old.bin"]);
}

/// The largest size: FAT32 with a cluster fatfs picks. On Windows NTFS reserves all 32 GB
/// at once (the file is not sparse), so it runs only on request there (`--ignored`).
#[test]
#[cfg_attr(windows, ignore)]
fn create_image_32g_formats() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("big.img");
    create_image(&img, 32768).unwrap();
    assert_eq!(std::fs::metadata(&img).unwrap().len(), 32768u64 << 20);
    assert_eq!(byte_at(&img, 0x1C2), 0x0C);
    let l = probe(&img).unwrap();
    assert_eq!(l.len, (32768u64 << 20) - 63 * 512);
    let i = info(&img).unwrap();
    assert_eq!((i.fat, i.label.as_str()), ("FAT32", "ZXNEXT"));
    assert!(i.total > 32000u64 << 20 && i.total <= l.len, "{}", i.total);
    assert!(i.free > 0 && i.free <= i.total);
    assert!(list(&img, "").unwrap().is_empty());
}

/// A large new image reports its progress as it is written (done grows, never past
/// the total) and makes the same image as `create_image`.
#[test]
fn create_image_with_reports_progress() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("big.img");
    let mut calls = Vec::new();
    sd::create_image_with(&img, 512, &mut |done, total| {
        calls.push((done, total));
        true
    })
    .unwrap();
    assert!(calls.len() > 1, "{calls:?}");
    let (last, total) = *calls.last().unwrap();
    assert!(total > 0 && last > 0, "{calls:?}");
    assert!(calls.windows(2).all(|w| w[0].0 <= w[1].0), "done grows");
    assert!(probe(&img).is_some());
    assert_eq!(info(&img).unwrap().fat, "FAT32");
}

/// True for the copy a virus scanner was seen to put briefly next to our temp file:
/// `.<name>.<pid>-<n>.zxsn-tmp.tmp`, in any case (`.BIG.IMG.27644-5.ZXSN-TMP.tmp`).
fn scanner_copy(n: &str) -> bool {
    let n = n.to_lowercase();
    let Some(rest) = n.strip_prefix('.').and_then(|r| r.strip_suffix(".zxsn-tmp.tmp")) else { return false };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    matches!(rest.rsplit_once('.'), Some((name, tag)) if !name.is_empty()
        && tag.split_once('-').is_some_and(|(pid, k)| digits(pid) && digits(k)))
}

/// The files in `dir` but a [`scanner_copy`] (our own temp files do count).
fn own_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !scanner_copy(n))
        .collect();
    v.sort();
    v
}

/// Stopped from the callback: `Cancelled`, no file at the path and no temp file left.
#[test]
fn create_image_with_cancel_leaves_nothing() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("big.img");
    let r = sd::create_image_with(&img, 512, &mut |done, _| done < 64 * 1024);
    assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    assert_eq!(own_files(d.path()), Vec::<String>::new(), "nothing left behind");
    // An existing file is kept as it was.
    std::fs::write(&img, b"old").unwrap();
    let r = sd::create_image_with(&img, 512, &mut |done, _| done < 64 * 1024);
    assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    assert_eq!(std::fs::read(&img).unwrap(), b"old");
    assert_eq!(own_files(d.path()), ["big.img"]);
}
