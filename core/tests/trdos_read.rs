use zxsn_core::disk::{SectorDisk, TrdDisk};
use zxsn_core::trdos::{is_trdos, DirEntry, DiskInfo, TrDos};
use zxsn_core::Error;

fn sample() -> Vec<u8> {
    let mut d = vec![0u8; 655360];
    d[0..8].copy_from_slice(b"hello   ");
    d[8] = b'C';
    d[9..11].copy_from_slice(&0x6000u16.to_le_bytes());
    d[11..13].copy_from_slice(&300u16.to_le_bytes());
    d[13] = 2;
    d[14] = 0;
    d[15] = 1;
    d[16..24].copy_from_slice(b"\x01ld     ");
    d[16 + 8] = b'B';
    d[16 + 13] = 1;
    d[16 + 14] = 2;
    d[16 + 15] = 1;
    let s9 = 0x800;
    d[s9 + 0xE1] = 3;
    d[s9 + 0xE2] = 1;
    d[s9 + 0xE3] = 0x16;
    d[s9 + 0xE4] = 2;
    d[s9 + 0xE5..s9 + 0xE7].copy_from_slice(&2540u16.to_le_bytes());
    d[s9 + 0xE7] = 0x10;
    d[s9 + 0xF4] = 1;
    d[s9 + 0xF5..s9 + 0xFD].copy_from_slice(b"MYDISK  ");
    d
}

#[test]
fn reads_info_and_dir() {
    let t = TrDos::open(TrdDisk::from_bytes(sample()).unwrap()).unwrap();
    assert_eq!(
        t.info,
        DiskInfo {
            first_free_sector: 3,
            first_free_track: 1,
            disk_type: 0x16,
            files: 2,
            free: 2540,
            deleted: 1,
            label: *b"MYDISK  \0\0\0"
        }
    );
    assert_eq!(t.dir.len(), 2);
    assert_eq!(
        t.dir[0],
        DirEntry {
            name: *b"hello   ",
            typ: b'C',
            start: 0x6000,
            length: 300,
            sectors: 2,
            first_sector: 0,
            first_track: 1
        }
    );
    assert!(!t.dir[0].is_deleted());
    assert!(t.dir[1].is_deleted());
    assert_eq!(t.dir[1].first_sector, 2);
    assert_eq!(t.disk.tracks(), 160);
}

#[test]
fn entry_and_info_roundtrip() {
    let t = TrDos::open(TrdDisk::from_bytes(sample()).unwrap()).unwrap();
    let raw = sample();
    assert_eq!(&t.dir[0].to_bytes()[..], &raw[0..16]);
    let mut out = [0xAAu8; 256];
    t.info.write_to(&mut out);
    assert_eq!(out[0xE0], 0xAA);
    assert_eq!(out[0xE7], 0xAA);
    assert_eq!(out[0xF3], 0xAA);
    // The label owns 0xF5..0xFF now: 8 standard bytes and the 3 after them.
    assert_eq!(&out[0xF5..0x100], b"MYDISK  \0\0\0");
    assert_eq!(DiskInfo::from_sector9(&out), t.info);
}

#[test]
fn rejects_non_trdos() {
    let mut d = sample();
    d[0x8E7] = 0x11;
    assert!(matches!(
        TrDos::open(TrdDisk::from_bytes(d).unwrap()),
        Err(Error::Format(_))
    ));
    assert!(matches!(
        TrdDisk::from_bytes(vec![0; 0x800]),
        Err(Error::Format(_))
    ));
    let s9: [u8; 256] = sample()[0x800..0x900].try_into().unwrap();
    assert!(is_trdos(&s9));
    let mut d = sample();
    d[0x8E4] = 129;
    assert!(TrDos::open(TrdDisk::from_bytes(d).unwrap()).is_err());
}

#[test]
fn short_image_after_pack() {
    let mut d = sample();
    d[0x1000] = 0x42; // file data at track 1 sector 0
    d.truncate(3 * 256 + 4096); // first free: track 1 sector 3
    let t = TrDos::open(TrdDisk::from_bytes(d.clone()).unwrap()).unwrap();
    assert_eq!(t.disk.read(1, 0).unwrap()[0], 0x42);
    assert_eq!(t.disk.read(1, 5).unwrap(), [0u8; 256]);
    assert_eq!(t.disk.read(100, 0).unwrap(), [0u8; 256]);
    assert_eq!(t.disk.to_bytes().len(), d.len());
    assert_eq!(t.disk.tracks(), 160);
}

#[test]
fn write_keeps_length_unless_past_end() {
    let mut disk = TrdDisk::from_bytes(sample()).unwrap();
    disk.write(2, 3, &[7u8; 256]).unwrap();
    assert_eq!(disk.to_bytes().len(), 655360);
    assert_eq!(disk.read(2, 3).unwrap(), [7u8; 256]);
    let mut short = TrdDisk::from_bytes(sample()[..0x900].to_vec()).unwrap();
    short.write(1, 0, &[9u8; 256]).unwrap();
    assert_eq!(short.to_bytes().len(), 0x1100);
    assert!(short.read(0, 16).is_err());
}
