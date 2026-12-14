//! After F5 / F6 the rows that were copied lose their mark, and only those: what was
//! not copied (cancelled, failed, skipped) stays marked, so F5 again takes the rest.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Mode, Side};
use zxsn::progress::{Progress, ProgressCtx};
use zxsn_core::sd;

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn mark(app: &mut App, names: &[&str]) {
    for n in names {
        go_to(app, n);
        let at = app.active().cursor;
        app.active_mut().toggle_mark_at(at);
    }
}

fn marked(p: &zxsn::panel::Panel) -> Vec<String> {
    p.marked.iter().map(|&i| p.items[i].name.clone()).collect()
}

fn cancel_when(app: &mut App, at: impl Fn(&Progress) -> bool + Send + Sync + 'static) {
    let pg = ProgressCtx::new();
    pg.watch(at);
    app.progress = pg;
}

fn write(dir: &Path, name: &str, n: usize) {
    fs::write(dir.join(name), vec![1u8; n]).unwrap();
}

fn pc_app(src: &Path, dst: &Path) -> App {
    App::new(src.to_path_buf(), dst.to_path_buf()).unwrap()
}

#[test]
fn copied_files_lose_their_marks() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for n in ["a.bin", "b.bin", "c.bin"] {
        write(src.path(), n, 100);
    }
    let mut app = pc_app(src.path(), dst.path());
    mark(&mut app, &["a.bin", "b.bin"]);
    app.handle(Action::Copy).unwrap();
    assert_eq!(marked(&app.left), Vec::<String>::new());
    assert!(dst.path().join("a.bin").exists() && dst.path().join("b.bin").exists());
}

#[test]
fn cancelled_copy_keeps_the_marks_of_the_rest() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(src.path(), "a.bin", 1000);
    write(src.path(), "b.bin", 300_000);
    write(src.path(), "c.bin", 1000);
    let mut app = pc_app(src.path(), dst.path());
    mark(&mut app, &["a.bin", "b.bin", "c.bin"]);
    cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    assert!(app.handle(Action::Copy).is_err());
    assert_eq!(marked(&app.left), ["b.bin", "c.bin"]);
    // F5 again takes exactly the rest.
    app.progress = ProgressCtx::new();
    app.handle(Action::Copy).unwrap();
    assert_eq!(marked(&app.left), Vec::<String>::new());
    assert!(dst.path().join("c.bin").exists());
}

#[test]
fn cancelled_move_keeps_the_marks_of_the_rest() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(src.path(), "a.bin", 1000);
    write(src.path(), "b.bin", 300_000);
    sd::create_image(&dst.path().join("t.img"), 32).unwrap();
    let mut app = pc_app(src.path(), dst.path());
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark(&mut app, &["a.bin", "b.bin"]);
    app.handle(Action::Move).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    assert!(app.handle(Action::Enter).is_err());
    assert!(!src.path().join("a.bin").exists() && src.path().join("b.bin").exists());
    assert_eq!(marked(&app.left), ["b.bin"]);
}

#[test]
fn cancelled_copy_into_sd_keeps_the_marks_of_the_rest() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(src.path(), "a.bin", 1000);
    write(src.path(), "b.bin", 300_000);
    write(src.path(), "c.bin", 1000);
    sd::create_image(&dst.path().join("t.img"), 32).unwrap();
    let mut app = pc_app(src.path(), dst.path());
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark(&mut app, &["a.bin", "b.bin", "c.bin"]);
    cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    assert!(app.handle(Action::Copy).is_err());
    assert_eq!(marked(&app.left), ["b.bin", "c.bin"]);
}

#[test]
fn copy_from_sd_cancelled_keeps_the_marks_of_the_rest() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let img = src.path().join("t.img");
    sd::create_image(&img, 32).unwrap();
    let mut w = sd::SdWriter::open(&img, None).unwrap();
    for (n, len) in [("a.bin", 1000), ("b.bin", 300_000), ("c.bin", 1000)] {
        w.write_new(n, &vec![2u8; len], std::time::SystemTime::now()).unwrap();
    }
    w.close().unwrap();
    let mut app = pc_app(src.path(), dst.path());
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    mark(&mut app, &["a.bin", "b.bin", "c.bin"]);
    cancel_when(&mut app, |p| p.name == "b.bin" && p.file_done > 0);
    assert!(app.handle(Action::Copy).is_err());
    assert_eq!(marked(&app.left), ["b.bin", "c.bin"]);
}

#[test]
fn pc_folder_copied_into_sd_loses_its_mark() {
    let (src, dst) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::create_dir(src.path().join("d")).unwrap();
    write(&src.path().join("d"), "x.bin", 10);
    write(src.path(), "f.bin", 10);
    sd::create_image(&dst.path().join("t.img"), 32).unwrap();
    let mut app = pc_app(src.path(), dst.path());
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark(&mut app, &["d", "f.bin"]);
    app.handle(Action::Copy).unwrap();
    assert_eq!(marked(&app.left), Vec::<String>::new());
}
