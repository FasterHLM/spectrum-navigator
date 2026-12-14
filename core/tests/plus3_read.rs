use zxsn_core::disk::DskImage;
use zxsn_core::plus3::{header, Plus3Fs, Plus3Header};

/// Standard +3 geometry: reserved track 0, block 1024 = 2 sectors of 512,
/// logical sector index from track 1 sector R=1.
fn put_sectors(disk: &mut DskImage, first_idx: usize, data: &[u8]) {
    for (i, chunk) in data.chunks(512).enumerate() {
        let idx = first_idx + i;
        let (t, s) = (1 + idx / 9, idx % 9);
        let sec = disk.sector_mut(t as u8, 0, s as u8 + 1).unwrap();
        sec[..chunk.len()].copy_from_slice(chunk);
    }
}

fn put_block(disk: &mut DskImage, block: u8, data: &[u8]) {
    assert!(data.len() <= 1024);
    put_sectors(disk, block as usize * 2, data);
}

fn put_entry(disk: &mut DskImage, slot: usize, entry: &[u8; 32]) {
    put_sectors_at(disk, slot * 32, entry);
}

fn put_sectors_at(disk: &mut DskImage, byte_off: usize, bytes: &[u8]) {
    let idx = byte_off / 512;
    let (t, s) = (1 + idx / 9, idx % 9);
    let sec = disk.sector_mut(t as u8, 0, s as u8 + 1).unwrap();
    let o = byte_off % 512;
    sec[o..o + bytes.len()].copy_from_slice(bytes);
}

fn entry(user: u8, name: &[u8; 11], ex: u8, rc: u8, blocks: &[u8]) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[0] = user;
    e[1..12].copy_from_slice(name);
    e[12] = ex;
    e[15] = rc;
    e[16..16 + blocks.len()].copy_from_slice(blocks);
    e
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| {
            (i as u32)
                .wrapping_mul(7)
                .wrapping_add(seed as u32 ^ (i as u32 >> 8)) as u8
        })
        .collect()
}

/// Writes a file into consecutive blocks starting at `first` (one extent).
fn put_file(disk: &mut DskImage, slot: usize, user: u8, name: &[u8; 11], first: u8, data: &[u8]) {
    let nblocks = data.len().div_ceil(1024);
    assert!(nblocks <= 16);
    let blocks: Vec<u8> = (0..nblocks).map(|i| first + i as u8).collect();
    for (i, chunk) in data.chunks(1024).enumerate() {
        put_block(disk, blocks[i], chunk);
    }
    let rc = data.len().div_ceil(128) as u8;
    put_entry(disk, slot, &entry(user, name, 0, rc, &blocks));
}

fn screen_file() -> (Vec<u8>, Vec<u8>) {
    let body = pattern(6912, 3);
    let h = Plus3Header {
        typ: 3,
        length: 6912,
        param1: 16384,
        param2: 32768,
    };
    let mut full = header::build(&h, body.len()).to_vec();
    full.extend_from_slice(&body);
    (full, body)
}

#[test]
fn blank_is_empty() {
    let fs = Plus3Fs::open(DskImage::blank_plus3()).unwrap();
    assert!(fs.files.is_empty());
    assert_eq!(fs.free_kb(), 173);
    assert!(!fs.read_only);
}

#[test]
fn header_checksum() {
    let h = Plus3Header {
        typ: 0,
        length: 1234,
        param1: 10,
        param2: 1200,
    };
    let rec = header::build(&h, 1234);
    assert_eq!(&rec[..8], b"PLUS3DOS");
    assert_eq!(rec[8], 0x1A);
    assert_eq!((rec[9], rec[10]), (1, 0));
    assert!(rec[23..127].iter().all(|&b| b == 0));
    assert_eq!(header::parse(&rec), Some((h, 1234 + 128)));
    let mut bad = rec;
    bad[127] = bad[127].wrapping_add(1);
    assert_eq!(header::parse(&bad), None);
    assert_eq!(header::parse(&rec[..100]), None);
}

#[test]
fn reads_code_file() {
    let mut disk = DskImage::blank_plus3();
    let (full, body) = screen_file();
    put_file(&mut disk, 0, 0, b"SCREEN  SCR", 2, &full);
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    let e = &fs.files[0];
    assert_eq!(&e.name, b"SCREEN  ");
    assert_eq!(&e.ext, b"SCR");
    assert_eq!(e.user, 0);
    let h = e.header.unwrap();
    assert_eq!((h.typ, h.length, h.param1), (3, 6912, 16384));
    assert_eq!(e.size, 6912);
    let f = fs.load(0).unwrap();
    assert_eq!(f.data, body);
    assert_eq!(f.header, Some(h));
    assert_eq!(&f.name, b"SCREEN  ");
    // 7040 bytes = 7 blocks used.
    assert_eq!(fs.free_kb(), 173 - 7);
    assert!(fs.load(1).is_err());
}

#[test]
fn attribute_bits_stripped() {
    let mut disk = DskImage::blank_plus3();
    let mut name = *b"READMEX TXT";
    name[8] |= 0x80; // read-only attribute
    name[9] |= 0x80; // system attribute
    put_file(&mut disk, 0, 0, &name, 2, b"hello");
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(&fs.files[0].ext, b"TXT");
    assert!(fs.files[0].header.is_none());
    assert_eq!(fs.files[0].size, 128);
}

#[test]
fn reads_multi_extent() {
    let mut disk = DskImage::blank_plus3();
    let data = pattern(40960, 9);
    for (i, chunk) in data.chunks(1024).enumerate() {
        put_block(&mut disk, 2 + i as u8, chunk);
    }
    let blocks: Vec<u8> = (2..42).collect();
    // Extents written out of order on purpose.
    put_entry(
        &mut disk,
        0,
        &entry(0, b"BIG     BIN", 2, 64, &blocks[32..40]),
    );
    put_entry(
        &mut disk,
        1,
        &entry(0, b"BIG     BIN", 0, 128, &blocks[0..16]),
    );
    put_entry(
        &mut disk,
        2,
        &entry(0, b"BIG     BIN", 1, 128, &blocks[16..32]),
    );
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.files[0].size, 40960);
    assert!(fs.files[0].header.is_none());
    assert_eq!(fs.load(0).unwrap().data, data);
    assert_eq!(fs.free_kb(), 173 - 40);
}

#[test]
fn deleted_hidden() {
    let mut disk = DskImage::blank_plus3();
    put_file(&mut disk, 0, 0xE5, b"GONE    BIN", 2, &pattern(500, 1));
    put_file(&mut disk, 1, 0, b"KEPT    BIN", 3, &pattern(300, 2));
    // Non-file entry (e.g. disk label, user 0x20) is skipped too.
    put_entry(&mut disk, 2, &entry(0x20, b"LABEL      ", 0, 0, &[]));
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    assert_eq!(&fs.files[0].name, b"KEPT    ");
    assert_eq!(fs.load(0).unwrap().data.len(), 384);
}

#[test]
fn users_are_separate_files() {
    let mut disk = DskImage::blank_plus3();
    put_file(&mut disk, 0, 0, b"SAME    BIN", 2, &pattern(100, 1));
    put_file(&mut disk, 1, 3, b"SAME    BIN", 3, &pattern(200, 2));
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 2);
    assert_eq!(fs.files[1].user, 3);
}

#[test]
fn bad_pointer_is_err() {
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(0, b"BAD     BIN", 0, 8, &[200]));
    assert!(Plus3Fs::open(disk).is_err());
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(0, b"BAD     BIN", 0, 8, &[175]));
    assert!(Plus3Fs::open(disk).is_err());
    // Pointer to a directory block.
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(0, b"BAD     BIN", 0, 16, &[2, 1]));
    assert!(Plus3Fs::open(disk).is_err());
}

#[test]
fn overlap_is_err() {
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(0, b"ONE     BIN", 0, 16, &[5, 6]));
    put_entry(&mut disk, 1, &entry(0, b"TWO     BIN", 0, 16, &[7, 6]));
    assert!(Plus3Fs::open(disk).is_err());
}

#[test]
fn invalid_spec_on_empty_disk_is_no_directory() {
    // An invalid record (a bad type, an out-of-range block shift) on a
    // standard boot sector is read in the standard format, but an empty
    // directory proves nothing (another system's blank disk): no disk. With a
    // +3DOS file it opens (`plus3_lenient.rs`); with another boot sector it is
    // no +3 disk (`other_first_id_with_bad_spec_is_not_plus3`).
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap()[0] = 0x55;
    let e = Plus3Fs::open(disk).unwrap_err().to_string();
    assert!(e.contains("no readable directory"), "{e}");
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap()[6] = 9;
    assert!(Plus3Fs::open(disk).is_err());
}

#[test]
fn e5_boot_sector_uses_standard_params() {
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap().fill(0xE5);
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.free_kb(), 173);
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
fn irregular_is_read_only() {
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
    let (full, body) = screen_file();
    put_file(&mut disk, 0, 0, b"SCREEN  SCR", 2, &full);
    let fs = Plus3Fs::open(disk).unwrap();
    assert!(fs.read_only);
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.load(0).unwrap().data, body);
}

#[test]
fn sample_files() {
    let dir = std::path::Path::new(r"C:\zxdev\tools\emuls\unreal-ng\testdata\loaders\dsk");
    let Ok(raw) = std::fs::read(dir.join("plus3-blank.dsk")) else {
        return;
    };
    let fs = Plus3Fs::open(DskImage::from_bytes(&raw).unwrap()).unwrap();
    assert!(fs.files.is_empty());
    assert_eq!(fs.free_kb(), 173);
    assert!(!fs.read_only);
    if let Ok(raw) = std::fs::read(dir.join("edsk-protected.dsk")) {
        if let Ok(disk) = DskImage::from_bytes(&raw) {
            if let Ok(fs) = Plus3Fs::open(disk) {
                assert!(fs.read_only);
                for i in 0..fs.files.len() {
                    let _ = fs.load(i);
                }
            }
        }
    }
}

/// Standard disk re-specced with 2048-byte blocks: 87 blocks, EXM = 1.
fn blank_2k() -> DskImage {
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap()[6] = 4;
    disk
}

fn put_block_2k(disk: &mut DskImage, block: u8, data: &[u8]) {
    assert!(data.len() <= 2048);
    put_sectors(disk, block as usize * 4, data);
}

#[test]
fn exm1_header_in_first_physical_extent() {
    let mut disk = blank_2k();
    assert_eq!(Plus3Fs::open(disk.clone()).unwrap().free_kb(), 170);
    let body = pattern(20480, 5);
    let h = Plus3Header {
        typ: 3,
        length: 20480,
        param1: 32768,
        param2: 0,
    };
    let mut full = header::build(&h, body.len()).to_vec();
    full.extend_from_slice(&body);
    // 20608 bytes = 161 records = 11 blocks of 2048.
    let blocks: Vec<u8> = (2..13).collect();
    for (i, chunk) in full.chunks(2048).enumerate() {
        put_block_2k(&mut disk, blocks[i], chunk);
    }
    // One physical extent covers logical extents 0..=1; EX holds the highest.
    put_entry(&mut disk, 0, &entry(0, b"BIG2K   BIN", 1, 33, &blocks));
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.files[0].header, Some(h));
    assert_eq!(fs.files[0].size, 20480);
    assert_eq!(fs.load(0).unwrap().data, body);
    assert_eq!(fs.free_kb(), 170 - 22);
}

#[test]
fn exm1_multi_entry_without_header() {
    let mut disk = blank_2k();
    // 40 KB: entry 1 covers 32 KB (EX=1, RC=128), entry 2 the rest (EX=2).
    let data = pattern(40960, 11);
    for (i, chunk) in data.chunks(2048).enumerate() {
        put_block_2k(&mut disk, 2 + i as u8, chunk);
    }
    let blocks: Vec<u8> = (2..22).collect();
    put_entry(
        &mut disk,
        0,
        &entry(0, b"DATA    BIN", 2, 64, &blocks[16..]),
    );
    put_entry(
        &mut disk,
        1,
        &entry(0, b"DATA    BIN", 1, 128, &blocks[..16]),
    );
    let fs = Plus3Fs::open(disk).unwrap();
    assert!(fs.files[0].header.is_none());
    assert_eq!(fs.files[0].size, 40960);
    assert_eq!(fs.load(0).unwrap().data, data);
}

#[test]
fn exm1_same_physical_extent_is_err() {
    let mut disk = blank_2k();
    put_entry(&mut disk, 0, &entry(0, b"DUP     BIN", 0, 128, &[2, 3]));
    put_entry(&mut disk, 1, &entry(0, b"DUP     BIN", 1, 16, &[4]));
    assert!(Plus3Fs::open(disk).is_err());
}

// ------------------------------------------------------------ CPC formats

/// Standard 40-track DSK with sector IDs `base..base+8` on every track and
/// an empty (0xE5) first sector.
fn cpc_disk(base: u8) -> DskImage {
    let mut raw = DskImage::blank_plus3().to_bytes();
    for t in 0..40usize {
        for i in 0..9usize {
            raw[0x100 + t * 0x1300 + 0x18 + i * 8 + 2] = base + i as u8;
        }
    }
    let mut disk = DskImage::from_bytes(&raw).unwrap();
    disk.sector_mut(0, 0, base).unwrap().fill(0xE5);
    disk
}

/// Writes `bytes` at data-area offset `off` of a CPC disk.
fn cpc_put(disk: &mut DskImage, base: u8, reserved: usize, off: usize, bytes: &[u8]) {
    for (k, &b) in bytes.iter().enumerate() {
        let pos = off + k;
        let idx = pos / 512;
        let (t, s) = (reserved + idx / 9, idx % 9);
        disk.sector_mut(t as u8, 0, base + s as u8).unwrap()[pos % 512] = b;
    }
}

fn cpc_file(base: u8, reserved: usize) -> (DskImage, Vec<u8>) {
    let mut disk = cpc_disk(base);
    let (full, body) = screen_file();
    // Blocks 2..=8 (7040 bytes), directory entry in slot 0 (block 0).
    cpc_put(&mut disk, base, reserved, 2 * 1024, &full);
    let blocks: Vec<u8> = (2..9).collect();
    let rc = full.len().div_ceil(128) as u8;
    cpc_put(&mut disk, base, reserved, 0, &entry(0, b"SCREEN  SCR", 0, rc, &blocks));
    (disk, body)
}

#[test]
fn cpc_data_format() {
    use zxsn_core::plus3::Plus3Format;
    let fs = Plus3Fs::open(cpc_disk(0xC1)).unwrap();
    assert_eq!(fs.format(), Plus3Format::CpcData);
    assert!(fs.files.is_empty());
    assert_eq!(fs.free_kb(), 178);
    assert!(!fs.read_only);
    let (disk, body) = cpc_file(0xC1, 0);
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    assert_eq!(&fs.files[0].name, b"SCREEN  ");
    assert_eq!(fs.files[0].size, 6912);
    assert_eq!(fs.load(0).unwrap().data, body);
    assert_eq!(fs.free_kb(), 178 - 7);
}

#[test]
fn cpc_system_format() {
    use zxsn_core::plus3::Plus3Format;
    let fs = Plus3Fs::open(cpc_disk(0x41)).unwrap();
    assert_eq!(fs.format(), Plus3Format::CpcSystem);
    assert_eq!(fs.free_kb(), 169);
    let (disk, body) = cpc_file(0x41, 2);
    let fs = Plus3Fs::open(disk).unwrap();
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.load(0).unwrap().data, body);
    // The directory starts on track 2: track 0 holds nothing of it.
    assert!(fs.disk.sector(0, 0, 0x41).unwrap().iter().all(|&b| b == 0xE5));
}

#[test]
fn other_first_id_with_bad_spec_is_not_plus3() {
    let mut disk = cpc_disk(0x21);
    disk.sector_mut(0, 0, 0x21).unwrap()[0] = 0x55;
    let e = Plus3Fs::open(disk).unwrap_err();
    assert!(e.to_string().contains("not a +3 disk"), "{e}");
}

#[test]
fn afterburner_sample() {
    let p = std::path::Path::new(
        r"C:\zxdev\tools\emuls\Unreal\soft\!all_denied\Afterburner (1988)(Activision)(Side A)(t)(a).dsk",
    );
    if !p.exists() {
        return;
    }
    let img = zxsn_core::image::Image::open(p).unwrap();
    let zxsn_core::image::Image::Dsk(fs) = &img else { panic!("not a DSK image") };
    assert_eq!(fs.format(), zxsn_core::plus3::Plus3Format::CpcData);
    assert!(!img.entries().is_empty());
    for i in 0..fs.files.len() {
        let _ = fs.load(i);
    }
}
