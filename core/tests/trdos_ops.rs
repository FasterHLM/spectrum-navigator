use zxsn_core::disk::{SectorDisk, TrdDisk};
use zxsn_core::trdos::{new_trd, DirEntry, TrDos};
use zxsn_core::{Error, ZxFile};

fn file(name: &[u8], typ: u8, sectors: u8, fill: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 0x6000,
        length: sectors as u16 * 256 - 10,
        sectors,
        line: None,
        body: vec![fill; sectors as usize * 256],
    }
}

fn fresh() -> TrDos<TrdDisk> {
    TrDos::open(new_trd(80, b"test").unwrap()).unwrap()
}

/// Re-opening from the raw bytes must give the same info and catalog.
fn assert_consistent(t: &TrDos<TrdDisk>) {
    let again = TrDos::open(TrdDisk::from_bytes(t.disk.to_bytes()).unwrap()).unwrap();
    assert_eq!(again.info, t.info);
    assert_eq!(again.dir, t.dir);
}

fn sector_is(t: &TrDos<TrdDisk>, track: u8, sector: u8, v: u8) -> bool {
    t.disk.read(track, sector).unwrap().iter().all(|&b| b == v)
}

#[test]
fn new_trd_80_bytes() {
    let d = new_trd(80, b"test").unwrap().to_bytes();
    assert_eq!(d.len(), 655360);
    assert_eq!(d[0x8E3], 0x16);
    assert_eq!(&d[0x8E5..0x8E7], &[0xF0, 0x09]);
    assert_eq!(d[0x8E2], 1);
    assert_eq!(d[0x8E1], 0);
    assert_eq!(d[0x8E7], 0x10);
    assert_eq!(&d[0x8F5..0x8FD], b"test    ");
    assert_eq!(d[0x8EA], 0);
}

#[test]
fn new_trd_40_bytes() {
    let t = TrDos::open(new_trd(40, b"").unwrap()).unwrap();
    assert_eq!(t.disk.to_bytes().len(), 327680);
    assert_eq!(t.disk.to_bytes()[0x8E3], 0x17);
    assert_eq!(t.info.free, 1264);
    assert_eq!(t.info.label, *b"           ");
}

#[test]
fn trd_label_11_roundtrip() {
    let t = TrDos::open(new_trd(80, b"HELLOWORLD1").unwrap()).unwrap();
    let d = t.disk.to_bytes();
    assert_eq!(&d[0x8F5..0x900], b"HELLOWORLD1");
    assert_eq!(t.info.label, *b"HELLOWORLD1");
    assert_eq!(t.info.label_text(), "HELLOWORLD1");
    // Longer: cut to 11; shorter: padded with spaces.
    let t = TrDos::open(new_trd(40, b"ABCDEFGHIJKLMN").unwrap()).unwrap();
    assert_eq!(t.info.label, *b"ABCDEFGHIJK");
    let mut t = TrDos::open(new_trd(80, b"ab").unwrap()).unwrap();
    assert_eq!(t.info.label, *b"ab         ");
    t.set_label(*b"My Game 01 ").unwrap();
    let d = t.disk.to_bytes();
    assert_eq!(&d[0x8F5..0x900], b"My Game 01 ");
    let again = TrDos::open(TrdDisk::from_bytes(d).unwrap()).unwrap();
    assert_eq!(again.info.label, *b"My Game 01 ");
    assert_eq!(again.info.label_text(), "My Game 01");
}

#[test]
fn trd_label_tail_stops_at_control_bytes() {
    // Older images keep zeros after the 8 standard bytes: they are not part of the label.
    let mut d = new_trd(80, b"").unwrap().to_bytes();
    d[0x8F5..0x900].copy_from_slice(b"MYDISK  \0\0\0");
    let t = TrDos::open(TrdDisk::from_bytes(d.clone()).unwrap()).unwrap();
    assert_eq!(t.info.label_text(), "MYDISK");
    d[0x8F5..0x900].copy_from_slice(b"MYDISK12AB\0");
    let t = TrDos::open(TrdDisk::from_bytes(d).unwrap()).unwrap();
    assert_eq!(t.info.label_text(), "MYDISK12AB");
    // The first 8 are shown as before, whatever they are.
    let mut d = new_trd(80, b"").unwrap().to_bytes();
    d[0x8F5..0x900].copy_from_slice(b"A\0      XYZ");
    let t = TrDos::open(TrdDisk::from_bytes(d).unwrap()).unwrap();
    assert_eq!(t.info.label_text(), "A.      XYZ");
    // Only printable ASCII counts in the tail: other bytes there are old garbage.
    for tail in [b"\xFF\xFF\xFF", b"AB\x80", b"\x7FAB", b"A\xE5B"] {
        let mut d = new_trd(80, b"").unwrap().to_bytes();
        d[0x8F5..0x8FD].copy_from_slice(b"GAMES   ");
        d[0x8FD..0x900].copy_from_slice(tail);
        let t = TrDos::open(TrdDisk::from_bytes(d).unwrap()).unwrap();
        let want = match tail {
            b"AB\x80" => "GAMES   AB",
            b"A\xE5B" => "GAMES   A",
            _ => "GAMES",
        };
        assert_eq!(t.info.label_text(), want, "{tail:?}");
    }
}

#[test]
fn save_places_sequentially() {
    let mut t = fresh();
    t.save(&file(b"one", b'C', 3, 0x11)).unwrap();
    t.save(&file(b"two", b'B', 17, 0x22)).unwrap();
    assert_eq!(t.dir[0].first_track, 1);
    assert_eq!(t.dir[0].first_sector, 0);
    assert_eq!(t.dir[1].first_track, 1);
    assert_eq!(t.dir[1].first_sector, 3);
    assert_eq!(t.info.first_free_track, 2);
    assert_eq!(t.info.first_free_sector, 4);
    assert_eq!(t.info.free, 2544 - 20);
    assert_eq!(t.info.files, 2);
    assert_eq!(t.dir[0].name, *b"one     ");
    assert_consistent(&t);
    let l = t.load(1).unwrap();
    assert_eq!(l.body, vec![0x22; 17 * 256]);
    assert_eq!(l.name, b"two     ".to_vec());
    assert_eq!(l.typ, b'B');
    assert_eq!(l.sectors, 17);
    assert_eq!(l.line, None);
    assert_eq!(t.load(0).unwrap().body, vec![0x11; 3 * 256]);
}

#[test]
fn save_full_disk() {
    let mut t = fresh();
    t.info.free = 2;
    let before = t.disk.to_bytes();
    let (info, dir) = (t.info, t.dir.clone());
    assert!(matches!(t.save(&file(b"big", b'C', 3, 1)), Err(Error::DiskFull)));
    assert_eq!(t.disk.to_bytes(), before);
    assert_eq!((t.info, t.dir.clone()), (info, dir));
}

#[test]
fn save_full_directory() {
    let mut t = fresh();
    t.info.files = 128;
    t.dir = vec![DirEntry::from_bytes(&[b'x'; 16]); 128];
    let before = t.disk.to_bytes();
    assert!(matches!(t.save(&file(b"a", b'C', 1, 1)), Err(Error::DirFull)));
    assert_eq!(t.disk.to_bytes(), before);
}

fn three() -> TrDos<TrdDisk> {
    let mut t = fresh();
    t.save(&file(b"a", b'C', 2, 0xA1)).unwrap();
    t.save(&file(b"b", b'C', 3, 0xB2)).unwrap();
    t.save(&file(b"c", b'B', 20, 0xC3)).unwrap();
    t
}

#[test]
fn delete_then_compact() {
    let mut t = three();
    t.delete(&[0], false).unwrap();
    assert_eq!(t.info.deleted, 1);
    assert_eq!(t.info.files, 3);
    assert!(t.dir[0].is_deleted());
    assert_consistent(&t);

    t.compact().unwrap();
    assert_eq!(t.info.deleted, 0);
    assert_eq!(t.info.files, 2);
    assert_eq!(t.dir.len(), 2);
    assert_eq!((t.dir[0].first_track, t.dir[0].first_sector), (1, 0));
    assert_eq!((t.dir[1].first_track, t.dir[1].first_sector), (1, 3));
    assert_eq!(t.info.free, 2544 - 23);
    assert_eq!((t.info.first_free_track, t.info.first_free_sector), (2, 7));
    assert_eq!(t.load(0).unwrap().body, vec![0xB2; 3 * 256]);
    assert_eq!(t.load(1).unwrap().body, vec![0xC3; 20 * 256]);
    // the stale third catalog entry is gone
    assert_eq!(t.disk.read(0, 0).unwrap()[32], 0);
    assert_consistent(&t);
}

#[test]
fn delete_with_auto_move_compacts() {
    let mut t = three();
    t.delete(&[0, 1], true).unwrap();
    assert_eq!(t.info.files, 1);
    assert_eq!(t.info.deleted, 0);
    assert_eq!((t.dir[0].first_track, t.dir[0].first_sector), (1, 0));
    assert_eq!(t.load(0).unwrap().body, vec![0xC3; 20 * 256]);
    assert_consistent(&t);
}

#[test]
fn delete_ignores_already_deleted_and_rejects_bad_index() {
    let mut t = three();
    t.delete(&[1], false).unwrap();
    t.delete(&[1], false).unwrap();
    assert_eq!(t.info.deleted, 1);
    let before = t.disk.to_bytes();
    assert!(t.delete(&[0, 9], false).is_err());
    assert_eq!(t.disk.to_bytes(), before);
}

#[test]
fn compact_without_deleted_is_noop() {
    let mut t = three();
    let before = t.disk.to_bytes();
    t.compact().unwrap();
    assert_eq!(t.disk.to_bytes(), before);
}

#[test]
fn clean_zeroes_unused() {
    let mut t = three();
    // dirty everything that clean must wipe
    let junk = [0x5Au8; 256];
    for s in 0..16u8 {
        t.disk.write(60, s, &junk).unwrap();
    }
    t.disk.write(2, 10, &junk).unwrap();
    let mut s8 = t.disk.read(0, 8).unwrap();
    for b in s8.iter_mut().take(0xE1) {
        *b = 0x77;
    }
    t.disk.write(0, 8, &s8).unwrap();
    for s in 9..16u8 {
        t.disk.write(0, s, &junk).unwrap();
    }
    let mut s2 = t.disk.read(0, 2).unwrap();
    s2[0x10..0x20].copy_from_slice(&[9; 16]);
    t.disk.write(0, 2, &s2).unwrap();
    t.delete(&[0], false).unwrap();

    t.clean().unwrap();

    assert_eq!(t.info.deleted, 0);
    assert_eq!(t.info.files, 2);
    let start = t.info.first_free_track as usize * 16 + t.info.first_free_sector as usize;
    for i in 0..t.info.free as usize {
        let p = start + i;
        assert!(sector_is(&t, (p / 16) as u8, (p % 16) as u8, 0), "sector {p}");
    }
    for s in 9..16u8 {
        assert!(sector_is(&t, 0, s, 0));
    }
    let d = t.disk.to_bytes();
    assert!(d[0x800..=0x8E0].iter().all(|&b| b == 0));
    assert!(d[16 * 2..0x800].iter().all(|&b| b == 0));
    assert!(d[0x900..0x1000].iter().all(|&b| b == 0));
    // live data and info survive
    assert_eq!(t.load(0).unwrap().body, vec![0xB2; 3 * 256]);
    assert_eq!(&d[0x8F5..0x8F9], b"test");
    assert_consistent(&t);
}

#[test]
fn clean_does_not_grow_packed_image() {
    let mut t = three();
    t.pack().unwrap();
    let len = t.disk.to_bytes().len();
    t.clean().unwrap();
    assert_eq!(t.disk.to_bytes().len(), len);
}

#[test]
fn pack_truncates() {
    let mut t = three();
    t.delete(&[0], false).unwrap();
    let n = t.pack().unwrap();
    assert_eq!(n, t.pack_len());
    assert_eq!(t.disk.to_bytes().len(), t.pack_len());
    assert_eq!(n, (2 * 16 + 7) * 256);
    let again = TrDos::open(TrdDisk::from_bytes(t.disk.to_bytes()).unwrap()).unwrap();
    assert_eq!(again.info, t.info);
    assert_eq!(again.load(1).unwrap().body, vec![0xC3; 20 * 256]);
}

#[test]
fn rename_and_label() {
    let mut t = three();
    t.rename(1, *b"newname ", b'D').unwrap();
    assert_eq!(t.dir[1].name, *b"newname ");
    assert_eq!(t.dir[1].typ, b'D');
    assert_eq!(t.dir[1].length, 3 * 256 - 10);
    t.set_label(*b"LABEL      ").unwrap();
    assert_eq!(t.info.label, *b"LABEL      ");
    assert_consistent(&t);
    assert!(t.rename(7, *b"x       ", b'C').is_err());
}

#[test]
fn rename_undeletes_and_adjusts_counter() {
    let mut t = three();
    t.delete(&[1], false).unwrap();
    t.rename(1, *b"back    ", b'C').unwrap();
    assert_eq!(t.info.deleted, 0);
    assert_consistent(&t);
}

#[test]
fn edit_params_keeps_location() {
    let mut t = three();
    let old = t.dir[2];
    let mut e = old;
    e.name = *b"prog    ";
    e.start = 1234;
    e.length = 500;
    e.sectors = 20;
    e.first_sector = 15; // must be ignored
    e.first_track = 77;
    t.edit_params(2, e, None).unwrap();
    assert_eq!(t.dir[2].name, *b"prog    ");
    assert_eq!(t.dir[2].start, 1234);
    assert_eq!(t.dir[2].length, 500);
    assert_eq!(t.dir[2].first_sector, old.first_sector);
    assert_eq!(t.dir[2].first_track, old.first_track);
    assert_consistent(&t);
}

#[test]
fn edit_params_writes_basic_line() {
    let mut t = three();
    let mut e = t.dir[2];
    // BASIC: the tail follows `start` bytes (program and variables)
    e.start = 300; // tail crosses into the second sector of the file
    e.length = 7;
    t.edit_params(2, e, Some(0x1234)).unwrap();
    let body = t.load(2).unwrap().body;
    assert_eq!(&body[300..304], &[0x80, 0xAA, 0x34, 0x12]);
    assert_eq!(body[299], 0xC3);
    assert_eq!(body[304], 0xC3);
    assert_consistent(&t);
}

#[test]
fn edit_params_line_across_sector_edge_and_limits() {
    let mut t = three();
    let mut e = t.dir[0]; // 2 sectors, 512 bytes
    e.typ = b'B';
    e.start = 254;
    t.edit_params(0, e, Some(10)).unwrap();
    let body = t.load(0).unwrap().body;
    assert_eq!(&body[254..258], &[0x80, 0xAA, 10, 0]);

    // does not fit: catalog fields stored, data bytes untouched
    let mut e = t.dir[0];
    e.start = 510;
    e.length = 4321;
    t.edit_params(0, e, Some(1)).unwrap();
    assert_eq!(t.dir[0].start, 510);
    assert_eq!(t.dir[0].length, 4321);
    assert_eq!(t.load(0).unwrap().body, body);
    assert_consistent(&t);
}

#[test]
fn edit_params_line_only_for_basic() {
    let mut t = three();
    let before = t.load(0).unwrap().body;
    let mut e = t.dir[0];
    e.typ = b'C';
    e.length = 100;
    t.edit_params(0, e, Some(5)).unwrap();
    assert_eq!(t.load(0).unwrap().body, before);
}

#[test]
fn delete_last_then_compact_restores_free_space() {
    let mut t = three();
    let old = t.dir[2];
    let free_before = t.info.free;
    t.delete(&[2], false).unwrap();
    t.compact().unwrap();
    assert_eq!(t.info.files, 2);
    assert_eq!(
        (t.info.first_free_track, t.info.first_free_sector),
        (old.first_track, old.first_sector)
    );
    assert_eq!(t.info.free, free_before + 20);
    assert_consistent(&t);
}

fn compact_fails_unchanged(patch: impl Fn(&mut [u8; 256])) {
    let mut t = three();
    t.delete(&[0], false).unwrap();
    let mut s = t.disk.read(0, 0).unwrap();
    patch(&mut s);
    t.disk.write(0, 0, &s).unwrap();
    let mut t = TrDos::open(TrdDisk::from_bytes(t.disk.to_bytes()).unwrap()).unwrap();
    let before = t.disk.to_bytes();
    let (info, dir) = (t.info, t.dir.clone());
    assert!(matches!(t.compact(), Err(Error::Format(_))));
    assert_eq!(t.disk.to_bytes(), before);
    assert_eq!((t.info, t.dir.clone()), (info, dir));
}

#[test]
fn compact_rejects_out_of_order_catalog() {
    // entry 2 (offset 32) claims a position before the hole left by entry 0
    compact_fails_unchanged(|s| {
        s[32 + 14] = 0;
        s[32 + 15] = 1;
    });
}

#[test]
fn compact_rejects_data_inside_system_track() {
    // the deleted entry claims track 0, so data would be moved over the catalog
    compact_fails_unchanged(|s| {
        s[14] = 4;
        s[15] = 0;
    });
}

#[test]
fn compact_rejects_source_beyond_disk() {
    compact_fails_unchanged(|s| {
        s[32 + 15] = 200;
    });
}

#[test]
fn new_trd_rejects_other_track_counts() {
    for n in [0u8, 1, 39, 41, 79, 81, 128] {
        assert!(matches!(new_trd(n, b"x"), Err(Error::Format(_))), "{n}");
    }
}
