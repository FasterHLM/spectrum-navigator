use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::config::Config;
use zxsn::dialog::Dialog;
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::zip::ZipArchive;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn write_trd(path: &Path) {
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    let f = ZxFile { name: b"hello".to_vec(), typ: b'C', start: 0x6000, length: 300, sectors: 2, line: None, body: vec![7; 512] };
    t.save(&f).unwrap();
    fs::write(path, t.disk.to_bytes()).unwrap();
}

/// A directory with a sub-directory, two plain files and a TRD image.
fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("subdir")).unwrap();
    fs::write(d.path().join("a.txt"), b"hello").unwrap();
    fs::write(d.path().join("b.bin"), vec![0u8; 1234]).unwrap();
    write_trd(&d.path().join("game.trd"));
    d
}

fn many(n: usize) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for i in 0..n {
        fs::write(d.path().join(format!("f{i:03}.txt")), b"x").unwrap();
    }
    d
}

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn term(w: u16, h: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(w, h)).unwrap()
}

fn draw(t: &mut Terminal<TestBackend>, app: &App) {
    t.draw(|f| app.draw(f)).unwrap();
}

fn ev(kind: MouseKind, col: u16, row: u16) -> MouseEvent {
    MouseEvent { kind, col, row }
}

fn click(app: &mut App, col: u16, row: u16) {
    app.mouse(ev(MouseKind::Click, col, row)).unwrap();
}

/// Column of `s` in row `y` of the screen.
fn col_of(t: &Terminal<TestBackend>, y: u16, s: &str) -> u16 {
    let row: Vec<String> = {
        let buf = t.backend().buffer();
        (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect()
    };
    let joined: String = row.concat();
    let byte = joined.find(s).unwrap_or_else(|| panic!("{s} not in row {y}: {joined}"));
    joined[..byte].chars().count() as u16
}

fn pos(p: &zxsn::panel::Panel, name: &str) -> usize {
    p.items.iter().position(|i| i.name == name).unwrap()
}

// 80x25: left panel x 0..40, right 40..80, file rows y 2..21, info y 22, status y 24.

#[test]
fn click_moves_cursor_and_focus() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    click(&mut app, 45, 4);
    assert_eq!(app.focus, Side::Right);
    assert_eq!(app.right.cursor, 2);
    assert_eq!(app.left.cursor, 0);
    draw(&mut t, &app);
    click(&mut app, 5, 3);
    assert_eq!(app.focus, Side::Left);
    assert_eq!(app.left.cursor, 1);
    assert_eq!(app.right.cursor, 2);
}

#[test]
fn double_click_enters_dir_and_image() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let sub = pos(&app.left, "subdir") as u16;
    app.mouse(ev(MouseKind::DoubleClick, 5, 2 + sub)).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { dir } if dir.ends_with("subdir")));
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::DoubleClick, 5, 2)).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { dir } if dir == d.path()));
    draw(&mut t, &app);
    let trd = pos(&app.left, "game.trd") as u16;
    app.mouse(ev(MouseKind::DoubleClick, 5, 2 + trd)).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
}

#[test]
fn right_click_toggles_mark() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::RightClick, 45, 4)).unwrap();
    assert_eq!(app.focus, Side::Right);
    assert!(app.right.marked.contains(&2));
    assert_eq!(app.right.cursor, 0);
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::RightClick, 45, 4)).unwrap();
    assert!(app.right.marked.is_empty());
    assert_eq!(app.right.cursor, 0);
    // `..` cannot be marked.
    app.mouse(ev(MouseKind::RightClick, 45, 2)).unwrap();
    assert!(app.right.marked.is_empty());
}

#[test]
fn wheel_scrolls() {
    let d = many(50);
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::Wheel(-1), 10, 10)).unwrap();
    assert_eq!(app.left.cursor, 3);
    app.mouse(ev(MouseKind::Wheel(-2), 10, 10)).unwrap();
    assert_eq!(app.left.cursor, 9);
    app.mouse(ev(MouseKind::Wheel(1), 10, 10)).unwrap();
    assert_eq!(app.left.cursor, 6);
    app.mouse(ev(MouseKind::Wheel(5), 10, 10)).unwrap();
    assert_eq!(app.left.cursor, 0);
    // Wheeling the inactive panel focuses it, as a click does.
    assert_eq!(app.focus, Side::Left);
    app.mouse(ev(MouseKind::Wheel(-1), 60, 10)).unwrap();
    assert_eq!(app.focus, Side::Right);
    assert_eq!(app.right.cursor, 3);
    assert_eq!(app.left.cursor, 0);
}

#[test]
fn click_outside_rows_is_noop() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let n = app.right.items.len() as u16;
    // Frame, column header, below the last file, separator, info line, bottom frame, right border.
    for (x, y) in [(40, 0), (40, 5), (50, 1), (50, 2 + n), (50, 20), (50, 21), (50, 22), (50, 23), (79, 4), (60, 0)] {
        click(&mut app, x, y);
        app.mouse(ev(MouseKind::RightClick, x, y)).unwrap();
        app.mouse(ev(MouseKind::DoubleClick, x, y)).unwrap();
        assert_eq!(app.focus, Side::Left, "at {x},{y}");
        assert_eq!(app.right.cursor, 0, "at {x},{y}");
        assert!(app.right.marked.is_empty(), "at {x},{y}");
        assert!(matches!(app.mode, Mode::Normal));
        assert!(matches!(&app.right.source, PanelSource::Pc { dir } if dir == d.path()));
    }
    // Off the screen.
    click(&mut app, 500, 500);
    assert_eq!(app.focus, Side::Left);
}

#[test]
fn click_second_column() {
    let d = many(150);
    let mut app = app_in(d.path());
    let mut t = term(200, 60);
    draw(&mut t, &app);
    assert_eq!(app.right.page(), (56, 2));
    // Right panel x 100..200; second column starts at 100 + 1 + 49.
    click(&mut app, 152, 2);
    assert_eq!(app.focus, Side::Right);
    assert_eq!(app.right.cursor, 56);
    // The column separator is not a row.
    draw(&mut t, &app);
    click(&mut app, 149, 3);
    assert_eq!(app.right.cursor, 56);
    // With the view scrolled.
    app.handle(Action::End).unwrap();
    draw(&mut t, &app);
    let top = app.right.top;
    assert!(top > 0);
    click(&mut app, 152, 2);
    assert_eq!(app.right.cursor, top + 56);
    draw(&mut t, &app);
    click(&mut app, 110, 3);
    assert_eq!(app.right.cursor, top + 1);
}

#[test]
fn keybar_click_runs_command() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let a = pos(&app.left, "a.txt") as u16;
    click(&mut app, 5, 2 + a);
    draw(&mut t, &app);
    let f8 = col_of(&t, 24, "8Delete");
    click(&mut app, f8 + 1, 24);
    assert!(matches!(app.mode, Mode::Dialog(Dialog::Confirm { .. })));
    app.handle(Action::Cancel).unwrap();
    draw(&mut t, &app);
    // F2: the new image list.
    click(&mut app, col_of(&t, 24, "2NewImg") + 2, 24);
    assert!(matches!(app.mode, Mode::Dialog(Dialog::List { .. })));
    app.handle(Action::Cancel).unwrap();
    draw(&mut t, &app);
    // F10: the menu, not out of the program.
    let menu = col_of(&t, 24, "10Menu");
    click(&mut app, menu, 24);
    assert!(matches!(app.mode, Mode::Menu(_)), "{:?}", app.mode);
    assert!(!app.quit);
}

#[test]
fn keybar_uses_key_table() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.cfg.keys.insert("f2".into(), Action::Help);
    let mut t = term(80, 25);
    draw(&mut t, &app);
    click(&mut app, col_of(&t, 24, "2Help") + 2, 24);
    assert!(!app.quit);
    assert!(matches!(app.mode, Mode::Help(_)));
}

#[test]
fn dialog_click_buttons_and_fields() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let a = pos(&app.left, "a.txt") as u16;
    click(&mut app, 5, 2 + a);
    app.handle(Action::RenameOnly).unwrap();
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    draw(&mut t, &app);
    click(&mut app, g.cancel.x + 1, g.cancel.y);
    assert!(matches!(app.mode, Mode::Normal));

    // Two fields: the second window of a new TRD on a PC panel (F2).
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Enter).unwrap();
    for c in "n".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    assert_eq!(g.fields.len(), 2);
    draw(&mut t, &app);
    // Outside the dialog and on the label: nothing.
    click(&mut app, 1, 1);
    click(&mut app, g.frame.x + 2, g.fields[1].y);
    let Mode::Dialog(Dialog::Input { focus, .. }) = &app.mode else { panic!("dialog closed") };
    assert_eq!(*focus, 0);
    click(&mut app, g.fields[1].x + 1, g.fields[1].y);
    let Mode::Dialog(Dialog::Input { focus, .. }) = &app.mode else { panic!("dialog closed") };
    assert_eq!(*focus, 1);
    app.handle(Action::Cancel).unwrap();

    // Enter - OK accepts.
    app.handle(Action::MkDir).unwrap();
    for c in "newdir".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    draw(&mut t, &app);
    click(&mut app, g.accept.x + g.accept.width - 1, g.accept.y);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(d.path().join("newdir").is_dir());

    // Confirm: Enter - Yes / Esc - No.
    let mut app = app_in(d.path());
    draw(&mut t, &app);
    let y = 2 + pos(&app.left, "a.txt") as u16;
    click(&mut app, 5, y);
    app.handle(Action::Delete).unwrap();
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    draw(&mut t, &app);
    click(&mut app, g.cancel.x, g.cancel.y);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(d.path().join("a.txt").exists());
    app.handle(Action::Delete).unwrap();
    draw(&mut t, &app);
    click(&mut app, g.accept.x, g.accept.y);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(!d.path().join("a.txt").exists());
}

#[test]
fn viewer_wheel_scrolls() {
    let d = tempfile::tempdir().unwrap();
    let text: String = (0..200).map(|i| format!("line {i}\n")).collect();
    fs::write(d.path().join("long.txt"), text).unwrap();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let y = 2 + pos(&app.left, "long.txt") as u16;
    click(&mut app, 5, y);
    app.handle(Action::View).unwrap();
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::Wheel(-1), 10, 10)).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("no viewer") };
    assert_eq!(v.scroll, 3);
    app.mouse(ev(MouseKind::Wheel(-2), 10, 10)).unwrap();
    app.mouse(ev(MouseKind::Wheel(1), 10, 10)).unwrap();
    // Clicks do nothing in the viewer.
    click(&mut app, 10, 10);
    let Mode::Viewer(v) = &app.mode else { panic!("no viewer") };
    assert_eq!(v.scroll, 6);
}

#[test]
fn help_wheel_scrolls() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    app.handle(Action::Help).unwrap();
    draw(&mut t, &app);
    app.mouse(ev(MouseKind::Wheel(-1), 40, 12)).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.scroll == 3));
}

#[test]
fn mouse_ignored_when_too_small() {
    let d = fixture();
    let mut app = app_in(d.path());
    // Nothing drawn yet.
    click(&mut app, 45, 4);
    assert_eq!(app.focus, Side::Left);
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let mut small = term(79, 24);
    draw(&mut small, &app);
    for y in 0..30 {
        for x in (0..90).step_by(3) {
            for kind in [MouseKind::Click, MouseKind::DoubleClick, MouseKind::RightClick, MouseKind::Wheel(-1)] {
                app.mouse(ev(kind, x, y)).unwrap();
            }
        }
    }
    assert_eq!(app.focus, Side::Left);
    assert_eq!((app.left.cursor, app.right.cursor), (0, 0));
    assert!(app.left.marked.is_empty() && app.right.marked.is_empty());
    assert!(matches!(app.mode, Mode::Normal));
    assert!(!app.quit);
    for (w, h) in [(80, 24), (79, 25), (0, 0)] {
        draw(&mut term(w, h), &app);
        click(&mut app, 45, 4);
        assert_eq!(app.focus, Side::Left);
    }
}

/// The text of `r` (one row) in `buf`.
fn text_at(buf: &Buffer, r: Rect) -> String {
    (r.x..r.x + r.width).map(|x| buf[(x, r.y)].symbol().to_string()).collect()
}

#[test]
fn dialog_geometry_matches_draw() {
    let d = fixture();
    // The right panel in another folder: F6 has somewhere to move to.
    let mut app = App::new(d.path().to_path_buf(), d.path().join("subdir")).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let y = 2 + pos(&app.left, "a.txt") as u16;
    click(&mut app, 5, y);
    for (w, h) in [(80, 25), (200, 60)] {
        for a in [Action::Move, Action::RenameOnly, Action::MkDir, Action::Delete] {
            app.handle(a).unwrap();
            let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog for {a:?}") };
            let area = Rect::new(0, 0, w, h);
            let g = dlg.geometry(area);
            let mut buf = Buffer::empty(area);
            dlg.draw(&mut buf, area);
            assert_eq!(text_at(&buf, Rect::new(g.frame.x, g.frame.y, 1, 1)), "╔");
            let br = g.frame.x + g.frame.width - 1;
            assert_eq!(text_at(&buf, Rect::new(br, g.frame.y + g.frame.height - 1, 1, 1)), "╝");
            match dlg {
                Dialog::List { items, .. } => assert_eq!(g.rows.len(), items.len()),
                Dialog::Confirm { .. } => {
                    assert!(g.fields.is_empty());
                    assert_eq!(text_at(&buf, g.accept), "Enter - Yes");
                    assert_eq!(text_at(&buf, g.cancel), "Esc - No");
                }
                Dialog::Input { fields, .. } => {
                    assert_eq!(text_at(&buf, g.accept), "Enter - OK");
                    assert_eq!(text_at(&buf, g.cancel), "Esc - Cancel");
                    assert_eq!(g.fields.len(), fields.len());
                    for (f, r) in fields.iter().zip(&g.fields) {
                        let shown = text_at(&buf, *r);
                        // A long text (F6: the other panel's path) shows its end.
                        assert!(f.text.ends_with(shown.trim_end()), "{a:?}: {shown:?} vs {:?}", f.text);
                        assert!(f.text.is_empty() || !shown.trim().is_empty(), "{a:?}: field drawn empty");
                        // The label ends right before the field; the field ends inside the frame.
                        assert_eq!(text_at(&buf, Rect::new(r.x - 1, r.y, 1, 1)), " ");
                        assert!(r.x + r.width < br);
                        for x in r.x..r.x + r.width {
                            assert_eq!(buf[(x, r.y)].bg, zxsn::theme::dialog_input().bg.unwrap(), "{a:?} at {x}");
                        }
                        assert_ne!(buf[(r.x - 1, r.y)].bg, zxsn::theme::dialog_input().bg.unwrap());
                    }
                }
                Dialog::Choice { .. } => unreachable!("no choice dialog opens from a key"),
            }
            app.handle(Action::Cancel).unwrap();
        }
    }
}

#[test]
fn resolver_reset_drops_esc_prefix() {
    let cfg = Config::default();
    let mut keys = KeyResolver::new();
    let now = Instant::now();
    let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
    assert_eq!(keys.feed(key(KeyCode::Esc), &cfg, Ctx::Panel, now), None);
    keys.reset();
    // Without the prefix `5` is a plain character, not F5.
    assert_eq!(keys.feed(key(KeyCode::Char('5')), &cfg, Ctx::Panel, now), Some(Action::Char('5')));
    assert_eq!(keys.feed(key(KeyCode::Esc), &cfg, Ctx::Panel, now), None);
    assert_eq!(keys.feed(key(KeyCode::Char('5')), &cfg, Ctx::Panel, now), Some(Action::Copy));
}

// ---------------------------------------------------------------- drag and drop

mod common;

fn zx(name: &[u8], typ: u8, sectors: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 0x6000,
        length: sectors as u16 * 256 - 10,
        sectors,
        line: None,
        body: vec![7; sectors as usize * 256],
    }
}

fn hob_file(dir: &Path, name: &str, f: &ZxFile) {
    let mut d = zxsn_core::hobeta::header(f).to_vec();
    d.extend_from_slice(&f.body);
    fs::write(dir.join(name), d).unwrap();
}

fn trd_bytes(files: &[ZxFile]) -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    t.disk.to_bytes()
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn marked_names(p: &zxsn::panel::Panel) -> Vec<String> {
    p.marked.iter().map(|&i| p.items[i].name.clone()).collect()
}

fn image_names(img: &Image) -> Vec<String> {
    img.entries().iter().map(|e| e.name.trim_end().to_string()).collect()
}

/// Opens `name` (an image or zip) in the right panel; focus goes back left.
fn open_right(app: &mut App, name: &str) {
    app.focus = Side::Right;
    let i = pos(&app.right, name);
    app.right.move_to(i);
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
}

fn zip_read(zip: &Path, name: &str) -> Vec<u8> {
    let z = ZipArchive::open(zip).unwrap();
    let e = z.entries.iter().find(|e| e.name == name).unwrap();
    z.read_entry(e.index).unwrap()
}

/// Cell of `name` in the left panel (80x25, nothing scrolled).
fn left_row(app: &App, name: &str) -> (u16, u16) {
    (5, 2 + pos(&app.left, name) as u16)
}

#[test]
fn drag_copies_marked_or_single() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    for n in ["x1.txt", "x2.txt", "x3.txt"] {
        fs::write(src.path().join(n), n).unwrap();
    }
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let (i1, i2) = (pos(&app.left, "x1.txt"), pos(&app.left, "x2.txt"));
    app.left.toggle_mark_at(i1);
    app.left.toggle_mark_at(i2);
    let cursor = app.left.cursor;
    app.drag(left_row(&app, "x1.txt"), (50, 10)).unwrap();
    assert_eq!(names_in(dst.path()), ["x1.txt", "x2.txt"]);
    assert_eq!(marked_names(&app.left), ["x1.txt", "x2.txt"]);
    assert_eq!(app.left.cursor, cursor);
    assert!(app.right.items.iter().any(|i| i.name == "x2.txt"), "target refreshed");
    draw(&mut t, &app);
    app.drag(left_row(&app, "x3.txt"), (60, 3)).unwrap();
    assert_eq!(names_in(dst.path()), ["x1.txt", "x2.txt", "x3.txt"]);
    assert_eq!(fs::read(dst.path().join("x3.txt")).unwrap(), b"x3.txt");
    assert_eq!(marked_names(&app.left), ["x1.txt", "x2.txt"]);
    assert_eq!(app.left.cursor, cursor);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn drag_same_panel_noop() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("x1.txt"), b"1").unwrap();
    fs::write(dst.path().join("y1.txt"), b"1").unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let from = left_row(&app, "x1.txt");
    // Same panel, the status line, off the screen.
    for to in [(20, 10), (5, 2), (10, 24), (50, 24), (500, 500)] {
        app.drag(from, to).unwrap();
    }
    let y = 2 + pos(&app.right, "y1.txt") as u16;
    app.drag((50, y), (60, 5)).unwrap();
    assert_eq!(names_in(src.path()), ["x1.txt"]);
    assert_eq!(names_in(dst.path()), ["y1.txt"]);
    assert_eq!(app.left.cursor, 0);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn drag_from_parent_row_noop() {
    let top = tempfile::tempdir().unwrap();
    let src = top.path().join("src");
    let dst = tempfile::tempdir().unwrap();
    fs::create_dir(&src).unwrap();
    fs::write(src.join("x1.txt"), b"1").unwrap();
    let mut app = App::new(src.clone(), dst.path().to_path_buf()).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert!(app.left.items[0].is_parent());
    let x = pos(&app.left, "x1.txt");
    app.left.toggle_mark_at(x);
    // `..`, the column header, the frame, below the last file.
    for from in [(5, 2), (5, 1), (0, 5), (5, 10)] {
        app.drag(from, (50, 10)).unwrap();
    }
    assert!(names_in(dst.path()).is_empty());
    // Last drawn below 80x25: ignored.
    draw(&mut term(79, 24), &app);
    app.drag((5, 3), (50, 10)).unwrap();
    assert!(names_in(dst.path()).is_empty());
}

#[test]
fn drag_pc_to_trd_and_back() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "p.$c", &zx(b"pcfile", b'C', 2));
    let trd = dst.path().join("t.trd");
    fs::write(&trd, trd_bytes(&[zx(b"inside", b'C', 3)])).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    open_right(&mut app, "t.trd");
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.drag(left_row(&app, "p.$c"), (50, 10)).unwrap();
    assert!(matches!(app.mode, Mode::Normal), "Hobeta needs no block size");
    assert_eq!(image_names(&Image::open(&trd).unwrap()), ["inside", "pcfile"]);
    // Back: `inside` from the image to the PC folder.
    draw(&mut t, &app);
    let y = 2 + app.right.items.iter().position(|i| i.name.trim_end() == "inside").unwrap() as u16;
    app.drag((50, y), (5, 10)).unwrap();
    let names = names_in(src.path());
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.iter().any(|n| n.starts_with("inside")), "{names:?}");
    assert_eq!(image_names(&Image::open(&trd).unwrap()), ["inside", "pcfile"]);
}

#[test]
fn drag_plain_file_asks_block_size() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("plain.bin"), vec![1u8; 700]).unwrap();
    fs::write(src.path().join("other.bin"), vec![2u8; 300]).unwrap();
    let trd = dst.path().join("t.trd");
    fs::write(&trd, trd_bytes(&[])).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    open_right(&mut app, "t.trd");
    // The active panel's selection is `other.bin`.
    let o = pos(&app.left, "other.bin");
    app.left.move_to(o);
    app.left.toggle_mark_at(o);
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.drag(left_row(&app, "plain.bin"), (50, 10)).unwrap();
    let Mode::Dialog(Dialog::Input { title, fields, .. }) = &app.mode else { panic!("no block-size dialog") };
    assert_eq!(title, "Copy");
    assert_eq!(fields[0].label, "Block size (sectors)");
    assert_eq!(fields[0].text, "255");
    app.handle(Action::Char('2')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    let img = Image::open(&trd).unwrap();
    let e = img.entries();
    // 700 bytes in pieces of 2 sectors: 512 + 188, both from plain.bin.
    assert_eq!(e.len(), 2, "{:?}", image_names(&img));
    assert_eq!((e[0].length, e[1].length), (512, 188));
    assert!(image_names(&img).iter().all(|n| n.starts_with("plain")), "{:?}", image_names(&img));
    assert_eq!(marked_names(&app.left), ["other.bin"]);
    assert_eq!(app.left.cursor, o);
}

#[test]
fn drop_files_from_outside() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("inner.txt"), b"in").unwrap();
    let left = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(a.path().join("f1.txt"), b"one").unwrap();
    fs::write(b.path().join("f2.txt"), b"two").unwrap();
    fs::write(dst.path().join("f1.txt"), b"old").unwrap();
    let mut app = App::new(left.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let paths =
        vec![a.path().join("f1.txt"), b.path().join("f2.txt"), folder.path().to_path_buf(), a.path().join("gone.txt")];
    app.drop_files(paths, Some((50, 10))).unwrap();
    let names = names_in(dst.path());
    assert_eq!(names.len(), 3, "{names:?}");
    // Never overwritten: the copy gets a new name.
    assert_eq!(fs::read(dst.path().join("f1.txt")).unwrap(), b"old");
    assert_eq!(fs::read(dst.path().join("f2.txt")).unwrap(), b"two");
    assert!(names.iter().any(|n| n != "f1.txt" && n != "f2.txt" && fs::read(dst.path().join(n)).unwrap() == b"one"));
    assert!(names_in(left.path()).is_empty());
    assert!(app.right.items.iter().any(|i| i.name == "f2.txt"), "target refreshed");
    assert_eq!(names_in(a.path()), ["f1.txt"]);
}

#[test]
fn drop_target_falls_back_to_active() {
    let a = tempfile::tempdir().unwrap();
    fs::write(a.path().join("f1.txt"), b"one").unwrap();
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let mut app = App::new(left.path().to_path_buf(), right.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    let f1 = || vec![a.path().join("f1.txt")];
    // Nothing drawn yet: the active panel.
    app.drop_files(f1(), Some((5, 5))).unwrap();
    assert_eq!(names_in(right.path()).len(), 1);
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.drop_files(f1(), None).unwrap();
    app.drop_files(f1(), Some((500, 500))).unwrap();
    app.drop_files(f1(), Some((10, 24))).unwrap();
    assert_eq!(names_in(right.path()).len(), 4);
    assert!(names_in(left.path()).is_empty());
    // Over the left panel: the left one.
    app.drop_files(f1(), Some((5, 5))).unwrap();
    assert_eq!(names_in(left.path()), ["f1.txt"]);
}

#[test]
fn drop_into_zip_refused() {
    let a = tempfile::tempdir().unwrap();
    hob_file(a.path(), "p.$c", &zx(b"pcfile", b'C', 2));
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let zip = right.path().join("g.zip");
    common::write_zip(&zip, &[("readme.txt", b"hi")]);
    let before = fs::read(&zip).unwrap();
    let mut app = App::new(left.path().to_path_buf(), right.path().to_path_buf()).unwrap();
    open_right(&mut app, "g.zip");
    assert!(matches!(app.right.source, PanelSource::Zip { .. }));
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let r = app.drop_files(vec![a.path().join("p.$c")], Some((50, 10)));
    assert_eq!(r, Err("Archive is read-only".to_string()));
    assert_eq!(app.last_error.as_deref(), Some("Archive is read-only"));
    assert_eq!(fs::read(&zip).unwrap(), before);
    assert_eq!(names_in(right.path()), ["g.zip"]);
}

#[test]
fn drop_into_full_trd() {
    let a = tempfile::tempdir().unwrap();
    hob_file(a.path(), "big.$c", &zx(b"big", b'C', 255));
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let trd = right.path().join("t.trd");
    let fill: Vec<ZxFile> = (0..9).map(|i| zx(format!("f{i}").as_bytes(), b'C', 255)).collect();
    fs::write(&trd, trd_bytes(&fill)).unwrap();
    let before = fs::read(&trd).unwrap();
    let mut app = App::new(left.path().to_path_buf(), right.path().to_path_buf()).unwrap();
    open_right(&mut app, "t.trd");
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let r = app.drop_files(vec![a.path().join("big.$c")], Some((50, 10)));
    assert_eq!(r, Err("Disk full".to_string()));
    assert_eq!(app.last_error.as_deref(), Some("Disk full"));
    assert_eq!(fs::read(&trd).unwrap(), before);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn drop_into_image_in_zip() {
    let a = tempfile::tempdir().unwrap();
    hob_file(a.path(), "p.$c", &zx(b"pcfile", b'C', 2));
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let zip = right.path().join("g.zip");
    let inner = trd_bytes(&[zx(b"one", b'C', 2)]);
    common::write_zip(&zip, &[("a.trd", &inner), ("readme.txt", b"hi")]);
    let mut app = App::new(left.path().to_path_buf(), right.path().to_path_buf()).unwrap();
    open_right(&mut app, "g.zip");
    open_right(&mut app, "a.trd");
    assert!(matches!(app.right.source, PanelSource::Image { .. }));
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.drop_files(vec![a.path().join("p.$c")], Some((50, 10))).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    let img = Image::from_bytes(zip_read(&zip, "a.trd"), "trd").unwrap();
    assert_eq!(image_names(&img), ["one", "pcfile"]);
    assert_eq!(zip_read(&zip, "readme.txt"), b"hi");
    assert_eq!(app.right.items.len(), 3, "image panel refreshed");
}

/// A double click on a dialog's OK: the Click accepts and closes it, the
/// DoubleClick that follows does not open the row now under the pointer.
#[test]
fn dialog_double_click_on_ok_accepts_once() {
    let d = many(40);
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.handle(Action::MkDir).unwrap();
    for c in "newdir".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    draw(&mut t, &app);
    let (x, y) = (g.accept.x + 1, g.accept.y);
    assert!((2..22).contains(&y), "OK lies over a file row");
    click(&mut app, x, y);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(d.path().join("newdir").is_dir());
    draw(&mut t, &app);
    let before = (app.focus, app.left.cursor, app.right.cursor, pc_dir(&app.left), pc_dir(&app.right));
    app.mouse(ev(MouseKind::DoubleClick, x, y)).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!((app.focus, app.left.cursor, app.right.cursor, pc_dir(&app.left), pc_dir(&app.right)), before);
    // Any other mouse event in between ends the swallowing.
    app.handle(Action::MkDir).unwrap();
    app.handle(Action::Char('q')).unwrap();
    draw(&mut t, &app);
    click(&mut app, x, y);
    click(&mut app, x, y);
    app.mouse(ev(MouseKind::DoubleClick, x, y)).unwrap();
    assert_ne!((app.focus, app.left.cursor, app.right.cursor), (before.0, before.1, before.2));
}

/// The folder a PC panel shows; `None` for any other source.
fn pc_dir(p: &zxsn::panel::Panel) -> Option<std::path::PathBuf> {
    match &p.source {
        PanelSource::Pc { dir } => Some(dir.clone()),
        _ => None,
    }
}

#[test]
fn press_allows_drag_only_after_a_plain_click_that_changed_nothing() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::create_dir(src.path().join("sub")).unwrap();
    fs::write(src.path().join("x1.txt"), "x").unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let ev = |kind, (col, row)| MouseEvent { kind, col, row };
    // A plain click on a file row: a drag may follow.
    let x1 = left_row(&app, "x1.txt");
    assert!(app.press(ev(MouseKind::Click, x1)));
    // A double click enters the folder: the listing changed, no drag.
    let sub = left_row(&app, "sub");
    assert!(!app.press(ev(MouseKind::DoubleClick, sub)));
    draw(&mut t, &app);
    // The panel now lists `sub`: a drop from the old press copies nothing (main drops the drag).
    assert!(app.left.items.iter().all(|i| i.name != "x1.txt"));
    // A press while a dialog is open is never a drag start.
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    draw(&mut t, &app);
    app.handle(Action::MkDir).unwrap();
    assert!(!matches!(app.mode, Mode::Normal));
    assert!(!app.press(ev(MouseKind::Click, (5, 3))));
}

/// The viewer open on a long text file, with the first frame drawn.
fn viewer_app(d: &tempfile::TempDir) -> (App, Terminal<TestBackend>) {
    let text: String = (0..200).map(|i| format!("line {i}\n")).collect();
    fs::write(d.path().join("long.txt"), text).unwrap();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let y = 2 + pos(&app.left, "long.txt") as u16;
    click(&mut app, 5, y);
    app.handle(Action::View).unwrap();
    draw(&mut t, &app);
    (app, t)
}

fn viewer_title(app: &App) -> String {
    let Mode::Viewer(v) = &app.mode else { panic!("no viewer") };
    v.title()
}

#[test]
fn viewer_hint_f8_f4_esc_click() {
    let d = tempfile::tempdir().unwrap();
    let (mut app, mut t) = viewer_app(&d);
    assert!(viewer_title(&app).contains("[Text "), "{}", viewer_title(&app));
    let before = viewer_title(&app);
    click(&mut app, col_of(&t, 24, "F8"), 24);
    assert_ne!(viewer_title(&app), before);
    assert!(viewer_title(&app).contains("CP1251"), "{}", viewer_title(&app));
    draw(&mut t, &app);
    // The label text after the key counts too.
    click(&mut app, col_of(&t, 24, "Mode") + 1, 24);
    assert!(viewer_title(&app).contains("[Hex "), "{}", viewer_title(&app));
    draw(&mut t, &app);
    click(&mut app, col_of(&t, 24, "Esc"), 24);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn viewer_hint_scroll_words_and_gaps() {
    let d = tempfile::tempdir().unwrap();
    let (mut app, mut t) = viewer_app(&d);
    let scroll = |app: &App| {
        let Mode::Viewer(v) = &app.mode else { panic!("no viewer") };
        v.scroll
    };
    click(&mut app, col_of(&t, 24, "PgDn"), 24);
    let page = scroll(&app);
    assert!(page > 0);
    click(&mut app, col_of(&t, 24, "End") + 1, 24);
    let end = scroll(&app);
    assert!(end > page);
    click(&mut app, col_of(&t, 24, "PgUp"), 24);
    assert!(scroll(&app) < end);
    click(&mut app, col_of(&t, 24, "Home"), 24);
    assert_eq!(scroll(&app), 0);
    // Gaps, the plain word "Scroll", the slashes and the body do nothing.
    click(&mut app, col_of(&t, 24, "PgDn"), 24);
    let at = scroll(&app);
    let title = viewer_title(&app);
    for x in [col_of(&t, 24, "Mode") + 4, col_of(&t, 24, "Scroll"), col_of(&t, 24, "PgUp") + 4, 79] {
        click(&mut app, x, 24);
    }
    click(&mut app, col_of(&t, 24, "F8"), 23);
    click(&mut app, 10, 10);
    assert_eq!(scroll(&app), at);
    assert_eq!(viewer_title(&app), title);
    draw(&mut t, &app);
}

#[test]
fn viewer_hint_double_click_close_does_not_click_through() {
    let d = tempfile::tempdir().unwrap();
    let (mut app, t) = viewer_app(&d);
    let x = col_of(&t, 24, "Esc");
    let cursor = app.left.cursor;
    click(&mut app, x, 24);
    assert!(matches!(app.mode, Mode::Normal));
    app.mouse(ev(MouseKind::DoubleClick, x, 24)).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(app.left.cursor, cursor);
}

#[test]
fn viewer_hint_double_click_f8_presses_twice() {
    let d = tempfile::tempdir().unwrap();
    let (mut app, t) = viewer_app(&d);
    let x = col_of(&t, 24, "F8");
    click(&mut app, x, 24);
    app.mouse(ev(MouseKind::DoubleClick, x, 24)).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    // CP866 -> CP1251 (click) -> KOI8-R (double click): advanced twice.
    assert!(viewer_title(&app).contains("KOI8-R"), "{}", viewer_title(&app));
}

#[test]
fn help_hint_esc_click_closes() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    app.handle(Action::Help).unwrap();
    draw(&mut t, &app);
    let y = (0..25).find(|&y| (0..80).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect::<String>().contains("Esc closes")).unwrap();
    // No Tab or PgDn in the hint; a click between the words does nothing.
    let row: String = (0..80).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect();
    assert!(!row.contains("Tab") && !row.contains("PgDn"), "{row}");
    click(&mut app, col_of(&t, y, "go,") + 3, y);
    assert!(matches!(app.mode, Mode::Help(_)));
    click(&mut app, col_of(&t, y, "Esc"), y);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn format_list_click_focuses_double_click_accepts() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    app.handle(Action::NewImage).unwrap();
    draw(&mut t, &app);
    let Mode::Dialog(dlg) = &app.mode else { panic!("no dialog") };
    let g = dlg.geometry(Rect::new(0, 0, 80, 25));
    assert_eq!(g.rows.len(), 21);
    // Outside: nothing.
    click(&mut app, 1, 1);
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { focus: 0, .. })));
    let r = g.rows[2];
    click(&mut app, r.x + 2, r.y);
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { focus: 2, .. })));
    app.mouse(ev(MouseKind::DoubleClick, r.x + 2, r.y)).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { .. })), "{:?}", app.mode);
}
