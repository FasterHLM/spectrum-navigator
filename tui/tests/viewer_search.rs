//! F7 in the viewer: text and hex search, Shift+F7 for the next match,
//! wrapping and the messages.

use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::viewer::{parse_hex, Hit, ViewMode, Viewer};

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn open(dir: &Path, name: &str) -> App {
    let mut app = app_in(dir);
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if app.active().items[app.active().cursor].name.trim_end() == name {
            break;
        }
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::View).unwrap();
    app
}

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
}

fn draw(app: &App, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    term.backend().buffer().clone()
}

fn row_text(b: &Buffer, y: u16) -> String {
    (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect()
}

/// The text of the cells drawn reversed in the body.
fn marked(b: &Buffer) -> Vec<(u16, String)> {
    let mut out = Vec::new();
    for y in 1..b.area.height - 1 {
        let s: String = (0..b.area.width)
            .filter(|&x| b[(x, y)].modifier.contains(Modifier::REVERSED))
            .map(|x| b[(x, y)].symbol().to_string())
            .collect();
        if !s.is_empty() {
            out.push((y, s));
        }
    }
    out
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn search(app: &mut App, s: &str) {
    app.handle(Action::Compact).unwrap(); // F7
    assert!(viewer(app).searching());
    type_text(app, s);
    app.handle(Action::Enter).unwrap();
}

fn lines_file(dir: &Path) {
    let text: String = (1..=100).map(|i| format!("line {i} of the text\r\n")).collect();
    fs::write(dir.join("t.txt"), text).unwrap();
}

#[test]
fn text_search_finds_scrolls_highlights_and_repeats() {
    let d = tempfile::tempdir().unwrap();
    lines_file(d.path());
    let mut app = open(d.path(), "t.txt");
    search(&mut app, "line 42 ");
    assert!(!viewer(&app).searching());
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 41, col: 0, len: 8 }));
    assert_eq!(viewer(&app).note(), None);
    let b = draw(&app, 80, 25);
    assert_eq!(marked(&b).len(), 1);
    let (y, s) = &marked(&b)[0];
    assert_eq!(s, "line 42 ");
    assert!(row_text(&b, *y).starts_with("line 42 of the text"));

    // Shift+F7: the next match; "line 4" matches line 4, 40..49, so go on from 42.
    search_next_all(&mut app);
}

fn search_next_all(app: &mut App) {
    // The query is "line 42 ": only one line has it, so the next one wraps to it again.
    app.handle(Action::FindNext).unwrap();
    assert_eq!(viewer(app).note(), Some("Search wrapped"));
    assert_eq!(viewer(app).hit(), Some(Hit::Text { line: 41, col: 0, len: 8 }));
    let b = draw(app, 80, 25);
    assert!(row_text(&b, 0).contains("Search wrapped"));
    // The note goes with the next key.
    app.handle(Action::Down).unwrap();
    assert_eq!(viewer(app).note(), None);
}

#[test]
fn next_walks_the_matches_and_wraps() {
    let d = tempfile::tempdir().unwrap();
    lines_file(d.path());
    let mut app = open(d.path(), "t.txt");
    search(&mut app, "LINE 9");
    // Case ignored by default: lines 9, 90..99.
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 8, col: 0, len: 6 }));
    for want in 89..=98 {
        app.handle(Action::FindNext).unwrap();
        assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: want, col: 0, len: 6 }));
        assert_eq!(viewer(&app).note(), None);
    }
    app.handle(Action::FindNext).unwrap();
    assert_eq!(viewer(&app).note(), Some("Search wrapped"));
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 8, col: 0, len: 6 }));
    // The match is on the screen.
    let b = draw(&app, 80, 25);
    assert_eq!(marked(&b).first().map(|m| m.1.as_str()), Some("line 9"));
}

#[test]
fn case_option_and_not_found() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), "Hello World\r\nhello again\r\n").unwrap();
    let mut app = open(d.path(), "t.txt");
    // Ignoring case: both lines.
    search(&mut app, "HELLO");
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 0, col: 0, len: 5 }));
    app.handle(Action::FindNext).unwrap();
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 1, col: 0, len: 5 }));
    // Case sensitive: the box is the second after the line (Tab, Space).
    app.handle(Action::Compact).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(viewer(&app).note(), Some("Not found"), "HELLO in capitals is nowhere");
    // The hit stays where it was.
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 1, col: 0, len: 5 }));
    search(&mut app, "o W");
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 0, col: 4, len: 3 }));
    assert_eq!(viewer(&app).note(), Some("Search wrapped"));
}

#[test]
fn cyrillic_ignores_case_and_a_long_line_wraps_the_highlight() {
    let d = tempfile::tempdir().unwrap();
    let mut long = "x".repeat(75);
    long.push_str("NEEDLE tail");
    fs::write(d.path().join("t.txt"), format!("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}\r\n{long}\r\n")).unwrap();
    let mut app = open(d.path(), "t.txt");
    assert_eq!(viewer(&app).encoding(), zxsn_core::Encoding::Utf8);
    search(&mut app, "\u{43f}\u{440}\u{438}\u{432}");
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 0, col: 0, len: 4 }));
    search(&mut app, "needle");
    assert_eq!(viewer(&app).hit(), Some(Hit::Text { line: 1, col: 75, len: 6 }));
    // 80 columns: the match starts at column 75 and goes on in the next row.
    let b = draw(&app, 80, 25);
    let m = marked(&b);
    assert_eq!(m.iter().map(|m| m.1.as_str()).collect::<Vec<_>>(), ["NEEDL", "E"]);
}

#[test]
fn hex_search_in_the_hex_view_scrolls_to_the_row() {
    let d = tempfile::tempdir().unwrap();
    let mut data = vec![0u8; 1024];
    data[0x2F8..0x2FB].copy_from_slice(&[0xF3, 0x00, 0xC9]);
    data[0x3A5..0x3A8].copy_from_slice(&[0xF3, 0x00, 0xC9]);
    fs::write(d.path().join("a.bin"), &data).unwrap();
    let mut app = open(d.path(), "a.bin");
    app.handle(Action::EditParams).unwrap(); // F4: Hex
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    // In the hex view the Hex box starts checked.
    search(&mut app, "f3 00 c9");
    assert_eq!(viewer(&app).hit(), Some(Hit::Bytes { off: 0x2F8, len: 3 }));
    let b = draw(&app, 80, 25);
    let rows = marked(&b);
    // Hex digits and the character cells of the three bytes.
    assert_eq!(rows.len(), 1);
    assert!(rows[0].1.starts_with("F300C9"), "{:?}", rows[0]);
    let y = rows[0].0;
    assert!(row_text(&b, y).starts_with("000002F0"), "{}", row_text(&b, y));
    app.handle(Action::FindNext).unwrap();
    assert_eq!(viewer(&app).hit(), Some(Hit::Bytes { off: 0x3A5, len: 3 }));
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, marked(&b)[0].0).starts_with("000003A0"));
    app.handle(Action::FindNext).unwrap();
    assert_eq!(viewer(&app).note(), Some("Search wrapped"));
    assert_eq!(viewer(&app).hit(), Some(Hit::Bytes { off: 0x2F8, len: 3 }));
}

#[test]
fn hex_box_in_the_text_view_goes_to_the_hex_view() {
    let d = tempfile::tempdir().unwrap();
    let mut data = b"some text here\r\n".to_vec();
    data.extend_from_slice(&[0xF3, 0x00, 0xC9]);
    fs::write(d.path().join("a.bin"), &data).unwrap();
    let mut app = open(d.path(), "a.bin");
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::Compact).unwrap();
    type_text(&mut app, "F3 00 C9");
    app.handle(Action::Tab).unwrap(); // Ignore case
    app.handle(Action::Tab).unwrap(); // Hex bytes
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    assert_eq!(viewer(&app).hit(), Some(Hit::Bytes { off: 16, len: 3 }));

    // Text typed in the hex view (Hex box off) is searched as bytes.
    app.handle(Action::Compact).unwrap();
    type_text(&mut app, "TEXT");
    app.handle(Action::Down).unwrap(); // Ignore case
    app.handle(Action::Down).unwrap(); // Hex bytes
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(viewer(&app).hit(), Some(Hit::Bytes { off: 5, len: 4 }));
}

#[test]
fn bad_hex_keeps_the_window_and_empty_text_closes_it() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.bin"), [1u8, 2, 3]).unwrap();
    let mut app = open(d.path(), "a.bin");
    app.handle(Action::EditParams).unwrap();
    search(&mut app, "F3 0");
    // "0" alone is a byte, so this is good: 0xF3 0x00, just not found.
    assert_eq!(viewer(&app).note(), Some("Not found"));
    app.handle(Action::Compact).unwrap();
    type_text(&mut app, "XYZ");
    app.handle(Action::Enter).unwrap();
    assert!(viewer(&app).searching(), "the window stays to mend the text");
    assert_eq!(viewer(&app).note(), Some("Bad hex bytes"));
    app.handle(Action::Cancel).unwrap();
    assert!(!viewer(&app).searching());
    // Esc in the window closes only the window.
    assert!(matches!(app.mode, Mode::Viewer(_)));
    // Shift+F7 with no query opens the window.
    let mut app = open(d.path(), "a.bin");
    app.handle(Action::FindNext).unwrap();
    assert!(viewer(&app).searching());
}

#[test]
fn basic_and_catalog_modes_search_the_shown_lines() {
    use zxsn::viewer::{self, BasicInfo, ViewSource};
    let src = ViewSource {
        name: "cat".into(),
        data: vec![0; 4],
        truncated: false,
        basic: None,
        catalog: Some(vec!["Title".into(), "alpha".into(), "beta".into(), "gamma beta".into()]),
        catalog_header: 1,
    };
    let mut v = viewer::open(src);
    assert_eq!(v.mode, ViewMode::Catalog);
    v.key(Action::Compact);
    for c in "BETA".chars() {
        v.key(Action::Char(c));
    }
    v.key(Action::Enter);
    assert_eq!(v.hit(), Some(Hit::Text { line: 2, col: 0, len: 4 }));
    v.key(Action::FindNext);
    assert_eq!(v.hit(), Some(Hit::Text { line: 3, col: 6, len: 4 }));

    let prog = vec![0u8, 10, 6, 0, 0xEA, b' ', b'h', b'i', 0x0D];
    let mut b = viewer::open(ViewSource {
        name: "p".into(),
        data: prog.clone(),
        truncated: false,
        basic: Some(BasicInfo::new(prog.len(), 0x8000)),
        catalog: None,
        catalog_header: 0,
    });
    assert_eq!(b.mode, ViewMode::Basic);
    b.key(Action::Compact);
    for c in "hi".chars() {
        b.key(Action::Char(c));
    }
    b.key(Action::Enter);
    assert!(matches!(b.hit(), Some(Hit::Text { line: 0, len: 2, .. })), "{:?}", b.hit());
}

#[test]
fn keys_hint_and_parse() {
    // F7 is the search in the viewer, Shift+F7 the next match.
    let cfg = zxsn::config::Config::default();
    let mut r = KeyResolver::new();
    let f7 = KeyEvent::new(KeyCode::F(7), KeyModifiers::NONE);
    assert_eq!(r.feed(f7, &cfg, Ctx::Viewer, Instant::now()), Some(Action::Compact));
    let sf7 = KeyEvent::new(KeyCode::F(7), KeyModifiers::SHIFT);
    assert_eq!(r.feed(sf7, &cfg, Ctx::Viewer, Instant::now()), Some(Action::FindNext));
    assert_eq!(cfg.keys.get("shift+f7"), Some(&Action::FindNext));

    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "abc").unwrap();
    let app = open(d.path(), "a.txt");
    let b = draw(&app, 80, 25);
    let hint = row_text(&b, 24);
    assert!(hint.contains("F7 Search") && hint.contains("Shift+F7 Next"), "{hint}");

    assert_eq!(parse_hex("F3 00 C9"), Some(vec![0xF3, 0, 0xC9]));
    assert_eq!(parse_hex("f300c9"), Some(vec![0xF3, 0, 0xC9]));
    assert_eq!(parse_hex("0xF3, #00 $C9 7"), Some(vec![0xF3, 0, 0xC9, 7]));
    assert_eq!(parse_hex("F30"), None);
    assert_eq!(parse_hex("GG"), None);
    assert_eq!(parse_hex("  "), None);
}

#[test]
fn the_window_draws_with_boxes_and_a_cursor() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "abc").unwrap();
    let mut app = open(d.path(), "a.txt");
    app.handle(Action::Compact).unwrap();
    type_text(&mut app, "ab");
    let b = draw(&app, 80, 25);
    let all: String = (0..25).map(|y| row_text(&b, y)).collect::<Vec<_>>().join("\n");
    assert!(all.contains("Search for") && all.contains("[x] Ignore case") && all.contains("[ ] Hex bytes"), "{all}");
    assert!(viewer(&app).cursor().is_some());
}

/// The mouse works in the F7 window like in other input windows: a click on the field
/// focuses it, on a check box toggles it, on a button answers; the wheel and a click
/// outside leave it open.
#[test]
fn the_search_window_takes_the_mouse() {
    use zxsn::mouse::{MouseEvent, MouseKind};
    let d = tempfile::tempdir().unwrap();
    lines_file(d.path());
    let mut app = open(d.path(), "t.txt");
    let cell = |app: &App, s: &str| -> (u16, u16) {
        let b = draw(app, 80, 25);
        for y in 0..25 {
            let t = row_text(&b, y);
            if let Some(i) = t.find(s) {
                return (t[..i].chars().count() as u16, y);
            }
        }
        panic!("no {s:?} on the screen");
    };
    let click = |app: &mut App, (x, y): (u16, u16)| app.mouse(MouseEvent { kind: MouseKind::Click, col: x, row: y }).unwrap();
    app.handle(Action::Compact).unwrap();
    assert!(viewer(&app).searching());
    // Ignore case is on; a click on its row toggles it, a second one turns it on again.
    let (x, y) = cell(&app, "Ignore case");
    assert!(row_text(&draw(&app, 80, 25), y).contains("[x] Ignore case"));
    click(&mut app, (x + 3, y));
    assert!(row_text(&draw(&app, 80, 25), y).contains("[ ] Ignore case"));
    click(&mut app, (x, y));
    assert!(row_text(&draw(&app, 80, 25), y).contains("[x] Ignore case"));
    // The hex box toggles too.
    let (hx, hy) = cell(&app, "Hex bytes");
    click(&mut app, (hx, hy));
    assert!(row_text(&draw(&app, 80, 25), hy).contains("[x] Hex bytes"));
    click(&mut app, (hx, hy));
    // A click on the field focuses it: the typed text lands there.
    click(&mut app, (x, y));
    let (fx, fy) = cell(&app, "Search for");
    click(&mut app, (fx + 12, fy));
    type_text(&mut app, "line 42 ");
    // A click outside the window and the wheel leave it open.
    click(&mut app, (0, 0));
    app.mouse(MouseEvent { kind: MouseKind::Wheel(-1), col: 5, row: 5 }).unwrap();
    assert!(viewer(&app).searching());
    // Enter by key finds the text.
    app.handle(Action::Enter).unwrap();
    assert!(!viewer(&app).searching());
    assert!(marked(&draw(&app, 80, 25)).iter().any(|(_, s)| s.contains("line 42")), "{:?}", marked(&draw(&app, 80, 25)));
    // The hints are buttons: Cancel closes the window, OK answers (empty: closes too).
    app.handle(Action::Compact).unwrap();
    let p = cell(&app, "Esc - Cancel");
    click(&mut app, p);
    assert!(!viewer(&app).searching());
    app.handle(Action::Compact).unwrap();
    let p = cell(&app, "Enter - OK");
    click(&mut app, p);
    assert!(!viewer(&app).searching(), "OK with the last text searches and closes");
}
