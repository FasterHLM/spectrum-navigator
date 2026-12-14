//! Opus Discovery disks (`.opd`): rows, data, the tape forms, malformed images.
//! `SN_OPUS_DIR=<dir> cargo test -p zxsn-core --test opus -- --ignored
//! --nocapture` checks every `.opd`/`.opu` under a tree against the rules of
//! `core/src/opus/mod.rs`.

use zxsn_core::catalog;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::opus::{Opus, OpusFile};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

mod common;
use common::opus_disk::{disk, record, BASIC};

fn open(bytes: Vec<u8>) -> Image {
    Image::from_bytes(bytes, "opd").unwrap()
}

/// Two sides: logical sectors run through side 0, then side 1; the image
/// keeps both sides of a track together.
#[test]
fn two_sided_sector_order() {
    const TRACKS: usize = 80;
    let at = |n: usize| {
        let s = n + 1;
        ((s / 18 % TRACKS * 2 + s / (TRACKS * 18)) * 18 + s % 18) * 256
    };
    let mut d = vec![0xE5u8; TRACKS * 2 * 18 * 256];
    d[..5].copy_from_slice(&[0x18, 0x05, TRACKS as u8, 0x12, 0x50]);
    d[256..262].copy_from_slice(&[0xFF, 0, 0, 0, 6, 0]);
    d[262..272].copy_from_slice(b"TWOSIDES  ");
    // 1000 bytes of code from logical sector 15 (track 0 into track 1) and 300
    // from the last sector of side 0 into side 1.
    let mut put = |first: usize, len: usize, seed: u8| -> Vec<u8> {
        let mut f = vec![3u8];
        f.extend_from_slice(&(len as u16).to_le_bytes());
        f.extend_from_slice(&[0, 0x80, 0, 0]);
        f.extend((0..len).map(|i| (i as u8).wrapping_add(seed)));
        for (k, chunk) in f.chunks(256).enumerate() {
            let o = at(first + k);
            d[o..o + chunk.len()].copy_from_slice(chunk);
        }
        f
    };
    let a = put(15, 1000, 1);
    let side1 = TRACKS * 18 - 2;
    let b = put(side1, 300, 7);
    record(&mut d, 1, b"across    ", 15, 15 + (a.len() as u16 - 1) / 256, a.len());
    record(&mut d, 2, b"side1     ", side1 as u16, side1 as u16 + 1, b.len());
    let o = Opus::parse(d).unwrap();
    assert_eq!((o.tracks(), o.sides()), (TRACKS, 2));
    for (i, f) in [a, b].iter().enumerate() {
        assert_eq!(o.load(i).unwrap().data, f[7..], "file {i}");
    }
}

#[test]
fn rows_and_data() {
    let img = open(disk());
    assert!(matches!(img, Image::Opus(_)));
    let e = img.entries();
    assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["hello", "code", "nums"]);
    assert_eq!(e.iter().map(|e| e.ext.as_str()).collect::<Vec<_>>(), ["P", "B", "N"]);
    assert_eq!((e[0].length, e[0].cols[2].as_str()), (BASIC.len() as u32, "10"));
    assert_eq!((e[1].length, e[1].cols[0].as_str()), (300, "32,768"));
    assert_eq!(img.file_count(), 3);
    assert_eq!(img.free_kb(), Some((720 - 1 - 7 - 1 - 2 - 1) as u32 / 4));
    let t = img.load_transfer(1, &CopyCfg::default()).unwrap();
    let Transfer::Opus(f) = &t else { panic!() };
    assert_eq!(f.data, (0..300).map(|i| i as u8).collect::<Vec<_>>());
    // To the PC through the tape form: a TR-DOS style file `.$c`, raw: the data.
    let (name, data) = export_bytes(&t, true, &CopyCfg::default()).unwrap().unwrap();
    assert_eq!(name, "code.$c!");
    assert_eq!(data.len(), 300);
    let z = img.load(0, &CopyCfg::default()).unwrap();
    assert_eq!((z.typ, z.line), (b'B', Some(10)));
    assert_eq!(&z.body[..BASIC.len()], BASIC);
}

#[test]
fn summary_and_info() {
    let bytes = disk();
    let s = catalog::summary(&bytes, "opd").unwrap().join("\n");
    assert!(s.contains("Opus Discovery disk") && s.contains("TESTDISK") && s.contains("3 files"), "{s}");
    let info = catalog::image_info(&open(bytes));
    assert!(info.title.contains("Opus"));
}

fn code(name: &[u8], len: usize, seed: u8) -> OpusFile {
    let mut n = [b' '; 10];
    n[..name.len()].copy_from_slice(name);
    OpusFile { name: n, kind: 3, param1: 0x8000, param2: 0, data: (0..len).map(|i| (i as u8).wrapping_add(seed)).collect() }
}

fn names(o: &Opus) -> Vec<String> {
    o.entries().iter().map(|e| e.display_name()).collect()
}

#[test]
fn blank_disks() {
    for (t, s, len) in [(40, 1, 184320), (80, 1, 368640), (80, 2, 737280)] {
        let o = Opus::blank(t, s, b"BLANK").unwrap();
        let bytes = o.to_bytes();
        assert_eq!(bytes.len(), len);
        assert_eq!(&bytes[..5], &[0x18, 5, t as u8, 18, if s == 2 { 0x50 } else { 0x40 }]);
        let o = Opus::parse(bytes).unwrap();
        assert_eq!((o.tracks(), o.sides(), o.dir_sectors(), o.label().as_str(), o.entries().len()), (t, s, 7, "BLANK", 0));
        assert_eq!(o.free_bytes(), (len / 256 - 1 - 7) * 256);
    }
    assert!(Opus::blank(41, 1, b"x").is_err());
}

#[test]
fn save_reload_and_load() {
    let mut o = Opus::blank(40, 1, b"T").unwrap();
    let a = code(b"a", 1000, 1);
    let b = OpusFile { name: *b"prog      ", kind: 0, param1: 10, param2: 5, data: vec![1, 2, 3, 4, 5, 6, 7] };
    let raw = OpusFile { name: *b"text      ", kind: 255, param1: 0, param2: 0, data: b"hello".to_vec() };
    for f in [&a, &b, &raw] {
        o.save(f).unwrap();
    }
    let o = Opus::parse(o.to_bytes()).unwrap();
    assert_eq!(names(&o), ["a", "prog", "text"]);
    assert_eq!(o.load(0).unwrap(), a);
    assert_eq!(o.load(1).unwrap(), b);
    assert_eq!(o.load(2).unwrap(), raw);
    // the end marker follows the files and holds the sectors of the disk
    let bytes = o.to_bytes();
    let m = &bytes[256 + 4 * 16..256 + 5 * 16];
    assert_eq!((m[0], m[1], u16::from_le_bytes([m[2], m[3]]), m[4], m[5], &m[6..8]), (0xFF, 0, 719, 0xFF, 0xFF, &b"T "[..]));
    assert!(bytes[256 + 5 * 16..256 + 6 * 16].iter().all(|&c| c == 0xE5));
    assert!(matches!(Opus::parse(o.to_bytes()).unwrap().save(&a), Err(Error::Format(_))));
}

#[test]
fn two_sided_write_across_the_boundary() {
    let mut o = Opus::blank(80, 2, b"TWO").unwrap();
    let per_side = 80 * 18 - 1;
    // fill side 0 up to 7 sectors before its end, then a file that crosses into side 1
    let mut big = Vec::new();
    for (i, sectors) in [255, 255, 255, 255, 255, 150].into_iter().enumerate() {
        let f = code(format!("big{i}").as_bytes(), sectors * 256 - 7, i as u8);
        o.save(&f).unwrap();
        big.push(f);
    }
    let cross = code(b"cross", 5000, 9);
    o.save(&cross).unwrap();
    let o = Opus::parse(o.to_bytes()).unwrap();
    for (i, f) in big.iter().enumerate() {
        assert_eq!(&o.load(i).unwrap(), f);
    }
    assert_eq!(o.load(6).unwrap(), cross);
    assert!(usize::from(o.entries()[6].first) < per_side && usize::from(o.entries()[6].last) >= per_side);
}

#[test]
fn largest_gap_delete_and_compact() {
    let mut o = Opus::blank(40, 1, b"G").unwrap();
    for (n, len) in [(&b"a"[..], 600), (b"b", 600), (b"c", 600)] {
        o.save(&code(n, len, 1)).unwrap();
    }
    let kept = [o.load(0).unwrap(), o.load(2).unwrap()];
    // b goes: the directory closes up, the gap is 3 sectors
    o.delete(&[1]).unwrap();
    assert_eq!(names(&o), ["a", "c"]);
    // the big gap after c is the largest: d goes there, not into the small one
    o.save(&code(b"d", 100, 5)).unwrap();
    let d = o.entries()[2].clone();
    assert!(d.first > o.entries()[1].last);
    let before = o.free_bytes();
    o.compact().unwrap();
    assert_eq!(o.free_bytes(), before);
    assert_eq!(o.entries()[1].first, o.entries()[0].last + 1);
    assert_eq!(o.load(0).unwrap(), kept[0]);
    assert_eq!(o.load(1).unwrap(), kept[1]);
    assert_eq!(o.load(2).unwrap(), code(b"d", 100, 5));
    // a rename and a label
    o.rename(0, b"zed").unwrap();
    assert!(o.rename(1, b"ZED").is_err());
    o.set_label(b"NEWLABEL").unwrap();
    let o = Opus::parse(o.to_bytes()).unwrap();
    assert_eq!((names(&o)[0].as_str(), o.label().as_str()), ("zed", "NEWLABEL"));
    assert_eq!(&o.to_bytes()[256 + 4 * 16 + 6..256 + 4 * 16 + 14], b"NEWLABEL");
}

#[test]
fn disk_and_directory_full() {
    let mut o = Opus::blank(40, 1, b"F").unwrap();
    // 720 - 1 - 7 = 712 sectors free
    for (i, n) in [255, 255, 190].into_iter().enumerate() {
        o.save(&code(format!("x{i}").as_bytes(), n * 256 - 7, 0)).unwrap();
    }
    assert!(matches!(o.save(&code(b"y", 13 * 256, 0)), Err(Error::DiskFull)));
    o.save(&code(b"y", 12 * 256 - 7, 0)).unwrap();
    assert!(matches!(o.check_room(&[&code(b"z", 1, 0)]), Err(Error::DiskFull)));
    let mut o = Opus::blank(80, 2, b"F").unwrap();
    for i in 0..111 {
        o.save(&code(format!("f{i}").as_bytes(), 10, 0)).unwrap();
    }
    assert!(matches!(o.save(&code(b"more", 10, 0)), Err(Error::DirFull)));
    assert!(matches!(o.check_room(&[&code(b"more", 10, 0)]), Err(Error::DirFull)));
    let o = Opus::parse(o.to_bytes()).unwrap();
    assert_eq!(o.entries().len(), 111);
}

#[test]
fn through_the_image_api() {
    let cfg = CopyCfg::default();
    let mut img = Image::Opus(Opus::blank(40, 1, b"IMG").unwrap());
    let z = open(disk()).load(0, &cfg).unwrap();
    let t = img.accept(Transfer::Zx(z.clone()), &cfg).unwrap().unwrap();
    img.check_room(std::slice::from_ref(&t)).unwrap();
    img.save_transfer(&t).unwrap();
    let c = open(disk()).load_transfer(1, &cfg).unwrap();
    let t = img.accept(c, &cfg).unwrap().unwrap();
    img.save_transfer(&t).unwrap();
    let img = Image::from_bytes(img.to_bytes(), "opd").unwrap();
    assert_eq!(img.file_count(), 2);
    let back = img.load(0, &cfg).unwrap();
    assert_eq!((back.typ, back.line, &back.body[..BASIC.len()]), (b'B', Some(10), BASIC));
    let Transfer::Opus(f) = img.load_transfer(1, &cfg).unwrap() else { panic!() };
    assert_eq!((f.kind, f.param1, f.data.len()), (3, 0x8000, 300));
}

/// A real sample, copied: add and delete a file, the others stay.
#[test]
#[ignore]
fn real_sample_round_trip() {
    let Ok(dir) = std::env::var("SN_OPUS_DIR") else { return };
    let mut files = Vec::new();
    walk(std::path::Path::new(&dir), &mut files);
    let mut done = 0;
    for p in files {
        let bytes = std::fs::read(&p).unwrap();
        let Ok(mut o) = Opus::parse(bytes) else { continue };
        if o.entries().len() < 2 || o.entries().iter().any(|e| !e.ok) {
            continue;
        }
        let want: Vec<_> = (1..o.entries().len()).map(|i| (o.entries()[i].display_name(), o.load(i).unwrap())).collect();
        let extra = code(b"~added", 777, 4);
        if o.save(&extra).is_err() {
            continue;
        }
        o.delete(&[0]).unwrap();
        let o = Opus::parse(o.to_bytes()).unwrap();
        assert_eq!(o.entries().len(), want.len() + 1, "{}", p.display());
        // the new file lies in the largest gap: its row is where the block order puts it
        let mut seen = 0;
        for i in 0..o.entries().len() {
            let f = o.load(i).unwrap();
            if f == extra {
                seen += 1;
            } else {
                assert!(want.iter().any(|(n, w)| *n == o.entries()[i].display_name() && *w == f), "{} {}", p.display(), i);
            }
        }
        assert_eq!(seen, 1, "{}", p.display());
        done += 1;
    }
    println!("round-tripped {done} samples");
    assert!(done > 50);
}

#[test]
fn malformed_never_panics() {
    // Wrong extension content, too short, extents outside the disk, reversed.
    assert!(Image::from_bytes(vec![0; 100], "opd").is_err());
    assert!(Image::from_bytes(vec![0xE5; 40 * 18 * 256], "opd").is_err());
    let mut d = disk();
    record(&mut d, 4, b"far       ", 700, 9000, 100);
    record(&mut d, 5, b"back      ", 9, 8, 100);
    record(&mut d, 6, b"huge      ", 10, 719, 0x1_0000);
    let img = open(d);
    for i in 0..img.file_count() {
        let _ = img.load_transfer(i, &CopyCfg::default());
    }
    assert!(Opus::is_opus(&disk()));
    // Every cut and a damaged byte at a time of the directory is safe.
    let base = disk();
    for n in (0..base.len()).step_by(4099) {
        let _ = Image::from_bytes(base[..n].to_vec(), "opd");
    }
    for at in 256..256 + 7 * 256 {
        let mut d = base.clone();
        d[at] ^= 0xFF;
        if let Ok(img) = Image::from_bytes(d, "opd") {
            for i in 0..img.file_count() {
                let _ = img.load_transfer(i, &CopyCfg::default());
            }
        }
    }
}

fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["opd", "opu"].contains(&x.to_ascii_lowercase().as_str())) {
            out.push(p);
        }
    }
}

/// The rules of the module against every sample: the header of each file
/// holds the type and its length matches the extent.
#[test]
#[ignore]
fn samples() {
    let Ok(dir) = std::env::var("SN_OPUS_DIR") else { return };
    let mut files = Vec::new();
    walk(std::path::Path::new(&dir), &mut files);
    let (mut disks, mut rows, mut unknown, mut len_ok, mut len_bad, mut damaged) = (0, 0, 0, 0, 0, 0);
    for p in files {
        let bytes = std::fs::read(&p).unwrap();
        let Ok(o) = Opus::parse(bytes) else {
            println!("NOT OPUS {}", p.display());
            continue;
        };
        disks += 1;
        for (i, e) in o.entries().iter().enumerate() {
            rows += 1;
            if !e.ok {
                damaged += 1;
                println!("damaged {} #{i} {:?} {}-{}", p.display(), e.display_name(), e.first, e.last);
            } else if !e.known() {
                unknown += 1;
                println!("unknown type {} {} #{i} {:?}", e.kind, p.display(), e.display_name());
            } else {
                let hl = o.load(i).unwrap().data.len() as u32;
                if hl == e.size() && (e.total == hl + 7 || e.total == hl + 8) {
                    len_ok += 1;
                } else {
                    len_bad += 1;
                    println!("length {hl} != {} {} #{i} {:?}", e.size(), p.display(), e.display_name());
                }
            }
        }
    }
    println!("disks {disks} rows {rows} header-length-ok {len_ok} differ {len_bad} unknown {unknown} damaged {damaged}");
}

/// Scene+ 056: the first directory sector is a copy of the boot sector.
#[test]
fn lost_first_directory_sector_opens_read_only() {
    let mut b = vec![0xE5u8; 40 * 2 * 18 * 256];
    // boot sector twice (physical 0, 1), then sector logical 1 with a file, an end marker
    let mut boot = vec![0xFFu8; 256];
    boot[..4].copy_from_slice(&[0x18, 0x05, 40, 0x12]);
    b[..256].copy_from_slice(&boot);
    b[256..512].copy_from_slice(&boot);
    let total = (b.len() / 256 - 1) as u16;
    let mut rec = [0u8; 16];
    rec[..2].copy_from_slice(&9u16.to_le_bytes());
    rec[2..4].copy_from_slice(&3u16.to_le_bytes());
    rec[4..6].copy_from_slice(&3u16.to_le_bytes());
    rec[6..].copy_from_slice(b"HELLO     ");
    b[512..528].copy_from_slice(&rec);
    let mut mark = [0u8; 16];
    mark[..6].copy_from_slice(&[0xFF, 0, total as u8, (total >> 8) as u8, 0xFF, 0xFF]);
    mark[6..].copy_from_slice(b"LOSTDIR   ");
    b[528..544].copy_from_slice(&mark);
    // the file data: logical sector 3 = physical 4
    b[4 * 256..4 * 256 + 10].copy_from_slice(&[3, 3, 0, 0x80, 0, 0, 0, 0, 0, 0]);
    let img = zxsn_core::image::Image::from_bytes(b, "opd").unwrap();
    let zxsn_core::image::Image::Opus(o) = &img else { panic!("not Opus") };
    assert!(o.lost_first());
    assert_eq!(o.label(), "LOSTDIR");
    assert_eq!(o.entries().len(), 1);
    let mut img = img;
    let f = zxsn_core::ZxFile { name: b"x".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(zxsn_core::Error::ReadOnly)));
}
