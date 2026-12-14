//! Panel modes (Ctrl+1..Ctrl+4) and the totals in the bottom border.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Side};
use zxsn::config::Config;
use zxsn::keymap::KeySpec;
use zxsn::layout;
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::{Panel, PanelMode};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::plus3::Plus3File;
use zxsn_core::scl::Scl;
use zxsn_core::tap::Tap;
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

mod common;

const MODES: [PanelMode; 4] = [PanelMode::Brief, PanelMode::Medium, PanelMode::Full, PanelMode::Wide];

fn zx(name: &[u8], length: u16, sectors: u8) -> ZxFile {
    let mut n = name.to_vec();
    n.resize(8, b' ');
    ZxFile { name: n, typ: b'C', start: 0x6000, length, sectors, line: None, body: vec![7; sectors as usize * 256] }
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

fn row(t: &Terminal<TestBackend>, y: u16) -> Vec<String> {
    let buf = t.backend().buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect()
}

fn text(t: &Terminal<TestBackend>, y: u16, from: u16, to: u16) -> String {
    row(t, y)[from as usize..to as usize].concat()
}

fn pos(p: &Panel, name: &str) -> usize {
    p.items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("{name} not in panel"))
}

/// Opens `name` (an image or zip) in the left panel.
fn open(app: &mut App, name: &str) {
    app.focus = Side::Left;
    let i = pos(&app.left, name);
    app.left.move_to(i);
    app.handle(Action::Enter).unwrap();
}

#[test]
fn modes_column_counts() {
    let d = many(10);
    for ((w, h), want) in [((80, 25), [3, 2, 1, 1]), ((200, 60), [3, 2, 2, 1])] {
        for (mode, cols) in MODES.into_iter().zip(want) {
            let mut app = app_in(d.path());
            app.left.set_mode(mode);
            let mut t = term(w, h);
            draw(&mut t, &app);
            assert_eq!(app.left.mode, mode);
            assert_eq!(app.left.page().1, cols, "{mode:?} {w}x{h}");
            assert_eq!(app.left.columns(w / 2), cols, "{mode:?} {w}x{h}");
            // One separator between neighbouring columns and, in Full and Wide, three lines between the data columns.
            let data = if matches!(mode, PanelMode::Full | PanelMode::Wide) { 3 } else { 0 };
            let seps = row(&t, 2)[..(w / 2) as usize].iter().filter(|s| *s == "│").count();
            assert_eq!(seps, cols - 1 + data * cols, "{mode:?} {w}x{h}");
        }
    }
    // Never more columns than fit at 12 cells each.
    let app = app_in(d.path());
    let mut p = app.left;
    p.set_mode(PanelMode::Brief);
    assert_eq!(p.columns(40), 3);
    assert_eq!(p.columns(30), 2);
    assert_eq!(p.columns(20), 1);
    p.set_mode(PanelMode::Medium);
    assert_eq!(p.columns(20), 1);
}

#[test]
fn modes_hit_matches_draw() {
    let d = many(150);
    for (w, h) in [(80, 25), (200, 60)] {
        for mode in MODES {
            let mut app = app_in(d.path());
            app.left.set_mode(mode);
            let mut t = term(w, h);
            draw(&mut t, &app);
            let pw = w / 2;
            let file_rows = h - 1 - 5;
            // Column bounds from the drawn separators.
            let r2 = row(&t, 2);
            let cols = app.left.page().1;
            let mut bounds = vec![1u16];
            // The column separators sit where the grid puts them (the data columns of
            // Full and Wide have their own lines in between).
            let cw = (pw - 2 - (cols as u16 - 1)) / cols as u16;
            for k in 0..cols as u16 - 1 {
                let x = 1 + k * (cw + 1) + cw;
                assert_eq!(r2[x as usize], "│", "{mode:?} {w}x{h}");
                bounds.push(x);
                bounds.push(x + 1);
            }
            bounds.push(pw - 1);
            assert_eq!(bounds.len() / 2, app.left.page().1, "{mode:?} {w}x{h}");
            for seg in bounds.chunks(2) {
                let (sx, ex) = (seg[0], seg[1]);
                for y in [2, 2 + file_rows / 2, 2 + file_rows - 1] {
                    let drawn = text(&t, y, sx, ex);
                    for x in [sx, (sx + ex) / 2, ex - 1] {
                        if drawn.trim().is_empty() {
                            assert_eq!(layout::row_at(&app.left, Rect::new(0, 0, pw, h - 1), x, y), None);
                            continue;
                        }
                        app.mouse(MouseEvent { kind: MouseKind::Click, col: x, row: y }).unwrap();
                        let name = &app.left.items[app.left.cursor].name;
                        assert!(drawn.starts_with(name.as_str()), "{mode:?} {w}x{h} ({x},{y}): {name} vs {drawn}");
                    }
                }
                // The separator after the column is not a row.
                if ex < pw - 1 {
                    let before = app.left.cursor;
                    assert_eq!(layout::row_at(&app.left, Rect::new(0, 0, pw, h - 1), ex, 2), None);
                    app.mouse(MouseEvent { kind: MouseKind::Click, col: ex, row: 2 }).unwrap();
                    assert_eq!(app.left.cursor, before);
                }
            }
        }
    }
}

#[test]
fn wide_shows_full_names() {
    let d = tempfile::tempdir().unwrap();
    let long = "a_really_long_file_name_123456.txt";
    fs::write(d.path().join(long), b"12345").unwrap();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let line = |t: &Terminal<TestBackend>| (2..20).map(|y| text(t, y, 1, 39)).find(|l| l.starts_with("a_")).unwrap();
    assert!(!line(&t).contains(long), "Full cuts the name: {}", line(&t));
    app.left.set_mode(PanelMode::Wide);
    draw(&mut t, &app);
    assert!(line(&t).starts_with(long), "{}", line(&t));
    // Brief and Medium cut it in their narrow columns.
    app.left.set_mode(PanelMode::Brief);
    draw(&mut t, &app);
    assert!(line(&t).contains('}'));
}

#[test]
fn ctrl_digits_switch_mode() {
    let d = many(40);
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert_eq!(app.left.mode, PanelMode::Full);
    let cfg = Config::default();
    for (key, mode, cols) in
        [("ctrl+1", PanelMode::Brief, 3), ("ctrl+2", PanelMode::Medium, 2), ("ctrl+4", PanelMode::Wide, 1), ("ctrl+3", PanelMode::Full, 1)]
    {
        let a = *cfg.keys.get(&KeySpec::parse(key).unwrap().to_string()).unwrap();
        assert_eq!(a, Action::PanelMode(mode));
        app.handle(a).unwrap();
        assert_eq!(app.left.mode, mode);
        assert_eq!(app.right.mode, PanelMode::Full, "only the active panel changes");
        // Paging follows the new layout before the next draw.
        assert_eq!(app.left.page(), (21, cols), "{key}");
        draw(&mut t, &app);
        assert_eq!(app.left.page(), (21, cols), "{key}");
    }
    // The mode stays when the panel changes folder.
    app.handle(Action::PanelMode(PanelMode::Brief)).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.left.mode, PanelMode::Brief);
}

fn bottom(t: &Terminal<TestBackend>, y: u16, from: u16, to: u16) -> String {
    text(t, y, from, to)
}

#[test]
fn totals_pc() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub1")).unwrap();
    fs::create_dir(d.path().join("sub2")).unwrap();
    fs::write(d.path().join("a.bin"), vec![0u8; 20_000_000]).unwrap();
    fs::write(d.path().join("b.bin"), vec![0u8; 656_000]).unwrap();
    fs::write(d.path().join("c.txt"), b"abc").unwrap();
    let mut app = app_in(d.path());
    assert_eq!(layout::totals(&app.left), "Bytes: 19.7M, files: 3, folders: 2");
    let mut t = term(80, 25);
    draw(&mut t, &app);
    // Centred in the bottom border, framed by `═`.
    let b = bottom(&t, 23, 0, 40);
    assert!(b.contains("═ Bytes: 19.7M, files: 3, folders: 2 ═"), "{b}");
    let s = " Bytes: 19.7M, files: 3, folders: 2 ";
    let x = b.find(s).unwrap();
    let left = b[..x].chars().count();
    let right = 40 - left - s.len();
    assert!(left.abs_diff(right) <= 1, "{b}");
    // Small sizes.
    fs::remove_file(d.path().join("a.bin")).unwrap();
    fs::remove_file(d.path().join("b.bin")).unwrap();
    app.left.reload().unwrap();
    assert_eq!(layout::totals(&app.left), "Bytes: 3, files: 1, folders: 2");
    fs::write(d.path().join("k.bin"), vec![0u8; 2048]).unwrap();
    app.left.reload().unwrap();
    assert_eq!(layout::totals(&app.left), "Bytes: 2.0K, files: 2, folders: 2");
}

#[test]
fn totals_marked_pc_and_trd() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("a.bin"), vec![0u8; 18_000]).unwrap();
    fs::write(d.path().join("b.bin"), vec![0u8; 400]).unwrap();
    fs::write(d.path().join("c.bin"), vec![0u8; 32]).unwrap();
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    t.save(&zx(b"one", 300, 2)).unwrap();
    t.save(&zx(b"two", 5000, 20)).unwrap();
    t.save(&zx(b"three", 100, 1)).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    for n in ["a.bin", "b.bin", "c.bin"] {
        let i = pos(&app.left, n);
        app.left.toggle_mark_at(i);
    }
    assert_eq!(layout::totals(&app.left), "Marked: 3 files, 18,432 bytes");
    // A marked folder is counted apart, with no bytes.
    let i = pos(&app.left, "sub");
    app.left.toggle_mark_at(i);
    assert_eq!(layout::totals(&app.left), "Marked: 3 files, 1 folder, 18,432 bytes");
    let mut term = term(120, 30);
    draw(&mut term, &app);
    assert!(bottom(&term, 28, 0, 60).contains(" Marked: 3 files, 1 folder, 18,432 bytes "));
    app.left.toggle_mark_at(i);
    let i = pos(&app.left, "b.bin");
    app.left.toggle_mark_at(i);
    let i = pos(&app.left, "c.bin");
    app.left.toggle_mark_at(i);
    assert_eq!(layout::totals(&app.left), "Marked: 1 file, 18,000 bytes");

    open(&mut app, "g.trd");
    app.left.toggle_mark_at(1);
    app.left.toggle_mark_at(2);
    assert_eq!(layout::totals(&app.left), "Marked: 2 files, 5,300 bytes (22 sectors)");
}

#[test]
fn totals_trd_dsk_scl_tap() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    t.save(&zx(b"one", 300, 2)).unwrap();
    t.save(&zx(b"two", 300, 2)).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut scl = Scl::new();
    for n in [b"a", b"b", b"c"] {
        scl.save(&zx(n, 300, 2)).unwrap();
    }
    fs::write(d.path().join("g.scl"), scl.to_bytes()).unwrap();
    let mut tap = Tap::new();
    tap.save(&zx(b"blk", 300, 2)).unwrap();
    fs::write(d.path().join("g.tap"), tap.to_bytes()).unwrap();
    let mut img = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let p3 = Plus3File { name: *b"PROG    ", ext: *b"BIN", user: 0, header: None, data: vec![1; 100] };
    img.save_transfer(&Transfer::Plus3(p3)).unwrap();
    let free = img.free_kb().unwrap();
    fs::write(d.path().join("g.dsk"), img.to_bytes()).unwrap();

    let mut app = app_in(d.path());
    open(&mut app, "g.trd");
    // 80 tracks, two sides: 2544 data sectors, 4 used.
    assert_eq!(layout::totals(&app.left), "Files: 2, free: 2,540 sectors");
    let mut term = term(80, 25);
    draw(&mut term, &app);
    assert!(bottom(&term, 23, 0, 40).contains(" Files: 2, free: 2,540 sectors "));
    app.handle(Action::Parent).unwrap();
    open(&mut app, "g.scl");
    assert_eq!(layout::totals(&app.left), "Files: 3");
    app.handle(Action::Parent).unwrap();
    open(&mut app, "g.tap");
    // A header and a data block.
    assert_eq!(layout::totals(&app.left), "Blocks: 2");
    app.handle(Action::Parent).unwrap();
    open(&mut app, "g.dsk");
    assert_eq!(layout::totals(&app.left), format!("Files: 1, free: {free}K"));
}

#[test]
fn totals_zip_and_found() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(
        &d.path().join("g.zip"),
        &[("demo/", b""), ("demo/b.scl", b"S"), ("other/x.txt", b"x"), ("a.trd", &[1u8; 1234]), ("r.txt", &[2u8; 20])],
    );
    let mut app = app_in(d.path());
    open(&mut app, "g.zip");
    assert_eq!(layout::totals(&app.left), "Files: 2, folders: 2, bytes: 1,254");
    let i = pos(&app.left, "a.trd");
    app.left.toggle_mark_at(i);
    assert_eq!(layout::totals(&app.left), "Marked: 1 file, 1,234 bytes");

    let paths = vec![d.path().join("g.zip"), d.path().join("nothing.txt"), d.path().to_path_buf()];
    app.left.open_found(d.path().to_path_buf(), "*".into(), String::new(), paths);
    assert_eq!(layout::totals(&app.left), "Found: 3");
    let mut term = term(80, 25);
    draw(&mut term, &app);
    assert!(bottom(&term, 23, 0, 40).contains(" Found: 3 "));
}

#[test]
fn totals_ignore_parent() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.bin"), vec![0u8; 10]).unwrap();
    let mut app = app_in(d.path());
    assert_eq!(app.left.items[0].name, "..");
    assert_eq!(layout::totals(&app.left), "Bytes: 10, files: 1, folders: 0");
    // `..` cannot be marked; even forced into the marks it is not counted.
    app.left.toggle_mark_at(0);
    assert!(app.left.marked.is_empty());
    app.left.marked.insert(0);
    let i = pos(&app.left, "a.bin");
    app.left.toggle_mark_at(i);
    assert_eq!(layout::totals(&app.left), "Marked: 1 file, 10 bytes");
    app.left.marked.clear();
    app.left.marked.insert(0);
    // Only `..` in the marks: nothing is marked.
    assert_eq!(layout::totals(&app.left), "Bytes: 10, files: 1, folders: 0");

    // An image: `<<` is not a file.
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    t.save(&zx(b"one", 300, 2)).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    app.left.reload().unwrap();
    open(&mut app, "g.trd");
    assert_eq!(app.left.items[0].name, "<<");
    assert_eq!(layout::totals(&app.left), "Files: 1, free: 2,542 sectors");
    // Find results.
    app.left.open_found(d.path().to_path_buf(), "*".into(), String::new(), vec![]);
    assert_eq!(layout::totals(&app.left), "Found: 0");
}

/// Ctrl+1..Ctrl+4 change the active panel: the right one after Tab, the left one after a
/// click on it; in the info panel or quick view the view becomes that panel's files
/// again (FAR). The F9 menu's Left and Right items change their own panel. The saved
/// setup has both modes.
#[test]
fn panel_modes_follow_the_active_panel() {
    use zxsn::app::Mode;
    use zxsn::panel::PanelView;
    let d = many(40);
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.handle(Action::Tab).unwrap();
    app.handle(Action::PanelMode(PanelMode::Brief)).unwrap();
    assert_eq!((app.left.mode, app.right.mode), (PanelMode::Full, PanelMode::Brief));
    draw(&mut t, &app);
    // A click on the left panel makes it active.
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 5, row: 4 }).unwrap();
    assert_eq!(app.focus, Side::Left);
    app.handle(Action::PanelMode(PanelMode::Wide)).unwrap();
    assert_eq!((app.left.mode, app.right.mode), (PanelMode::Wide, PanelMode::Brief));
    // The right panel shows the info panel; Tab puts the focus in it.
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(app.view_focused());
    app.handle(Action::PanelMode(PanelMode::Medium)).unwrap();
    assert_eq!((app.left.mode, app.right.mode), (PanelMode::Wide, PanelMode::Medium));
    assert_eq!((app.focus, app.view_of(Side::Right), app.view_focused()), (Side::Right, PanelView::Files, false));
    // The menu: Left > Full while the right panel is active, Right > Brief.
    for (menu_side, letter) in [(0, 'f'), (4, 'b')] {
        app.handle(Action::Menu).unwrap();
        let Mode::Menu(st) = app.mode else { panic!("menu") };
        let steps = (menu_side + 5 - st.top) % 5;
        for _ in 0..steps {
            app.handle(Action::Right).unwrap();
        }
        app.handle(Action::Char(letter)).unwrap();
        assert_eq!(app.mode, Mode::Normal);
    }
    assert_eq!((app.left.mode, app.right.mode), (PanelMode::Full, PanelMode::Brief));
    app.capture_setup();
    assert_eq!((app.cfg.setup.left.mode, app.cfg.setup.right.mode), (Some(PanelMode::Full), Some(PanelMode::Brief)));
}
