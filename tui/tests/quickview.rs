//! Quick view (Ctrl+Q) and the info panel (Ctrl+L) in the other panel.

use std::fs;
use std::path::Path;
use std::time::Instant;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::PanelView;
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if app.active().items[app.active().cursor].name.trim_end() == name {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("{name} not in panel");
}

/// One frame as the window runs it: tick, then draw.
fn frame(app: &mut App, w: u16, h: u16) -> Buffer {
    app.tick(Instant::now());
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    term.backend().buffer().clone()
}

/// Rows of the right half of the screen (the right panel).
fn right_rows(b: &Buffer) -> Vec<String> {
    let half = b.area.width / 2;
    (0..b.area.height).map(|y| (half..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect()).collect()
}

fn right_text(b: &Buffer) -> String {
    right_rows(b).join("\n")
}

fn scr_bytes() -> Vec<u8> {
    let mut d = vec![0u8; 6912];
    d[6144..].fill(0b00_000_111);
    d[0] = 0x80;
    d
}

/// A stored BASIC line: number (big-endian), length, text, 0x0D.
fn basic_line(n: u16, text: &[u8]) -> Vec<u8> {
    let mut v = n.to_be_bytes().to_vec();
    v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
    v.extend_from_slice(text);
    v.push(0x0D);
    v
}

/// A TRD with a screen `pic` and a BASIC program `prog` (`10 PRINT "HI"`, LINE 10).
fn trd_scr_basic() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"ELITE").unwrap()).unwrap();
    let mut scr = scr_bytes();
    scr.resize(27 * 256, 0);
    t.save(&ZxFile { name: b"pic".to_vec(), typ: b'C', start: 0x4000, length: 6912, sectors: 27, line: None, body: scr })
        .unwrap();
    let prog = basic_line(10, b"\xF5\"HI\"");
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 10, 0]);
    body.resize(256, 0);
    let n = prog.len() as u16;
    t.save(&ZxFile { name: b"prog".to_vec(), typ: b'B', start: n, length: n, sectors: 1, line: None, body }).unwrap();
    t.disk.to_bytes()
}

#[test]
fn quick_view_follows_cursor() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::QuickView).unwrap();
    go_to(&mut app, "pic");
    let b = frame(&mut app, 80, 25);
    let text = right_text(&b);
    assert!(right_rows(&b)[0].contains("pic.C"), "{}", right_rows(&b)[0]);
    assert!(!text.contains('▀'), "no picture, the bytes as text: {text}");
    assert!(right_rows(&b)[1].contains('А'), "#80 in CP866: {text}");
    go_to(&mut app, "prog");
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("10 PRINT \"HI\""), "{text}");
    assert!(!text.contains('▀'));
    // `<<`: the open image, as the info panel shows it.
    go_to(&mut app, "<<");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Disk Image Info") && text.contains("Name:    ELITE"), "{text}");
}

#[test]
fn quick_view_reads_once_per_cursor_move() {
    let d = tempfile::tempdir().unwrap();
    for n in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        fs::write(d.path().join(n), n).unwrap();
    }
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    assert_eq!(app.quick_reads(), 0);
    app.handle(Action::QuickView).unwrap();
    for _ in 0..3 {
        frame(&mut app, 80, 25);
    }
    assert_eq!(app.quick_reads(), 1, "frames on the same file read it once");
    app.handle(Action::Down).unwrap();
    frame(&mut app, 80, 25);
    frame(&mut app, 80, 25);
    assert_eq!(app.quick_reads(), 2);
    assert!(right_text(&frame(&mut app, 80, 25)).contains("b.txt"));
    // Several moves between two frames: only where the cursor stopped.
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    frame(&mut app, 80, 25);
    assert_eq!(app.quick_reads(), 3);
    assert!(right_text(&frame(&mut app, 80, 25)).contains("d.txt"));
    // Away and back before a frame: nothing new to read.
    app.handle(Action::Up).unwrap();
    app.handle(Action::Down).unwrap();
    frame(&mut app, 80, 25);
    assert_eq!(app.quick_reads(), 3);
    // Off: no reads at all.
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Up).unwrap();
    frame(&mut app, 80, 25);
    assert_eq!(app.quick_reads(), 3);
}

#[test]
fn quick_view_toggle_and_switch() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let mut app = app_in(d.path());
    let views = |app: &App| (app.view_of(Side::Left), app.view_of(Side::Right));
    assert_eq!(views(&app), (PanelView::Files, PanelView::Files));
    app.handle(Action::QuickView).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::QuickView));
    app.handle(Action::InfoPanel).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::Info), "the other key switches");
    app.handle(Action::QuickView).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::QuickView));
    app.handle(Action::QuickView).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::Files), "the same key turns it off");
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::Files));
    // Tab goes into the view and back, the view stays; with Ctrl+Q off Tab
    // moves to that panel's files.
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    assert_eq!((app.focus, app.view_focused(), views(&app)), (Side::Left, true, (PanelView::Files, PanelView::QuickView)));
    app.handle(Action::Tab).unwrap();
    assert_eq!((app.focus, app.view_focused(), views(&app)), (Side::Left, false, (PanelView::Files, PanelView::QuickView)));
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    assert_eq!(app.focus, Side::Right);
    assert_eq!(views(&app), (PanelView::Files, PanelView::Files));
    let b = frame(&mut app, 80, 25);
    assert!(right_text(&b).contains("a.txt"), "the right panel shows its files again");
    // From the right panel the view goes to the left one.
    app.handle(Action::InfoPanel).unwrap();
    assert_eq!(views(&app), (PanelView::Info, PanelView::Files));
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::Tab).unwrap();
    assert_eq!((app.focus, views(&app)), (Side::Left, (PanelView::Files, PanelView::Files)));
    // The menu's Left/Right items: that panel shows the view, focus on the other one.
    app.set_view(Side::Left, PanelView::QuickView);
    assert_eq!((app.focus, views(&app)), (Side::Right, (PanelView::QuickView, PanelView::Files)));
    app.set_view(Side::Left, PanelView::Files);
    assert_eq!((app.focus, views(&app)), (Side::Right, (PanelView::Files, PanelView::Files)));
    app.set_view(Side::Left, PanelView::Info);
    app.set_view(Side::Right, PanelView::Info);
    assert_eq!((app.focus, views(&app)), (Side::Left, (PanelView::Files, PanelView::Info)));
    // Inside a modal window the keys do nothing to the panels.
    app.handle(Action::Help).unwrap();
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(views(&app), (PanelView::Files, PanelView::Info));
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn quick_view_keys_go_to_active_panel() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..30 {
        fs::write(d.path().join(format!("f{i:02}.txt")), "x").unwrap();
    }
    let mut app = app_in(d.path());
    app.handle(Action::QuickView).unwrap();
    let right_cursor = app.right.cursor;
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    assert_eq!(app.left.cursor, 2);
    app.handle(Action::End).unwrap();
    assert_eq!(app.left.cursor, app.left.items.len() - 1);
    app.handle(Action::Home).unwrap();
    assert_eq!((app.focus, app.right.cursor), (Side::Left, right_cursor));
    // The wheel over the quick view scrolls the view, not a panel; clicks there
    // change nothing in the panels (a click focuses the view).
    frame(&mut app, 80, 25);
    app.mouse(MouseEvent { kind: MouseKind::Wheel(-1), col: 60, row: 10 }).unwrap();
    assert_eq!((app.focus, app.left.cursor, app.right.cursor), (Side::Left, 0, right_cursor));
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 60, row: 5 }).unwrap();
    app.mouse(MouseEvent { kind: MouseKind::DoubleClick, col: 60, row: 5 }).unwrap();
    app.mouse(MouseEvent { kind: MouseKind::RightClick, col: 60, row: 5 }).unwrap();
    assert_eq!((app.focus, app.right.cursor, app.view_of(Side::Right)), (Side::Left, right_cursor, PanelView::QuickView));
    assert!(app.right.marked.is_empty());
    // A drag onto the quick view copies nothing.
    app.drag((5, 3), (60, 5)).unwrap();
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 30);
    assert_eq!(app.mode, Mode::Normal);
    // Clicks in the active panel still work.
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 5, row: 4 }).unwrap();
    assert_eq!(app.left.cursor, 2);
}

/// A Hobeta `$B` file: `10 PRINT "HI"`, autostart LINE 20.
fn hobeta_basic() -> Vec<u8> {
    let prog = basic_line(10, b"\xF5\"HI\"");
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 20, 0]);
    body.resize(256, 0);
    let n = prog.len() as u16;
    let f = ZxFile { name: b"prog    ".to_vec(), typ: b'B', start: n, length: n, sectors: 1, line: None, body };
    let mut file = zxsn_core::hobeta::header(&f).to_vec();
    file.extend_from_slice(&f.body);
    file
}

#[test]
fn info_for_image_pc_file_folder() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    fs::write(d.path().join("prog.$b"), hobeta_basic()).unwrap();
    fs::write(d.path().join("p.scr"), scr_bytes()).unwrap();
    fs::write(d.path().join("t.txt"), vec![b'x'; 1234]).unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("sub").join("one"), [0u8; 100]).unwrap();
    fs::write(d.path().join("sub").join("two"), [0u8; 23]).unwrap();
    fs::create_dir(d.path().join("sub").join("deeper")).unwrap();
    fs::write(d.path().join("sub").join("deeper").join("not counted"), [0u8; 1000]).unwrap();
    let mut app = app_in(d.path());
    app.handle(Action::InfoPanel).unwrap();

    go_to(&mut app, "g.trd");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("TR-DOS disk (TRD), label ELITE, 2 files"), "{text}");
    assert!(!text.contains("pic      C"), "no file list: {text}");

    go_to(&mut app, "prog.$b");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("prog.$b"), "{text}");
    assert!(text.contains("Hobeta"), "{text}");
    assert!(text.contains("prog.B"), "{text}");
    assert!(text.contains("LINE 20"), "{text}");

    go_to(&mut app, "p.scr");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("6,912 bytes"), "{text}");
    assert!(text.contains("ZX screen"), "{text}");

    go_to(&mut app, "t.txt");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("1,234 bytes"), "{text}");
    assert!(text.contains("Type:    File"), "{text}");
    assert!(text.contains("Date:    "), "{text}");

    go_to(&mut app, "sub");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Files:   2"), "{text}");
    assert!(text.contains("Folders: 1"), "{text}");
    assert!(text.contains("Bytes:   123"), "not recursive: {text}");

    // Quick view on a folder is the same as the info.
    app.handle(Action::QuickView).unwrap();
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Files:   2") && text.contains("Folders: 1"), "{text}");
    app.handle(Action::InfoPanel).unwrap();

    // Inside the image: `<<` is the open image; an entry shows its fields.
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "<<");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Disk Image Info") && text.contains("Name:    ELITE"), "{text}");
    go_to(&mut app, "pic");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("pic.C"), "{text}");
    assert!(text.contains("6,912"), "{text}");
}

#[test]
fn quick_view_unreadable_shows_reason() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("gone.txt"), "soon gone").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "gone.txt");
    fs::remove_file(d.path().join("gone.txt")).unwrap();
    app.handle(Action::QuickView).unwrap();
    let b = frame(&mut app, 80, 25);
    assert!(right_text(&b).contains("Cannot read gone.txt"), "the reason is shown: {}", right_text(&b));
    assert_eq!(app.last_error, None, "not an error");
    assert_eq!(app.mode, Mode::Normal);
    app.handle(Action::InfoPanel).unwrap();
    let b = frame(&mut app, 80, 25);
    assert!(right_text(&b).contains("Cannot read gone.txt"), "{}", right_text(&b));
    assert_eq!(app.last_error, None);
}

#[test]
fn views_render_at_any_size() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    fs::write(d.path().join("p.scr"), scr_bytes()).unwrap();
    fs::write(d.path().join("t.txt"), "text\n".repeat(200)).unwrap();
    fs::write(d.path().join("long name ".repeat(20)), "x").unwrap();
    let mut app = app_in(d.path());
    let names: Vec<String> = app.left.items.iter().map(|i| i.name.clone()).collect();
    for view in [Action::QuickView, Action::InfoPanel] {
        app.handle(view).unwrap();
        for name in &names {
            go_to(&mut app, name.trim_end());
            for (w, h) in [(80, 25), (200, 60), (79, 24), (81, 26), (10, 3)] {
                frame(&mut app, w, h);
            }
        }
        app.handle(view).unwrap();
    }
}

#[test]
fn quick_view_shows_a_screen_file_as_text() {
    // 6912 bytes (an SCR) are shown like any other data: as text.
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("p.scr"), vec![0x41u8; 6912]).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "p.scr");
    app.handle(Action::QuickView).unwrap();
    let text = right_text(&frame(&mut app, 100, 32));
    assert!(text.contains("AAAAAAAAAAAAAAAAAAAA"), "{text}");
    assert!(!text.contains("Screen"), "{text}");
    // F3 over it: the viewer in the text mode.
    app.handle(Action::View).unwrap();
    frame(&mut app, 100, 32);
    assert!(matches!(&app.mode, Mode::Viewer(v) if v.mode == zxsn::viewer::ViewMode::Text));
}

// ------------------------------------------- commands that change the content

#[test]
fn reread_on_parent_refreshes_info() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "..");
    app.handle(Action::InfoPanel).unwrap();
    assert!(right_text(&frame(&mut app, 200, 60)).contains("Files:   1"));
    fs::write(d.path().join("b.txt"), "b").unwrap();
    app.handle(Action::Reread).unwrap();
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Files:   2"), "{text}");
    // Moving the cursor alone does not read again.
    let reads = app.quick_reads();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Up).unwrap();
    frame(&mut app, 200, 60);
    assert_eq!(app.quick_reads(), reads);
}

#[test]
fn edit_params_type_change_switches_quick_view_mode() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::QuickView).unwrap();
    go_to(&mut app, "prog");
    assert!(right_rows(&frame(&mut app, 80, 25))[0].contains("[Basic"));
    // F4: type B -> C.
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Char('C')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let top = right_rows(&frame(&mut app, 80, 25))[0].clone();
    assert!(top.contains("prog.C") && top.contains("[Text"), "{top}");
}

#[test]
fn delete_on_parent_updates_image_summary() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    go_to(&mut app, "pic");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "<<");
    let before = right_text(&frame(&mut app, 200, 60));
    assert!(before.lines().any(|l| l.contains("│ Total") && l.contains(" 2 │")), "{before}");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.active().current().map(|i| i.name.as_str()), Some("<<"));
    let after = right_text(&frame(&mut app, 200, 60));
    assert_ne!(before, after, "the summary follows the delete");
}

#[test]
fn f3_drops_the_quick_view_cache() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), "text").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::QuickView).unwrap();
    frame(&mut app, 80, 25);
    assert!(app.has_quick_view());
    app.handle(Action::View).unwrap();
    assert!(!app.has_quick_view(), "only the viewer's copy is held");
    frame(&mut app, 80, 25);
    assert!(!app.has_quick_view());
    app.handle(Action::Cancel).unwrap();
    assert!(right_text(&frame(&mut app, 80, 25)).contains("text"));
}

// ------------------------------------------- focus in the quick view (Tab)

/// `t.txt` with lines `line 000`..`line 199` and a short `u.txt`.
fn long_text_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let text: String = (0..200).map(|i| format!("line {i:03}\n")).collect();
    fs::write(d.path().join("t.txt"), text).unwrap();
    fs::write(d.path().join("u.txt"), "other").unwrap();
    d
}

/// The first body row of the right panel at 80x25.
fn first_row(app: &mut App) -> String {
    right_rows(&frame(app, 80, 25))[1].clone()
}

/// The background of the panel title (row 0) of the 40-column panel starting at `x0`.
fn title_bg(b: &Buffer, x0: u16) -> Option<ratatui::style::Color> {
    (x0 + 1..x0 + 39).map(|x| &b[(x, 0)]).find(|c| c.symbol() != "═").map(|c| c.bg)
}

#[test]
fn tab_focuses_quick_view_and_keys_scroll_it() {
    let d = long_text_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    let cursor = app.left.cursor;
    app.handle(Action::QuickView).unwrap();
    assert!(first_row(&mut app).contains("line 000"));
    assert!(!app.view_focused());
    let reads = app.quick_reads();

    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused(), "Tab goes into the quick view");
    assert_eq!((app.focus, app.view_of(Side::Right)), (Side::Left, PanelView::QuickView));
    let b = frame(&mut app, 80, 25);
    let active = zxsn::theme::qview_title().bg;
    assert_eq!(title_bg(&b, 40), active, "the quick view title is drawn active");
    assert_ne!(title_bg(&b, 0), active, "the file panel title is passive");

    app.handle(Action::Down).unwrap();
    assert!(first_row(&mut app).contains("line 001"), "{}", first_row(&mut app));
    // The page is the 22 body rows of the panel.
    app.handle(Action::PgDn).unwrap();
    assert!(first_row(&mut app).contains("line 023"), "{}", first_row(&mut app));
    app.handle(Action::PgUp).unwrap();
    assert!(first_row(&mut app).contains("line 001"));
    app.handle(Action::End).unwrap();
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("line 199") && !text.contains("line 000"), "{text}");
    app.handle(Action::Home).unwrap();
    assert!(first_row(&mut app).contains("line 000"));
    // The file panel keeps its cursor; the same file is not read again.
    assert_eq!(app.left.cursor, cursor);
    assert_eq!(app.quick_reads(), reads);

    app.handle(Action::Down).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(!app.view_focused(), "Tab again: back to the files");
    assert_eq!((app.focus, app.view_of(Side::Right)), (Side::Left, PanelView::QuickView));
    let b = frame(&mut app, 80, 25);
    assert_eq!(title_bg(&b, 0), active);
    assert!(right_rows(&b)[1].contains("line 001"), "the scroll stays while the file does");
    // The keys move the file cursor again.
    app.handle(Action::Down).unwrap();
    assert_eq!(app.left.cursor, cursor + 1);
}

#[test]
fn tab_twice_keeps_the_quick_view_of_the_same_file() {
    let d = long_text_dir();
    for (view, pv) in [(Action::QuickView, PanelView::QuickView), (Action::InfoPanel, PanelView::Info)] {
        let mut app = app_in(d.path());
        go_to(&mut app, "t.txt");
        app.handle(view).unwrap();
        let before = right_text(&frame(&mut app, 80, 25));
        let reads = app.quick_reads();
        app.handle(Action::Tab).unwrap();
        assert_eq!(app.view_of(Side::Right), pv, "Tab does not turn the view off");
        frame(&mut app, 80, 25);
        app.handle(Action::Tab).unwrap();
        assert_eq!((app.focus, app.view_of(Side::Right)), (Side::Left, pv));
        assert_eq!(right_text(&frame(&mut app, 80, 25)), before, "the same file, as it was");
        assert_eq!(app.quick_reads(), reads, "not read again");
        assert_eq!(app.active().current().map(|i| i.name.as_str()), Some("t.txt"));
    }
}

#[test]
fn esc_and_view_off_leave_the_quick_view() {
    let d = long_text_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    app.handle(Action::Cancel).unwrap();
    assert!(!app.view_focused(), "Esc returns to the files");
    assert_eq!((app.focus, app.mode.clone()), (Side::Left, Mode::Normal));
    // Ctrl+Q there turns the view off and the focus is on the files.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::QuickView).unwrap();
    assert!(!app.view_focused());
    assert_eq!(app.view_of(Side::Right), PanelView::Files);
    // Without a view Tab is the other panel, as before.
    app.handle(Action::Tab).unwrap();
    assert_eq!((app.focus, app.view_focused()), (Side::Right, false));
    // Ctrl+L while in the quick view: the info panel keeps the focus.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    assert!(app.view_focused());
    assert_eq!(app.view_of(Side::Right), PanelView::Info);
    // Enter and Ins do nothing there; F3 views the file under the cursor.
    let cursor = app.left.cursor;
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!((app.left.cursor, app.left.marked.len()), (cursor, 0));
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    app.handle(Action::Cancel).unwrap();
    assert!(app.view_focused(), "the viewer closes back into the info panel");
    // The menu's Left/Right items move the focus to a file panel.
    app.set_view(Side::Left, PanelView::QuickView);
    assert!(!app.view_focused());
}

#[test]
fn esc_in_the_quick_view_is_cancel_at_once() {
    use crossterm::event::{KeyCode, KeyEvent};
    use zxsn::keymap::{Ctx, KeyResolver};
    let d = long_text_dir();
    let mut app = app_in(d.path());
    assert_eq!(Ctx::of(&app), Ctx::Panel);
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    assert_eq!(Ctx::of(&app), Ctx::View);
    let mut r = KeyResolver::new();
    let now = Instant::now();
    let esc = KeyEvent::from(KeyCode::Esc);
    assert_eq!(r.feed(esc, &app.cfg, Ctx::View, now), Some(Action::Cancel), "no Esc prefix there");
    assert_eq!(r.feed(KeyEvent::from(KeyCode::F(10)), &app.cfg, Ctx::View, now), Some(Action::Menu), "F10 is the menu there");
    assert_eq!(r.feed(KeyEvent::from(KeyCode::Tab), &app.cfg, Ctx::View, now), Some(Action::Tab));
    assert_eq!(r.feed(KeyEvent::from(KeyCode::PageDown), &app.cfg, Ctx::View, now), Some(Action::PgDn));
    assert_eq!(r.feed(KeyEvent::from(KeyCode::Char('+')), &app.cfg, Ctx::View, now), Some(Action::MarkMask));
    app.handle(Action::Help).unwrap();
    assert_eq!(Ctx::of(&app), Ctx::Modal, "a window over the view takes the keys");
}

#[test]
fn tab_focuses_info_panel() {
    let d = long_text_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    let cursor = app.left.cursor;
    app.handle(Action::InfoPanel).unwrap();
    assert!(right_text(&frame(&mut app, 80, 25)).contains("Name:    t.txt"));
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    assert_eq!((app.focus, app.view_of(Side::Right)), (Side::Left, PanelView::Info));
    let b = frame(&mut app, 80, 25);
    assert_eq!(title_bg(&b, 40), zxsn::theme::qview_title().bg);
    // A page shorter than the panel does not scroll; the keys do not move the file cursor.
    for a in [Action::Down, Action::PgDn, Action::End] {
        app.handle(a).unwrap();
    }
    assert_eq!(app.left.cursor, cursor);
    assert!(first_row(&mut app).contains("Name:    t.txt"), "{}", first_row(&mut app));
    app.handle(Action::Tab).unwrap();
    assert!(!app.view_focused());
    app.handle(Action::Down).unwrap();
    assert_eq!(app.left.cursor, cursor + 1);
}

#[test]
fn wheel_scrolls_the_quick_view_and_a_click_focuses_it() {
    let d = long_text_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    let cursor = app.left.cursor;
    app.handle(Action::QuickView).unwrap();
    frame(&mut app, 80, 25);
    // Without the focus: the wheel over the view scrolls it, 3 rows a notch.
    app.mouse(MouseEvent { kind: MouseKind::Wheel(-1), col: 60, row: 10 }).unwrap();
    assert!(first_row(&mut app).contains("line 003"), "{}", first_row(&mut app));
    app.mouse(MouseEvent { kind: MouseKind::Wheel(-2), col: 60, row: 10 }).unwrap();
    assert!(first_row(&mut app).contains("line 009"));
    app.mouse(MouseEvent { kind: MouseKind::Wheel(1), col: 60, row: 10 }).unwrap();
    assert!(first_row(&mut app).contains("line 006"));
    assert_eq!((app.focus, app.left.cursor, app.view_focused()), (Side::Left, cursor, false));
    // A click on the view focuses it; a click on the files goes back.
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 60, row: 5 }).unwrap();
    assert!(app.view_focused());
    assert_eq!(app.left.cursor, cursor);
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 5, row: 3 }).unwrap();
    assert!(!app.view_focused());
    assert_eq!(app.focus, Side::Left);
}

#[test]
fn another_file_resets_the_quick_view_scroll() {
    let d = long_text_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::QuickView).unwrap();
    frame(&mut app, 80, 25);
    app.handle(Action::Tab).unwrap();
    app.handle(Action::PgDn).unwrap();
    assert!(first_row(&mut app).contains("line 022"), "{}", first_row(&mut app));
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "u.txt");
    assert!(first_row(&mut app).contains("other"));
    go_to(&mut app, "t.txt");
    assert!(first_row(&mut app).contains("line 000"), "a new file starts at the top");
}

// ---------------------------------------------------------------- F8 in the focused quick view

/// F8 as the window resolves it: the key goes through the resolver in the app's context.
fn press(app: &mut App, code: crossterm::event::KeyCode) {
    use zxsn::keymap::{Ctx, KeyResolver};
    let ev = crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE);
    let a = KeyResolver::new().feed(ev, &app.cfg, Ctx::of(app), Instant::now()).unwrap();
    app.handle(a).unwrap();
}

/// "Привет" in CP1251 (not valid UTF-8), and the same in UTF-8.
const HELLO_1251: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2";
const HELLO: &str = "Привет";

fn enc_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), HELLO_1251).unwrap();
    fs::write(d.path().join("b.txt"), HELLO_1251).unwrap();
    fs::write(d.path().join("u.txt"), HELLO.as_bytes()).unwrap();
    d
}

#[test]
fn f8_in_focused_quick_view_changes_the_kept_encoding() {
    use crossterm::event::KeyCode;
    let d = enc_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::QuickView).unwrap();
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text CP866]") && !t.contains(HELLO), "{t}");
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    press(&mut app, KeyCode::F(8));
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text CP1251]") && t.contains(HELLO), "{t}");
    assert!(app.view_focused(), "the focus stays in the view");
    assert!(app.left.items.iter().any(|i| i.name == "a.txt"), "nothing was deleted");
    assert!(matches!(app.mode, Mode::Normal));

    // Another file keeps the encoding.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Down).unwrap();
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("b.txt [Text CP1251]") && t.contains(HELLO), "{t}");

    // F3 opens in it.
    app.handle(Action::View).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("viewer expected") };
    assert_eq!(v.encoding(), zxsn_core::encoding::Encoding::Cp1251);
}

#[test]
fn f8_in_viewer_encoding_reaches_quick_view_and_utf8_still_auto() {
    use crossterm::event::KeyCode;
    let d = enc_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "u.txt");
    app.handle(Action::QuickView).unwrap();
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text UTF-8]") && t.contains(HELLO), "{t}");
    app.handle(Action::Tab).unwrap();
    // F8 on a UTF-8 text goes on in the cycle: UTF-8 -> ZX.
    press(&mut app, KeyCode::F(8));
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text ZX]"), "{t}");
    // Cycle back to CP866, then CP1251: a CP1251 file decodes.
    for _ in 0..2 {
        press(&mut app, KeyCode::F(8));
    }
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "a.txt");
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text CP1251]") && t.contains(HELLO), "{t}");
    // The kept CP1251 does not stop UTF-8 files from opening as UTF-8.
    go_to(&mut app, "u.txt");
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text UTF-8]") && t.contains(HELLO), "{t}");
}

#[test]
fn f8_without_view_focus_still_deletes_and_info_ignores_it() {
    use crossterm::event::KeyCode;
    let d = enc_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::QuickView).unwrap();
    press(&mut app, KeyCode::F(8));
    assert!(matches!(app.mode, Mode::Dialog(_)), "F8 on the file panel opens the Delete confirm");
    app.handle(Action::Cancel).unwrap();
    // Info panel with focus: no encoding, no delete dialog.
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    press(&mut app, KeyCode::F(8));
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn f8_in_hex_view_and_f4_mode_cycle() {
    use crossterm::event::KeyCode;
    let d = enc_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    press(&mut app, KeyCode::F(4));
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Hex CP866]"), "{t}");
    press(&mut app, KeyCode::F(8));
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Hex CP1251]") && t.contains("При"), "{t}");
    press(&mut app, KeyCode::F(4));
    let t = right_text(&frame(&mut app, 80, 25));
    assert!(t.contains("[Text CP1251]"), "{t}");
}

#[test]
fn key_bar_shows_encod_while_view_focused() {
    let d = enc_dir();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::QuickView).unwrap();
    let last = |app: &mut App| {
        let b = frame(app, 120, 25);
        (0..b.area.width).map(|x| b[(x, 24)].symbol().to_string()).collect::<String>()
    };
    let bar = last(&mut app);
    assert!(bar.contains("8Delete") && !bar.contains("Encod"), "{bar}");
    app.handle(Action::Tab).unwrap();
    let bar = last(&mut app);
    assert!(bar.contains("8Encod") && bar.contains("4Mode"), "{bar}");
    app.handle(Action::Tab).unwrap();
    assert!(last(&mut app).contains("8Delete"));
}

fn kept_enc(app: &mut App) -> zxsn_core::encoding::Encoding {
    // F3 opens in the kept encoding unless auto-detection says UTF-8: use a CP1251 file.
    app.handle(Action::View).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("viewer expected") };
    let e = v.encoding();
    app.handle(Action::Cancel).unwrap();
    e
}

#[test]
fn utf8_auto_and_info_panel_keys_leave_the_kept_encoding() {
    use crossterm::event::KeyCode;
    use zxsn_core::encoding::Encoding;
    let d = enc_dir();
    fs::create_dir(d.path().join("sub")).unwrap();
    let mut app = app_in(d.path());
    // Auto-detected UTF-8 in the quick view does not change the kept encoding.
    go_to(&mut app, "u.txt");
    app.handle(Action::QuickView).unwrap();
    frame(&mut app, 80, 25);
    go_to(&mut app, "a.txt");
    assert_eq!(kept_enc(&mut app), Encoding::Cp866);
    // Info panel with focus: F8 and F4 do nothing (no mode change, no params, no encoding).
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    for k in [KeyCode::F(8), KeyCode::F(4)] {
        press(&mut app, k);
        assert!(matches!(app.mode, Mode::Normal));
    }
    assert!(!frame(&mut app, 120, 25).content().iter().map(|c| c.symbol()).collect::<String>().contains("8Encod"));
    app.handle(Action::Tab).unwrap();
    assert_eq!(kept_enc(&mut app), Encoding::Cp866);
    // The quick view of a folder has no data: F8 is inert, nothing kept.
    app.handle(Action::QuickView).unwrap();
    go_to(&mut app, "sub");
    frame(&mut app, 80, 25);
    app.handle(Action::Tab).unwrap();
    press(&mut app, KeyCode::F(8));
    press(&mut app, KeyCode::F(4));
    assert!(matches!(app.mode, Mode::Normal));
    let bar = frame(&mut app, 120, 25).content().iter().map(|c| c.symbol()).collect::<String>();
    assert!(!bar.contains("8Encod"), "{bar}");
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "a.txt");
    assert_eq!(kept_enc(&mut app), Encoding::Cp866);
}

/// A TRD with 60 files `f00`..`f59`.
fn long_trd() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"BIG").unwrap()).unwrap();
    for i in 0..60 {
        t.save(&ZxFile {
            name: format!("f{i:02}").into_bytes(),
            typ: b'C',
            start: 0x6000,
            length: 5,
            sectors: 1,
            line: None,
            body: vec![0; 256],
        })
        .unwrap();
    }
    t.disk.to_bytes()
}

/// The body rows of the right panel without its frame.
fn body_of(app: &mut App) -> Vec<String> {
    right_rows(&frame(app, 80, 25)).iter().map(|r| r.trim_matches('║').trim_end().to_string()).collect()
}

fn first_file(rows: &[String]) -> Option<usize> {
    rows.iter().find(|r| r.starts_with('f')).map(|r| r[1..3].parse().unwrap())
}

#[test]
fn quick_view_catalog_header_stays_while_scrolling() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), long_trd()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::Tab).unwrap();
    // The 40 column panel wraps the summary: 2 rows, a blank one and the titles.
    let head = body_of(&mut app)[1..5].to_vec();
    assert!(head[0].starts_with("TR-DOS disk (TRD), label BIG"), "{head:?}");
    assert!(head[3].starts_with("Name     T"), "{head:?}");
    assert_eq!(first_file(&body_of(&mut app)), Some(0));
    app.handle(Action::PgDn).unwrap();
    let rows = body_of(&mut app);
    assert_eq!(rows[1..5], head[..], "{rows:?}");
    assert!(first_file(&rows).is_some_and(|n| n > 0), "{rows:?}");
    app.handle(Action::End).unwrap();
    let rows = body_of(&mut app);
    assert_eq!(rows[1..5], head[..], "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("f59")), "{rows:?}");
}

/// Ctrl+L on PC files with a `PLUS3DOS` header: a program shows its BASIC
/// line (program length, autostart) as Hobeta files do; code its start.
#[test]
fn info_for_plus3dos_pc_files() {
    use zxsn_core::plus3::{header, Plus3Header};
    let prog = basic_line(10, b"\xF5\"hi\"");
    let vars = [0x41u8, 5, 0, 0, 0, 0];
    let mut body = prog.clone();
    body.extend_from_slice(&vars);
    let h = Plus3Header { typ: 0, length: body.len() as u16, param1: 10, param2: prog.len() as u16 };
    let mut bas = header::build(&h, body.len()).to_vec();
    bas.extend_from_slice(&body);
    let h = Plus3Header { typ: 3, length: 4, param1: 40000, param2: 32768 };
    let mut code = header::build(&h, 4).to_vec();
    code.extend_from_slice(&[1, 2, 3, 4]);
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("prog.bas"), &bas).unwrap();
    fs::write(d.path().join("code.bin"), &code).unwrap();
    let mut app = app_in(d.path());
    app.handle(Action::InfoPanel).unwrap();

    go_to(&mut app, "prog.bas");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("+3DOS file"), "{text}");
    assert!(text.contains(&format!("Basic:   {} bytes, LINE 10", prog.len())), "{text}");

    go_to(&mut app, "code.bin");
    let text = right_text(&frame(&mut app, 200, 60));
    assert!(text.contains("Start:   40,000"), "{text}");
    assert!(!text.contains("Basic:"), "{text}");
}

/// Rows of the left half of the screen (the left panel).
fn left_rows(b: &Buffer) -> Vec<String> {
    let half = b.area.width / 2;
    (0..b.area.height).map(|y| (0..half).map(|x| b[(x, y)].symbol().to_string()).collect()).collect()
}

#[test]
fn full_mode_trdos_rows_have_ft_fs_and_column_lines() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    let rows = left_rows(&frame(&mut app, 80, 25));
    let cells = |r: &str, a: usize, b: usize| r.chars().skip(a).take(b - a).collect::<String>();
    assert_eq!(cells(&rows[1], 1, 39), "  Name   │T│Start│ Size│Line│Sec│FT│FS", "the spare cell goes to the name");
    assert_eq!(cells(&rows[3], 1, 39), "pic      │C│16384│ 6912│    │ 27│ 1│ 0");
    assert_eq!(cells(&rows[4], 1, 39), "prog     │B│   10│   10│  10│  1│ 2│11");
    // The lines run from the header to the bottom border (which they join), also over empty rows.
    let at: Vec<usize> = rows[1].chars().enumerate().filter(|(_, c)| *c == '│').map(|(i, _)| i).collect();
    assert_eq!(at.len(), 7);
    assert!(rows[23].contains('╧'), "{}", rows[23]);
    for &x in &at {
        assert!(rows[2..23].iter().all(|r| r.chars().nth(x) == Some('│')), "line at {x}");
        // (the totals written over the bottom border hide the join under them)
        let c = rows[23].chars().nth(x).unwrap();
        assert!(c == '╧' || !matches!(c, '═' | '┴' | '│'), "{}", rows[23]);
    }
}

#[test]
fn brief_mode_shows_the_type_in_brackets() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::PanelMode(zxsn::panel::PanelMode::Brief)).unwrap();
    let rows = left_rows(&frame(&mut app, 80, 25));
    assert!(rows[3].contains("║pic      <C>│"), "{}", rows[3]);
    assert!(rows[4].contains("║prog     <B>│"), "{}", rows[4]);
}

#[test]
fn ctrl_l_in_an_image_shows_frames_and_the_file() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    go_to(&mut app, "prog");
    let text = right_text(&frame(&mut app, 200, 60));
    for want in [
        "File ", "Line:", "First track:", "Disk Image Info", "Length:  655360 bytes", "Format:  TRD, 80x2",
        "ZX Spectrum Disk Info", "Name:    ELITE", "┌─ Files ", "┌─ Sectors ", "┌─ Other ", "Sect. on disk",
    ] {
        assert!(text.contains(want), "{want} in\n{text}");
    }
}

/// The info boxes take the width of the panel they are in (no empty column
/// on the right); a resize redraws them on the next tick.
#[test]
fn ctrl_l_boxes_fill_the_panel_width() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    for w in [80u16, 140] {
        frame(&mut app, w, 30);
        let b = frame(&mut app, w, 30);
        let inner = (w / 2 - 2) as usize;
        let rows = right_rows(&b);
        let top = rows.iter().find(|r| r.contains("Disk Image Info")).unwrap();
        // The box line runs from the panel's left frame to its right one.
        let line: String = top.chars().skip(1).take(inner).collect();
        assert!(line.starts_with('╔') && line.ends_with('╗'), "{w}: {top}");
    }
}

/// In a wide panel the columns spread over all of it: the room goes to the
/// columns by their widths, numbers stay at the right, the last line ends at
/// the panel's right frame.
#[test]
fn full_mode_columns_spread_over_a_wide_panel() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), trd_scr_basic()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    let rows = left_rows(&frame(&mut app, 160, 25));
    let inner = 160 / 2 - 2;
    let header: String = rows[1].chars().skip(1).take(inner).collect();
    let row: String = rows[4].chars().skip(1).take(inner).collect();
    // Seven lines as before, the last column (FS) ends at the right frame.
    assert_eq!(header.matches('│').count(), 7, "{header}");
    assert!(header.trim_end().ends_with("FS") && header.ends_with("FS"), "{header}");
    assert!(row.ends_with("11") && row.starts_with("prog "), "{row}");
    // The column lines are spread: the first is well past the 8-cell name.
    assert!(header.find('│').unwrap() > 15, "{header}");
    assert_eq!(header.chars().position(|c| c == '│'), row.chars().position(|c| c == '│'));
}
