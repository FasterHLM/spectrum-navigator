//! +3DOS disks as copy protection, other tools and dual-format releases leave
//! them: invalid specification records, flawed directories, successive sides,
//! the "FILE" EDSK signature, AMSDOS headers. All images are built here.

use zxsn_core::disk::DskImage;
use zxsn_core::image::Image;
use zxsn_core::plus3::{header, Plus3Fs, Plus3Header};

/// Standard +3 geometry: block `b` is data sectors 2b, 2b+1 from track 1, R=1.
fn put_block(disk: &mut DskImage, block: u8, data: &[u8]) {
    for (i, chunk) in data.chunks(512).enumerate() {
        let idx = block as usize * 2 + i;
        let sec = disk.sector_mut(1 + (idx / 9) as u8, 0, (idx % 9) as u8 + 1).unwrap();
        sec[..chunk.len()].copy_from_slice(chunk);
    }
}

fn put_entry(disk: &mut DskImage, slot: usize, e: &[u8; 32]) {
    let sec = disk.sector_mut(1, 0, (slot / 16) as u8 + 1).unwrap();
    sec[slot % 16 * 32..][..32].copy_from_slice(e);
}

fn entry(name: &[u8; 11], ex: u8, rc: u8, blocks: &[u8]) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[1..12].copy_from_slice(name);
    e[12] = ex;
    e[15] = rc;
    e[16..16 + blocks.len()].copy_from_slice(blocks);
    e
}

/// A code file with a +3DOS header, one block.
fn code_file(seed: u8) -> (Vec<u8>, Vec<u8>) {
    let body: Vec<u8> = (0..300u16).map(|i| (i as u8).wrapping_add(seed)).collect();
    let h = Plus3Header { typ: 3, length: 300, param1: 32768, param2: 32768 };
    let mut full = header::build(&h, body.len()).to_vec();
    full.extend_from_slice(&body);
    (full, body)
}

fn put_code(disk: &mut DskImage, slot: usize, name: &[u8; 11], block: u8, seed: u8) -> Vec<u8> {
    let (full, body) = code_file(seed);
    put_block(disk, block, &full);
    put_entry(disk, slot, &entry(name, 0, full.len().div_ceil(128) as u8, &[block]));
    body
}

#[test]
fn invalid_spec_on_standard_track_is_standard_format() {
    for spec in [[0u8; 10], [0xB0; 10], [0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x09, 0x02, 0x2A, 0x52]] {
        let mut disk = DskImage::blank_plus3();
        disk.sector_mut(0, 0, 1).unwrap()[..10].copy_from_slice(&spec);
        let body = put_code(&mut disk, 0, b"GAME    BIN", 2, 1);
        let fs = Plus3Fs::open(disk).unwrap();
        assert_eq!(fs.free_kb(), 172, "{spec:02X?}");
        assert!(fs.read_only, "the standard format stood in: not written");
        assert_eq!(fs.load(0).unwrap().data, body);
    }
    // Track 0 spoilt past the boot sector (Kobrahsoft): sector 9 is N=0.
    let mut disk = DskImage::blank_plus3();
    disk.sector_mut(0, 0, 1).unwrap()[..10].fill(0xB0);
    let body = put_code(&mut disk, 0, b"GAME    BIN", 2, 1);
    let mut raw = disk.to_bytes();
    raw[0x100 + 0x18 + 8 * 8 + 3] = 0;
    let fs = Plus3Fs::open(DskImage::from_bytes(&raw).unwrap()).unwrap();
    assert_eq!(fs.load(0).unwrap().data, body);
}

#[test]
fn flawed_directory_lists_its_sound_files_read_only() {
    let mut disk = DskImage::blank_plus3();
    // A decoy with blocks past the disk (175 blocks) and an unnamed one.
    put_entry(&mut disk, 0, &entry(b"\x01\x02junk\x00\x00\x00\x00\x00", 0, 8, &[0xFF, 0xFE]));
    put_entry(&mut disk, 1, &entry(b"           ", 0, 8, &[40]));
    let body = put_code(&mut disk, 2, b"GAME    BIN", 2, 7);
    let fs = Plus3Fs::open(disk.clone()).unwrap();
    assert!(fs.read_only);
    assert_eq!(fs.files.len(), 1);
    assert_eq!(&fs.files[0].name, b"GAME    ");
    assert_eq!(fs.load(0).unwrap().data, body);
    let mut img = Image::from_bytes(disk.to_bytes(), "dsk").unwrap();
    assert_eq!(img.entries().len(), 1);
    assert!(img.delete(&[0], &Default::default()).is_err(), "read-only");
}

#[test]
fn shared_blocks_and_twice_listed_extents_open_read_only() {
    let mut disk = DskImage::blank_plus3();
    let a = put_code(&mut disk, 0, b"ONE     BIN", 2, 3);
    put_entry(&mut disk, 1, &entry(b"TWO     BIN", 0, 3, &[2]));
    // The same extent of ONE once more: the first is kept.
    put_entry(&mut disk, 2, &entry(b"ONE     BIN", 0, 3, &[5]));
    let fs = Plus3Fs::open(disk).unwrap();
    assert!(fs.read_only);
    assert_eq!(fs.files.len(), 2);
    assert_eq!(fs.load(0).unwrap().data, a);
    assert_eq!(fs.load(1).unwrap().data, a, "TWO reads the shared block");
}

#[test]
fn junk_directory_is_no_directory() {
    // Printable names, but blocks out of range and no header anywhere:
    // a copy-protected disk's data read as a directory.
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(b"HEX 00FF00F", 0, 8, &[3, 0xF0]));
    put_entry(&mut disk, 1, &entry(b"FOOTBALL MA", 0, 8, &[4]));
    let e = Plus3Fs::open(disk).unwrap_err().to_string();
    assert!(e.contains("no readable directory (copy-protected"), "{e}");
    // Nothing named at all.
    let mut disk = DskImage::blank_plus3();
    put_entry(&mut disk, 0, &entry(b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B", 0, 8, &[0xFF]));
    assert!(Plus3Fs::open(disk).is_err());
    // A directory area that does not read (a protected track 1).
    let mut raw = DskImage::blank_plus3().to_bytes();
    raw[0x1400 + 0x15] = 0; // track 1 lists no sectors
    let e = Plus3Fs::open(DskImage::from_bytes(&raw).unwrap()).unwrap_err().to_string();
    assert!(e.contains("no readable directory"), "{e}");
}

#[test]
fn edsk_signature_with_upper_case_file() {
    let mut disk = DskImage::blank_plus3();
    let body = put_code(&mut disk, 0, b"GAME    BIN", 2, 9);
    // As an EDSK: same tracks, per-track sizes, the "FILE" spelling.
    let std = disk.to_bytes();
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK FILE\r\nDisk-Info\r\n");
    raw[0x30] = 40;
    raw[0x31] = 1;
    for c in 0..40 {
        raw[0x34 + c] = 0x13;
    }
    raw.extend_from_slice(&std[0x100..]);
    // EDSK sector sizes live in the Track-Info entries.
    for c in 0..40 {
        for s in 0..9 {
            let e = 0x100 + c * 0x1300 + 0x18 + s * 8;
            raw[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
        }
    }
    assert!(DskImage::has_signature(&raw));
    let d = DskImage::from_bytes(&raw).unwrap();
    assert!(d.is_extended());
    assert_eq!(d.to_bytes(), raw);
    let fs = Plus3Fs::open(d).unwrap();
    assert_eq!(fs.load(0).unwrap().data, body);
}

/// A plain DSK of `heads` sides, 9 x 512 sectors, IDs 1–9, filler 0xE5.
fn dsk(cyls: u8, heads: u8) -> DskImage {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n");
    raw[0x30] = cyls;
    raw[0x31] = heads;
    raw[0x32..0x34].copy_from_slice(&0x1300u16.to_le_bytes());
    for c in 0..cyls {
        for h in 0..heads {
            let mut t = vec![0u8; 0x100];
            t[..12].copy_from_slice(b"Track-Info\r\n");
            t[0x10] = c;
            t[0x11] = h;
            t[0x14] = 2;
            t[0x15] = 9;
            t[0x16] = 0x2A;
            t[0x17] = 0xE5;
            for s in 0..9 {
                let e = 0x18 + s * 8;
                t[e] = c;
                t[e + 1] = h;
                t[e + 2] = s as u8 + 1;
                t[e + 3] = 2;
            }
            t.resize(0x1300, 0xE5);
            raw.extend(t);
        }
    }
    DskImage::from_bytes(&raw).unwrap()
}

#[test]
fn successive_sides() {
    // Sidedness 2: logical tracks 0–39 on side 0, then 40–79 on side 1 from
    // cylinder 39 back to 0 (as libdsk reads PCW successive sides). 79 data
    // tracks x 9 KB of 2 KB blocks: 177 blocks; directory 2 blocks.
    let mut disk = dsk(40, 2);
    disk.sector_mut(0, 0, 1).unwrap()[..10].copy_from_slice(&[0, 2, 40, 9, 2, 1, 4, 2, 0x2A, 0x52]);
    // Block 88: data sectors 352–355 = logical track 40, R=2–5: cylinder 39, side 1.
    let (full, body) = code_file(5);
    let mut sec = full.clone();
    sec.resize(512, 0);
    disk.sector_mut(39, 1, 2).unwrap().copy_from_slice(&sec);
    let e = entry(b"FAR     BIN", 0, full.len().div_ceil(128) as u8, &[88]);
    disk.sector_mut(1, 0, 1).unwrap()[..32].copy_from_slice(&e);
    let fs = Plus3Fs::open(disk).unwrap();
    assert!(!fs.read_only);
    assert_eq!(fs.files.len(), 1);
    assert_eq!(fs.load(0).unwrap().data, body);
    assert_eq!(fs.free_kb(), (177 - 2 - 1) * 2);
}

#[test]
fn amsdos_header_shown_and_kept() {
    let mut disk = DskImage::blank_plus3();
    let mut rec = vec![0u8; 128];
    rec[1..12].copy_from_slice(b"LOADER  BIN");
    rec[18] = 2; // binary
    rec[21..23].copy_from_slice(&0x4000u16.to_le_bytes());
    rec[24..26].copy_from_slice(&200u16.to_le_bytes());
    rec[26..28].copy_from_slice(&0x4010u16.to_le_bytes());
    rec[64..67].copy_from_slice(&[200, 0, 0]);
    let sum: u16 = rec[..67].iter().map(|&b| b as u16).sum();
    rec[67..69].copy_from_slice(&sum.to_le_bytes());
    let mut file = rec.clone();
    file.extend((0..200u16).map(|i| i as u8));
    put_block(&mut disk, 2, &file);
    put_entry(&mut disk, 0, &entry(b"LOADER  BIN", 0, 3, &[2]));
    let fs = Plus3Fs::open(disk.clone()).unwrap();
    let a = fs.files[0].amsdos.expect("AMSDOS header");
    assert_eq!((a.typ, a.load, a.entry, a.length), (2, 0x4000, 0x4010, 200));
    assert!(fs.files[0].header.is_none());
    assert_eq!(fs.files[0].size, 384, "the header stays in the file");
    assert_eq!(&fs.load(0).unwrap().data[..328], &file[..]);
    let img = Image::from_bytes(disk.to_bytes(), "dsk").unwrap();
    let e = &img.entries()[0];
    assert_eq!((e.ext.as_str(), e.cols[0].as_str()), ("A", "16384"));
    // A broken checksum, or a zero record, is no header.
    let mut d2 = disk.clone();
    d2.sector_mut(1, 0, 5).unwrap()[67] ^= 1;
    assert!(Plus3Fs::open(d2).unwrap().files[0].amsdos.is_none());
    assert_eq!(zxsn_core::plus3::amsdos::parse(&[0u8; 128]), None);
}

#[test]
fn zip_named_as_disk_says_so() {
    let mut zip = b"PK\x03\x04".to_vec();
    zip.resize(5000, 0);
    let e = Image::from_bytes(zip, "dsk").err().unwrap().to_string();
    assert!(e.contains("a ZIP archive, not a disk image"), "{e}");
}

/// Other systems' 9 x 512 disks in a DSK container are not +3 disks, even
/// with a +3DOS file where a +3 directory would be: MDOS (`SDOS` at 204) and
/// PC/MSX FAT (a jump and a BPB first); nor a blank one with junk in the spec.
#[test]
fn mdos_and_fat_in_dsk_are_not_plus3() {
    let mdos = |boot: &mut [u8]| {
        boot[177..184].copy_from_slice(&[0x14, 0x50, 0x09, 0x00, 0x14, 0x50, 0x09]);
        boot[192..197].copy_from_slice(b"LABEL");
        boot[204..208].copy_from_slice(b"SDOS");
    };
    let fat = |boot: &mut [u8]| {
        boot[..11].copy_from_slice(b"\xEB\x3C\x90MSDOS5.0");
        boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    };
    let near = |boot: &mut [u8]| boot[..3].copy_from_slice(&[0xE9, 0x00, 0x01]);
    for (name, f) in [("MDOS", &mdos as &dyn Fn(&mut [u8])), ("FAT", &fat), ("E9", &near)] {
        for with_file in [false, true] {
            let mut disk = dsk(80, 2);
            f(disk.sector_mut(0, 0, 1).unwrap());
            if with_file {
                put_code(&mut disk, 0, b"GAME    BIN", 2, 1);
            }
            assert!(Plus3Fs::open(disk.clone()).is_err(), "{name} {with_file}");
            assert!(Image::from_bytes(disk.to_bytes(), "dsk").is_err(), "{name} {with_file}");
        }
    }
}
