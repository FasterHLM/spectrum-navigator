//! Copying from an open tape: a header row stands for its file (the data block
//! after it); a header and its data block picked together copy once, in order.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::tap::Tap;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn zx(name: &[u8], sectors: u8, fill: u8) -> ZxFile {
    let mut n = name.to_vec();
    n.resize(8, b' ');
    ZxFile { name: n, typ: b'C', start: 0x8000, length: sectors as u16 * 256 - 5, sectors, line: None, body: vec![fill; sectors as usize * 256] }
}

fn setup(dir: &Path) {
    let mut t = Tap::new();
    t.save(&zx(b"first", 1, 1)).unwrap();
    t.save(&zx(b"second", 2, 2)).unwrap();
    t.save(&zx(b"third", 1, 3)).unwrap();
    fs::write(dir.join("t.tap"), t.to_bytes()).unwrap();
    let d = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(dir.join("d.trd"), d.disk.to_bytes()).unwrap();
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

/// Left: the tape, right: the TRD.
fn app(dir: &Path) -> App {
    let mut app = App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "d.trd");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "t.tap");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    app
}

fn trd_names(dir: &Path) -> Vec<String> {
    let img = Image::open(&dir.join("d.trd")).unwrap();
    img.entries().iter().filter(|e| !e.deleted).map(|e| e.name.trim_end().to_string()).collect()
}

#[test]
fn all_tape_rows_copy_each_file_once_in_order() {
    let d = tempfile::tempdir().unwrap();
    setup(d.path());
    let mut app = app(d.path());
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Copy).unwrap();
    assert!(!matches!(app.mode, Mode::Dialog(_)));
    assert_eq!(trd_names(d.path()), ["first", "second", "third"]);
}

#[test]
fn header_row_alone_copies_its_file() {
    let d = tempfile::tempdir().unwrap();
    setup(d.path());
    let mut app = app(d.path());
    go_to(&mut app, "second");
    app.handle(Action::Copy).unwrap();
    assert_eq!(trd_names(d.path()), ["second"]);
    let img = Image::open(&d.path().join("d.trd")).unwrap();
    let f = img.load(0, &app.cfg.copy).unwrap();
    assert_eq!(f.length, 2 * 256 - 5);
    assert!(f.body[..f.length as usize].iter().all(|&b| b == 2));
}

#[test]
fn move_from_tape_takes_header_and_data() {
    let d = tempfile::tempdir().unwrap();
    setup(d.path());
    let mut app = app(d.path());
    go_to(&mut app, "first");
    app.handle(Action::Move).unwrap(); // F6: move to the other panel
    app.handle(Action::Enter).unwrap(); // confirm
    assert_eq!(trd_names(d.path()), ["first"]);
    let tap = Image::open(&d.path().join("t.tap")).unwrap();
    // second and third: two blocks each are left.
    assert_eq!(tap.entries().len(), 4);
}
