use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{ItemKind, PanelSource, SortMode};
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn zx(name: &[u8], typ: u8) -> ZxFile {
    ZxFile { name: name.to_vec(), typ, start: 0x6000, length: 300, sectors: 2, line: None, body: vec![7; 512] }
}

fn write_trd(path: &Path) {
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    t.save(&zx(b"hello", b'C')).unwrap();
    t.save(&zx(b"world", b'B')).unwrap();
    fs::write(path, t.disk.to_bytes()).unwrap();
}

/// A directory with a sub-directory, two plain files and a TRD image.
fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("subdir")).unwrap();
    fs::write(d.path().join("a.txt"), b"hello").unwrap();
    fs::write(d.path().join("b.bin"), vec![0u8; 1234]).unwrap();
    fs::write(d.path().join("subdir").join("deep.txt"), b"x").unwrap();
    write_trd(&d.path().join("game.trd"));
    d
}

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn draw(term: &mut Terminal<TestBackend>, app: &App) {
    term.draw(|f| app.draw(f)).unwrap();
}

fn term(w: u16, h: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(w, h)).unwrap()
}

fn rows(term: &Terminal<TestBackend>) -> Vec<String> {
    let buf = term.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect())
        .collect()
}

fn screen(term: &Terminal<TestBackend>) -> String {
    rows(term).join("\n")
}

fn sym(term: &Terminal<TestBackend>, x: u16, y: u16) -> String {
    term.backend().buffer()[(x, y)].symbol().to_string()
}

fn cursor_name(app: &App) -> String {
    let p = app.active();
    p.items[p.cursor].name.clone()
}

fn move_to(app: &mut App, name: &str) {
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if cursor_name(app) == name {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("{name} not in panel");
}

#[test]
fn renders_80x25() {
    let d = fixture();
    let app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert_eq!(sym(&t, 0, 0), "╔");
    assert_eq!(sym(&t, 39, 0), "╗");
    assert_eq!(sym(&t, 40, 0), "╔");
    assert_eq!(sym(&t, 79, 0), "╗");
    assert_eq!(sym(&t, 0, 23), "╚");
    assert_eq!(sym(&t, 40, 23), "╚");
    let r = rows(&t);
    assert!(r[24].contains("5Copy"), "key bar: {}", r[24]);
    assert!(r[24].contains("Copy"));
    let s = screen(&t);
    for name in ["a.txt", "b.bin", "subdir", "game.trd", ".."] {
        assert!(s.contains(name), "{name} missing:\n{s}");
    }
    assert!(s.contains("SUB-DIR"));
    assert!(s.contains("1,234"), "{s}");
}

#[test]
fn renders_200x60_more_columns() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..80 {
        fs::write(d.path().join(format!("f{i:03}.txt")), b"x").unwrap();
    }
    let app = app_in(d.path());
    let mut t = term(200, 60);
    draw(&mut t, &app);
    assert_eq!(sym(&t, 100, 0), "╔");
    let r = rows(&t);
    // Second column of the left panel starts after the middle separator.
    let second = r.iter().any(|row| {
        let left: String = row.chars().take(100).collect();
        left.char_indices().any(|(i, _)| i >= 50 && left[i..].starts_with("f0"))
    });
    assert!(second, "no second column:\n{}", r.join("\n"));
    assert_eq!(app.left.columns(100), 2);
    assert_eq!(app.left.columns(99), 1);
    assert_eq!(app.left.columns(160), 3);
}

#[test]
fn too_small() {
    let d = fixture();
    let app = app_in(d.path());
    for (w, h) in [(79, 24), (79, 25), (80, 24)] {
        let mut t = term(w, h);
        draw(&mut t, &app);
        assert!(screen(&t).contains("Window too small (need 80x25)"), "{w}x{h}");
    }
}

#[test]
fn resize_redraw() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(120, 40);
    draw(&mut t, &app);
    assert_eq!(sym(&t, 60, 0), "╔");
    t.backend_mut().resize(80, 25);
    app.handle(Action::Resize(80, 25)).unwrap();
    draw(&mut t, &app);
    assert_eq!(t.backend().buffer().area, Rect::new(0, 0, 80, 25));
    assert_eq!(sym(&t, 39, 0), "╗");
    assert_eq!(sym(&t, 40, 0), "╔");
    assert_eq!(sym(&t, 79, 0), "╗");
    // The middle of the bottom border holds the totals; its ends are `═`.
    assert_eq!(sym(&t, 41, 23), "═");
    assert_eq!(sym(&t, 39, 23), "╝");
    assert_eq!(sym(&t, 79, 23), "╝");
    for row in rows(&t) {
        assert_eq!(row.chars().count(), 80);
    }
    // The 120x40 panel border (x 59/60) is gone from the interior of the right panel.
    for y in 1..21 {
        assert_ne!(sym(&t, 60, y), "║", "stale border at y={y}");
        assert_ne!(sym(&t, 59, y), "║", "stale border at y={y}");
    }
    // Growing again redraws everything with no leftovers of the small layout.
    t.backend_mut().resize(130, 30);
    draw(&mut t, &app);
    assert_eq!(sym(&t, 64, 0), "╗");
    assert_eq!(sym(&t, 65, 0), "╔");
    assert_eq!(sym(&t, 1, 28), "═");
    // The 80x25 border (x 39/40) and bottom border row (y 23) are gone.
    for y in 1..26 {
        assert_ne!(sym(&t, 39, y), "║", "stale border at y={y}");
        assert_ne!(sym(&t, 40, y), "║", "stale border at y={y}");
    }
    assert_ne!(sym(&t, 10, 23), "═");
    assert_ne!(sym(&t, 10, 26), "─");
}

#[test]
fn enter_image() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
    assert_eq!(app.active().items[0].name, "<<");
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let s = screen(&t);
    assert!(s.contains("<<"));
    assert!(s.contains("hello"), "{s}");
    assert!(s.contains("world"));
    assert!(s.contains("Files: 2, free:"), "totals of the image:
{s}");
    let bar = &rows(&t)[24];
    assert!(bar.contains("6Move") && bar.contains("7Pack") && bar.contains("9Rename"), "trd key bar: {bar}");
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(cursor_name(&app), "game.trd");
}

#[test]
fn enter_non_image_does_nothing() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "a.txt");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(cursor_name(&app), "a.txt");
}

#[test]
fn enter_dir_and_back() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "subdir");
    app.handle(Action::Enter).unwrap();
    assert_eq!(cursor_name(&app), "..");
    assert!(app.active().items.iter().any(|i| i.name == "deep.txt"));
    app.handle(Action::Enter).unwrap();
    assert_eq!(cursor_name(&app), "subdir");
}

#[test]
fn dirs_first_and_sorting() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("zdir")).unwrap();
    fs::write(d.path().join("b.aaa"), vec![0; 30]).unwrap();
    fs::write(d.path().join("a.zzz"), vec![0; 10]).unwrap();
    fs::write(d.path().join("c.mmm"), vec![0; 20]).unwrap();
    fs::write(d.path().join("x.trd"), vec![0; 5]).unwrap();
    let mut app = app_in(d.path());
    let names = |app: &App| app.active().items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    // Images form their own group after directories (SN priority groups).
    assert_eq!(names(&app)[1..], ["zdir", "x.trd", "a.zzz", "b.aaa", "c.mmm"]);
    app.handle(Action::Sort(SortMode::Ext)).unwrap();
    assert_eq!(names(&app)[1..], ["zdir", "x.trd", "b.aaa", "c.mmm", "a.zzz"]);
    app.handle(Action::Sort(SortMode::Size)).unwrap();
    assert_eq!(names(&app)[1..], ["zdir", "x.trd", "a.zzz", "c.mmm", "b.aaa"]);
    assert_eq!(names(&app)[0], "..");
}

#[test]
fn image_keeps_catalog_order_until_sorted() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"X").unwrap()).unwrap();
    t.save(&zx(b"zeta", b'C')).unwrap();
    t.save(&zx(b"alpha", b'C')).unwrap();
    fs::write(d.path().join("i.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    move_to(&mut app, "i.trd");
    app.handle(Action::Enter).unwrap();
    let names = |app: &App| app.active().items.iter().map(|i| i.name.trim().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&app), ["<<", "zeta", "alpha"]);
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    assert_eq!(names(&app), ["<<", "alpha", "zeta"]);
    match &app.active().items[1].kind {
        ItemKind::Zx { idx, .. } => assert_eq!(*idx, 1),
        _ => panic!(),
    }
    // Leaving the image restores the PC sort mode.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.active().sort, SortMode::Ext);
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

#[test]
fn mark_and_mask() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "b.bin");
    app.handle(Action::Mark).unwrap();
    let idx_a = app.active().items.iter().position(|i| i.name == "b.bin").unwrap();
    assert!(app.active().marked.contains(&idx_a));
    // Ins moves the cursor down.
    assert_eq!(cursor_name(&app), "a.txt");
    // '+' with "*.*" marks all files but not directories.
    app.handle(Action::MarkMask).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert!(screen(&t).contains("Select"));
    app.handle(Action::Enter).unwrap();
    let marked: Vec<String> = app.active().marked.iter().map(|&i| app.active().items[i].name.clone()).collect();
    assert_eq!(marked.len(), 3, "{marked:?}");
    assert!(!marked.contains(&"subdir".to_string()));
    // '-' with a mask unmarks matching files.
    app.handle(Action::UnmarkMask).unwrap();
    app.handle(Action::Backspace).unwrap();
    app.handle(Action::Backspace).unwrap();
    app.handle(Action::Backspace).unwrap();
    type_text(&mut app, "*.txt");
    app.handle(Action::Enter).unwrap();
    let marked: Vec<String> = app.active().marked.iter().map(|&i| app.active().items[i].name.clone()).collect();
    assert_eq!(marked.len(), 2, "{marked:?}");
    assert!(!marked.contains(&"a.txt".to_string()));
    // Esc cancels a dialog without changes.
    app.handle(Action::UnmarkMask).unwrap();
    // '+' typed inside the dialog is text, not a new dialog.
    app.handle(Action::MarkMask).unwrap();
    match &app.mode {
        Mode::Input(i) => assert!(i.text.ends_with('+'), "{}", i.text),
        _ => panic!("dialog closed"),
    }
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.active().marked.len(), 2);
}

#[test]
fn mask_in_image() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::MarkMask).unwrap();
    for _ in 0..3 {
        app.handle(Action::Backspace).unwrap();
    }
    type_text(&mut app, "*.B");
    app.handle(Action::Enter).unwrap();
    let marked: Vec<String> =
        app.active().marked.iter().map(|&i| app.active().items[i].name.trim().to_string()).collect();
    assert_eq!(marked, ["world"]);
}

#[test]
fn local_find() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::LocalFind).unwrap();
    type_text(&mut app, "b");
    assert_eq!(cursor_name(&app), "b.bin");
    app.handle(Action::Backspace).unwrap();
    type_text(&mut app, "g");
    assert_eq!(cursor_name(&app), "game.trd");
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert!(screen(&t).contains("Find:"));
    app.handle(Action::Enter).unwrap();
    // Plain letters no longer search after the dialog closed.
    app.handle(Action::Char('a')).unwrap();
    assert_eq!(cursor_name(&app), "game.trd");
}

#[test]
fn global_find() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::Find).unwrap();
    for _ in 0..3 {
        app.handle(Action::Backspace).unwrap();
    }
    type_text(&mut app, "deep*");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Found { .. }));
    let mut t = term(80, 25);
    draw(&mut t, &app);
    assert!(screen(&t).contains("deep.txt"));
    let first = app.active().items[1].name.clone();
    move_to(&mut app, &first);
    app.handle(Action::Enter).unwrap();
    match &app.active().source {
        PanelSource::Pc { dir } => assert!(dir.ends_with("subdir")),
        _ => panic!(),
    }
    assert_eq!(cursor_name(&app), "deep.txt");
}

#[test]
fn tab_switches_focus_and_quit() {
    let d = fixture();
    let mut app = app_in(d.path());
    assert_eq!(app.focus, Side::Left);
    app.handle(Action::Tab).unwrap();
    assert_eq!(app.focus, Side::Right);
    app.handle(Action::Down).unwrap();
    assert_eq!(app.right.cursor, 1);
    assert_eq!(app.left.cursor, 0);
    // Operations open dialogs now (tests/ops.rs); only the viewer is still a no-op.
    for a in [Action::View, Action::ViewAlt] {
        app.handle(a).unwrap();
    }
    assert!(!app.quit);
    app.handle(Action::Quit).unwrap();
    assert!(app.quit);
}

#[test]
fn scrolling_keeps_cursor_visible() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..100 {
        fs::write(d.path().join(format!("f{i:03}.txt")), b"x").unwrap();
    }
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    app.handle(Action::End).unwrap();
    draw(&mut t, &app);
    assert!(screen(&t).contains("f099.txt"));
    app.handle(Action::PgUp).unwrap();
    draw(&mut t, &app);
    // 101 rows (`..` + 100 files), 21 per page: End -> 100, PgUp -> 79.
    assert_eq!(app.active().cursor, 79);
    assert_eq!(cursor_name(&app), "f078.txt");
    assert!(screen(&t).contains("f078.txt"));
}

#[test]
fn degenerate_sizes_do_not_panic() {
    let d = fixture();
    let app = app_in(d.path());
    for (w, h) in [(0, 0), (1, 1), (0, 5), (5, 0)] {
        let mut t = term(w, h);
        draw(&mut t, &app);
    }
}

#[test]
fn empty_dir_and_empty_panel() {
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    assert_eq!(app.active().items.len(), 1);
    let all = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::PgUp,
        Action::PgDn,
        Action::End,
        Action::Home,
        Action::Mark,
        Action::Sort(SortMode::Name),
    ];
    let mut t = term(80, 25);
    // An empty folder (only `..`) and a panel with no rows at all (a root with nothing in it).
    for clear in [false, true] {
        if clear {
            app.left.items.clear();
            app.left.cursor = 0;
        }
        for a in all {
            app.handle(a).unwrap();
            draw(&mut t, &app);
        }
        app.handle(Action::MarkMask).unwrap();
        app.handle(Action::Enter).unwrap();
        app.handle(Action::LocalFind).unwrap();
        type_text(&mut app, "zz");
        app.handle(Action::LocalFind).unwrap();
        app.handle(Action::Cancel).unwrap();
        draw(&mut t, &app);
        assert!(app.active().marked.is_empty());
    }
    app.handle(Action::Enter).unwrap();
}

#[test]
fn vanished_dir_error_in_its_window() {
    let d = fixture();
    let mut app = app_in(d.path());
    move_to(&mut app, "subdir");
    fs::remove_dir_all(d.path().join("subdir")).unwrap();
    assert!(app.handle(Action::Enter).is_err());
    assert!(app.last_error.is_some());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let r = rows(&t);
    assert!(r.iter().any(|l| l.contains("Cannot read folder")) && r.iter().any(|l| l.contains("[ OK ]")), "{}", r.join("\n"));
    assert!(r[24].contains("5Copy"));
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(cursor_name(&app), "subdir");
    // The next action clears the message.
    app.handle(Action::Up).unwrap();
    draw(&mut t, &app);
    assert!(rows(&t)[24].contains("5Copy"));
}

#[test]
fn wide_names_keep_columns() {
    let d = tempfile::tempdir().unwrap();
    for n in ["日本.txt", "日本語のファイル名.txt", "plain.txt"] {
        fs::write(d.path().join(n), b"12345").unwrap();
    }
    let app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&mut t, &app);
    // Name field is 12 cells, then a space and a 10-cell right-aligned size: the last
    // digit of the size is at x = 1 + 12 + 1 + 9 = 23 on every file row.
    let file_rows: Vec<u16> = (2..21).filter(|&y| sym(&t, 23, y) != " ").collect();
    assert_eq!(file_rows.len(), 4, "{}", screen(&t)); // `..` (SUB-DIR) + 3 files
    for y in file_rows.iter().skip(1) {
        assert_eq!(sym(&t, 23, *y), "5", "row {y}:\n{}", screen(&t));
        assert_eq!(sym(&t, 39, *y), "║");
    }
}

#[test]
fn dsk_panel_columns_and_free_space() {
    use zxsn_core::disk::DskImage;
    use zxsn_core::image::Image;
    use zxsn_core::plus3::{Plus3File, Plus3Header};
    use zxsn_core::transfer::Transfer;
    let d = tempfile::tempdir().unwrap();
    let mut img = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let h = Plus3Header { typ: 3, length: 6912, param1: 16384, param2: 32768 };
    let f = Plus3File { name: *b"SCREEN  ", ext: *b"SCR", user: 0, header: Some(h), data: vec![0; 6912] };
    img.save_transfer(&Transfer::Plus3(f)).unwrap();
    fs::write(d.path().join("disk.dsk"), img.to_bytes()).unwrap();
    fs::write(d.path().join("blank.dsk"), DskImage::blank_plus3().to_bytes()).unwrap();
    let mut app = app_in(d.path());
    move_to(&mut app, "disk.dsk");
    app.handle(Action::Enter).unwrap();
    for (w, h) in [(80, 25), (200, 60)] {
        let mut t = term(w, h);
        draw(&mut t, &app);
        let s = screen(&t);
        assert!(s.contains("User"), "{s}");
        assert!(s.contains("free: 166K"), "{s}");
        assert!(s.contains("SCREEN.SCR"), "{s}");
        assert!(s.contains("16384"), "{s}");
    }
    app.handle(Action::Parent).unwrap();
    move_to(&mut app, "blank.dsk");
    app.handle(Action::Enter).unwrap();
    for (w, h) in [(80, 25), (200, 60)] {
        let mut t = term(w, h);
        draw(&mut t, &app);
        let s = screen(&t);
        assert!(s.contains("User") && s.contains("free: 173K"), "{s}");
    }
}

mod common;

#[test]
fn zip_panel_renders() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(
        &d.path().join("g.zip"),
        &[("demo/", b""), ("demo/b.scl", b"S"), ("a.trd", &[1u8; 1234])],
    );
    let mut app = app_in(d.path());
    move_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    for (w, h) in [(80, 25), (200, 60)] {
        let mut t = term(w, h);
        draw(&mut t, &app);
        let s = screen(&t);
        assert!(s.contains(" g.zip/ "), "{s}");
        assert!(s.contains("demo") && s.contains("SUB-DIR"), "{s}");
        assert!(s.contains("a.trd") && s.contains("1,234"), "{s}");
        assert!(s.contains("15-03-24") && s.contains("13:45"), "{s}");
    }
    move_to(&mut app, "demo");
    app.handle(Action::Enter).unwrap();
    let mut t = term(80, 25);
    draw(&mut t, &app);
    let s = screen(&t);
    assert!(s.contains(" g.zip/demo/ ") && s.contains("b.scl"), "{s}");
}

#[test]
fn zip_image_renders() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    t.save(&zx(b"hello", b'C')).unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("demo/", b""), ("demo/a.trd", &t.disk.to_bytes())]);
    let mut app = app_in(d.path());
    move_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    move_to(&mut app, "demo");
    app.handle(Action::Enter).unwrap();
    move_to(&mut app, "a.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
    let mut term = term(80, 25);
    draw(&mut term, &app);
    let s = screen(&term);
    assert!(s.contains("g.zip/demo/a.trd "), "{s}");
    assert!(s.contains("hello"), "{s}");
}

fn set_age(path: &Path, secs_ago: u64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
    fs::File::options().write(true).open(path).unwrap().set_modified(t).unwrap();
}

#[test]
fn the_same_sort_key_again_reverses_and_date_sorts_newest_first() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("zdir")).unwrap();
    fs::create_dir(d.path().join("adir")).unwrap();
    for (n, ago) in [("a.txt", 300), ("b.txt", 100), ("c.txt", 200)] {
        fs::write(d.path().join(n), n).unwrap();
        set_age(&d.path().join(n), ago);
    }
    let mut app = app_in(d.path());
    let names = |app: &App| app.active().items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    assert_eq!(names(&app)[1..], ["adir", "zdir", "a.txt", "b.txt", "c.txt"]);
    assert!(!app.active().reverse);
    // Again: reversed, folders still first.
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    assert!(app.active().reverse);
    assert_eq!(names(&app)[1..], ["zdir", "adir", "c.txt", "b.txt", "a.txt"]);
    // A third time: back.
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    assert_eq!(names(&app)[1..], ["adir", "zdir", "a.txt", "b.txt", "c.txt"]);
    // Another key starts in the normal order.
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    app.handle(Action::Sort(SortMode::Date)).unwrap();
    assert!(!app.active().reverse);
    // (folder dates are not set here: only the files are compared)
    assert_eq!(names(&app)[3..], ["b.txt", "c.txt", "a.txt"]);
    app.handle(Action::Sort(SortMode::Date)).unwrap();
    assert_eq!(names(&app)[3..], ["a.txt", "c.txt", "b.txt"]);
    // Unsorted never reverses.
    app.handle(Action::Sort(SortMode::Unsorted)).unwrap();
    app.handle(Action::Sort(SortMode::Unsorted)).unwrap();
    assert!(!app.active().reverse);
    // The letter in the top border: a capital when reversed.
    let mut t = term(100, 25);
    app.handle(Action::Sort(SortMode::Size)).unwrap();
    app.handle(Action::Sort(SortMode::Size)).unwrap();
    draw(&mut t, &app);
    assert_eq!(sym(&t, 2, 0), "S", "{}", screen(&t));
    app.handle(Action::Sort(SortMode::Size)).unwrap();
    draw(&mut t, &app);
    assert_eq!(sym(&t, 2, 0), "s");
}

#[test]
fn reverse_sort_is_kept_over_an_image_and_in_the_setup() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    move_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    // An image opens in catalog order, not reversed.
    assert!(!app.active().reverse);
    app.capture_setup();
    assert_eq!(app.cfg.setup.left.reverse, Some(true));
    assert_eq!(app.cfg.setup.left.sort, Some(SortMode::Name));
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(app.active().reverse);
    assert_eq!(app.active().sort, SortMode::Name);
    // sn.toml: written, read back and applied.
    let (cfg, msg) = zxsn::config::Config::parse("[panels]\nleft_sort = \"date\"\nleft_reverse = true\n");
    assert!(msg.is_none(), "{msg:?}");
    let mut app2 = app_in(d.path());
    app2.cfg = cfg;
    app2.apply_setup();
    assert_eq!((app2.left.sort, app2.left.reverse), (SortMode::Date, true));
    assert_eq!((app2.right.sort, app2.right.reverse), (SortMode::Ext, false));
}
