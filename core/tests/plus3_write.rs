use zxsn_core::disk::DskImage;
use zxsn_core::plus3::{header, Plus3File, Plus3Fs, Plus3Header};
use zxsn_core::Error;

/// Reads `len` bytes at data-area byte offset `off` of a standard +3 disk
/// (reserved track 0, 9 x 512 sectors, R from 1).
fn read_bytes(disk: &DskImage, off: usize, len: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = off;
    while out.len() < len {
        let idx = pos / 512;
        let (t, s) = (1 + idx / 9, idx % 9);
        let sec = disk.sector(t as u8, 0, s as u8 + 1).unwrap();
        let o = pos % 512;
        let take = (512 - o).min(len - out.len());
        out.extend_from_slice(&sec[o..o + take]);
        pos += take;
    }
    out
}

fn dir_slot(disk: &DskImage, slot: usize) -> Vec<u8> {
    read_bytes(disk, slot * 32, 32)
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| {
            (i as u32)
                .wrapping_mul(13)
                .wrapping_add(seed as u32 ^ (i as u32 >> 9)) as u8
        })
        .collect()
}

fn name8(s: &str) -> [u8; 8] {
    let mut n = [b' '; 8];
    n[..s.len()].copy_from_slice(s.as_bytes());
    n
}

fn ext3(s: &str) -> [u8; 3] {
    let mut n = [b' '; 3];
    n[..s.len()].copy_from_slice(s.as_bytes());
    n
}

fn file(name: &str, ext: &str, header: Option<Plus3Header>, data: Vec<u8>) -> Plus3File {
    Plus3File {
        name: name8(name),
        ext: ext3(ext),
        user: 0,
        header,
        data,
    }
}

fn code_header() -> Plus3Header {
    Plus3Header {
        typ: 3,
        length: 6912,
        param1: 16384,
        param2: 32768,
    }
}

fn blank() -> Plus3Fs {
    Plus3Fs::open(DskImage::blank_plus3()).unwrap()
}

fn reopen(fs: &Plus3Fs) -> Plus3Fs {
    Plus3Fs::open(DskImage::from_bytes(&fs.to_bytes()).unwrap()).unwrap()
}

/// In-memory state equals what a fresh open of the bytes yields.
fn assert_consistent(fs: &Plus3Fs) {
    let again = reopen(fs);
    assert_eq!(fs.files, again.files);
    assert_eq!(fs.free_kb(), again.free_kb());
    for i in 0..fs.files.len() {
        assert_eq!(fs.load(i).unwrap(), again.load(i).unwrap());
    }
}

#[test]
fn save_then_read() {
    let mut fs = blank();
    let body = pattern(6912, 1);
    let f = file("SCREEN", "SCR", Some(code_header()), body.clone());
    fs.save(&f).unwrap();
    assert_consistent(&fs);
    let again = reopen(&fs);
    assert_eq!(again.files.len(), 1);
    assert_eq!(again.load(0).unwrap(), f);
    assert_eq!(again.free_kb(), 173 - 7);

    // Header record at the start of block 2.
    let rec = read_bytes(&fs.disk, 2 * 1024, 128);
    assert_eq!(&rec[..8], b"PLUS3DOS");
    assert_eq!(rec[8], 0x1A);
    assert_eq!((rec[9], rec[10]), (1, 0));
    assert_eq!(
        u32::from_le_bytes([rec[11], rec[12], rec[13], rec[14]]),
        7040
    );
    assert_eq!(rec[15], 3);
    assert_eq!(header::parse(&rec), Some((code_header(), 7040)));
    // Block tail after 7040 bytes is 0xE5.
    let tail = read_bytes(&fs.disk, 8 * 1024 + 896, 128);
    assert!(tail.iter().all(|&b| b == 0xE5));

    let e = dir_slot(&fs.disk, 0);
    assert_eq!(e[0], 0);
    assert_eq!(&e[1..12], b"SCREEN  SCR");
    assert_eq!((e[12], e[13], e[14], e[15]), (0, 0, 0, 55));
    assert_eq!(&e[16..23], &[2, 3, 4, 5, 6, 7, 8]);
    assert!(e[23..].iter().all(|&b| b == 0));
    assert_eq!(dir_slot(&fs.disk, 1)[0], 0xE5);
}

#[test]
fn big_file() {
    let mut fs = blank();
    let data = pattern(100_000, 2);
    let f = file("BIG", "BIN", None, data.clone());
    fs.save(&f).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.free_kb(), 173 - 98);
    let again = reopen(&fs);
    assert_eq!(again.files.len(), 1);
    // Without a header the size is rounded up to whole records.
    let back = again.load(0).unwrap();
    assert_eq!(back.data.len(), 100_096);
    assert_eq!(&back.data[..100_000], &data[..]);
    assert!(back.data[100_000..].iter().all(|&b| b == 0x1A));
    // 7 extents: EX 0..=6, RC 128 except the last.
    for k in 0..7 {
        let e = dir_slot(&fs.disk, k);
        assert_eq!(&e[1..12], b"BIG     BIN");
        assert_eq!(e[12], k as u8);
        assert_eq!(e[14], 0);
        let rc = if k < 6 { 128 } else { 782 - 6 * 128 };
        assert_eq!(e[15], rc as u8);
    }
    assert_eq!(dir_slot(&fs.disk, 7)[0], 0xE5);
    // Block tail after the 0x1A padding is 0xE5 (last block 2 + 97 = 99).
    let last = read_bytes(&fs.disk, 99 * 1024, 1024);
    let used = 100_096 - 97 * 1024;
    assert!(last[used..].iter().all(|&b| b == 0xE5));
}

#[test]
fn full_disk_refused() {
    let mut fs = blank();
    let before = fs.to_bytes();
    let f = file("HUGE", "BIN", None, vec![0x55; 174 * 1024]);
    assert!(matches!(fs.check_room(&[&f]), Err(Error::DiskFull)));
    assert!(matches!(fs.save(&f), Err(Error::DiskFull)));
    assert_eq!(fs.to_bytes(), before);
    assert!(fs.files.is_empty());
    // 173 KB fits exactly.
    let f = file("HUGE", "BIN", None, vec![0x55; 173 * 1024]);
    fs.check_room(&[&f]).unwrap();
}

#[test]
fn dir_full_counts_extents() {
    let mut fs = blank();
    let files: Vec<Plus3File> = (0..65)
        .map(|i| file(&format!("F{i}"), "BIN", None, pattern(1024, i as u8)))
        .collect();
    let refs: Vec<&Plus3File> = files.iter().collect();
    assert!(matches!(fs.check_room(&refs), Err(Error::DirFull)));
    fs.check_room(&refs[..64]).unwrap();
    for f in &files[..63] {
        fs.save(f).unwrap();
    }
    let big = file("BIG", "BIN", None, pattern(17 * 1024, 7));
    assert!(matches!(fs.check_room(&[&big]), Err(Error::DirFull)));
    let before = fs.to_bytes();
    assert!(matches!(fs.save(&big), Err(Error::DirFull)));
    assert_eq!(fs.to_bytes(), before);
    fs.save(&files[63]).unwrap();
    assert!(matches!(fs.save(&files[64]), Err(Error::DirFull)));
    assert_eq!(fs.files.len(), 64);
    assert_consistent(&fs);
}

#[test]
fn duplicate_name_refused() {
    let mut fs = blank();
    fs.save(&file("GAME", "B", None, pattern(300, 1))).unwrap();
    let before = fs.to_bytes();
    let err = fs
        .save(&file("game", "b", None, pattern(200, 2)))
        .unwrap_err();
    assert!(
        matches!(&err, Error::Format(m) if m == "File exists"),
        "{err:?}"
    );
    assert_eq!(fs.to_bytes(), before);
    assert_eq!(fs.files.len(), 1);
}

#[test]
fn save_always_user_0() {
    let mut fs = blank();
    let mut f = file("GAME", "B", None, pattern(200, 2));
    f.user = 5;
    fs.save(&f).unwrap();
    assert_eq!(dir_slot(&fs.disk, 0)[0], 0);
    assert_eq!(fs.files[0].user, 0);
    assert_eq!(reopen(&fs).files[0].user, 0);
    // The user number does not dodge the duplicate check.
    let before = fs.to_bytes();
    f.user = 7;
    let err = fs.save(&f).unwrap_err();
    assert!(
        matches!(&err, Error::Format(m) if m == "File exists"),
        "{err:?}"
    );
    assert_eq!(fs.to_bytes(), before);

    // A same-named file in another user (put on disk directly) is no clash.
    let mut disk = fs.disk.clone();
    disk.sector_mut(1, 0, 1).unwrap()[0] = 3;
    let mut fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files[0].user, 3);
    fs.save(&file("GAME", "B", None, pattern(10, 4))).unwrap();
    assert_eq!(fs.files.len(), 2);
    assert_eq!(fs.files[1].user, 0);
    assert_consistent(&fs);
}

#[test]
fn duplicate_ignores_attribute_bits_and_case_on_disk() {
    let mut fs = blank();
    fs.save(&file("GAME", "B", None, pattern(300, 1))).unwrap();
    // Lower-case name with f1 and t1 attribute bits set, directly on disk.
    let mut disk = fs.disk.clone();
    let sec = disk.sector_mut(1, 0, 1).unwrap();
    sec[1..5].copy_from_slice(b"game");
    sec[1] |= 0x80;
    sec[9] = b'b' | 0x80;
    let mut fs = Plus3Fs::open(disk).unwrap();
    let err = fs
        .save(&file("GAME", "B", None, pattern(10, 2)))
        .unwrap_err();
    assert!(
        matches!(&err, Error::Format(m) if m == "File exists"),
        "{err:?}"
    );
}

#[test]
fn name_sanitized() {
    let mut fs = blank();
    fs.save(&file("a:b*c", "x", None, vec![1])).unwrap();
    fs.save(&file("a.b", "", None, vec![2])).unwrap();
    fs.save(&file("my file", "<>=", None, vec![3])).unwrap();
    let mut ctl = file("", "", None, vec![4]);
    ctl.name = [b'q', 1, 0x80, b'[', b']', b'?', b',', b';'];
    fs.save(&ctl).unwrap();
    assert_eq!(&fs.files[0].name, b"A_B_C   ");
    assert_eq!(&fs.files[0].ext, b"X  ");
    assert_eq!(&fs.files[1].name, b"A_B     ");
    assert_eq!(&fs.files[2].name, b"MY_FILE ");
    assert_eq!(&fs.files[2].ext, b"___");
    assert_eq!(&fs.files[3].name, b"Q_______");
    assert_consistent(&fs);
}

#[test]
fn delete_and_rename() {
    let mut fs = blank();
    fs.save(&file("ONE", "BIN", None, pattern(20 * 1024, 1)))
        .unwrap();
    fs.save(&file("TWO", "BIN", None, pattern(3000, 2)))
        .unwrap();
    fs.save(&file("THREE", "BIN", None, pattern(500, 3)))
        .unwrap();
    assert_eq!(fs.free_kb(), 173 - 20 - 3 - 1);

    // Bad index: nothing changes.
    let before = fs.to_bytes();
    assert!(fs.delete(&[0, 9]).is_err());
    assert_eq!(fs.to_bytes(), before);

    fs.delete(&[0, 2]).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.free_kb(), 173 - 3);
    assert_eq!(fs.files.len(), 1);
    assert_eq!(&fs.files[0].name, b"TWO     ");
    for s in [0, 1, 3] {
        assert_eq!(dir_slot(&fs.disk, s)[0], 0xE5);
    }
    // Freed blocks and slots are reused.
    fs.save(&file("NEW", "BIN", None, pattern(100, 4))).unwrap();
    assert_eq!(&dir_slot(&fs.disk, 0)[1..12], b"NEW     BIN");
    assert_eq!(dir_slot(&fs.disk, 0)[16], 2);

    // Read-only attribute (t1) on TWO, slot 2.
    let mut disk = fs.disk.clone();
    disk.sector_mut(1, 0, 1).unwrap()[2 * 32 + 9] |= 0x80;
    let mut fs = Plus3Fs::open(disk).unwrap();
    let ti = fs
        .files
        .iter()
        .position(|f| &f.name == b"TWO     ")
        .unwrap();
    let data = fs.load(ti).unwrap().data;
    fs.rename(ti, name8("renamed"), ext3("dat")).unwrap();
    assert_consistent(&fs);
    let e = dir_slot(&fs.disk, 2);
    assert_eq!(&e[1..9], b"RENAMED ");
    assert_eq!(e[9], b'D' | 0x80);
    assert_eq!(&e[10..12], b"AT");
    let ti = fs
        .files
        .iter()
        .position(|f| &f.name == b"RENAMED ")
        .unwrap();
    assert_eq!(&fs.files[ti].ext, b"DAT");
    assert_eq!(fs.load(ti).unwrap().data, data);

    // Rename onto an existing name is refused; renaming to itself is fine.
    let before = fs.to_bytes();
    let err = fs.rename(ti, name8("new"), ext3("bin")).unwrap_err();
    assert!(
        matches!(&err, Error::Format(m) if m == "File exists"),
        "{err:?}"
    );
    assert_eq!(fs.to_bytes(), before);
    fs.rename(ti, name8("Renamed"), ext3("Dat")).unwrap();
    assert!(fs.rename(9, name8("X"), ext3("Y")).is_err());
}

#[test]
fn rename_multi_extent_file() {
    let mut fs = blank();
    fs.save(&file("LONG", "BIN", None, pattern(40 * 1024, 5)))
        .unwrap();
    fs.rename(0, name8("LONGER"), ext3("DAT")).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.files.len(), 1);
    for s in 0..3 {
        assert_eq!(&dir_slot(&fs.disk, s)[1..12], b"LONGER  DAT");
    }
}

fn edsk_track(cyl: u8, nsec: u8) -> Vec<u8> {
    let mut t = vec![0u8; 0x100];
    t[..12].copy_from_slice(b"Track-Info\r\n");
    t[0x10] = cyl;
    t[0x14] = 2;
    t[0x15] = nsec;
    t[0x16] = 0x2A;
    t[0x17] = 0xE5;
    for i in 0..nsec as usize {
        let e = 0x18 + i * 8;
        t[e] = cyl;
        t[e + 2] = i as u8 + 1;
        t[e + 3] = 2;
        t[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
    }
    t.resize(0x100 + nsec as usize * 512, 0xE5);
    t
}

#[test]
fn read_only_refuses() {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 40;
    raw[0x31] = 1;
    let mut body = Vec::new();
    for c in 0..40u8 {
        let t = edsk_track(c, if c == 3 { 8 } else { 9 });
        raw[0x34 + c as usize] = (t.len() / 256) as u8;
        body.extend(t);
    }
    raw.extend(body);
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    disk.sector_mut(0, 0, 1).unwrap()[..10]
        .copy_from_slice(&[0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52]);
    let mut e = [0u8; 32];
    e[1..12].copy_from_slice(b"SCREEN  SCR");
    e[15] = 1;
    e[16] = 2;
    disk.sector_mut(1, 0, 1).unwrap()[..32].copy_from_slice(&e);
    let mut fs = Plus3Fs::open(disk).unwrap();
    assert!(fs.read_only);
    let before = fs.to_bytes();
    let f = file("X", "Y", None, vec![1]);
    assert!(matches!(fs.check_room(&[&f]), Err(Error::ReadOnly)));
    assert!(matches!(fs.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(fs.delete(&[0]), Err(Error::ReadOnly)));
    assert!(matches!(
        fs.rename(0, name8("A"), ext3("B")),
        Err(Error::ReadOnly)
    ));
    assert!(matches!(
        fs.set_header(0, code_header()),
        Err(Error::ReadOnly)
    ));
    assert_eq!(fs.to_bytes(), before);
}

#[test]
fn set_header() {
    let mut fs = blank();
    let body = pattern(6912, 9);
    fs.save(&file("PIC", "SCR", Some(code_header()), body.clone()))
        .unwrap();
    fs.save(&file("RAW", "BIN", None, pattern(100, 1))).unwrap();
    let mut h = code_header();
    h.param1 = 0x6000;
    fs.set_header(0, h).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.files[0].header, Some(h));
    assert_eq!(fs.files[0].size, 6912);
    let rec = read_bytes(&fs.disk, 2 * 1024, 128);
    // parse() verifies the checksum; the size stays as written.
    assert_eq!(header::parse(&rec), Some((h, 7040)));
    assert_eq!(fs.load(0).unwrap().data, body);

    let before = fs.to_bytes();
    let err = fs.set_header(1, h).unwrap_err();
    assert!(
        matches!(&err, Error::Format(m) if m == "no +3DOS header"),
        "{err:?}"
    );
    assert!(fs.set_header(5, h).is_err());
    assert_eq!(fs.to_bytes(), before);
}

#[test]
fn empty_file_round_trips() {
    let mut fs = blank();
    fs.save(&file("EMPTY", "", None, Vec::new())).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.files[0].size, 0);
    assert_eq!(fs.free_kb(), 173);
    let e = dir_slot(&fs.disk, 0);
    assert_eq!((e[12], e[15], e[16]), (0, 0, 0));
}

/// Standard disk re-specced with 2048-byte blocks: 87 blocks, EXM = 1.
#[test]
fn exm1_save_round_trips() {
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap()[6] = 4;
    let mut fs = Plus3Fs::open(disk).unwrap();
    let data = pattern(40 * 1024, 3);
    let h = Plus3Header {
        typ: 3,
        length: 0,
        param1: 0,
        param2: 0,
    };
    let f = file("BIG2K", "BIN", Some(h), data);
    fs.save(&f).unwrap();
    assert_consistent(&fs);
    assert_eq!(reopen(&fs).load(0).unwrap(), f);
    // 41088 bytes = 321 records = 21 blocks: entry 0 covers 32 KB (EX 1),
    // entry 1 the rest (logical extent 2, 65 records).
    let e0 = read_bytes(&fs.disk, 0, 32);
    let e1 = read_bytes(&fs.disk, 32, 32);
    assert_eq!((e0[12], e0[15]), (1, 128));
    assert_eq!((e1[12], e1[15]), (2, 65));
    assert_eq!(fs.free_kb(), 170 - 42);
}

/// 80 single-sided tracks of 18 x 512 with 2 KB blocks: 355 blocks, so
/// block pointers are 16-bit (8 per entry, EXM = 0).
#[test]
fn wide_pointers_round_trip() {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 80;
    raw[0x31] = 1;
    let mut body = Vec::new();
    for c in 0..80u8 {
        let t = edsk_track(c, 18);
        raw[0x34 + c as usize] = (t.len() / 256) as u8;
        body.extend(t);
    }
    raw.extend(body);
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    disk.sector_mut(0, 0, 1).unwrap()[..10]
        .copy_from_slice(&[0x00, 0x00, 0x50, 0x12, 0x02, 0x01, 0x04, 0x02, 0x2A, 0x52]);
    let mut fs = Plus3Fs::open(disk).unwrap();
    assert!(!fs.read_only);
    assert_eq!(fs.free_kb(), 353 * 2);
    // Fill past block 255 so 16-bit pointers are really needed.
    let filler = file("FILL", "BIN", None, pattern(260 * 2048, 1));
    fs.save(&filler).unwrap();
    let f = file("HIGH", "BIN", None, pattern(10 * 2048, 2));
    fs.save(&f).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.free_kb(), (353 - 270) * 2);
    let again = reopen(&fs);
    assert_eq!(again.load(0).unwrap(), filler);
    assert_eq!(again.load(1).unwrap(), f);
    // FILL takes 33 entries (8 pointers each); HIGH starts at block 262.
    // Slot 33 = byte 1056 of the directory = track 1, R=3, offset 32.
    let sec = fs.disk.sector(1, 0, 3).unwrap();
    let e = &sec[32..64];
    assert_eq!(&e[1..12], b"HIGH    BIN");
    assert_eq!(u16::from_le_bytes([e[16], e[17]]), 262);
    assert_eq!(u16::from_le_bytes([e[18], e[19]]), 263);
}

fn edsk_track_side(cyl: u8, head: u8, nsec: u8) -> Vec<u8> {
    let mut t = edsk_track(cyl, nsec);
    t[0x11] = head;
    for i in 0..nsec as usize {
        t[0x18 + i * 8 + 1] = head;
    }
    t
}

/// Genuine type-3 720K disk (PCW / +3 80-track DS): spec byte 1 is 0x81
/// (alternate sides + "double track" bit 7). 159 logical data tracks of
/// 9 x 512 with 2 KB blocks: 357 blocks, 4 directory blocks, 16-bit
/// pointers.
#[test]
fn type3_720k_double_sided() {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 80;
    raw[0x31] = 2;
    let mut body = Vec::new();
    for c in 0..80u8 {
        for h in 0..2u8 {
            let t = edsk_track_side(c, h, 9);
            raw[0x34 + c as usize * 2 + h as usize] = (t.len() / 256) as u8;
            body.extend(t);
        }
    }
    raw.extend(body);
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    disk.sector_mut(0, 0, 1).unwrap()[..10]
        .copy_from_slice(&[0x03, 0x81, 0x50, 0x09, 0x02, 0x01, 0x04, 0x04, 0x2A, 0x52]);
    let mut fs = Plus3Fs::open(disk).unwrap();
    assert!(!fs.read_only);
    assert_eq!(fs.free_kb(), 353 * 2);

    let filler = file("FILL", "BIN", None, pattern(300 * 2048, 1));
    fs.save(&filler).unwrap();
    let f = file("MULTI", "BIN", None, pattern(40 * 1024, 2));
    fs.save(&f).unwrap();
    assert_consistent(&fs);
    assert_eq!(fs.free_kb(), (353 - 320) * 2);
    let again = reopen(&fs);
    assert_eq!(again.files.len(), 2);
    assert_eq!(again.load(0).unwrap(), filler);
    assert_eq!(again.load(1).unwrap(), f);

    // FILL: 38 entries (8 pointers each), MULTI starts at block 304 in
    // slot 38 = directory byte 1216 = data sector 2 (logical track 1 =
    // cylinder 0, head 1, R=3), offset 192.
    let sec = fs.disk.sector(0, 1, 3).unwrap();
    let e = &sec[192..224];
    assert_eq!(&e[1..12], b"MULTI   BIN");
    assert_eq!(u16::from_le_bytes([e[16], e[17]]), 304);
    // Block 304 = data sector 1216 = 135 * 9 + 1 -> logical track 136 =
    // cylinder 68, head 0, R=2. File sector 9 = data sector 1225 ->
    // logical track 137 = cylinder 68, head 1 (the other side), R=2.
    assert_eq!(fs.disk.sector(68, 0, 2).unwrap(), &f.data[..512]);
    assert_eq!(fs.disk.sector(68, 1, 2).unwrap(), &f.data[9 * 512..10 * 512]);
}

#[test]
fn empty_base_name_becomes_underscore() {
    let mut fs = blank();
    fs.save(&file("", "BIN", None, vec![1])).unwrap();
    assert_eq!(&fs.files[0].name, b"_       ");
    assert_eq!(&fs.files[0].ext, b"BIN");
    fs.save(&file("  ", "", None, vec![2])).unwrap();
    assert_eq!(&fs.files[1].name, b"_       ");
    assert_eq!(&fs.files[1].ext, b"   ");
    fs.rename(1, name8(""), ext3("TXT")).unwrap();
    assert_eq!(&fs.files[1].name, b"_       ");
    assert_consistent(&fs);
}

// ------------------------------------------------------------ CPC formats

/// Standard 40-track DSK with sector IDs `base..base+8` and an empty first sector.
fn cpc_blank(base: u8) -> Plus3Fs {
    let mut raw = DskImage::blank_plus3().to_bytes();
    for t in 0..40usize {
        for i in 0..9usize {
            raw[0x100 + t * 0x1300 + 0x18 + i * 8 + 2] = base + i as u8;
        }
    }
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    disk.sector_mut(0, 0, base).unwrap().fill(0xE5);
    Plus3Fs::open(disk).unwrap()
}

#[test]
fn cpc_save_round_trip() {
    for (base, reserved, free) in [(0xC1u8, 0u8, 178u32), (0x41, 2, 169)] {
        let mut fs = cpc_blank(base);
        assert_eq!(fs.free_kb(), free);
        let body = pattern(6912, 4);
        let f = file("SCREEN", "SCR", Some(code_header()), body.clone());
        fs.save(&f).unwrap();
        fs.save(&file("RAW", "BIN", None, pattern(3000, 5))).unwrap();
        assert_consistent(&fs);
        let again = reopen(&fs);
        assert_eq!(again.files.len(), 2);
        assert_eq!(again.load(0).unwrap(), f);
        assert_eq!(again.free_kb(), free - 7 - 3);
        // The first entry lies in the first sector of the first data track.
        let sec = again.disk.sector(reserved, 0, base).unwrap();
        assert_eq!(&sec[1..12], b"SCREEN  SCR");
        fs.delete(&[0]).unwrap();
        assert_eq!(reopen(&fs).files.len(), 1);
    }
}

/// Standard DSK of `cyls` cylinders, 9 x 512 with IDs `base..` (track `odd`
/// with IDs from `odd_base` instead), first sector empty, every other sector `0x77`.
fn cpc_raw(base: u8, cyls: usize, odd: Option<(usize, u8)>) -> DskImage {
    let blank = DskImage::blank_plus3().to_bytes();
    let mut raw = blank[..0x100].to_vec();
    raw[0x30] = cyls as u8;
    for t in 0..cyls {
        let mut trk = blank[0x100..0x100 + 0x1300].to_vec();
        trk[0x10] = t as u8;
        let b = match odd {
            Some((o, ob)) if o == t => ob,
            _ => base,
        };
        for i in 0..9usize {
            trk[0x18 + i * 8] = t as u8;
            trk[0x18 + i * 8 + 2] = b + i as u8;
        }
        trk[0x100..].fill(0x77);
        raw.extend(trk);
    }
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    // An empty directory: blocks 0 and 1 (track 0, sectors 1-4).
    for i in 0..4 {
        disk.sector_mut(0, 0, base + i).unwrap().fill(0xE5);
    }
    disk
}

#[test]
fn cpc_extra_cylinders_stay_unused() {
    let mut fs = Plus3Fs::open(cpc_raw(0xC1, 42, None)).unwrap();
    assert!(!fs.read_only);
    assert_eq!(fs.free_kb(), 178, "40 tracks, as +3DOS's fixed CPC Data XDPB");
    let mut k = 0;
    while fs.save(&file(&format!("F{k}"), "BIN", None, pattern(16384, k as u8))).is_ok() {
        k += 1;
    }
    assert!(k > 0);
    assert_eq!(fs.free_kb(), 178 - 16 * k as u32);
    let again = reopen(&fs);
    for c in 40..42u8 {
        for r in 0xC1..=0xC9u8 {
            assert!(again.disk.sector(c, 0, r).unwrap().iter().all(|&b| b == 0x77), "track {c} touched");
        }
    }
}

#[test]
fn cpc_track_with_foreign_ids_is_read_only() {
    use zxsn_core::Error;
    for (base, odd) in [(0xC1u8, 0x01u8), (0xC1, 0x41), (0x41, 0xC1)] {
        let mut fs = Plus3Fs::open(cpc_raw(base, 40, Some((5, odd)))).unwrap();
        assert!(fs.read_only, "{base:02X} disk with a {odd:02X} track");
        assert!(matches!(fs.save(&file("X", "BIN", None, vec![1; 10])), Err(Error::ReadOnly)));
    }
    // A regular CPC disk is writable; a +3 disk does not care where a track's IDs start.
    assert!(!Plus3Fs::open(cpc_raw(0xC1, 40, None)).unwrap().read_only);
    assert!(!Plus3Fs::open(cpc_raw(0x01, 40, Some((5, 0x11)))).unwrap().read_only);
}
