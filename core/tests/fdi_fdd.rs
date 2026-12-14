use zxsn_core::disk::{FddDisk, FdiDisk, SectorDisk, TrdDisk};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{Error, ZxFile};

fn file(name: &[u8], sectors: u8, fill: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ: b'C',
        start: 0x6000,
        length: sectors as u16 * 256,
        sectors,
        line: None,
        body: vec![fill; sectors as usize * 256],
    }
}

/// 2 cylinders x 2 heads x 16 sectors of TRD with two files.
fn small_trd() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(40, b"small").unwrap()).unwrap();
    t.save(&file(b"alpha   ", 3, 0xA1)).unwrap();
    t.save(&file(b"beta    ", 20, 0xB2)).unwrap();
    let mut b = t.disk.to_bytes();
    b.truncate(4 * 4096);
    b
}

const FDI_TRACK_HDR: usize = 7 + 16 * 7;

/// Wraps a TRD image into an FDI; sectors within each track are stored in
/// reverse order, with R numbers attached, to prove R-lookup.
fn make_fdi(trd: &[u8]) -> Vec<u8> {
    let tracks = trd.len() / 4096;
    let hdr_len = 0x0E + tracks * FDI_TRACK_HDR;
    let mut f = vec![0u8; hdr_len];
    f[..3].copy_from_slice(b"FDI");
    f[4..6].copy_from_slice(&((tracks / 2) as u16).to_le_bytes());
    f[6..8].copy_from_slice(&2u16.to_le_bytes());
    f[0x0A..0x0C].copy_from_slice(&(hdr_len as u16).to_le_bytes());
    for t in 0..tracks {
        let h = 0x0E + t * FDI_TRACK_HDR;
        f[h..h + 4].copy_from_slice(&((t * 4096) as u32).to_le_bytes());
        f[h + 6] = 16;
        for k in 0..16usize {
            let r = 15 - k; // stored position k holds sector r (0-based)
            let e = h + 7 + k * 7;
            f[e] = (t / 2) as u8;
            f[e + 1] = (t % 2) as u8;
            f[e + 2] = r as u8 + 1;
            f[e + 3] = 1;
            f[e + 5..e + 7].copy_from_slice(&((k * 256) as u16).to_le_bytes());
        }
    }
    for t in 0..tracks {
        for k in 0..16usize {
            let src = t * 4096 + (15 - k) * 256;
            f.extend_from_slice(&trd[src..src + 256]);
        }
    }
    f
}

/// FDD with a track table at 36 and 8-byte sector records, data placed
/// after all headers.
fn make_fdd(trd: &[u8]) -> Vec<u8> {
    let tracks = trd.len() / 4096;
    let th = |t: usize| 36 + tracks * 4 + t * (2 + 16 * 8);
    let data_start = th(tracks);
    let mut f = vec![0u8; data_start];
    f[..8].copy_from_slice(b"SPM DISK");
    f[0x1E] = (tracks / 2) as u8;
    f[0x1F] = 2;
    for t in 0..tracks {
        f[36 + t * 4..40 + t * 4].copy_from_slice(&(th(t) as u32).to_le_bytes());
        for s in 0..16usize {
            let rec = th(t) + 2 + s * 8;
            f[rec] = (t / 2) as u8;
            f[rec + 1] = (t % 2) as u8;
            f[rec + 2] = s as u8 + 1;
            f[rec + 3] = 1;
            let off = data_start + t * 4096 + s * 256;
            f[rec + 4..rec + 8].copy_from_slice(&(off as u32).to_le_bytes());
        }
    }
    f.extend_from_slice(trd);
    f
}

fn open_trd(trd: &[u8]) -> TrDos<TrdDisk> {
    TrDos::open(TrdDisk::from_bytes(trd.to_vec()).unwrap()).unwrap()
}

#[test]
fn fdi_catalog_matches_trd() {
    let trd = small_trd();
    let want = open_trd(&trd);
    let d = FdiDisk::from_bytes(make_fdi(&trd)).unwrap();
    assert_eq!(d.tracks(), 4);
    let t = TrDos::open(d).unwrap();
    assert_eq!(t.info, want.info);
    assert_eq!(t.dir, want.dir);
    assert_eq!(t.load(1).unwrap().body, vec![0xB2; 20 * 256]);
}

#[test]
fn fdd_catalog_matches_trd() {
    let trd = small_trd();
    let want = open_trd(&trd);
    let d = FddDisk::from_bytes(make_fdd(&trd)).unwrap();
    assert_eq!(d.tracks(), 4);
    let t = TrDos::open(d).unwrap();
    assert_eq!(t.info, want.info);
    assert_eq!(t.dir, want.dir);
    assert_eq!(t.load(0).unwrap().body, vec![0xA1; 3 * 256]);
}

#[test]
fn fdi_save_roundtrip() {
    let img = make_fdi(&small_trd());
    let mut t = TrDos::open(FdiDisk::from_bytes(img.clone()).unwrap()).unwrap();
    t.save(&file(b"gamma   ", 5, 0xC3)).unwrap();
    let bytes = t.disk.to_bytes();
    assert_eq!(bytes.len(), img.len());
    let t2 = TrDos::open(FdiDisk::from_bytes(bytes).unwrap()).unwrap();
    assert_eq!(t2.dir.len(), 3);
    assert_eq!(t2.load(2).unwrap().body, vec![0xC3; 5 * 256]);
    assert_eq!(t2.load(1).unwrap().body, vec![0xB2; 20 * 256]);
}

#[test]
fn fdd_save_roundtrip() {
    let img = make_fdd(&small_trd());
    let mut t = TrDos::open(FddDisk::from_bytes(img.clone()).unwrap()).unwrap();
    t.save(&file(b"gamma   ", 5, 0xC3)).unwrap();
    let bytes = t.disk.to_bytes();
    assert_eq!(bytes.len(), img.len());
    let t2 = TrDos::open(FddDisk::from_bytes(bytes).unwrap()).unwrap();
    assert_eq!(t2.dir.len(), 3);
    assert_eq!(t2.load(2).unwrap().body, vec![0xC3; 5 * 256]);
}

#[test]
fn fdi_bad_signature() {
    let mut img = make_fdi(&small_trd());
    img[0] = b'X';
    assert!(matches!(FdiDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdi_one_head_rejected() {
    let mut img = make_fdi(&small_trd());
    img[6] = 1;
    assert!(matches!(FdiDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_one_head_rejected() {
    let mut img = make_fdd(&small_trd());
    img[0x1F] = 1;
    assert!(matches!(FddDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_bad_signature() {
    let mut img = make_fdd(&small_trd());
    img[0] = b'X';
    assert!(matches!(FddDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn not_trdos_rejected() {
    let mut trd = small_trd();
    trd[0x8E7] = 0;
    assert!(matches!(FdiDisk::from_bytes(make_fdi(&trd)), Err(Error::Format(_))));
    assert!(matches!(FddDisk::from_bytes(make_fdd(&trd)), Err(Error::Format(_))));
}

#[test]
fn fdi_write_protected() {
    let mut img = make_fdi(&small_trd());
    img[3] = 1;
    let mut d = FdiDisk::from_bytes(img.clone()).unwrap();
    assert!(d.read(0, 8).is_ok());
    assert!(matches!(d.write(1, 0, &[0; 256]), Err(Error::ReadOnly)));
    assert_eq!(d.to_bytes(), img);
}

#[test]
fn fdi_missing_track_and_sector() {
    let d = FdiDisk::from_bytes(make_fdi(&small_trd())).unwrap();
    assert!(matches!(d.read(9, 0), Err(Error::Format(_))));
    assert!(matches!(d.read(0, 16), Err(Error::Format(_))));
}

#[test]
fn fdi_non_256_sector_errors_on_that_sector_only() {
    let mut img = make_fdi(&small_trd());
    // track 1, stored position 0 holds R=16 (sector 15): set N=2
    img[0x0E + FDI_TRACK_HDR + 7 + 3] = 2;
    let d = FdiDisk::from_bytes(img).unwrap();
    assert!(matches!(d.read(1, 15), Err(Error::Format(_))));
    assert!(d.read(1, 0).is_ok());
}

#[test]
fn fdi_data_beyond_file() {
    // A cut-short image: the sector past the end (the last one stored: track 3,
    // R=1) is missing, the rest reads.
    let mut img = make_fdi(&small_trd());
    img.truncate(img.len() - 100);
    let d = FdiDisk::from_bytes(img).unwrap();
    assert!(matches!(d.read(3, 0), Err(Error::Format(_))));
    assert!(d.read(3, 1).is_ok());
    // Sector 9 itself past the end: no disk.
    let img = make_fdi(&small_trd());
    let mut short = img.clone();
    short.truncate(0x0E + 4 * FDI_TRACK_HDR + 7 * 256 + 100);
    let e = FdiDisk::from_bytes(short).unwrap_err().to_string();
    assert!(e.contains("image cut short"), "{e}");
}

/// Sector 9 with the TR-DOS mark but the disk information zeroed (boot disks
/// of loaders with their own format): the catalogue up to the first 0 entry,
/// read-only.
#[test]
fn fdi_zeroed_disk_info_opens_read_only() {
    let mut trd = small_trd();
    trd[0x8E1..0x8E7].fill(0);
    assert!(matches!(TrDos::open(FdiDisk::from_bytes(make_fdi(&trd)).unwrap()), Err(Error::Format(_))));
    let mut t = TrDos::open_relaxed(FdiDisk::from_bytes(make_fdi(&trd)).unwrap()).unwrap();
    assert_eq!(t.dir.len(), 2);
    assert_eq!(t.info.files, 2);
    assert_eq!(t.load(1).unwrap().body, vec![0xB2; 20 * 256]);
    assert!(matches!(t.delete(&[0], false), Err(Error::ReadOnly)));
    assert!(t.save(&file(b"gamma   ", 1, 0xC3)).is_err());
    assert_eq!(t.disk.to_bytes(), make_fdi(&trd));
    let img = zxsn_core::image::Image::from_bytes(make_fdi(&trd), "fdi").unwrap();
    assert_eq!(img.entries().len(), 2);
    assert!(matches!(
        img.check_room(&[zxsn_core::transfer::Transfer::Zx(file(b"gamma   ", 1, 0xC3))]),
        Err(Error::ReadOnly)
    ));
    let zxsn_core::image::Image::Fdi(t) = &img else { panic!("not FDI") };
    assert!(t.disk.read_only());
    assert!(zxsn_core::catalog::image_summary(&img)[0].ends_with(", read-only"));
    // Junk past the real entries (a control code in a name) ends the catalogue.
    let mut junk = trd.clone();
    junk[16 + 3] = 0x05;
    assert_eq!(TrDos::open_relaxed(FdiDisk::from_bytes(make_fdi(&junk)).unwrap()).unwrap().dir.len(), 1);
    let mut deleted = trd.clone();
    deleted[16] = 1;
    assert_eq!(TrDos::open_relaxed(FdiDisk::from_bytes(make_fdi(&deleted)).unwrap()).unwrap().dir.len(), 2);
    // A strict TR-DOS disk is not touched by the relaxed open.
    let t = TrDos::open_relaxed(FdiDisk::from_bytes(make_fdi(&small_trd())).unwrap()).unwrap();
    assert_eq!(t.info, open_trd(&small_trd()).info);
    // The mark alone, with an empty catalogue, is no disk.
    let mut empty = trd.clone();
    empty[..0x800].fill(0);
    assert!(TrDos::open_relaxed(FdiDisk::from_bytes(make_fdi(&empty)).unwrap()).is_err());
    // Without the mark: no disk.
    trd[0x8E7] = 0;
    assert!(FdiDisk::from_bytes(make_fdi(&trd)).is_err());
}

/// One FDI track 0 given as `(R, N, first byte pair)` sectors; the rest of
/// the image as `make_fdi` builds it.
fn fdi_track0(secs: &[(u8, u8, [u8; 2])]) -> Vec<u8> {
    let mut f = vec![0u8; 0x0E + 7 + secs.len() * 7];
    f[..3].copy_from_slice(b"FDI");
    f[4] = 1;
    f[6] = 2;
    let hdr_len = f.len() + 7; // second (empty) track header
    f.extend_from_slice(&[0; 7]);
    f[0x0A..0x0C].copy_from_slice(&(hdr_len as u16).to_le_bytes());
    f[0x0E + 6] = secs.len() as u8;
    let mut off = 0usize;
    let mut data = Vec::new();
    for (i, &(r, n, first)) in secs.iter().enumerate() {
        let e = 0x0E + 7 + i * 7;
        f[e + 2] = r;
        f[e + 3] = n;
        f[e + 5..e + 7].copy_from_slice(&(off as u16).to_le_bytes());
        let mut s = vec![0u8; 128 << n];
        s[..2].copy_from_slice(&first);
        data.extend_from_slice(&s);
        off += 128 << n;
    }
    f.extend_from_slice(&data);
    f
}

#[test]
fn fdi_foreign_disks_say_why() {
    let msg = |img: Vec<u8>| FdiDisk::from_bytes(img).unwrap_err().to_string();
    // IS-DOS: five 1024-byte sectors, the boot sector starting with JR +5E.
    let isdos: Vec<_> = (1..=5).map(|r| (r, 3, if r == 1 { [0x18, 0x5E] } else { [0, 0] })).collect();
    assert!(msg(fdi_track0(&isdos)).contains("IS-DOS disk (not supported)"));
    // A loader's own format: no 256-byte sector 9 on track 0.
    let custom: Vec<_> = (1..=9).map(|r| (r, 2, [0, 0])).collect();
    assert!(msg(fdi_track0(&custom)).contains("no TR-DOS catalogue"));
    assert!(msg(fdi_track0(&[])).contains("no TR-DOS catalogue"));
    let img = zxsn_core::image::Image::from_bytes(fdi_track0(&isdos), "fdi");
    assert!(img.err().unwrap().to_string().contains("IS-DOS"));
}

#[test]
fn fdd_pointer_outside_file() {
    // A track header pointer beyond the file is refused when opening.
    let mut img = make_fdd(&small_trd());
    img[36 + 4 * 3..40 + 4 * 3].copy_from_slice(&0xFFFF_0000u32.to_le_bytes());
    assert!(matches!(FddDisk::from_bytes(img), Err(Error::Format(_))));
}


#[test]
fn fdi_write_then_read_valid_image() {
    let mut d = FdiDisk::from_bytes(make_fdi(&small_trd())).unwrap();
    d.write(2, 5, &[0x77; 256]).unwrap();
    assert_eq!(d.read(2, 5).unwrap(), [0x77; 256]);
    assert_eq!(d.read(2, 6).unwrap(), open_trd(&small_trd()).disk.read(2, 6).unwrap());
}

#[test]
fn fdi_track_table_past_eof() {
    let img = make_fdi(&small_trd());
    assert!(matches!(FdiDisk::from_bytes(img[..0x0E + 100].to_vec()), Err(Error::Format(_))));
}

#[test]
fn fdi_too_many_tracks() {
    let mut img = make_fdi(&small_trd());
    img[4..6].copy_from_slice(&200u16.to_le_bytes());
    assert!(matches!(FdiDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_short_and_truncated() {
    assert!(matches!(FddDisk::from_bytes(b"SPM DISK".to_vec()), Err(Error::Format(_))));
    let img = make_fdd(&small_trd());
    assert!(matches!(FddDisk::from_bytes(img[..0x24].to_vec()), Err(Error::Format(_))));
    assert!(matches!(FddDisk::from_bytes(img[..40].to_vec()), Err(Error::Format(_))));
}

#[test]
fn fdi_sector_overlapping_header_rejected() {
    let mut img = make_fdi(&small_trd());
    // data area starts inside the track header table
    let hdr_end = 0x0E + 4 * FDI_TRACK_HDR;
    img[0x0A..0x0C].copy_from_slice(&((hdr_end - 256) as u16).to_le_bytes());
    assert!(matches!(FdiDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_sector_data_overlapping_headers_rejected() {
    let mut img = make_fdd(&small_trd());
    let rec = 36 + 4 * 4 + 2 + 3 * 8 + 4; // track 0, sector 3: data pointer
    img[rec..rec + 4].copy_from_slice(&40u32.to_le_bytes());
    assert!(matches!(FddDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_track_header_beyond_file_rejected() {
    let img = make_fdd(&small_trd());
    assert!(matches!(FddDisk::from_bytes(img[..60].to_vec()), Err(Error::Format(_))));
    // Sector data pointing past the end is refused when opening, not when reading.
    let mut img = make_fdd(&small_trd());
    let rec = 36 + 4 * 4 + 2 + 5 * 8 + 4;
    img[rec..rec + 4].copy_from_slice(&0xFFFF_0000u32.to_le_bytes());
    assert!(matches!(FddDisk::from_bytes(img), Err(Error::Format(_))));
}

#[test]
fn fdd_missing_track_and_sector() {
    let d = FddDisk::from_bytes(make_fdd(&small_trd())).unwrap();
    assert!(matches!(d.read(9, 0), Err(Error::Format(_))));
    assert!(matches!(d.read(0, 16), Err(Error::Format(_))));
}
