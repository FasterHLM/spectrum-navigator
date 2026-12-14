use std::fs;
use std::path::{Path, PathBuf};
use zxsn_core::copy::{export, import_pc, toggle_hobeta, CopyCfg};
use zxsn_core::disk::SectorDisk;
use zxsn_core::hobeta;
use zxsn_core::image::Image;
use zxsn_core::pcname;
use zxsn_core::scl::Scl;
use zxsn_core::tap::Tap;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{Error, ZxFile};

fn file(name: &[u8], typ: u8, sectors: u8, fill: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 0x6000,
        length: sectors as u16 * 256 - 7,
        sectors,
        line: None,
        body: (0..sectors as usize * 256).map(|i| fill.wrapping_add(i as u8)).collect(),
    }
}

fn trd_bytes(files: &[ZxFile]) -> Vec<u8> {
    let mut t = TrDos::open(new_trd(40, b"test").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    t.disk.to_bytes()
}

fn make_fdi(trd: &[u8]) -> Vec<u8> {
    const HDR: usize = 7 + 16 * 7;
    let tracks = trd.len() / 4096;
    let hdr_len = 0x0E + tracks * HDR;
    let mut f = vec![0u8; hdr_len];
    f[..3].copy_from_slice(b"FDI");
    f[4..6].copy_from_slice(&((tracks / 2) as u16).to_le_bytes());
    f[6..8].copy_from_slice(&2u16.to_le_bytes());
    f[0x0A..0x0C].copy_from_slice(&(hdr_len as u16).to_le_bytes());
    for t in 0..tracks {
        let h = 0x0E + t * HDR;
        f[h..h + 4].copy_from_slice(&((t * 4096) as u32).to_le_bytes());
        f[h + 6] = 16;
        for k in 0..16usize {
            let e = h + 7 + k * 7;
            f[e] = (t / 2) as u8;
            f[e + 1] = (t % 2) as u8;
            f[e + 2] = k as u8 + 1;
            f[e + 3] = 1;
            f[e + 5..e + 7].copy_from_slice(&((k * 256) as u16).to_le_bytes());
        }
    }
    f.extend_from_slice(trd);
    f
}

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

fn write(dir: &Path, name: &str, data: &[u8]) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, data).unwrap();
    p
}

#[test]
fn open_detects_each_format() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(b"alpha   ", b'C', 2, 1);
    let trd = trd_bytes(std::slice::from_ref(&f));

    let mut scl = Scl::new();
    scl.save(&f).unwrap();
    let mut tap = Tap::new();
    tap.save(&f).unwrap();

    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("a.trd", trd.clone(), "Trd"),
        ("a.fdi", make_fdi(&trd), "Fdi"),
        ("a.fdd", make_fdd(&trd), "Fdd"),
        ("a.scl", scl.to_bytes(), "Scl"),
        ("a.tap", tap.to_bytes(), "Tap"),
        ("noext", trd.clone(), "Trd"),
    ];
    for (name, bytes, kind) in cases {
        let p = write(dir.path(), name, &bytes);
        let img = Image::open(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = match img {
            Image::Trd(_) => "Trd",
            Image::Fdi(_) => "Fdi",
            Image::Fdd(_) => "Fdd",
            Image::Sec(_) => "Sec",
            Image::Scl(_) => "Scl",
            Image::Dsk(_) => "Dsk",
            Image::Tzx(_) => "Tzx",
            Image::Pzx(_) => "Pzx",
            Image::Tap(_) => "Tap",
            Image::Mdos(_) => "Mdos",
            Image::Mdr(_) => "Mdr",
            Image::Bsdos(_) => "Bsdos",
            Image::Mgt(_) => "Mgt",
            Image::Qdos(_) => "Qdos",
            Image::Nex(_) => "Nex",
            Image::Cart(_) => "Cart",
            Image::Spg(_) => "Spg",
            Image::Isdos(_) => "Isdos",
            Image::Hdf(_) => "Hdf",
            Image::Opus(_) => "Opus",
            Image::Kdi(_) => "Kdi",
            Image::Snap(_) => "Snap",
            Image::Prog(_) => "Prog",
        };
        assert_eq!(got, kind, "{name}");
        let e = img.entries();
        assert!(!e.is_empty(), "{name}");
        if kind != "Tap" {
            assert_eq!(e[0].name.trim(), "alpha", "{name}");
            assert_eq!(e[0].sectors, Some(2));
        }
    }
    // A TAP is only recognised by extension.
    let tap_bytes = tap.to_bytes();
    assert!(Image::from_bytes(tap_bytes.clone(), "bin").is_err());
    assert!(Image::from_bytes(tap_bytes, "TAP").is_ok());
    // Junk and Hobeta files are not images.
    assert!(Image::from_bytes(vec![0x55; 5000], "trd").is_err());
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    assert!(Image::from_bytes(hob, "$c").is_err());
}

#[test]
fn copy_trd_to_scl_to_tap_roundtrip() {
    let cfg = CopyCfg::default();
    let f = file(b"prog    ", b'C', 3, 9);
    let mut a = Image::from_bytes(trd_bytes(std::slice::from_ref(&f)), "trd").unwrap();
    assert_eq!(a.file_count(), 1);
    assert!(a.free_sectors().is_some());

    let mut b = Image::from_bytes(Scl::new().to_bytes(), "scl").unwrap();
    b.save(&a.load(0, &cfg).unwrap()).unwrap();
    let mut c = Image::from_bytes(Tap::new().to_bytes(), "tap").unwrap();
    let from_scl = b.load(0, &cfg).unwrap();
    c.save(&from_scl).unwrap();
    // TAP has a header block and a data block; the data block is index 1.
    let from_tap = c.load(1, &cfg).unwrap();
    let mut d = Image::from_bytes(trd_bytes(&[]), "trd").unwrap();
    d.save(&from_tap).unwrap();
    let back = d.load(0, &cfg).unwrap();
    assert_eq!(back.name8(), f.name8());
    assert_eq!(back.typ, f.typ);
    assert_eq!(back.start, f.start);
    assert_eq!(back.length, f.length);
    assert_eq!(&back.body[..f.length as usize], &f.body[..f.length as usize]);

    // Serialised images reopen to the same content.
    let d2 = Image::from_bytes(d.to_bytes(), "trd").unwrap();
    assert_eq!(d2.load(0, &cfg).unwrap(), back);
    a.delete(&[0], &cfg).unwrap();
    assert!(a.entries()[0].deleted);
}

#[test]
fn rename_and_tr_dos_only_ops() {
    let cfg = CopyCfg::default();
    let f = file(b"old     ", b'C', 1, 0);
    let mut t = Image::from_bytes(trd_bytes(std::slice::from_ref(&f)), "trd").unwrap();
    t.rename(0, b"new", None).unwrap();
    let r = t.load(0, &cfg).unwrap();
    assert_eq!(r.name8(), *b"new     ");
    assert_eq!(r.typ, b'C');
    t.rename(0, b"newer", Some(b'B')).unwrap();
    assert_eq!(t.load(0, &cfg).unwrap().typ, b'B');
    assert!(t.info().is_some());
    t.set_label(*b"lbl        ").unwrap();
    t.compact().unwrap();
    t.clean().unwrap();
    assert!(t.pack().is_ok());

    let mut s = Image::from_bytes(Scl::new().to_bytes(), "scl").unwrap();
    assert!(s.info().is_none());
    assert!(matches!(s.compact(), Err(Error::Format(m)) if m == "not supported for this image"));
    assert!(s.clean().is_err());
    assert!(s.pack().is_err());
    assert!(s.set_label(*b"x          ").is_err());
}

#[test]
fn export_names() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(b"a:b*c  ", b'C', 1, 3);
    let p1 = export(&f, dir.path(), false).unwrap();
    assert_eq!(p1.file_name().unwrap(), "a-b-c.$c");
    let data = fs::read(&p1).unwrap();
    assert_eq!(data.len(), 17 + 256);
    assert_eq!(&data[..17], &hobeta::header(&f)[..]);
    let p2 = export(&f, dir.path(), false).unwrap();
    assert_eq!(p2.file_name().unwrap(), "a-b-c000.$c");
    let p3 = export(&f, dir.path(), false).unwrap();
    assert_eq!(p3.file_name().unwrap(), "a-b-c001.$c");
    assert_eq!(fs::read(&p1).unwrap(), data);

    // Hostile type byte and empty name never reach the file name raw.
    let mut g = file(b"        ", 0x01, 1, 0);
    let p = export(&g, dir.path(), false).unwrap();
    assert_eq!(p.file_name().unwrap(), "________.$1");
    g.typ = 0xFF;
    let n = hobeta::pc_file_name(&g, true);
    assert!(n.ends_with('!') && !n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)));
}

#[test]
fn export_raw_lengths() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = file(b"code    ", b'C', 2, 5);
    f.length = 300;
    let p = export(&f, dir.path(), true).unwrap();
    assert_eq!(p.file_name().unwrap(), "code.$c!");
    assert_eq!(fs::read(&p).unwrap(), f.body[..300].to_vec());
    // BASIC: `start` bytes (program and variables) and the 4-byte tail
    let mut b = file(b"basic   ", b'B', 1, 5);
    (b.start, b.length) = (100, 60);
    let p = export(&b, dir.path(), true).unwrap();
    assert_eq!(fs::read(&p).unwrap().len(), 104);
}

#[test]
fn pcname_unique_matches_checkex() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(pcname::unique(dir.path(), "abcdefgh.$c"), dir.path().join("abcdefgh.$c"));
    write(dir.path(), "abcdefgh.$c", b"");
    assert_eq!(pcname::unique(dir.path(), "abcdefgh.$c"), dir.path().join("abcde000.$c"));
    write(dir.path(), "abcde000.$c", b"");
    assert_eq!(pcname::unique(dir.path(), "abcdefgh.$c"), dir.path().join("abcde001.$c"));
    write(dir.path(), "ab", b"");
    assert_eq!(pcname::unique(dir.path(), "ab"), dir.path().join("ab000"));
}

#[test]
fn import_large_raw() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = CopyCfg::default();
    let data: Vec<u8> = (0..70000u32).map(|i| (i % 253) as u8).collect();
    let p = write(dir.path(), "BigFile.bin", &data);
    let parts = import_pc(&p, 255, false, &cfg).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].length as usize, 65280);
    assert_eq!(parts[0].sectors, 255);
    assert_eq!(parts[0].typ, b'C');
    assert_eq!(parts[0].start, 32768);
    assert_eq!(parts[0].name8(), *b"bigfile ");
    assert_eq!(parts[1].length as usize, 4720);
    assert_eq!(parts[1].sectors, 19);
    assert_eq!(parts[1].typ, b'0');
    assert_eq!(parts[1].body.len(), 19 * 256);
    assert_eq!(&parts[1].body[..4720], &data[65280..]);
    assert!(parts[1].body[4720..].iter().all(|&b| b == 0));

    let data = vec![7u8; 274 * 256];
    let p = write(dir.path(), "x.bin", &data);
    let parts = import_pc(&p, 255, false, &cfg).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[0].sectors, parts[1].sectors), (255, 19));
    assert_eq!(parts[1].length, 19 * 256);

    // LZZ naming and TAP names.
    let lzz = CopyCfg { no_hob_naming: 0, ..CopyCfg::default() };
    let p = write(dir.path(), "game.bin", &[1u8; 700]);
    let parts = import_pc(&p, 1, false, &lzz).unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].name8(), *b"game 000");
    assert_eq!(parts[2].name8(), *b"game 002");
    assert!(parts.iter().all(|f| f.typ == b'C'));
    assert_eq!(parts[2].length, 700 - 512);
    let parts = import_pc(&p, 1, true, &CopyCfg::default()).unwrap();
    assert_eq!(parts[1].name, b"game   001".to_vec());
    assert_eq!(parts[1].typ, b'0');
    // A single piece keeps the plain name.
    let p = write(dir.path(), "tiny.bin", &[1, 2, 3]);
    let one = import_pc(&p, 255, false, &lzz).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].name8(), *b"tiny    ");
    assert_eq!(one[0].length, 3);
    assert_eq!(one[0].sectors, 1);
}

#[test]
fn import_hobeta_is_single_file() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(b"hobfile ", b'B', 2, 4);
    let mut data = hobeta::header(&f).to_vec();
    data.extend_from_slice(&f.body);
    let p = write(dir.path(), "hobfile.$b", &data);
    let parts = import_pc(&p, 255, false, &CopyCfg::default()).unwrap();
    assert_eq!(parts, vec![f]);
}

#[test]
fn commit_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let orig = trd_bytes(&[file(b"keep    ", b'C', 1, 1)]);
    let p = write(dir.path(), "d.trd", &orig);
    let mut img = Image::open(&p).unwrap();
    img.save(&file(b"more    ", b'C', 1, 2)).unwrap();

    // A missing directory makes the write fail; the original is intact.
    assert!(img.commit(&dir.path().join("nodir").join("d.trd")).is_err());
    assert_eq!(fs::read(&p).unwrap(), orig);

    // Rename over a directory fails: no temp file is left behind.
    let blocked = dir.path().join("blocked.trd");
    fs::create_dir(&blocked).unwrap();
    fs::write(blocked.join("f"), b"x").unwrap();
    assert!(img.commit(&blocked).is_err());
    let temps = |d: &Path| {
        fs::read_dir(d).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".zxsn-tmp")).count()
    };
    assert_eq!(temps(dir.path()), 0);

    // A file squatting on the old fixed temp name is never touched.
    let squat = write(dir.path(), ".d.trd.zxsn-tmp", b"not ours");
    img.commit(&p).unwrap();
    assert_eq!(fs::read(&squat).unwrap(), b"not ours");
    assert_eq!(fs::read(&p).unwrap(), img.to_bytes());
    assert_ne!(fs::read(&p).unwrap(), orig);
    assert_eq!(temps(dir.path()), 1);
    assert_eq!(Image::open(&p).unwrap().file_count(), 2);
}

#[test]
fn detection_falls_through_to_trd() {
    for name in [&b"FDItest "[..], b"SINCLAIR", b"SPM DISK"] {
        let img = Image::from_bytes(trd_bytes(&[file(name, b'C', 1, 0)]), "trd").unwrap();
        assert!(matches!(img, Image::Trd(_)), "{:?}", name);
        assert_eq!(img.file_count(), 1);
    }
    // A broken signature file that is no TRD either still fails.
    let mut bad = b"SINCLAIR".to_vec();
    bad.resize(3000, 0);
    assert!(Image::from_bytes(bad, "scl").is_err());
}

#[test]
fn export_hobsave_special_sizes() {
    let dir = tempfile::tempdir().unwrap();
    // length 0: whole sectors even for raw.
    let mut z = file(b"zero    ", b'C', 2, 1);
    z.length = 0;
    let p = export(&z, dir.path(), true).unwrap();
    assert_eq!(fs::read(&p).unwrap().len(), 512);
    // sectors 0: the data length (+4 for BASIC) after the header.
    let s = ZxFile { name: b"nosec   ".to_vec(), typ: b'B', start: 10, length: 6, sectors: 0, line: None, body: vec![] };
    let p = export(&s, dir.path(), false).unwrap();
    assert_eq!(fs::read(&p).unwrap().len(), 17 + 14);
    let c = ZxFile { typ: b'C', name: b"nosecc  ".to_vec(), start: 0, length: 10, ..s };
    let p = export(&c, dir.path(), false).unwrap();
    assert_eq!(fs::read(&p).unwrap().len(), 17 + 10);
}

#[test]
fn import_too_many_pieces() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "m.bin", &vec![0u8; 256 * 1000]);
    assert!(matches!(import_pc(&p, 1, false, &CopyCfg::default()), Err(Error::TooLarge)));
    assert_eq!(import_pc(&p, 2, false, &CopyCfg::default()).unwrap().len(), 500);
}

#[test]
fn toggle_hobeta_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = CopyCfg::default();
    let scr: Vec<u8> = (0..6912u32).map(|i| (i * 7 % 256) as u8).collect();
    let p = write(dir.path(), "x.scr", &scr);
    let hob = toggle_hobeta(&p, &cfg).unwrap();
    assert_eq!(hob.file_name().unwrap(), "x.$c");
    assert!(!p.exists());
    let data = fs::read(&hob).unwrap();
    let f = hobeta::parse(&data).unwrap();
    assert_eq!(f.start, 16384);
    assert_eq!(f.typ, b'C');
    assert_eq!(f.length, 6912);
    assert_eq!(f.sectors, 27);
    assert_eq!(f.name8(), *b"x       ");
    let back = toggle_hobeta(&hob, &cfg).unwrap();
    assert_eq!(back.file_name().unwrap(), "x.scr");
    assert!(!hob.exists());
    assert_eq!(fs::read(&back).unwrap(), scr);
}

#[test]
fn toggle_hobeta_variants() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = CopyCfg::default();
    // Basic with autostart trailer.
    let mut b = vec![5u8; 100];
    b.extend_from_slice(&[0x80, 0xAA, 10, 0]);
    let p = write(dir.path(), "Prog.bas", &b);
    let hob = toggle_hobeta(&p, &cfg).unwrap();
    assert_eq!(hob.file_name().unwrap(), "Prog.$b");
    let f = hobeta::parse(&fs::read(&hob).unwrap()).unwrap();
    assert_eq!((f.typ, f.start, f.length, f.sectors), (b'B', 100, 100, 1));
    assert_eq!(f.name8(), *b"prog    ");
    let back = toggle_hobeta(&hob, &cfg).unwrap();
    assert_eq!(back.file_name().unwrap(), "Prog.$b!");
    assert_eq!(fs::read(&back).unwrap(), b);

    // Plain code file gets the configured start address.
    let p = write(dir.path(), "c.bin", &[1, 2, 3]);
    let hob = toggle_hobeta(&p, &cfg).unwrap();
    let f = hobeta::parse(&fs::read(&hob).unwrap()).unwrap();
    assert_eq!((f.typ, f.start, f.length), (b'C', 32768, 3));

    // Existing target is never overwritten.
    write(dir.path(), "d.$c", b"precious");
    let p = write(dir.path(), "d.bin", &[9; 10]);
    let hob = toggle_hobeta(&p, &cfg).unwrap();
    assert_eq!(hob.file_name().unwrap(), "d000.$c");
    assert_eq!(fs::read(dir.path().join("d.$c")).unwrap(), b"precious");

    // Too big to wrap.
    let p = write(dir.path(), "big.bin", &vec![0u8; 65281]);
    assert!(toggle_hobeta(&p, &cfg).is_err());
    assert!(p.exists());
}

#[test]
fn reserved_names_com7_lpt9() {
    assert_eq!(hobeta::hob2pc(b"com7    "), "com7com7");
    assert_eq!(hobeta::hob2pc(b"LPT9    "), "LPT9LPT9");
}

#[test]
fn open_refuses_huge_file_without_reading() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("huge.trd");
    let f = fs::File::create(&path).unwrap();
    f.set_len(zxsn_core::image::MAX_IMAGE_BYTES + 1024 * 1024).unwrap();
    drop(f);
    let t = std::time::Instant::now();
    assert!(matches!(Image::open(&path), Err(Error::TooLarge)));
    assert!(t.elapsed().as_secs() < 2);
}

#[test]
fn import_too_large_is_refused_before_reading() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("huge.bin");
    let f = fs::File::create(&p).unwrap();
    f.set_len(999 * 256 + 1).unwrap();
    assert!(matches!(import_pc(&p, 1, false, &CopyCfg::default()), Err(Error::TooLarge)));
    f.set_len(999 * 256).unwrap();
    assert_eq!(import_pc(&p, 1, false, &CopyCfg::default()).unwrap().len(), 999);
}

#[test]
fn import_bytes_matches_import_pc() {
    use zxsn_core::copy::{import_bytes_transfer, import_pc_transfer};
    use zxsn_core::transfer::Transfer;
    let d = tempfile::tempdir().unwrap();
    let trd = Image::from_bytes(trd_bytes(&[]), "trd").unwrap();
    let cfg = CopyCfg::default();
    let data = vec![3u8; 700];
    let p = d.path().join("game.bin");
    fs::write(&p, &data).unwrap();
    let from_bytes = import_bytes_transfer("game.bin", &data, &trd, 2, &cfg).unwrap();
    let from_file = import_pc_transfer(&p, &trd, 2, &cfg).unwrap();
    assert_eq!(from_bytes.len(), 2);
    for (a, b) in from_bytes.iter().zip(&from_file) {
        let (Transfer::Zx(a), Transfer::Zx(b)) = (a, b) else { panic!("not Zx") };
        assert_eq!(a, b);
        assert_eq!(&a.name[..4], b"game");
    }
    // Hobeta bytes are one piece with their own name.
    let f = file(b"hobname ", b'C', 1, 9);
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    let ts = import_bytes_transfer("x.$c", &hob, &trd, 255, &cfg).unwrap();
    assert!(matches!(&ts[..], [Transfer::Zx(z)] if z.name == b"hobname "));
}

/// A TRD whose sector 9 keeps the TR-DOS mark with the disk type zeroed (a
/// loader's boot catalogue, as many demo and magazine disks have) opens
/// read-only, as FDI does; without the mark or files it is no TRD.
#[test]
fn trd_boot_catalogue_with_zeroed_disk_info_opens_read_only() {
    let mut b = trd_bytes(&[file(b"boot    ", b'B', 1, 1), file(b"data    ", b'C', 2, 2)]);
    b[0x8E1..0x8E7].fill(0);
    assert_eq!(b[0x8E7], 0x10);
    let img = Image::from_bytes(b.clone(), "trd").unwrap();
    let Image::Trd(t) = &img else { panic!("not TRD") };
    assert!(t.disk.read_only);
    assert_eq!(img.file_count(), 2);
    assert!(img.load(1, &zxsn_core::copy::CopyCfg::default()).is_ok());
    assert!(matches!(
        img.check_room(&[zxsn_core::transfer::Transfer::Zx(file(b"x       ", b'C', 1, 3))]),
        Err(zxsn_core::Error::ReadOnly)
    ));
    assert!(zxsn_core::catalog::image_summary(&img)[0].ends_with(", read-only"));
    // A sound TRD stays writable.
    let Image::Trd(t) = Image::from_bytes(trd_bytes(&[file(b"boot    ", b'B', 1, 1)]), "trd").unwrap() else { panic!() };
    assert!(!t.disk.read_only);
    // No mark: no TRD.
    b[0x8E7] = 0;
    assert!(Image::from_bytes(b, "trd").is_err());
}
