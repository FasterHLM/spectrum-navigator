//! Kempston Disk Interface disks (`.kdi`): Enter lists the files with tape-style
//! columns, F3 lists a program as BASIC, F5 copies a file to the PC; F2 makes a
//! blank disk, F5 into it, F4, F6, F8 and Alt+L write the image.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::panel::PanelSource;
use zxsn_core::image::Image;
use zxsn_core::kdi::Kdi;

mod common;

#[path = "../../core/tests/common/kdi_disk.rs"]
mod kdi_disk;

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
    fs::write(d.join("t.kdi"), kdi_disk::sample().0).unwrap();
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, "t.kdi");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Kdi(_), .. }));
    app
}

#[test]
fn lists_and_views() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    let s = render(&app, 100, 25);
    for want in ["AUTO", "code", "across", "32,768", "Length"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    go_to(&mut app, "AUTO");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let v = render(&app, 100, 25);
    assert!(v.contains("REM"), "{v}");
}

#[test]
fn copies_to_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    go_to(&mut app, "across");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(app.last_error, None);
    let out = pc.path().join("across.$c!");
    assert_eq!(fs::read(out).unwrap(), kdi_disk::sample().2);
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn kdi(path: &Path) -> Kdi {
    match Image::open(path).unwrap() {
        Image::Kdi(k) => k,
        _ => panic!("not a KDI disk"),
    }
}

#[test]
fn f2_makes_a_blank_disk() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    common::pick_format(&mut app, "KDI", "");
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal, "{:?}", app.last_error);
    let k = kdi(&d.path().join("games.kdi"));
    assert_eq!((k.label().as_str(), k.entries().len(), k.free_blocks()), ("games", 0, 795));
    assert_eq!(fs::metadata(d.path().join("games.kdi")).unwrap().len(), 256 + 160 * 5376);
}

#[test]
fn copy_between_disks_delete_rename_params_label() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.kdi"), kdi_disk::sample().0).unwrap();
    fs::write(d.path().join("b.kdi"), Kdi::blank(b"B").unwrap().to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.kdi");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "b.kdi");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let path = d.path().join("b.kdi");
    let k = kdi(&path);
    let (_, code, across) = kdi_disk::sample();
    assert_eq!(k.entries().len(), 3);
    assert_eq!((k.load(1).unwrap().data, k.load(2).unwrap().data), (code, across));
    assert_eq!((k.entries()[0].kind, k.entries()[0].param1), (0, 10));
    // The right panel is where the copy went: work on it.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "code");
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(kdi(&path).entries()[1].param1, 40000);
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "screen");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(kdi(&path).entries().iter().any(|e| e.display_name() == "screen"));
    app.handle(Action::Label).unwrap();
    type_text(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    assert_eq!(kdi(&path).label(), "GAMES");
    let free = kdi(&path).free_blocks();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let k = kdi(&path);
    assert_eq!(k.entries().len(), 2);
    assert_eq!(k.free_blocks(), free + 6);
    // Nothing is left to move: Compact is a no-op, the disk is dense.
    app.handle(Action::Compact).unwrap();
    assert_eq!(app.last_error, None);
}
