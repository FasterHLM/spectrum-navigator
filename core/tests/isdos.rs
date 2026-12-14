//! IS-DOS disks (FDI container): folders, contiguous and fragmented files, the
//! read-only image and its copies. `SN_ISDOS_DIR=<dir> cargo test -p zxsn-core
//! --test isdos -- --ignored --nocapture` reads every file of every IS-DOS FDI
//! under a tree.

use zxsn_core::catalog;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::disk::FdiDisk;
use zxsn_core::image::Image;
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::Error;

mod common;
use common::isdos_disk::{entry, pattern, sample, Disk};

fn open() -> Image {
    Image::from_bytes(sample().fdi(), "fdi").unwrap()
}

fn names(img: &Image) -> Vec<String> {
    img.entries().iter().map(|e| e.name.clone()).collect()
}

fn row(img: &Image, name: &str) -> usize {
    img.entries().iter().position(|e| e.name == name).unwrap_or_else(|| panic!("no {name}"))
}

fn data_of(img: &Image, name: &str) -> Vec<u8> {
    match img.load_transfer(row(img, name), &CopyCfg::default()).unwrap() {
        Transfer::Isdos(f) => f.data,
        t => panic!("{t:?}"),
    }
}

#[test]
fn opens_as_isdos_with_folders_and_files() {
    let img = open();
    assert!(matches!(img, Image::Isdos(_)));
    assert_eq!(names(&img), ["HELLO.TXT", "CODE.COM", "FRAG.TXT", "SUB", "BAD.BIN"]);
    let e = img.entries();
    assert!(e[3].is_dir && !e[0].is_dir);
    assert_eq!(e[0].length, 300);
    assert_eq!(e[1].cols, ["24000", "100", "22.02.06"], "start, length, date");
    assert_eq!(e[1].ext, "C");
    assert_eq!(e[2].cols[2], "", "junk in the date field: no date");
    assert_eq!(e[0].cols[2], "", "no date");
    assert_eq!(img.file_count(), 5);
    // Not an IS-DOS disk: the TR-DOS reasons stand.
    assert!(Image::from_bytes(Disk::new().fdi(), "fdi").is_err());
}

#[test]
fn files_read_whole_fragmented_too() {
    let img = open();
    assert_eq!(data_of(&img, "HELLO.TXT"), pattern(1, 300));
    assert_eq!(data_of(&img, "CODE.COM"), pattern(2, 100));
    let mut frag = pattern(3, 512);
    frag.extend(pattern(4, 88));
    assert_eq!(data_of(&img, "FRAG.TXT"), frag);
    // Past the end of the disk: this file alone fails.
    let bad = img.load_transfer(row(&img, "BAD.BIN"), &CopyCfg::default());
    assert!(matches!(bad, Err(Error::Format(m)) if m.contains("IS-DOS")));
    // A folder is not a file.
    assert!(img.load_transfer(row(&img, "SUB"), &CopyCfg::default()).is_err());
}

#[test]
fn folders_enter_up_and_path() {
    let mut img = open();
    assert_eq!(img.dir_path(), "");
    assert!(!img.enter_dir(0).unwrap());
    assert!(img.enter_dir(row(&img, "SUB")).unwrap());
    assert_eq!(img.dir_path(), "SUB/");
    // The header's size (128) wins over the parent's (256): no garbage rows.
    assert_eq!(names(&img), ["INNER.BIN", "ТЕСТ.TXT", "DEEP"]);
    assert_eq!(data_of(&img, "INNER.BIN"), b"0123456789");
    assert_eq!(data_of(&img, "ТЕСТ.TXT"), b"hello");
    // A fragmented folder.
    let deep = row(&img, "DEEP");
    let loc = img.sub_folder(deep);
    assert!(loc.is_some());
    assert!(img.enter_dir(deep).unwrap());
    assert_eq!(img.dir_path(), "SUB/DEEP/");
    assert_eq!(names(&img), ["Z.BIN"]);
    assert_eq!(img.folder(), loc);
    // Back where a saved folder says, and up with the name of the row it left.
    img.set_folder(None).unwrap();
    assert_eq!(img.dir_path(), "");
    img.set_folder(loc).unwrap();
    assert_eq!(img.dir_up().unwrap().as_deref(), Some("DEEP"));
    assert_eq!(img.dir_up().unwrap().as_deref(), Some("SUB"));
    assert_eq!(img.dir_up().unwrap(), None);
    assert!(img.set_folder(Some(zxsn_core::bsdos::Loc { disk: 0, dir: 999 })).is_err());
}

#[test]
fn read_only_refuses_every_write() {
    let mut img = open();
    let cfg = CopyCfg::default();
    let t = Transfer::Zx(zxsn_core::ZxFile {
        name: b"x".to_vec(),
        typ: b'C',
        start: 0,
        length: 1,
        sectors: 1,
        line: None,
        body: vec![0; 256],
    });
    assert!(matches!(img.accept(t.clone(), &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(std::slice::from_ref(&t)), Err(Error::ReadOnly)));
    assert!(matches!(img.save_transfer(&t), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"NEW", None), Err(Error::ReadOnly)));
    assert!(img.set_label(*b"label      ").is_err());
    // The bytes are the ones it was opened from.
    assert_eq!(img.to_bytes(), sample().fdi());
}

#[test]
fn copies_to_the_pc_as_raw_bytes() {
    let img = open();
    let cfg = CopyCfg::default();
    let t = img.load_transfer(row(&img, "HELLO.TXT"), &cfg).unwrap();
    for raw in [false, true] {
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap(), Some(("HELLO.TXT".to_string(), pattern(1, 300))));
    }
    let mut img = open();
    img.enter_dir(row(&img, "SUB")).unwrap();
    let t = img.load_transfer(row(&img, "ТЕСТ.TXT"), &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap(), Some(("ТЕСТ.TXT".to_string(), b"hello".to_vec())));
    assert_eq!(t.display_name(), "ТЕСТ.TXT");
}

#[test]
fn pc_names_are_safe() {
    use zxsn_core::isdos::IsdosFile;
    let f = |name: &[u8; 8], ext: &[u8; 3]| IsdosFile { name: *name, ext: *ext, attr: 0x41, load: 0, data: vec![] };
    assert_eq!(f(b"a:b*?   ", b"t/t").pc_name(), "a_b__.t_t");
    assert_eq!(f(b"con     ", b"txt").pc_name(), "con_.txt");
    assert_eq!(f(&[1, 2, 3, b' ', b' ', b' ', b' ', b' '], b"   ").pc_name(), "___");
    assert_eq!(f(b"        ", b"   ").pc_name(), "_");
    assert_eq!(f(b"x       ", b"   ").pc_name(), "x");
}

#[test]
fn code_with_a_load_address_goes_into_other_images_the_rest_is_skipped() {
    let img = open();
    let cfg = CopyCfg::default();
    let mut trd = Image::Trd(TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap());
    let code = img.load_transfer(row(&img, "CODE.COM"), &cfg).unwrap();
    let Some(Transfer::Zx(z)) = trd.accept(code, &cfg).unwrap() else { panic!("not mapped") };
    assert_eq!((z.typ, z.start, z.length, z.sectors), (b'C', 0x5DC0, 100, 1));
    assert_eq!(z.name, b"CODE");
    assert_eq!(&z.body[..100], &pattern(2, 100)[..]);
    trd.save(&z).unwrap();
    // Data without a load address has no form on a Spectrum disk.
    let text = img.load_transfer(row(&img, "HELLO.TXT"), &cfg).unwrap();
    assert!(trd.accept(text, &cfg).unwrap().is_none());
}

#[test]
fn catalog_summary() {
    let bytes = sample().fdi();
    let s = catalog::summary(&bytes, "fdi").unwrap();
    assert_eq!(s[0], "IS-DOS disk (FDI), label TESTDISK, 7 files, 2 folders, 84K free, read-only");
    let mut img = open();
    img.enter_dir(row(&img, "SUB")).unwrap();
    assert!(catalog::image_summary(&img)[0].contains("folder /SUB/"));
}

#[test]
fn a_folder_met_twice_is_listed_once() {
    // DEEP holds an entry that points back at DEEP: the disk opens, the alias cannot be entered.
    let mut d = sample();
    d.put_entries(
        26,
        &[
            entry(b"SUB", b"", 0x61, 0, 128, 26),
            entry(b"INNER", b"BIN", 0x41, 0, 10, 28),
            entry(&[0x92, 0x85, 0x91, 0x92], b"TXT", 0x41, 0, 5, 29),
            entry(b"DEEP", b"", 0x21, 0, 96, 50),
        ],
    );
    d.put_entries(
        51,
        &[
            entry(b"DEEP", b"", 0x21, 0, 96, 50),
            entry(b"Z", b"BIN", 0x41, 0, 3, 52),
            entry(b"LOOP", b"", 0x21, 0, 96, 50),
        ],
    );
    let mut img = Image::from_bytes(d.fdi(), "fdi").unwrap();
    img.enter_dir(row(&img, "SUB")).unwrap();
    img.enter_dir(row(&img, "DEEP")).unwrap();
    assert_eq!(names(&img), ["Z.BIN", "LOOP"]);
    let at = img.folder();
    // The alias is DEEP itself: it leads nowhere (copies and totals never walk
    // round it), Enter says why and stays where it is.
    assert_eq!(img.sub_folder(row(&img, "LOOP")), None);
    let e = img.enter_dir(row(&img, "LOOP")).unwrap_err().to_string();
    assert!(e.contains("loop"), "{e}");
    assert_eq!(img.folder(), at);
    assert!(catalog::image_summary(&img)[0].contains("IS-DOS disk (FDI)"));
}

#[test]
fn a_boot_sector_alone_says_what_it_is() {
    // An FDI whose boot sector looks like IS-DOS but has no root directory.
    let mut d = Disk::new();
    d.put(0, &[0x18, 0x5E]);
    let e = Image::from_bytes(d.fdi(), "fdi").err().unwrap().to_string();
    assert!(e.contains("IS-DOS"), "{e}");
    assert!(FdiDisk::from_bytes(d.fdi()).is_err());
}

fn walk_dir(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk_dir(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("fdi")) {
            out.push(p);
        }
    }
}

/// Every file of every folder of every IS-DOS FDI under `SN_ISDOS_DIR` is read.
#[test]
#[ignore]
fn sample_disks() {
    let Ok(dir) = std::env::var("SN_ISDOS_DIR") else {
        eprintln!("SN_ISDOS_DIR not set");
        return;
    };
    let mut files = Vec::new();
    walk_dir(std::path::Path::new(&dir), &mut files);
    files.sort();
    let cfg = CopyCfg::default();
    let (mut disks, mut read, mut failed) = (0, 0, 0);
    for p in files {
        let Ok(mut img) = Image::from_bytes(std::fs::read(&p).unwrap(), "fdi") else { continue };
        if !matches!(img, Image::Isdos(_)) {
            continue;
        }
        disks += 1;
        let (mut r, mut f) = (0, 0);
        let mut todo = vec![Vec::<usize>::new()];
        while let Some(path) = todo.pop() {
            img.set_folder(None).unwrap();
            for &i in &path {
                img.enter_dir(i).unwrap();
            }
            for (i, e) in img.entries().iter().enumerate() {
                if e.is_dir {
                    let mut p2 = path.clone();
                    p2.push(i);
                    todo.push(p2);
                } else {
                    match img.load_transfer(i, &cfg) {
                        Ok(_) => r += 1,
                        Err(err) => {
                            f += 1;
                            println!("  unreadable: {}{} ({err}) in {}", img.dir_path(), e.name, p.display());
                        }
                    }
                }
            }
        }
        println!("{}: {r} files read, {f} unreadable", p.display());
        (read, failed) = (read + r, failed + f);
    }
    println!("{disks} IS-DOS disks, {read} files read, {failed} unreadable");
    assert!(disks > 0);
}

/// The checksum (bytes 26-27): the 16-bit sum of the file's bytes plus it is
/// 0 (`ch+2.com`); 0 stored means none.
#[test]
fn checksum_is_checked() {
    let Image::Isdos(d) = open() else { panic!("not IS-DOS") };
    let i = |n: &str| d.rows().iter().position(|e| e.display_name() == n).unwrap();
    // The sample builder stores no sums.
    assert_eq!(d.sum_ok(i("HELLO.TXT")).unwrap(), None);
    assert_eq!(d.sum_ok(i("SUB")).unwrap(), None, "a folder");
    // HELLO.TXT with its sum written in, then one byte of it changed.
    let mut disk = common::isdos_disk::sample();
    let data = common::isdos_disk::pattern(1, 300);
    let sum = 0u16.wrapping_sub(data.iter().fold(0u16, |a, &b| a.wrapping_add(b.into())));
    let mut e = common::isdos_disk::entry(b"HELLO", b"TXT", 0x41, 0, 300, 20);
    e[26..28].copy_from_slice(&sum.to_le_bytes());
    disk.blocks[4 * 256 + 32..4 * 256 + 64].copy_from_slice(&e);
    let Image::Isdos(d) = Image::from_bytes(disk.fdi(), "fdi").unwrap() else { panic!() };
    assert_eq!(d.sum_ok(i("HELLO.TXT")).unwrap(), Some(true));
    disk.blocks[20 * 256] ^= 1;
    let Image::Isdos(d) = Image::from_bytes(disk.fdi(), "fdi").unwrap() else { panic!() };
    assert_eq!(d.sum_ok(i("HELLO.TXT")).unwrap(), Some(false));
}

/// Bit 0 of the attributes clear: a deleted file (Info Guide #07), shown as
/// deleted and not counted; a deleted folder is not entered.
#[test]
fn deleted_entries_are_marked_and_not_counted() {
    let mut d = sample();
    // HELLO.TXT (root entry 1) deleted: attributes 0x40 (contiguous, no bit 0).
    d.blocks[4 * 256 + 32 + 11] = 0x40;
    // SUB (entry 5) deleted: 0x60.
    d.blocks[4 * 256 + 5 * 32 + 11] = 0x60;
    let img = Image::from_bytes(d.fdi(), "fdi").unwrap();
    let e = img.entries();
    let hello = e.iter().find(|x| x.name == "HELLO.TXT").unwrap();
    assert!(hello.deleted);
    let sub = e.iter().find(|x| x.name == "SUB").unwrap();
    assert!(sub.deleted && !sub.is_dir, "a deleted folder is no folder");
    let s = catalog::image_summary(&img);
    assert!(s[0].contains(", 3 files,") && !s[0].contains("folders"), "{}", s[0]);
}

/// The blocks one after another (`sv_image.com` IMG) open the same way.
#[test]
fn a_raw_img_of_blocks_opens() {
    let d = sample();
    let img = Image::from_bytes(d.blocks.clone(), "img").unwrap();
    assert!(matches!(img, Image::Isdos(_)));
    assert_eq!(names(&img), ["HELLO.TXT", "CODE.COM", "FRAG.TXT", "SUB", "BAD.BIN"]);
    assert_eq!(catalog::image_summary(&img)[0], "IS-DOS disk (IMG), label TESTDISK, 7 files, 2 folders, 84K free, read-only");
    assert_eq!(data_of(&img, "HELLO.TXT"), pattern(1, 300));
    // A hard disk partition: no boot code, the old 8-character name with DSK at 10.
    let mut b = d.blocks.clone();
    b[..2].fill(0);
    b[2..16].copy_from_slice(b"HARD    DSKDSK");
    let img = Image::from_bytes(b, "img").unwrap();
    assert!(catalog::image_summary(&img)[0].starts_with("IS-DOS disk (IMG), label HARD,"));
    // No mark: no IS-DOS image.
    let mut b = d.blocks.clone();
    b[13..16].fill(0);
    assert!(!zxsn_core::isdos::Isdos::is_raw(&b));
}

/// Block 0 says the disk is larger than the image: the summary says so.
#[test]
fn an_image_shorter_than_its_disk_says_so() {
    let mut d = sample();
    let more = (common::isdos_disk::BLOCKS + 20) as u16;
    d.blocks[18..20].copy_from_slice(&more.to_le_bytes());
    let img = Image::from_bytes(d.fdi(), "fdi").unwrap();
    let s = catalog::image_summary(&img);
    assert!(s[1].starts_with("The image holds 400 of the disk's 420 blocks"), "{s:?}");
}

/// A damaged disk whose every slot is a folder entry: the walk stops at the
/// limits (folders, entries) instead of growing without bound.
#[test]
fn a_disk_of_folder_entries_is_read_within_limits() {
    let mut d = sample();
    // Root folder: 16 blocks of entries, each naming a folder at blocks 60..
    let mut entries = vec![entry(b".", b"", 0xE1, 0, 16 * 256, 4)];
    for k in 1..128u16 {
        entries.push(entry(format!("D{k}").as_bytes(), b"", 0x61, 0, 0xFFFF, 60 + (k % 40)));
    }
    for (n, chunk) in entries.chunks(8).enumerate() {
        d.put_entries(4 + n as u32, chunk);
    }
    // The root's own header with its size, contiguous from block 4.
    let t = std::time::Instant::now();
    let img = Image::from_bytes(d.blocks.clone(), "img").unwrap();
    assert!(t.elapsed().as_secs() < 5);
    let s = catalog::image_summary(&img);
    assert!(s[0].contains("unreadable"), "{s:?}");
}
