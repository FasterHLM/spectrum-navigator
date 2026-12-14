//! F5 from the PC (or a zip/SD folder) into an image takes image files apart:
//! the files inside a `.scl`, `.tap`, `.trd`… go in, not the whole container.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::scl::Scl;
use zxsn_core::tap::Tap;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn zx(name: &[u8], typ: u8, sectors: u8, fill: u8) -> ZxFile {
    let mut n = name.to_vec();
    n.resize(8, b' ');
    ZxFile { name: n, typ, start: 0x8000, length: sectors as u16 * 256 - 5, sectors, line: None, body: vec![fill; sectors as usize * 256] }
}

fn scl_with(path: &Path, files: &[ZxFile]) {
    let mut s = Scl::new();
    for f in files {
        s.save(f).unwrap();
    }
    fs::write(path, s.to_bytes()).unwrap();
}

fn empty_trd(path: &Path) {
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(path, t.disk.to_bytes()).unwrap();
}

fn go_to(app: &mut App, name: &str) {
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if app.active().items[app.active().cursor].name == name {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("{name} not in panel");
}

/// Left: `src` (PC), right: the TRD `t.trd` in `dst`; cursor on `file` on the left.
fn app_pc_to_trd(src: &Path, dst: &Path, file: &str) -> App {
    let mut app = App::new(src.to_path_buf(), dst.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Image { .. }));
    app.focus = Side::Left;
    go_to(&mut app, file);
    app
}

fn names(img: &Image) -> Vec<String> {
    img.entries().iter().filter(|e| !e.deleted).map(|e| e.name.trim_end().to_string()).collect()
}

#[test]
fn f5_scl_file_puts_its_files_into_trd() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let a = zx(b"alpha", b'C', 2, 0x11);
    let b = zx(b"beta", b'C', 3, 0x22);
    scl_with(&src.path().join("game.scl"), &[a.clone(), b.clone()]);
    empty_trd(&dst.path().join("t.trd"));
    let mut app = app_pc_to_trd(src.path(), dst.path(), "game.scl");
    app.handle(Action::Copy).unwrap();
    assert!(!matches!(app.mode, Mode::Dialog(_)), "no block-size question for an image file");
    let img = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(names(&img), ["alpha", "beta"]);
    // The data is the files' own, with no SCL header inside.
    let cfg = app.cfg.copy;
    let f = img.load(0, &cfg).unwrap();
    assert_eq!(&f.body[..a.length as usize], &a.body[..a.length as usize]);
    assert!(!f.body.windows(8).any(|w| w == b"SINCLAIR"));
    let g = img.load(1, &cfg).unwrap();
    assert_eq!(&g.body[..b.length as usize], &b.body[..b.length as usize]);
}

#[test]
fn alt_f5_keeps_the_scl_file_whole() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    scl_with(&src.path().join("game.scl"), &[zx(b"alpha", b'C', 2, 0x11)]);
    empty_trd(&dst.path().join("t.trd"));
    let mut app = app_pc_to_trd(src.path(), dst.path(), "game.scl");
    app.handle(Action::CopyRaw).unwrap();
    // A plain file into TR-DOS asks the block size; take the default.
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    let img = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(names(&img), ["game"]);
    let f = img.load(0, &app.cfg.copy).unwrap();
    assert!(f.body.starts_with(b"SINCLAIR"));
}

#[test]
fn f5_tap_file_puts_its_files_into_trd() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let mut t = Tap::new();
    t.save(&zx(b"tapcode", b'C', 1, 0x33)).unwrap();
    fs::write(src.path().join("prog.tap"), t.to_bytes()).unwrap();
    empty_trd(&dst.path().join("t.trd"));
    let mut app = app_pc_to_trd(src.path(), dst.path(), "prog.tap");
    app.handle(Action::Copy).unwrap();
    let img = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(names(&img), ["tapcode"]);
}

#[test]
fn a_bin_file_named_like_an_image_but_not_one_is_copied_whole() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("fake.scl"), vec![0x5Au8; 300]).unwrap();
    empty_trd(&dst.path().join("t.trd"));
    let mut app = app_pc_to_trd(src.path(), dst.path(), "fake.scl");
    app.handle(Action::Copy).unwrap();
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    let img = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(names(&img), ["fake"]);
}
