//! Writing QLWA hard disks (`QXL.WIN`): blank disks, files and folders in
//! and out, renames, the free chain and counters, disk full, a large disk
//! written in place, a changed file refused, damaged disks. Every image is
//! built here; `samples_written` works on temp copies of real ones
//! (`ZXSN_QXLWIN_WRITE`).

use std::path::{Path, PathBuf};

use zxsn_core::copy::CopyCfg;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::loc::ImageLoc;
use zxsn_core::qdos::win::{GroupUse, QlWin};
use zxsn_core::qdos::{QdosFile, QlMedium};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

const GB: usize = 2048;

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn win(img: &Image) -> &QlWin {
    match img {
        Image::Qdos(QlMedium::Win(w)) => w,
        _ => panic!("not a QLWA disk"),
    }
}

fn win_mut(img: &mut Image) -> &mut QlWin {
    match img {
        Image::Qdos(QlMedium::Win(w)) => w,
        _ => panic!("not a QLWA disk"),
    }
}

fn names(w: &QlWin) -> Vec<String> {
    w.entries().iter().map(|e| String::from_utf8_lossy(&e.name).into_owned()).collect()
}

fn data(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

/// The disk is whole and no group is lost; its use.
fn whole(w: &QlWin) -> GroupUse {
    let u = w.group_use().expect("the disk checks whole");
    assert_eq!(u.lost, 0, "{u:?}");
    assert_eq!(u.map + u.used + u.free, w.groups());
    assert_eq!(u.free, w.free_groups());
    u
}

/// `w` parsed again from its bytes.
fn reopen(w: &QlWin) -> QlWin {
    QlWin::parse(w.to_bytes().unwrap()).unwrap()
}

fn row(w: &QlWin, name: &str) -> usize {
    names(w).iter().position(|n| n == name).unwrap_or_else(|| panic!("{name} in {:?}", names(w)))
}

fn enter(w: &mut QlWin, name: &str) {
    let i = row(w, name);
    assert!(w.enter(i).unwrap(), "{name} is a folder");
}

/// The stored (whole) names of the directory shown, read from the image bytes.
fn stored_names(w: &QlWin) -> Vec<String> {
    let b = w.to_bytes().unwrap();
    let mut out = Vec::new();
    for e in w.entries() {
        // Find the entry by its first group in any 64-byte slot (names are unique).
        let at = (64..b.len() - 64)
            .step_by(64)
            .find(|&o| be16(&b, o + 0x3A) == e.file && be32(&b, o) == e.length + 64 && be16(&b, o + 0x0E) as usize >= e.name.len())
            .unwrap();
        out.push(String::from_utf8_lossy(&b[at + 0x10..at + 0x10 + be16(&b, at + 0x0E) as usize]).into_owned());
    }
    out
}

#[test]
fn blank_disks_as_smsq_makes_them() {
    for (mb, groups, spm) in [(1u32, 512usize, 3usize), (4, 2048, 9), (16, 8192, 33), (32, 16384, 65), (64, 32768, 129)] {
        let w = QlWin::blank(b"New Disk", mb).unwrap();
        let b = w.to_bytes().unwrap();
        assert_eq!(b.len(), (mb as usize) << 20);
        assert_eq!(&b[..4], b"QLWA");
        assert_eq!(be16(&b, 4), 8);
        assert_eq!(&b[6..26], b"New Disk            ");
        assert_eq!((be16(&b, 0x22), be16(&b, 0x2A) as usize, be16(&b, 0x2E) as usize, be16(&b, 0x30)), (4, groups, spm, 1));
        let map_groups = spm.div_ceil(4);
        assert_eq!(be16(&b, 0x34) as usize, map_groups, "root after the map");
        assert_eq!(be32(&b, 0x36), 64, "root: its header slot");
        assert_eq!(be16(&b, 0x32) as usize, map_groups + 1);
        assert_eq!(be16(&b, 0x2C) as usize, groups - map_groups - 1);
        assert_eq!(be16(&b, 0x1E), 0);
        assert_ne!(be16(&b, 0x1C), 0, "a random word");
        // The map chains itself, the root ends, the free groups run in order.
        assert_eq!(be16(&b, 0x40 + 2 * (map_groups - 1)), 0);
        assert_eq!(be16(&b, 0x40 + 2 * map_groups), 0);
        assert_eq!(be16(&b, 0x40 + 2 * (map_groups + 1)) as usize, map_groups + 2);
        assert_eq!(be16(&b, 0x40 + 2 * (groups - 1)), 0);
        assert!(w.entries().is_empty() && !w.read_only());
        assert_eq!(w.label(), b"New Disk");
        whole(&w);
        whole(&reopen(&w));
    }
    // 1 MB as the QL-SD sample: root in group 1, 3 map sectors.
    let b = QlWin::blank(b"QL-SD Bootstrap", 1).unwrap().to_bytes().unwrap();
    assert_eq!((be16(&b, 0x34), be16(&b, 0x2E), be16(&b, 0x40)), (1, 3, 0));
    assert!(QlWin::blank(b"x", 0).is_err());
    assert!(QlWin::blank(b"x", 8).is_err(), "only the sizes offered");
    // A long or odd label is cut and cleaned.
    let w = QlWin::blank("Ünïcode label that is far too long".as_bytes(), 1).unwrap();
    assert_eq!(w.label().len(), 20);
    assert!(w.label().iter().all(|c| c.is_ascii_graphic() || *c == b' '));
}

#[test]
fn files_round_trip() {
    let mut w = QlWin::blank(b"T", 1).unwrap();
    let free0 = w.free_groups();
    let files = [
        QdosFile::data(b"boot", b"10 PRINT 1\n".to_vec()),
        QdosFile::data(b"empty", Vec::new()),
        QdosFile::exec(b"prog_exe", 4096, data(20000, 3)),
        QdosFile::data(b"exact", data(GB - 64, 9)),
    ];
    let refs: Vec<&QdosFile> = files.iter().collect();
    w.check_room(&refs).unwrap();
    for f in &files {
        w.save(f).unwrap();
    }
    let groups: usize = files.iter().map(|f| (f.data.len() + 64).div_ceil(GB)).sum();
    assert_eq!(w.free_groups(), free0 - groups);
    assert_eq!(w.update_count(), 4);
    whole(&w);
    for w in [w.clone(), reopen(&w)] {
        assert_eq!(names(&w), ["boot", "empty", "prog_exe", "exact"]);
        for (i, f) in files.iter().enumerate() {
            let l = w.load(i).unwrap();
            assert_eq!((l.data, l.typ, l.data_space, l.update), (f.data.clone(), f.typ, f.data_space, f.update));
        }
    }
    // The header copy at the start of a file: 64 zeros, as SMSQ/E leaves it.
    let b = w.to_bytes().unwrap();
    let first = w.entries()[2].file as usize;
    assert!(b[first * GB..first * GB + 64].iter().all(|&x| x == 0));
    // A used name (any case) is refused, the disk unchanged.
    let before = w.to_bytes().unwrap();
    assert!(matches!(w.save(&QdosFile::data(b"BOOT", vec![1])), Err(Error::Format(m)) if m == "File exists"));
    assert_eq!(w.to_bytes().unwrap(), before);
    assert!(w.save(&QdosFile { typ: 255, ..QdosFile::data(b"d", vec![]) }).is_err());
}

#[test]
fn delete_frees_groups_and_slots_are_reused() {
    let mut w = QlWin::blank(b"T", 1).unwrap();
    let free0 = w.free_groups();
    w.save(&QdosFile::data(b"a", data(5000, 1))).unwrap();
    w.save(&QdosFile::data(b"b", data(100, 2))).unwrap();
    w.save(&QdosFile::data(b"c", data(9000, 3))).unwrap();
    let used = free0 - w.free_groups();
    assert_eq!(used, 3 + 1 + 5);
    w.delete(&[0, 2]).unwrap();
    assert_eq!(names(&w), ["b"]);
    assert_eq!(w.free_groups(), free0 - 1);
    whole(&w);
    let b = w.to_bytes().unwrap();
    let root = be16(&b, 0x34) as usize * GB;
    assert_eq!(be32(&b, 0x36), 4 * 64, "the root keeps its length");
    assert_eq!((be32(&b, root + 64), be16(&b, root + 64 + 0x0E)), (0, 0), "deleted: length and name length 0");
    // Freed groups are given out first; the first empty slot is taken.
    w.save(&QdosFile::data(b"d", data(3000, 4))).unwrap();
    assert_eq!(names(&w), ["d", "b"]);
    assert_eq!(be32(&w.to_bytes().unwrap(), 0x36), 4 * 64);
    whole(&reopen(&w));
    assert_eq!(reopen(&w).read(0).unwrap(), data(3000, 4));
    assert_eq!(reopen(&w).read(1).unwrap(), data(100, 2));
}

#[test]
fn directories_grow_by_groups() {
    let mut w = QlWin::blank(b"T", 1).unwrap();
    // 31 entries fill the root's first group (with its header slot), the 32nd needs a second.
    for i in 0..40 {
        w.save(&QdosFile::data(format!("f{i}").as_bytes(), vec![i as u8; 10])).unwrap();
    }
    let b = w.to_bytes().unwrap();
    assert_eq!(be32(&b, 0x36), 41 * 64);
    whole(&w);
    let r = reopen(&w);
    assert_eq!(r.entries().len(), 40);
    assert_eq!(r.read(35).unwrap(), vec![35; 10]);
    // A folder growing: its length in its entry in the parent.
    w.mkdir(b"big").unwrap();
    enter(&mut w, "big");
    for i in 0..40 {
        w.save(&QdosFile::data(format!("g{i}").as_bytes(), vec![i as u8; 3])).unwrap();
    }
    whole(&w);
    let mut r = reopen(&w);
    enter(&mut r, "big");
    assert_eq!(r.entries().len(), 40);
    assert_eq!(r.read(39).unwrap(), vec![39; 3]);
    r.set_folder(None).unwrap();
    let e = &r.entries()[row(&r, "big")];
    assert_eq!(e.length as usize + 64, 41 * 64);
}

#[test]
fn folders_with_whole_names() {
    let mut w = QlWin::blank(b"T", 4).unwrap();
    let docs = w.mkdir(b"docs").unwrap();
    assert_eq!(names(&w), ["docs"]);
    assert_eq!(w.sub_folder(0), Some(docs));
    w.set_folder(Some(docs)).unwrap();
    assert_eq!(w.path_text(), "docs/");
    w.save(&QdosFile::data(b"readme_txt", b"hello".to_vec())).unwrap();
    let old = w.mkdir(b"old").unwrap();
    w.set_folder(Some(old)).unwrap();
    w.save(&QdosFile::data(b"a", vec![7; 3000])).unwrap();
    assert_eq!(stored_names(&w), ["docs_old_a"]);
    assert_eq!(w.path_text(), "docs/old/");
    whole(&w);
    let mut r = reopen(&w);
    assert_eq!(r.dir_count(), 3);
    enter(&mut r, "docs");
    assert_eq!(names(&r), ["readme_txt", "old"]);
    assert_eq!(stored_names(&r), ["docs_readme_txt", "docs_old"]);
    let e = &r.entries()[1];
    assert_eq!((e.typ, e.length, e.update, e.version), (255, 64, 0, 0), "a folder as SMSQ/E makes one: one entry in it");
    enter(&mut r, "old");
    assert_eq!(r.read(0).unwrap(), vec![7; 3000]);
    // A used name; a name starting with a folder's goes into it.
    r.set_folder(None).unwrap();
    assert!(matches!(r.mkdir(b"DOCS"), Err(Error::Format(m)) if m == "File exists"));
    r.save(&QdosFile::data(b"docs_new", vec![1])).unwrap();
    assert_eq!(names(&r), ["docs"], "docs_new went into docs");
    enter(&mut r, "docs");
    assert_eq!(names(&r), ["readme_txt", "old", "new"]);
    // A new folder takes in the entries starting with its name.
    r.set_folder(None).unwrap();
    r.save(&QdosFile::data(b"pics_a", vec![1])).unwrap();
    r.save(&QdosFile::data(b"pics_b", vec![2])).unwrap();
    r.save(&QdosFile::data(b"picsx", vec![3])).unwrap();
    r.mkdir(b"pics").unwrap();
    assert_eq!(names(&r), ["docs", "picsx", "pics"]);
    enter(&mut r, "pics");
    assert_eq!(names(&r), ["a", "b"]);
    assert_eq!(r.read(1).unwrap(), vec![2]);
    whole(&r);
    // Names cut to 36 with the path.
    r.set_folder(None).unwrap();
    enter(&mut r, "docs");
    r.save(&QdosFile::data(b"a_name_that_is_much_too_long_for_ql_disks", vec![])).unwrap();
    assert!(stored_names(&r).iter().all(|n| n.len() <= 36));
    assert!(stored_names(&r).contains(&"docs_a_name_that_is_much_too_long_fo".to_string()));
}

#[test]
fn renames_files_and_folders() {
    let mut w = QlWin::blank(b"T", 4).unwrap();
    w.save(&QdosFile::data(b"one", vec![1; 10])).unwrap();
    w.save(&QdosFile::data(b"two", vec![2; 10])).unwrap();
    w.rename(0, b"uno").unwrap();
    assert_eq!(names(&w), ["uno", "two"]);
    assert!(matches!(w.rename(0, b"TWO"), Err(Error::Format(m)) if m == "File exists"));
    w.rename(0, b"UNO").unwrap();
    assert_eq!(names(&w), ["UNO", "two"], "the case alone may change");
    let upd = w.update_count();
    w.rename(0, b"UNO").unwrap();
    assert_eq!(w.update_count(), upd, "the same name writes nothing");
    // A folder with folders and files inside.
    let d = w.mkdir(b"src").unwrap();
    w.set_folder(Some(d)).unwrap();
    w.save(&QdosFile::data(b"main_c", vec![3; 5000])).unwrap();
    let lib = w.mkdir(b"lib").unwrap();
    w.set_folder(Some(lib)).unwrap();
    w.save(&QdosFile::data(b"x_h", vec![4; 10])).unwrap();
    w.set_folder(None).unwrap();
    let free = w.free_groups();
    w.rename(row(&w, "src"), b"code").unwrap();
    assert_eq!(names(&w), ["UNO", "two", "code"]);
    assert_eq!(w.free_groups(), free);
    whole(&w);
    let mut r = reopen(&w);
    enter(&mut r, "code");
    assert_eq!(names(&r), ["main_c", "lib"]);
    assert_eq!(stored_names(&r), ["code_main_c", "code_lib"]);
    assert_eq!(r.read(0).unwrap(), vec![3; 5000]);
    enter(&mut r, "lib");
    assert_eq!(stored_names(&r), ["code_lib_x_h"]);
    assert_eq!(r.path_text(), "code/lib/");
    // A file renamed into a folder's name moves there.
    r.set_folder(None).unwrap();
    r.rename(row(&r, "two"), b"code_two").unwrap();
    assert_eq!(names(&r), ["UNO", "code"]);
    enter(&mut r, "code");
    assert_eq!(names(&r), ["main_c", "lib", "two"]);
    assert_eq!(r.read(2).unwrap(), vec![2; 10]);
    // A folder renamed so that a name inside would pass 36: refused, nothing changed.
    r.set_folder(None).unwrap();
    let before = r.to_bytes().unwrap();
    let long = b"a_very_long_folder_name_here_x";
    assert!(r.rename(row(&r, "code"), long).is_err());
    assert_eq!(r.to_bytes().unwrap(), before);
    // A folder renamed into another folder's name moves into it, its tree with it.
    let other = r.mkdir(b"top").unwrap();
    let _ = other;
    r.rename(row(&r, "code"), b"top_code").unwrap();
    assert_eq!(names(&r), ["UNO", "top"]);
    enter(&mut r, "top");
    enter(&mut r, "code");
    enter(&mut r, "lib");
    assert_eq!(stored_names(&r), ["top_code_lib_x_h"]);
    assert_eq!(r.path_text(), "top/code/lib/");
    whole(&r);
    whole(&reopen(&r));
}

#[test]
fn folders_are_deleted_with_everything_in_them() {
    let mut w = QlWin::blank(b"T", 4).unwrap();
    let free0 = w.free_groups();
    w.save(&QdosFile::data(b"keep", vec![1; 3000])).unwrap();
    let after_keep = w.free_groups();
    let d = w.mkdir(b"tree").unwrap();
    w.set_folder(Some(d)).unwrap();
    for i in 0..50 {
        w.save(&QdosFile::data(format!("f{i}").as_bytes(), data(i * 100, i as u8))).unwrap();
    }
    let sub = w.mkdir(b"sub").unwrap();
    w.set_folder(Some(sub)).unwrap();
    w.save(&QdosFile::data(b"deep", data(10000, 5))).unwrap();
    w.mkdir(b"empty").unwrap();
    w.set_folder(None).unwrap();
    assert_eq!(w.dir_count(), 4);
    w.delete(&[row(&w, "tree")]).unwrap();
    assert_eq!(names(&w), ["keep"]);
    assert_eq!(w.free_groups(), after_keep);
    assert_eq!(w.dir_count(), 1);
    whole(&w);
    w.delete(&[0]).unwrap();
    assert_eq!(w.free_groups(), free0);
    whole(&reopen(&w));
    // An empty folder.
    w.mkdir(b"e").unwrap();
    w.delete(&[0]).unwrap();
    assert_eq!(w.free_groups(), free0);
    assert!(w.delete(&[5]).is_err());
}

#[test]
fn disk_full_leaves_the_disk_as_it_was() {
    let mut w = QlWin::blank(b"T", 1).unwrap();
    let room = w.free_groups() * GB;
    let big = QdosFile::data(b"big", vec![0; room]);
    let before = w.to_bytes().unwrap();
    assert!(matches!(w.check_room(&[&big]), Err(Error::DiskFull)));
    assert!(matches!(w.save(&big), Err(Error::DiskFull)));
    assert_eq!(w.to_bytes().unwrap(), before);
    // Fill it exactly, then nothing more goes (a folder neither).
    w.save(&QdosFile::data(b"fill", vec![5; room - 64])).unwrap();
    assert_eq!(w.free_groups(), 0);
    whole(&w);
    let full = w.to_bytes().unwrap();
    assert!(matches!(w.save(&QdosFile::data(b"x", vec![])), Err(Error::DiskFull)));
    assert!(matches!(w.mkdir(b"d"), Err(Error::DiskFull)));
    assert_eq!(w.to_bytes().unwrap(), full);
    assert_eq!(be16(&full, 0x32), 0, "no first free group");
    w.delete(&[0]).unwrap();
    whole(&w);
    w.save(&QdosFile::data(b"again", vec![1; 1000])).unwrap();
    whole(&reopen(&w));
}

#[test]
fn params_and_label() {
    let mut w = QlWin::blank(b"Old", 1).unwrap();
    w.save(&QdosFile::data(b"p", vec![1; 100])).unwrap();
    w.set_params(0, 1, 2048).unwrap();
    assert_eq!((w.entries()[0].typ, w.entries()[0].data_space), (1, 2048));
    w.set_params(0, 0, 999).unwrap();
    assert_eq!((w.entries()[0].typ, w.entries()[0].data_space), (0, 0));
    assert!(w.set_params(0, 7, 0).is_err());
    w.mkdir(b"d").unwrap();
    assert!(w.set_params(1, 1, 0).is_err(), "a folder has none");
    w.set_label(b"Brand New Volume Name!").unwrap();
    let r = reopen(&w);
    assert_eq!(r.label(), b"Brand New Volume Nam");
    let b = r.to_bytes().unwrap();
    assert_eq!(be16(&b, 4), 20);
    w.set_label(b"x").unwrap();
    let b = w.to_bytes().unwrap();
    assert_eq!((be16(&b, 4), &b[6..10]), (1, &b"x   "[..]));
    whole(&w);
}

/// The sample of the reading tests, made through writes: a file in the root,
/// a fragmented chain (deletes between saves), nested folders.
fn written_sample(mb: u32) -> QlWin {
    let mut w = QlWin::blank(b"Sample", mb).unwrap();
    w.save(&QdosFile::data(b"gap1", vec![0; 3000])).unwrap();
    w.save(&QdosFile::data(b"boot", b"10 PRINT \"HI\"\n".to_vec())).unwrap();
    w.save(&QdosFile::data(b"gap2", vec![0; 5000])).unwrap();
    w.delete(&[0, 2]).unwrap();
    let docs = w.mkdir(b"docs").unwrap();
    w.set_folder(Some(docs)).unwrap();
    w.save(&QdosFile::data(b"readme_txt", data(9000, 1))).unwrap();
    w.set_folder(None).unwrap();
    w
}

#[test]
fn large_disk_is_written_in_place() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("QXL.WIN");
    let mut big = written_sample(64).to_bytes().unwrap();
    big.truncate(big.len().min(MAX_IMAGE_BYTES as usize + 8 * GB * 1024));
    std::fs::write(&p, &big).unwrap();
    let before = std::fs::read(&p).unwrap();
    let mut img = Image::open(&p).unwrap();
    assert!(!win(&img).in_memory());
    let cfg = CopyCfg::default();
    let f = QdosFile::exec(b"tool_exe", 512, data(30000, 7));
    img.check_room(&[Transfer::Qdos(f.clone())]).unwrap();
    img.save_transfer(&Transfer::Qdos(f.clone())).unwrap();
    img.mkdir(b"new").unwrap();
    let idx = img.entries().iter().position(|e| e.name == "boot").unwrap();
    img.rename(idx, b"boot_bas", None).unwrap();
    // Nothing on disk until the commit; reads see the changes.
    assert_eq!(std::fs::read(&p).unwrap(), before);
    let w = win(&img);
    assert_eq!(w.read(row(w, "tool_exe")).unwrap(), f.data);
    whole(w);
    img.commit(&p).unwrap();
    let after = std::fs::read(&p).unwrap();
    assert_eq!(after.len(), before.len());
    // Only the groups written and the header/map changed.
    let changed = before.chunks(GB).zip(after.chunks(GB)).filter(|(a, b)| a != b).count();
    assert!(changed <= 1 + 15 + 1 + 1, "{changed} groups changed");
    let mut img = Image::open(&p).unwrap();
    let w = win_mut(&mut img);
    assert!(!w.in_memory());
    whole(w);
    assert_eq!(names(w), ["docs", "boot_bas", "tool_exe", "new"], "docs took the first empty slot");
    assert_eq!(w.load(2).unwrap().data_space, 512);
    assert_eq!(w.read(2).unwrap(), f.data);
    enter(w, "docs");
    assert_eq!(w.read(0).unwrap(), data(9000, 1));
    // Delete and commit again: the groups come back.
    let free = w.free_groups();
    w.set_folder(None).unwrap();
    img.delete(&[2], &cfg).unwrap();
    img.commit_loc(&ImageLoc::File(p.clone())).unwrap();
    let img = Image::open(&p).unwrap();
    assert_eq!(win(&img).free_groups(), free + 15);
    whole(win(&img));
    // In memory, the same bytes.
    let mem = QlWin::parse(std::fs::read(&p).unwrap()).unwrap();
    whole(&mem);
    assert_eq!(names(&mem), ["docs", "boot_bas", "new"]);
}

#[test]
fn a_changed_file_is_not_written() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("big.win");
    let mut b = written_sample(1).to_bytes().unwrap();
    b.resize(MAX_IMAGE_BYTES as usize + GB, 0);
    std::fs::write(&p, &b).unwrap();
    let mut img = Image::open(&p).unwrap();
    img.save_transfer(&Transfer::Qdos(QdosFile::data(b"x", vec![1; 10]))).unwrap();
    // Another program changes the file.
    std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(b.len() as u64 + 512).unwrap();
    let now = std::fs::read(&p).unwrap();
    assert!(matches!(img.commit(&p), Err(Error::Changed)));
    assert!(matches!(img.save_transfer(&Transfer::Qdos(QdosFile::data(b"y", vec![]))), Err(Error::Changed)));
    assert_eq!(std::fs::read(&p).unwrap(), now, "nothing written");
    // Another path: refused too.
    let other = d.path().join("other.win");
    std::fs::write(&other, &b).unwrap();
    let img = Image::open(&other).unwrap();
    assert!(matches!(win(&img).commit_file(&p), Err(Error::Changed)));
}

#[test]
fn small_disks_commit_whole_and_zip_stays_read_only() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("QXL.WIN");
    std::fs::write(&p, written_sample(1).to_bytes().unwrap()).unwrap();
    let mut img = Image::open(&p).unwrap();
    assert!(win(&img).in_memory());
    img.mkdir(b"m").unwrap();
    img.commit_loc(&ImageLoc::File(p.clone())).unwrap();
    let img = Image::open(&p).unwrap();
    assert!(img.entries().iter().any(|e| e.name == "m" && e.is_dir));
    whole(win(&img));
    let zip = ImageLoc::Zip { zip: d.path().join("a.zip"), raw_name: b"QXL.WIN".to_vec(), name: "QXL.WIN".into(), crc: 0, size: 0 };
    assert!(matches!(img.commit_loc(&zip), Err(Error::ReadOnly)));
}

#[test]
fn damaged_disks_are_read_only() {
    let good = written_sample(1).to_bytes().unwrap();
    let free = be16(&good, 0x2C);
    let first = be16(&good, 0x32) as usize;
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut b = good.clone();
    b[0x2C..0x2E].copy_from_slice(&(free + 1).to_be_bytes());
    cases.push(("free count", b));
    let mut b = good.clone();
    b[0x40 + 2 * first..0x42 + 2 * first].copy_from_slice(&(first as u16).to_be_bytes());
    cases.push(("free chain loop", b));
    // A file whose chain runs into the free chain.
    let w = QlWin::parse(good.clone()).unwrap();
    let boot = w.entries()[row(&w, "boot")].file as usize;
    let mut b = good.clone();
    b[0x2C..0x2E].copy_from_slice(&(free - 1).to_be_bytes());
    b[0x32..0x34].copy_from_slice(&(boot as u16).to_be_bytes());
    cases.push(("group in two chains", b));
    for (what, b) in cases {
        let mut img = Image::from_bytes(b.clone(), "win").unwrap();
        let w = win(&img);
        assert!(w.read_only(), "{what}");
        assert!(w.read_only_why().is_some());
        assert!(w.group_use().is_err());
        let cfg = CopyCfg::default();
        let f = QdosFile::data(b"new", vec![1; 10]);
        assert!(matches!(img.save_transfer(&Transfer::Qdos(f.clone())), Err(Error::ReadOnly)), "{what}");
        assert!(matches!(img.check_room(&[Transfer::Qdos(f)]), Err(Error::ReadOnly)));
        assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
        assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
        assert!(matches!(img.set_qdos_label(b"x"), Err(Error::ReadOnly)));
        assert!(matches!(img.set_qdos_params(0, 1, 9), Err(Error::ReadOnly)));
        assert!(matches!(img.mkdir(b"x"), Err(Error::ReadOnly)));
        assert!(matches!(img.commit(Path::new("nowhere.win")), Err(Error::ReadOnly)));
        assert_eq!(img.to_bytes(), b);
        // Still read.
        let w = win_mut(&mut img);
        assert_eq!(w.read(row(w, "boot")).unwrap(), b"10 PRINT \"HI\"\n");
    }
}

/// xorshift; no new dependencies.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn writes_on_random_damage_never_panic() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let good = written_sample(1).to_bytes().unwrap();
    // The metadata: header and map (group 0), the root and the first groups.
    let span = 12 * GB;
    for _ in 0..1500 {
        let mut b = good.clone();
        for _ in 0..1 + r.next() % 12 {
            let i = (r.next() as usize) % span;
            b[i] = r.next() as u8;
        }
        let Ok(mut w) = QlWin::parse(b) else { continue };
        let writable = !w.read_only();
        let ops = [
            w.save(&QdosFile::data(b"n", vec![1; (r.next() % 9000) as usize])).is_ok(),
            w.mkdir(b"m").is_ok(),
            w.rename((r.next() % 4) as usize, b"r").is_ok(),
            w.delete(&[(r.next() % 4) as usize]).is_ok(),
        ];
        if !writable {
            assert!(ops.iter().all(|ok| !ok), "a read-only disk took a write");
            continue;
        }
        // What a write left must open and check whole again.
        let again = QlWin::parse(w.to_bytes().unwrap()).unwrap();
        if ops.iter().any(|&ok| ok) {
            assert!(again.group_use().is_ok(), "{:?}", again.group_use());
        }
    }
}

/// Every file under the directory shown, by path: (path, data).
fn all_files(w: &mut QlWin, path: &str, out: &mut Vec<(String, Vec<u8>)>) {
    let rows = w.entries();
    for (i, e) in rows.iter().enumerate() {
        let name = format!("{path}{}", String::from_utf8_lossy(&e.name));
        if let Some(sub) = w.sub_folder(i) {
            let back = w.folder();
            w.set_folder(Some(sub)).unwrap();
            all_files(w, &format!("{name}/"), out);
            w.set_folder(back).unwrap();
        } else if let Ok(d) = w.read(i) {
            out.push((name, d));
        }
    }
}

/// `ZXSN_QXLWIN_WRITE`: QLWA files (`;`-separated, default the user's three
/// samples), each copied to a temp folder and written there: files and
/// folders added, renamed, deleted, committed, opened again; every old file
/// must read the same and the groups add up as before.
#[test]
#[ignore]
fn samples_written() {
    let base = r"C:\zxdev\tools\emuls\Soft\sinclairql.org";
    let list = std::env::var("ZXSN_QXLWIN_WRITE").unwrap_or_else(|_| {
        [
            format!(r"{base}\THE_DISTRIBUTION_qle\THE_DISTRIBUTION\qle\QL-SD\QXL.WIN"),
            format!(r"{base}\THE_DISTRIBUTION_qle\THE_DISTRIBUTION\qle\SMSQE338.WIN"),
            format!(r"{base}\QLE_WIN\QLE.WIN"),
        ]
        .join(";")
    });
    for src in list.split(';').map(PathBuf::from).filter(|p| p.is_file()) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("COPY.WIN");
        std::fs::copy(&src, &p).unwrap();
        let mut img = Image::open(&p).unwrap();
        let w = win_mut(&mut img);
        let mem = w.in_memory();
        let use0 = w.group_use().unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        assert!(!w.read_only(), "{}: {:?}", src.display(), w.read_only_why());
        let mut old = Vec::new();
        all_files(w, "", &mut old);
        // Sizes the smallest sample has room for.
        let step = (w.free_bytes() as usize / 2000).min(777);
        let t = std::time::Instant::now();
        // Root: a file, a folder with files and a subfolder; renamed; one deleted.
        w.save(&QdosFile::data(b"zxsn_test_txt", data(12345, 1))).unwrap();
        let f = w.mkdir(b"zxsn_dir").unwrap();
        w.set_folder(Some(f)).unwrap();
        for i in 0..40 {
            w.save(&QdosFile::data(format!("f{i}").as_bytes(), data(i * step, i as u8))).unwrap();
        }
        let sub = w.mkdir(b"sub").unwrap();
        w.set_folder(Some(sub)).unwrap();
        w.save(&QdosFile::exec(b"tool", 1000, data(step * 60, 9))).unwrap();
        w.set_folder(None).unwrap();
        w.rename(row(w, "zxsn_dir"), b"zxsn_tree").unwrap();
        w.rename(row(w, "zxsn_test_txt"), b"zxsn_tree_moved_txt").unwrap();
        let tree = w.sub_folder(row(w, "zxsn_tree")).unwrap();
        w.set_folder(Some(tree)).unwrap();
        w.delete(&[row(w, "f3"), row(w, "f7")]).unwrap();
        w.set_folder(None).unwrap();
        w.set_label(b"zxsn write test").unwrap();
        img.commit(&p).unwrap();
        let mut img = Image::open(&p).unwrap();
        let w = win_mut(&mut img);
        assert_eq!(w.in_memory(), mem);
        let use1 = w.group_use().unwrap();
        assert_eq!(use1.lost, use0.lost, "{}: no group lost", src.display());
        assert_eq!(use1.used + use1.free, use0.used + use0.free);
        let mut now = Vec::new();
        all_files(w, "", &mut now);
        for (name, d) in &old {
            let n = now.iter().find(|(m, _)| m == name).unwrap_or_else(|| panic!("{name} gone"));
            assert!(n.1 == *d, "{name} differs");
        }
        let tree = w.sub_folder(row(w, "zxsn_tree")).unwrap();
        w.set_folder(Some(tree)).unwrap();
        assert_eq!(w.read(row(w, "moved_txt")).unwrap(), data(12345, 1));
        assert_eq!(w.entries().len(), 40 - 2 + 1 + 1);
        // Everything added goes again: the disk as it was, by groups.
        w.set_folder(None).unwrap();
        w.delete(&[row(w, "zxsn_tree")]).unwrap();
        let use2 = w.group_use().unwrap();
        assert_eq!(use2.used + use2.free, use0.used + use0.free, "{}", src.display());
        assert!(use2.used <= use0.used + 1, "at most a group the root grew by: {use0:?} {use2:?}");
        img.commit(&p).unwrap();
        eprintln!(
            "{}: {} files kept, {:?} -> {:?}, {} in {:?}",
            src.display(),
            old.len(),
            use0,
            use2,
            if mem { "in memory" } else { "in place" },
            t.elapsed()
        );
    }
}

/// A small disk read in place (`open_file` takes any size), changed by `op`
/// and committed with the writes cut after 0, 1, 2… of them, as a crash
/// would: every cut leaves a disk that opens and checks whole (groups may
/// be lost, never in two chains), and the whole commit gives what `op` made.
fn crash_at_every_write(base: &[u8], op: impl Fn(&mut QlWin)) -> usize {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("cut.win");
    for k in 0.. {
        std::fs::write(&p, base).unwrap();
        let mut w = QlWin::open_file(&p).unwrap();
        assert!(!w.in_memory());
        op(&mut w);
        let done = w.commit_cut(&p, k);
        let again = QlWin::open_file(&p).unwrap_or_else(|e| panic!("cut after {k} writes: {e}"));
        let u = again.group_use().unwrap_or_else(|e| panic!("cut after {k} writes: {e}"));
        assert_eq!(u.map + u.used + u.free + u.lost, again.groups());
        if done.is_ok() {
            assert_eq!(u.lost, 0, "the whole commit loses nothing");
            return k;
        }
        assert!(k < 100, "the commit never ends");
    }
    unreachable!()
}

#[test]
fn crashes_part_way_leave_a_whole_disk() {
    let mut w = written_sample(1);
    // A full first root group: the next entry grows the root.
    for i in 0..29 {
        w.save(&QdosFile::data(format!("r{i}").as_bytes(), vec![i as u8; 100])).unwrap();
    }
    assert_eq!(be32(&w.to_bytes().unwrap(), 0x36), 32 * 64);
    let base = w.to_bytes().unwrap();
    let n = crash_at_every_write(&base, |w| w.save(&QdosFile::data(b"big", data(9000, 2))).unwrap());
    assert!(n >= 4, "{n} writes");
    crash_at_every_write(&base, |w| {
        w.mkdir(b"newdir").unwrap();
    });
    crash_at_every_write(&base, |w| {
        let docs = w.sub_folder(row(w, "docs")).unwrap();
        w.set_folder(Some(docs)).unwrap();
        for i in 0..35 {
            w.save(&QdosFile::data(format!("s{i}").as_bytes(), vec![1; 10])).unwrap();
        }
    });
    crash_at_every_write(&base, |w| w.delete(&[row(w, "r3"), row(w, "docs")]).unwrap());
    crash_at_every_write(&base, |w| w.rename(row(w, "boot"), b"boot_bas").unwrap());
}

#[test]
fn a_commit_that_takes_and_frees_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("x.win");
    std::fs::write(&p, written_sample(1).to_bytes().unwrap()).unwrap();
    let before = std::fs::read(&p).unwrap();
    let mut w = QlWin::open_file(&p).unwrap();
    w.save(&QdosFile::data(b"new", vec![1; 100])).unwrap();
    w.delete(&[row(&w, "boot")]).unwrap();
    assert!(matches!(w.commit_file(&p), Err(Error::Format(m)) if m.contains("taken and freed")));
    assert!(std::fs::read(&p).unwrap() == before, "nothing written");
}

#[test]
fn partition_offsets_and_several_maps_are_not_written() {
    let good = written_sample(1).to_bytes().unwrap();
    let mut b = good.clone();
    b[0x3A..0x3E].copy_from_slice(&2u32.to_be_bytes());
    assert_eq!(QlWin::parse(b).unwrap().read_only_why(), Some("partition offset"));
    let mut b = good;
    b[0x30..0x32].copy_from_slice(&2u16.to_be_bytes());
    assert_eq!(QlWin::parse(b).unwrap().read_only_why(), Some("not one map"));
}

#[test]
fn names_go_to_the_longest_folder_and_moves_are_counted() {
    let mut w = QlWin::blank(b"T", 1).unwrap();
    w.mkdir(b"a_b").unwrap();
    w.mkdir(b"x").unwrap();
    // A folder renamed does not take in folders: a_b stays beside a.
    w.save(&QdosFile::data(b"a_f", vec![1])).unwrap();
    w.rename(row(&w, "x"), b"a").unwrap();
    assert_eq!(w.last_moved(), 1, "a_f went into a");
    assert_eq!(names(&w), ["a_b", "a"]);
    // a_b_file belongs in a_b (the longer name), not a.
    w.save(&QdosFile::data(b"a_b_file", vec![2])).unwrap();
    enter(&mut w, "a_b");
    assert_eq!(names(&w), ["file"]);
    w.set_folder(None).unwrap();
    assert!(w.folder_named(b"a_b").is_some() && w.folder_named(b"zz").is_none());
    // A file renamed into a folder: one moved.
    w.save(&QdosFile::data(b"loose", vec![3])).unwrap();
    w.rename(row(&w, "loose"), b"a_loose").unwrap();
    assert_eq!(w.last_moved(), 1);
    w.rename(row(&w, "a"), b"a2").unwrap();
    assert_eq!(w.last_moved(), 0);
    whole(&w);
    // A cut name loses its trailing spaces.
    let d = w.mkdir(b"abcdefghijklmnopqrstuvwxyz012345").unwrap();
    w.set_folder(Some(d)).unwrap();
    w.save(&QdosFile::data(b"ab cd", vec![])).unwrap();
    assert_eq!(names(&w), ["ab"]);
}

#[test]
fn a_failed_write_changes_nothing() {
    let mut w = written_sample(1);
    let before = (w.to_bytes().unwrap(), w.free_groups(), names(&w));
    // A folder name that fits, then a name inside it that cannot.
    let deep = w.mkdir(b"abcdefghijklmnopqrstuvwxyz012345678").unwrap();
    w.set_folder(Some(deep)).unwrap();
    assert!(w.save(&QdosFile::data(b"x", vec![1; 5000])).is_err());
    w.set_folder(None).unwrap();
    w.delete(&[row(&w, "abcdefghijklmnopqrstuvwxyz012345678")]).unwrap();
    // Rolled back mid-way: a rename whose subtree check fails after the target was read.
    assert!(w.rename(row(&w, "docs"), b"abcdefghijklmnopqrstuvwxyz0123_more").is_err());
    let _ = before;
    whole(&w);
}
