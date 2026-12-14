use zxsn_core::catalog::catalog;
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::tap::Tap;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn zx(name: &[u8], typ: u8, start: u16, len: u16) -> ZxFile {
    let sectors = (len as usize).div_ceil(256).max(1);
    ZxFile { name: name.to_vec(), typ, start, length: len, sectors: sectors as u8, line: None, body: vec![7; sectors * 256] }
}

#[test]
fn trd_catalog() {
    let mut t = TrDos::open(new_trd(80, b"ELITE").unwrap()).unwrap();
    t.save(&zx(b"elite", b'C', 24576, 6912)).unwrap();
    t.save(&zx(b"gone", b'C', 32768, 300)).unwrap();
    t.save(&zx(b"boot", b'B', 10, 100)).unwrap();
    t.delete(&[1], false).unwrap();
    let lines = catalog(&t.disk.to_bytes(), "trd").unwrap();
    assert!(lines[0].starts_with("TR-DOS disk (TRD), label ELITE, 3 files, 1 deleted, "), "{}", lines[0]);
    assert!(lines[0].ends_with(" sectors free"), "{}", lines[0]);
    let text = lines.join("\n");
    assert!(text.contains("elite    C   24,576    6,912   (  27)"), "{text}");
    assert!(text.contains(".one     C"), "deleted entry shown as in the panel: {text}");
    assert!(text.contains("boot     B"), "{text}");
}

#[test]
fn summary_is_the_catalog_without_files() {
    let mut t = TrDos::open(new_trd(80, b"ELITE").unwrap()).unwrap();
    t.save(&zx(b"elite", b'C', 24576, 6912)).unwrap();
    let bytes = t.disk.to_bytes();
    let full = catalog(&bytes, "trd").unwrap();
    let s = zxsn_core::catalog::summary(&bytes, "trd").unwrap();
    assert_eq!(s, full[..1]);
    assert!(!s.join("\n").contains("elite    C"));
    assert_eq!(zxsn_core::catalog::summary(b"text", "txt"), None);
    // A DSK keeps its layout.
    let dsk = DskImage::blank_plus3().to_bytes();
    let s = zxsn_core::catalog::summary(&dsk, "dsk").unwrap();
    assert!(s.iter().any(|l| l == "Layout:"), "{s:?}");
    assert!(!s.iter().any(|l| l.starts_with("Name.Ext")), "{s:?}");
}

#[test]
fn tap_catalog_and_non_images() {
    let mut tap = Tap::new();
    tap.save(&zx(b"prog", b'C', 30000, 10)).unwrap();
    let lines = catalog(&tap.to_bytes(), "tap").unwrap();
    assert_eq!(lines[0], "TAP tape, 2 blocks");
    assert!(lines.iter().any(|l| l.starts_with("prog")), "{lines:?}");
    // Not an image: no catalog; a TAP only by its extension.
    assert_eq!(catalog(b"just some text", "txt"), None);
    assert_eq!(catalog(&tap.to_bytes(), "bin"), None);
    assert_eq!(catalog(&[], ""), None);
}

/// Extended DSK track with the given (R, N, stored length) sectors.
fn edsk_track(cyl: u8, secs: &[(u8, u8, usize)]) -> Vec<u8> {
    let mut t = vec![0u8; 0x100];
    t[..12].copy_from_slice(b"Track-Info\r\n");
    t[0x10] = cyl;
    t[0x14] = 2;
    t[0x15] = secs.len() as u8;
    t[0x16] = 0x2A;
    t[0x17] = 0xE5;
    for (i, &(r, n, len)) in secs.iter().enumerate() {
        let e = 0x18 + i * 8;
        t[e] = cyl;
        t[e + 2] = r;
        t[e + 3] = n;
        t[e + 6..e + 8].copy_from_slice(&(len as u16).to_le_bytes());
    }
    let total: usize = secs.iter().map(|s| s.2).sum();
    t.resize((0x100 + total).div_ceil(256) * 256, 0xE5);
    t
}

fn edsk(tracks: &[Vec<u8>]) -> Vec<u8> {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = tracks.len() as u8;
    raw[0x31] = 1;
    for (i, t) in tracks.iter().enumerate() {
        raw[0x34 + i] = (t.len() / 256) as u8;
    }
    for t in tracks {
        raw.extend_from_slice(t);
    }
    raw
}

fn cpc_track(cyl: u8) -> Vec<u8> {
    let secs: Vec<_> = (0..9u8).map(|i| (0xC1 + i, 2, 512)).collect();
    edsk_track(cyl, &secs)
}

#[test]
fn cpc_dsk_with_protected_track() {
    let mut tracks: Vec<Vec<u8>> = (0..40).map(cpc_track).collect();
    tracks[12] = edsk_track(12, &[(0xC1, 2, 512), (0xC1, 2, 512), (0x07, 6, 6144)]);
    let lines = catalog(&edsk(&tracks), "dsk").unwrap();
    assert_eq!(lines[0], "+3DOS disk (Extended DSK, CPC Data format), 40x1 tracks, 0 files, 178K free, read-only");
    let text = lines.join("\n");
    assert!(text.contains("\n  Tracks  0-11 side 0: 9 x 512, IDs C1-C9\n"), "{text}");
    assert!(text.contains("\n* Track  12    side 0: 3 sectors: C1/512 C1/512 07/6144/N6\n"), "{text}");
    assert!(text.contains("\n  Tracks 13-39 side 0: 9 x 512, IDs C1-C9\n"), "{text}");
    assert!(text.contains("No files"), "{text}");
}

#[test]
fn plus3_dsk_catalog_lists_files() {
    use zxsn_core::image::Image;
    use zxsn_core::plus3::{Plus3File, Plus3Header};
    use zxsn_core::transfer::Transfer;
    let mut img = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let h = Plus3Header { typ: 3, length: 5, param1: 30000, param2: 32768 };
    let f = Plus3File { name: *b"HELLO   ", ext: *b"BIN", user: 0, header: Some(h), data: b"hello".to_vec() };
    img.save_transfer(&Transfer::Plus3(f)).unwrap();
    let lines = catalog(&img.to_bytes(), "dsk").unwrap();
    assert_eq!(lines[0], "+3DOS disk (DSK, +3 format), 40x1 tracks, 1 file, 172K free");
    assert!(lines.contains(&"  Tracks  0-39 side 0: 9 x 512, IDs 01-09".to_string()), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("HELLO.BIN    C  30000        5    0")), "{lines:?}");
}

#[test]
fn unreadable_dsk_shows_layout_and_error() {
    let secs: Vec<_> = (0..9u8).map(|i| (0x21 + i, 2, 512)).collect();
    let mut tracks: Vec<Vec<u8>> = (0..40).map(|c| edsk_track(c, &secs)).collect();
    tracks[0][0x100] = 0x55; // spec byte: not a +3 disk
    let lines = catalog(&edsk(&tracks), "dsk").unwrap();
    assert_eq!(lines[0], "Extended DSK image, 40x1 tracks");
    assert!(lines.contains(&"  Tracks  0-39 side 0: 9 x 512, IDs 21-29".to_string()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "Directory: not a +3 disk");
    // A broken container: no layout, but still a catalog.
    let mut raw = edsk(&tracks);
    raw.truncate(0x400);
    let lines = catalog(&raw, "dsk").unwrap();
    assert_eq!(lines[0], "Extended DSK image");
    assert!(lines.last().unwrap().starts_with("Container: "), "{lines:?}");
}

#[test]
fn afterburner_sample() {
    let p = std::path::Path::new(
        r"C:\zxdev\tools\emuls\Unreal\soft\!all_denied\Afterburner (1988)(Activision)(Side A)(t)(a).dsk",
    );
    let Ok(raw) = std::fs::read(p) else { return };
    let lines = catalog(&raw, "dsk").unwrap();
    assert!(lines[0].contains(" CPC Data format), 40x1 tracks, "), "{}", lines[0]);
    assert!(lines.iter().any(|l| l.starts_with("AFTERBUR.")), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("Layout:")));
}

#[test]
fn hostile_bytes_do_not_panic() {
    let mut tracks: Vec<Vec<u8>> = (0..3).map(cpc_track).collect();
    tracks[1] = edsk_track(1, &[(0xC1, 0xFF, 0), (0xC2, 9, 16)]);
    let raw = edsk(&tracks);
    for cut in [0x100, 0x150, raw.len() - 1, raw.len()] {
        let _ = catalog(&raw[..cut], "dsk");
    }
    let lines = catalog(&raw, "dsk").unwrap();
    assert!(lines.iter().any(|l| l.contains("C1/0/N255 C2/16/N9")), "{lines:?}");
}

#[test]
fn cpc_track_with_foreign_ids_is_marked() {
    let mut tracks: Vec<Vec<u8>> = (0..40).map(cpc_track).collect();
    let secs: Vec<_> = (0..9u8).map(|i| (0x01 + i, 2, 512)).collect();
    tracks[5] = edsk_track(5, &secs);
    let lines = catalog(&edsk(&tracks), "dsk").unwrap();
    assert!(lines[0].ends_with(", read-only"), "{}", lines[0]);
    assert!(lines.iter().any(|l| l.starts_with("* Track   5    side 0: 9 sectors: 01/512 02/512")), "{lines:?}");
    // Cylinders past the 40 of the CPC format are listed, not marked.
    let mut tracks: Vec<Vec<u8>> = (0..42).map(cpc_track).collect();
    tracks[41] = edsk_track(41, &secs);
    let lines = catalog(&edsk(&tracks), "dsk").unwrap();
    assert!(!lines[0].contains("read-only"), "{}", lines[0]);
    assert!(lines.contains(&"  Tracks  0-40 side 0: 9 x 512, IDs C1-C9".to_string()), "{lines:?}");
    assert!(lines.contains(&"  Track  41    side 0: 9 x 512, IDs 01-09".to_string()), "{lines:?}");
}

#[test]
fn image_sniffing() {
    use zxsn_core::catalog::may_be_image;
    assert!(!may_be_image(&vec![0u8; 0x1000], "bin"));
    assert!(!may_be_image(b"hello", "txt"));
    assert!(may_be_image(b"hello", "TAP"));
    for sig in [&b"SINCLAIR"[..], b"FDI", b"SPM DISK", b"MV - CPC", b"EXTENDED CPC DSK File", b"ZXTape!\x1A"] {
        assert!(may_be_image(sig, "bin"), "{sig:?}");
    }
    let trd = TrDos::open(new_trd(80, b"X").unwrap()).unwrap().disk.to_bytes();
    assert!(may_be_image(&trd[..0x900], "bin"));
}

fn row(l: &str, v: &str) -> (String, String) {
    (l.to_string(), v.to_string())
}

#[test]
fn image_info_trdos_groups() {
    use zxsn_core::image::Image;
    let mut t = TrDos::open(new_trd(80, b"ELITE").unwrap()).unwrap();
    t.save(&zx(b"elite", b'C', 24576, 6912)).unwrap();
    t.save(&zx(b"gone", b'C', 32768, 300)).unwrap();
    t.delete(&[1], false).unwrap();
    let img = Image::from_bytes(t.disk.to_bytes(), "trd").unwrap();
    let i = img.info().unwrap();
    let info = zxsn_core::catalog::image_info(&img);
    assert_eq!((info.format.as_str(), info.title.as_str()), ("TRD, 80x2", "ZX Spectrum Disk Info"));
    assert_eq!(info.head, vec![row("Name:", "ELITE")]);
    let titles: Vec<&str> = info.groups.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(titles, ["Files", "Sectors", "Other"]);
    assert_eq!(info.groups[0].rows, vec![row("Total", &i.files.to_string()), row("Deleted", &i.deleted.to_string())]);
    let free = i.free;
    assert_eq!(info.groups[1].rows, vec![row("Used", &(2544 - u32::from(free)).to_string()), row("Free", &free.to_string())]);
    assert_eq!(
        info.groups[2].rows,
        vec![
            row("Sect. on disk", "2544"),
            row("1st Free Sector", &i.first_free_sector.to_string()),
            row("1st Free Track", &i.first_free_track.to_string()),
            row("Free KBytes", &format!("{:.2}", f64::from(free) / 4.0)),
        ]
    );
    assert!(info.notes.is_empty());
    // A file: its place on the disk, the first on track 1.
    let f = zxsn_core::catalog::file_info(&img, 0, "elite.C").unwrap();
    assert_eq!(f.title, "File");
    assert!(f.rows.contains(&row("First track", "1")) && f.rows.contains(&row("First sector", "0")), "{:?}", f.rows);
    assert!(f.rows.contains(&row("Sectors", "27")), "{:?}", f.rows);
}

#[test]
fn image_info_tape_and_scl() {
    use zxsn_core::image::Image;
    let mut tap = Tap::new();
    tap.save(&zx(b"prog", b'C', 30000, 10)).unwrap();
    let img = Image::from_bytes(tap.to_bytes(), "tap").unwrap();
    let info = zxsn_core::catalog::image_info(&img);
    assert_eq!(info.format, "TAP");
    assert_eq!(info.groups.len(), 1);
    assert_eq!((info.groups[0].title.as_str(), info.groups[0].rows[0].clone()), ("Blocks", row("Total", "2")));
    // SCL: no free space or tracks, only what it holds.
    let mut scl = zxsn_core::scl::Scl::default();
    scl.save(&zx(b"elite", b'C', 24576, 6912)).unwrap();
    let img = Image::from_bytes(scl.to_bytes(), "scl").unwrap();
    let info = zxsn_core::catalog::image_info(&img);
    assert_eq!(info.format, "SCL");
    assert_eq!(info.groups[0].rows, vec![row("Total", "1")]);
    assert_eq!(info.groups[1].rows, vec![row("Used", "27")]);
}
