//! IS-DOS disks (FDI): Enter lists the files with folders as folders, F3 views
//! a file, F5 copies files and folders out to the PC as raw bytes; nothing is
//! written into the disk.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn::viewer::Viewer;
use zxsn_core::image::Image;

#[path = "../../core/tests/common/isdos_disk.rs"]
mod isdos_disk;
use isdos_disk::{pattern, sample};

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().skip(1).map(|i| i.name.trim_end().to_string()).collect()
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

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
}

fn opened(d: &Path, pc: &Path) -> App {
    fs::write(d.join("is.fdi"), sample().fdi()).unwrap();
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, "is.fdi");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Isdos(_), .. }));
    app
}

#[test]
fn enter_lists_files_and_folders() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    assert_eq!(names(&app), ["HELLO.TXT", "CODE.COM", "FRAG.TXT", "SUB", "BAD.BIN"]);
    let s = render(&app, 100, 25);
    for want in ["Name.Ext", "SUB-DIR", "24000", "Files: 4, folders: 1", "[read-only]"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    go_to(&mut app, "SUB");
    app.handle(Action::Enter).unwrap();
    // A folder first, as in any panel with folders.
    assert_eq!(names(&app), ["DEEP", "INNER.BIN", "ТЕСТ.TXT"]);
    assert!(render(&app, 100, 25).contains("is.fdi/SUB/"));
    // Up through `..` comes back to the row of the folder.
    app.handle(Action::Parent).unwrap();
    assert!(names(&app).contains(&"HELLO.TXT".to_string()));
    assert_eq!(app.active().current().unwrap().name.trim_end(), "SUB");
}

#[test]
fn f3_views_a_file_whole_even_when_fragmented() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    go_to(&mut app, "FRAG.TXT");
    app.handle(Action::View).unwrap();
    let mut want = pattern(3, 512);
    want.extend(pattern(4, 88));
    assert_eq!(viewer(&app).data(), &want[..]);
}

#[test]
fn files_and_folders_copy_to_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut app = opened(d.path(), pc.path());
    go_to(&mut app, "HELLO.TXT");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("HELLO.TXT")).unwrap(), pattern(1, 300));
    go_to(&mut app, "CODE.COM");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("CODE.COM")).unwrap(), pattern(2, 100));
    go_to(&mut app, "SUB");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("SUB").join("INNER.BIN")).unwrap(), b"0123456789");
    assert_eq!(fs::read(pc.path().join("SUB").join("ТЕСТ.TXT")).unwrap(), b"hello");
    assert_eq!(fs::read(pc.path().join("SUB").join("DEEP").join("Z.BIN")).unwrap(), b"zzz");
}

#[test]
fn nothing_is_written_into_the_disk() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    fs::write(d.path().join("is.fdi"), sample().fdi()).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "is.fdi");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "HELLO.TXT");
    app.handle(Action::Delete).unwrap();
    let r = match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    };
    assert_eq!(r.unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(d.path().join("is.fdi")).unwrap(), sample().fdi());
}

/// The date column is whole in a half-screen panel at 80 and 90 columns
/// (the columns spread over the panel; the date is not cut).
#[test]
fn the_date_is_shown_whole() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let app = opened(d.path(), pc.path());
    for w in [80, 90, 120] {
        let s = render(&app, w, 25);
        assert!(s.contains("22.02.06") && !s.contains("22.02}"), "{w}:\n{s}");
    }
}
