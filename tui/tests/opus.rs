//! Opus Discovery disks (`.opd`): Enter lists the files with tape-style columns,
//! F3 lists a program as BASIC, F5 copies a file to the PC; F2 makes a new disk,
//! F5 into it and F8 write the image.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::panel::PanelSource;
use zxsn_core::image::Image;

mod common;
#[path = "../../core/tests/common/opus_disk.rs"]
mod opus_disk;
use opus_disk::disk;

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn render(app: &App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn opened(d: &Path, pc: &Path) -> App {
    fs::write(d.join("t.opd"), disk()).unwrap();
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, "t.opd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Opus(_), .. }));
    app
}

#[test]
fn lists_and_views() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    let s = render(&app, 100, 25);
    for want in ["hello", "code", "nums", "32,768", "Length",] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    go_to(&mut app, "hello");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let v = render(&app, 100, 25);
    assert!(v.contains("LET a=1") || v.contains("a=1"), "{v}");
}

#[test]
fn copies_to_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    go_to(&mut app, "code");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(app.last_error, None);
    let out = pc.path().join("code.$c!");
    assert_eq!(fs::read(out).unwrap(), (0..300).map(|i| i as u8).collect::<Vec<_>>());
}

#[test]
fn new_disk_takes_files_and_deletes() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    common::pick_format(&mut app, "OPD", "");
    app.handle(Action::Enter).unwrap();
    for c in "n".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    // The size window: 40x1, 80x1, 80x2.
    app.handle(Action::Right).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let p = d.path().join("n.opd");
    assert_eq!(fs::metadata(&p).unwrap().len(), 368640);
    let o = zxsn_core::opus::Opus::parse(fs::read(&p).unwrap()).unwrap();
    assert_eq!((o.tracks(), o.sides(), o.label().as_str()), (80, 1, "n"));
    // Open it, put a file in with the image API and see the panel list it.
    let mut img = Image::from_bytes(fs::read(&p).unwrap(), "opd").unwrap();
    let t = zxsn_core::transfer::Transfer::Opus(zxsn_core::opus::OpusFile {
        name: *b"code      ",
        kind: 3,
        param1: 0x8000,
        param2: 0,
        data: vec![1, 2, 3],
    });
    img.save_transfer(&t).unwrap();
    fs::write(&p, img.to_bytes()).unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "n.opd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "code");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let o = zxsn_core::opus::Opus::parse(fs::read(&p).unwrap()).unwrap();
    assert!(o.entries().is_empty(), "{:?}", app.last_error);
}
