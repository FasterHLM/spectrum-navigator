//! UDI and TD0 disks (read-only TR-DOS), and SNX snapshots, built in memory.

use zxsn_core::copy::{import_bytes_unpacking, CopyCfg};
use zxsn_core::transfer::Transfer;
use zxsn_core::disk::lzhuf::compress_literals;
use zxsn_core::disk::td0;
use zxsn_core::disk::{SectorDisk, TrdDisk};
use zxsn_core::image::Image;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{Error, ZxFile};

/// A TRD (80 tracks, 2 sides) with two files.
fn trd() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"UDITEST").unwrap()).unwrap();
    for (name, fill, sectors) in [(&b"hello"[..], 0x55u8, 2u8), (&b"zeros"[..], 0, 1)] {
        let body: Vec<u8> = (0..sectors as usize * 256).map(|i| if fill == 0 { 0 } else { fill ^ i as u8 }).collect();
        let f = ZxFile { name: name.to_vec(), typ: b'C', start: 0x8000, length: body.len() as u16, sectors, line: None, body };
        t.save(&f).unwrap();
    }
    t.disk.to_bytes()
}

fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// One MFM track (decoded bytes and the clock flags of the `A1` syncs).
fn udi_track(cyl: usize, side: usize, sectors: &[&[u8]]) -> (Vec<u8>, Vec<u8>) {
    let mut t = vec![0x4E; 80];
    let mut sync = Vec::new();
    for (i, data) in sectors.iter().enumerate() {
        t.extend([0u8; 12]);
        for _ in 0..3 {
            sync.push(t.len());
            t.push(0xA1);
        }
        let id = [0xFE, cyl as u8, side as u8, i as u8 + 1, 1];
        t.extend(id);
        let mut c = vec![0xA1; 3];
        c.extend(id);
        t.extend(crc16(&c).to_be_bytes());
        t.extend([0x4E; 22]);
        t.extend([0u8; 12]);
        for _ in 0..3 {
            sync.push(t.len());
            t.push(0xA1);
        }
        t.push(0xFB);
        t.extend(*data);
        let mut c = vec![0xA1, 0xA1, 0xA1, 0xFB];
        c.extend(*data);
        t.extend(crc16(&c).to_be_bytes());
        t.extend([0x4E; 54]);
    }
    t.resize(6250, 0x4E);
    let mut clk = vec![0u8; t.len().div_ceil(8)];
    for p in sync {
        clk[p / 8] |= 1 << (p % 8);
    }
    (t, clk)
}

fn udi(trd: &[u8]) -> Vec<u8> {
    let mut out = b"UDI!".to_vec();
    out.extend([0; 4]);
    out.extend([0, 79, 1, 0, 0, 0, 0, 0]);
    for lin in 0..160 {
        let secs: Vec<&[u8]> = (0..16).map(|s| &trd[(lin * 16 + s) * 256..][..256]).collect();
        let (t, clk) = udi_track(lin / 2, lin % 2, &secs);
        out.push(0);
        out.extend((t.len() as u16).to_le_bytes());
        out.extend(t);
        out.extend(clk);
    }
    let size = out.len() as u32;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    out.extend(crc32(&out).to_le_bytes());
    out
}

/// TD0 tracks; `comment` adds the optional comment block.
fn td0_body(trd: &[u8], comment: bool) -> Vec<u8> {
    let mut b = Vec::new();
    if comment {
        let mut c = 5u16.to_le_bytes().to_vec();
        c.extend([95, 1, 1, 0, 0, 0]);
        c.extend(b"hello");
        b.extend(td0::crc16(&c).to_le_bytes());
        b.extend(c);
    }
    for lin in 0..160usize {
        let head = [16, (lin / 2) as u8, (lin % 2) as u8];
        b.extend(head);
        b.push(td0::crc16(&head) as u8);
        for s in 0..16usize {
            let d = &trd[(lin * 16 + s) * 256..][..256];
            b.extend([(lin / 2) as u8, (lin % 2) as u8, s as u8 + 1, 1, 0, td0::crc16(d) as u8]);
            let mut blk = Vec::new();
            if d.iter().all(|&x| x == d[0]) {
                // a repeated 2-byte pattern
                blk.push(1);
                blk.extend(128u16.to_le_bytes());
                blk.extend([d[0], d[0]]);
            } else if s % 2 == 1 {
                // run-length block: literals of 128, twice
                blk.push(2);
                for half in d.chunks(128) {
                    blk.extend([0, 128]);
                    blk.extend(half);
                }
            } else {
                blk.push(0);
                blk.extend(d);
            }
            b.extend((blk.len() as u16).to_le_bytes());
            b.extend(blk);
        }
    }
    b.extend([0xFF, 0, 0, 0]);
    b
}

fn td0(trd: &[u8], packed: bool, comment: bool) -> Vec<u8> {
    let mut out = vec![if packed { b't' } else { b'T' }, if packed { b'd' } else { b'D' }, 0, 0, 21, 0, 3];
    out.push(if comment { 0x80 } else { 0 });
    out.extend([0, 2]);
    out.extend(td0::crc16(&out).to_le_bytes());
    let body = td0_body(trd, comment);
    out.extend(if packed { compress_literals(&body) } else { body });
    out
}

fn check(img: &Image, trd: &[u8]) {
    assert!(matches!(img, Image::Sec(_)), "opens as a sector disk");
    let e = img.entries();
    assert_eq!(e.iter().map(|e| e.name.trim_end().to_string()).collect::<Vec<_>>(), ["hello", "zeros"]);
    let cfg = CopyCfg::default();
    let want = TrDos::open(TrdDisk::from_bytes(trd.to_vec()).unwrap()).unwrap().load(0).unwrap().body;
    assert_eq!(img.load(0, &cfg).unwrap().body, want);
    assert_eq!(img.load(1, &cfg).unwrap().body, vec![0u8; 256]);
    assert!(img.load_transfer(0, &cfg).is_ok());
}

fn read_only(mut img: Image) {
    let f = ZxFile { name: b"new".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &CopyCfg::default()), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    assert!(matches!(img.set_label(*b"LABEL      "), Err(Error::ReadOnly)));
    assert!(matches!(img.compact(), Err(Error::ReadOnly)));
}

#[test]
fn udi_disk() {
    let t = trd();
    let img = Image::from_bytes(udi(&t), "udi").unwrap();
    check(&img, &t);
    read_only(img);
    // by content, whatever the name
    assert!(matches!(Image::from_bytes(udi(&t), "bin").unwrap(), Image::Sec(_)));
}

/// F5 of a UDI or TD0 file into a TRD copies the files inside it.
#[test]
fn udi_and_td0_files_unpack_into_a_trd() {
    let t = trd();
    let target = Image::Trd(TrDos::open(new_trd(80, b"TARGET").unwrap()).unwrap());
    for (name, data) in [("disk.udi", udi(&t)), ("disk.td0", td0(&t, true, false))] {
        let ts = import_bytes_unpacking(name, &data, &target, 255, &CopyCfg::default(), true).unwrap();
        let names: Vec<String> = ts.iter().map(Transfer::display_name).collect();
        assert_eq!(names.len(), 2, "{name}: {names:?}");
        assert!(names[0].starts_with("hello") && names[1].starts_with("zeros"), "{name}: {names:?}");
    }
}

#[test]
fn udi_cut_short_is_an_error() {
    let t = trd();
    let u = udi(&t);
    assert!(Image::from_bytes(u[..u.len() / 2].to_vec(), "udi").is_err());
    assert!(Image::from_bytes(b"UDI!".to_vec(), "udi").is_err());
}

#[test]
fn td0_plain_with_and_without_comment() {
    let t = trd();
    for comment in [false, true] {
        let img = Image::from_bytes(td0(&t, false, comment), "td0").unwrap();
        check(&img, &t);
        read_only(img);
    }
}

#[test]
fn td0_compressed() {
    let t = trd();
    let img = Image::from_bytes(td0(&t, true, true), "td0").unwrap();
    check(&img, &t);
}

#[test]
fn td0_cut_short_keeps_what_was_read_or_fails_cleanly() {
    let t = trd();
    let d = td0(&t, false, false);
    // the catalogue is on the first tracks: a cut near the end still opens
    assert!(Image::from_bytes(d[..d.len() - 5000].to_vec(), "td0").is_ok());
    assert!(Image::from_bytes(d[..100].to_vec(), "td0").is_err());
}

#[test]
fn a_trd_named_td_is_not_a_teledisk() {
    let mut t = trd();
    t[..2].copy_from_slice(b"TD");
    assert!(matches!(Image::from_bytes(t, "trd").unwrap(), Image::Trd(_)));
}

#[test]
fn snx_is_an_sna() {
    let mut b = vec![0u8; 49179];
    b[23..25].copy_from_slice(&0x8000u16.to_le_bytes());
    assert!(matches!(Image::from_bytes(b, "snx").unwrap(), Image::Snap(_)));
}

fn crc_note(bytes: &[u8], ext: &str) -> bool {
    zxsn_core::catalog::summary(bytes, ext).unwrap().iter().any(|l| l.contains("CRC error"))
}

#[test]
fn udi_crc_is_checked_but_a_mismatch_still_opens() {
    let t = trd();
    let good = udi(&t);
    assert!(zxsn_core::disk::udi::crc_ok(&good));
    assert!(!crc_note(&good, "udi"));
    // Unreal Speccy starts its CRC-32 from 0
    let mut unreal = good.clone();
    let n = unreal.len() - 4;
    let raw = unreal[..n].iter().fold(0u32, |c, &b| (0..8).fold(c ^ u32::from(b), |c, _| if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }));
    unreal[n..].copy_from_slice(&(!raw).to_le_bytes());
    assert!(zxsn_core::disk::udi::crc_ok(&unreal));
    // a flipped bit in a file area that does not matter to the sectors
    let mut bad = good.clone();
    let n = bad.len() - 4;
    bad[n] ^= 1;
    assert!(!zxsn_core::disk::udi::crc_ok(&bad));
    let img = Image::from_bytes(bad.clone(), "udi").unwrap();
    check(&img, &t);
    assert!(crc_note(&bad, "udi"));
    assert!(zxsn_core::catalog::image_info(&img).notes.iter().any(|n| n.contains("CRC error")));
}

#[test]
fn td0_crcs_are_checked_but_a_mismatch_still_opens() {
    let t = trd();
    for (packed, comment) in [(false, false), (false, true), (true, false)] {
        let good = td0(&t, packed, comment);
        assert!(td0::crc_ok(&good));
        assert!(!crc_note(&good, "td0"), "packed {packed} comment {comment}");
    }
    // header CRC
    let mut bad = td0(&t, false, false);
    bad[10] ^= 1;
    assert!(!td0::crc_ok(&bad));
    let img = Image::from_bytes(bad.clone(), "td0").unwrap();
    check(&img, &t);
    assert!(crc_note(&bad, "td0"));
    // comment CRC
    let mut bad = td0(&t, false, true);
    bad[12] ^= 1;
    assert!(crc_note(&bad, "td0"));
    // a sector CRC (first sector of track 0: header 4 + sector header 6 - 1)
    let mut bad = td0(&t, false, false);
    bad[12 + 4 + 5] ^= 1;
    assert!(crc_note(&bad, "td0"));
    // a track header CRC
    let mut bad = td0(&t, false, false);
    bad[12 + 3] ^= 1;
    assert!(crc_note(&bad, "td0"));
}
