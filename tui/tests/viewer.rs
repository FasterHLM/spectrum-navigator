use std::fs;
use std::path::Path;
use std::time::Instant;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::viewer::{hex, ViewMode, ViewSource, Viewer};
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

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
}

fn is_viewer(app: &App) -> bool {
    matches!(app.mode, Mode::Viewer(_))
}

fn draw(app: &App, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    term.backend().buffer().clone()
}

fn row_text(b: &Buffer, y: u16) -> String {
    (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect()
}

fn scr_bytes() -> Vec<u8> {
    let mut d = vec![0u8; 6912];
    d[6144..].fill(0b00_000_111); // paper black, ink white
    d[0] = 0x80;
    d
}

#[test]
fn hex_width() {
    assert_eq!(hex::bytes_per_row(80), 16);
    assert_eq!(hex::bytes_per_row(78), 16);
    assert_eq!(hex::bytes_per_row(77), 8);
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.bin"), (0..64u8).collect::<Vec<_>>()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.bin");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::EditParams).unwrap(); // F4
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 1).starts_with("00000000  00 01 02"));
    assert!(row_text(&b, 2).starts_with("00000010  10 11 12"));
    assert!(row_text(&b, 4).starts_with("00000030  30 31"));
    let b = draw(&app, 60, 25);
    assert!(row_text(&b, 2).starts_with("00000008  08 09"));
}

#[test]
fn view_pc_file_modes_and_close() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), "one\r\n\ttwo\n").unwrap();
    fs::write(d.path().join("p.scr"), scr_bytes()).unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    let mut app = app_in(d.path());

    // directory and `..`: nothing happens
    go_to(&mut app, "sub");
    app.handle(Action::View).unwrap();
    assert!(!is_viewer(&app));
    go_to(&mut app, "..");
    app.handle(Action::View).unwrap();
    assert!(!is_viewer(&app));

    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("t.txt"));
    assert!(row_text(&b, 1).starts_with("one"));
    assert!(row_text(&b, 2).starts_with("        two"));
    // Text -> Hex -> Text (no Screen for this length)
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    // other actions are ignored; Esc closes
    app.handle(Action::Copy).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(is_viewer(&app));
    assert_eq!(app.focus, Side::Left);
    app.handle(Action::Cancel).unwrap();
    assert!(!is_viewer(&app));
    for close in [Action::Quit, Action::View] {
        app.handle(Action::View).unwrap();
        app.handle(close).unwrap();
        assert!(!is_viewer(&app));
        assert!(!app.quit);
    }

    // SCR: data like any other, Text -> Hex -> Text
    go_to(&mut app, "p.scr");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::Cancel).unwrap();
    // Alt+F3 forces Text
    app.handle(Action::ViewAlt).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
}

#[test]
fn view_inside_image() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let mut body = b"hello from trd".to_vec();
    body.resize(256, 0);
    t.save(&ZxFile { name: b"note".to_vec(), typ: b'C', start: 0x6000, length: 14, sectors: 1, line: None, body })
        .unwrap();
    let mut scr = scr_bytes();
    scr.resize(27 * 256, 0);
    t.save(&ZxFile { name: b"pic".to_vec(), typ: b'C', start: 0x4000, length: 6912, sectors: 27, line: None, body: scr })
        .unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();

    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "<<");
    app.handle(Action::View).unwrap();
    assert!(!is_viewer(&app));

    go_to(&mut app, "note");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).data(), b"hello from trd");
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("hello from trd"));
    app.handle(Action::Cancel).unwrap();

    go_to(&mut app, "pic");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).data().len(), 6912);
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::ViewAlt).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
}

#[test]
fn scrolling_text() {
    let d = tempfile::tempdir().unwrap();
    let text: String = (0..100).map(|i| format!("line {i}\n")).collect();
    fs::write(d.path().join("t.txt"), text).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    draw(&app, 80, 25); // sets the viewport: 23 body rows
    app.handle(Action::Down).unwrap();
    assert_eq!(viewer(&app).scroll, 1);
    app.handle(Action::Up).unwrap();
    app.handle(Action::Up).unwrap();
    assert_eq!(viewer(&app).scroll, 0);
    app.handle(Action::PgDn).unwrap();
    assert_eq!(viewer(&app).scroll, 23);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("line 23"));
    app.handle(Action::End).unwrap();
    assert_eq!(viewer(&app).scroll, 100 - 23);
    app.handle(Action::Down).unwrap();
    assert_eq!(viewer(&app).scroll, 77);
    app.handle(Action::PgUp).unwrap();
    assert_eq!(viewer(&app).scroll, 54);
    app.handle(Action::Home).unwrap();
    assert_eq!(viewer(&app).scroll, 0);
    // a mode change resets the position
    app.handle(Action::End).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).scroll, 0);
}

#[test]
fn text_wraps_to_window_width() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), "abcdefghij\nxy\n").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    let b = draw(&app, 4, 6);
    assert!(row_text(&b, 1).starts_with("abcd"));
    assert!(row_text(&b, 2).starts_with("efgh"));
    assert!(row_text(&b, 3).starts_with("ij  "));
    assert!(row_text(&b, 4).starts_with("xy  "));
}

/// Screen-sized data (SCR 6912, XPC 18432 bytes) is data like any other:
/// F3, Alt+F3 and every F4 step stay in Text and Hex, never a picture.
#[test]
fn screen_sized_files_never_enter_a_screen_mode() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("p.scr"), scr_bytes()).unwrap();
    fs::write(d.path().join("p.xpc"), vec![0x41u8; 18432]).unwrap();
    let mut app = app_in(d.path());
    for name in ["p.scr", "p.xpc"] {
        for open in [Action::View, Action::ViewAlt] {
            go_to(&mut app, name);
            app.handle(open).unwrap();
            assert_eq!(viewer(&app).mode, ViewMode::Text, "{name}");
            let mut seen = Vec::new();
            for _ in 0..4 {
                app.tick(Instant::now());
                let b = draw(&app, 80, 25);
                assert!(!row_text(&b, 0).contains("Screen"), "{name}: {}", row_text(&b, 0));
                assert!(!row_text(&b, 24).contains("Layout"), "{name}: no XPC layout key");
                seen.push(viewer(&app).mode);
                app.handle(Action::EditParams).unwrap();
            }
            assert_eq!(seen, [ViewMode::Text, ViewMode::Hex, ViewMode::Text, ViewMode::Hex], "{name}");
            // Space does nothing; small windows do not panic.
            app.handle(Action::Char(' ')).unwrap();
            assert_eq!(viewer(&app).mode, ViewMode::Text);
            let _ = draw(&app, 5, 3);
            let _ = draw(&app, 1, 1);
            app.handle(Action::Cancel).unwrap();
        }
    }
    // The text of an XPC: its bytes.
    go_to(&mut app, "p.xpc");
    app.handle(Action::View).unwrap();
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("AAAA"));
}

#[test]
fn big_file_is_cut_with_a_note() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("big.txt"), vec![b'a'; 4 * 1024 * 1024 + 10]).unwrap();
    fs::write(d.path().join("ok.txt"), vec![b'a'; 100]).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "big.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).data().len(), 4 * 1024 * 1024);
    assert!(row_text(&draw(&app, 80, 25), 0).contains("first 4 MiB"));
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "ok.txt");
    app.handle(Action::View).unwrap();
    assert!(!row_text(&draw(&app, 80, 25), 0).contains("4 MiB"));
}

#[test]
fn hobeta_wrapped_screen_is_shown_without_header() {
    let d = tempfile::tempdir().unwrap();
    let f = ZxFile {
        name: b"pic     ".to_vec(),
        typ: b'C',
        start: 16384,
        length: 6912,
        sectors: 27,
        line: None,
        body: scr_bytes(),
    };
    let mut file = zxsn_core::hobeta::header(&f).to_vec();
    file.extend_from_slice(&f.body);
    assert_eq!(file.len(), 6929);
    fs::write(d.path().join("pic.$c"), &file).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "pic.$c");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).data(), &scr_bytes()[..]);
    assert_eq!(viewer(&app).mode, ViewMode::Text);
}

// ------------------------------------------------------- encodings and BASIC

use zxsn_core::Encoding;

/// A stored BASIC line: number (big-endian), length, text, 0x0D.
fn basic_line(n: u16, text: &[u8]) -> Vec<u8> {
    let mut v = n.to_be_bytes().to_vec();
    v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
    v.extend_from_slice(text);
    v.push(0x0D);
    v
}

/// `10 PRINT "HI"` / `20 GO TO 10` followed by a variable; also the program length.
fn basic_prog() -> (Vec<u8>, usize) {
    let mut p = basic_line(10, b"\xF5\"HI\"");
    p.extend(basic_line(20, b"\xEC10\x0E\x00\x00\x0A\x00\x00"));
    let n = p.len();
    p.extend_from_slice(b"\x61\x00\x00\x01\x00\x00\x80"); // variable a and the end mark
    (p, n)
}

#[test]
fn f8_cycles_encodings_and_title_shows_it() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), [0xC0, 0xC1, b'`']).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Cp866);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Text CP866]"), "{}", row_text(&b, 0));
    assert!(row_text(&b, 1).starts_with("└┴`"));
    assert!(row_text(&b, 24).contains("F8"));
    let expect = [("CP1251", "АБ`"), ("KOI8-R", "юа`"), ("UTF-8", "..`"), ("ZX", "USR STR$ £"), ("CP866", "└┴`")];
    for (label, text) in expect {
        app.handle(Action::Delete).unwrap(); // F8 in the viewer
        let b = draw(&app, 80, 25);
        assert!(row_text(&b, 0).contains(&format!("[Text {label}]")), "{}", row_text(&b, 0));
        assert!(row_text(&b, 1).starts_with(text), "{label}: {}", row_text(&b, 1));
    }
    // Hex: the character column follows the encoding; a keyword byte is one cell.
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Delete).unwrap();
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Hex CP1251]"), "{}", row_text(&b, 0));
    assert!(row_text(&b, 1).contains("C0 C1 60") && row_text(&b, 1).contains("АБ`"));
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Delete).unwrap(); // UTF-8
    app.handle(Action::Delete).unwrap();
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Hex ZX]"));
    assert!(row_text(&b, 1).trim_end().ends_with("..£"), "{}", row_text(&b, 1));
}

#[test]
fn encoding_is_remembered_for_the_next_view() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), [0xC0]).unwrap();
    fs::write(d.path().join("p.scr"), scr_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Koi8r);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with('ю'));
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::ViewAlt).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Koi8r);
    app.handle(Action::Cancel).unwrap();
    // An SCR opens as text too, in the remembered encoding; F4 keeps it.
    go_to(&mut app, "p.scr");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Koi8r);
    assert!(row_text(&draw(&app, 80, 25), 0).contains("[Text KOI8-R]"));
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    assert!(row_text(&draw(&app, 80, 25), 0).contains("[Hex KOI8-R]"));
}

#[test]
fn trdos_basic_with_a_false_length_lists_its_loader() {
    // As HDE's boot.B: start 170 (all of it), length 6 (the "program": 4353
    // OVER USR with a false length #F340 and no 0x0D), the loader follows as
    // the variables up to its first 0x0D; autostart LINE 1.
    let d = tempfile::tempdir().unwrap();
    let mut body = vec![0x11, 0x01, 0x40, 0xF3, 0xDE, 0xC0];
    body.extend_from_slice(b"x\x8F\x3A\x76\x00\x00");
    body.resize(60, b'Q');
    body.push(0x0D);
    body.resize(170, 0x0D);
    body.extend_from_slice(&[0x80, 0xAA, 1, 0]);
    body.resize(256, 0);
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let f = ZxFile { name: b"boot".to_vec(), typ: b'B', start: 170, length: 6, sectors: 1, line: None, body };
    t.save(&f).unwrap();
    fs::write(d.path().join("hde.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "hde.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "boot");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert_eq!(viewer(&app).data().len(), 170, "the viewer gets program and variables");
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic  LINE 1]"), "{}", row_text(&b, 0));
    assert!(row_text(&b, 1).starts_with("4353 OVER USR x█:v"), "{}", row_text(&b, 1));
    assert!(row_text(&b, 1).trim_end().ends_with("QQQQ"), "{}", row_text(&b, 1));
    assert_eq!(row_text(&b, 2).trim_end(), "", "the line ends at the first 0x0D");
}

#[test]
fn basic_files_on_the_pc_without_hobeta_list_too() {
    use zxsn_core::plus3::header::build;
    use zxsn_core::plus3::Plus3Header;
    let d = tempfile::tempdir().unwrap();
    let (prog, n) = basic_prog();
    // a +3DOS file (as on a ZX Next SD card): the 128-byte header, the program
    let h = Plus3Header { typ: 0, length: prog.len() as u16, param1: 20, param2: n as u16 };
    let mut p3 = build(&h, prog.len()).to_vec();
    p3.extend_from_slice(&prog);
    p3.extend_from_slice(&[0x1A; 16]); // padding past the file size
    fs::write(d.path().join("GAME.BAS"), &p3).unwrap();
    // a raw TR-DOS dump (Alt+F5): program, variables, the autostart tail
    let mut raw = prog.clone();
    raw.extend_from_slice(&[0x80, 0xAA, 10, 0]);
    fs::write(d.path().join("prog.$b!"), &raw).unwrap();
    fs::write(d.path().join("code.$c!"), &raw).unwrap();
    // a +3DOS Code file and a QL SuperBASIC file stay text
    let c = Plus3Header { typ: 3, length: 4, param1: 32768, param2: 0x8000 };
    let mut code = build(&c, 4).to_vec();
    code.extend_from_slice(b"\xF5\xF5\xF5\xF5");
    fs::write(d.path().join("CODE.BIN"), &code).unwrap();
    fs::write(d.path().join("boot_bas"), b"100 PRINT \"QL\"\n110 STOP\n").unwrap();

    let mut app = app_in(d.path());
    for (name, title, first) in
        [("GAME.BAS", "[Basic  LINE 20]", "  10 PRINT \"HI\""), ("prog.$b!", "[Basic  LINE 10]", "  10 PRINT \"HI\"")]
    {
        go_to(&mut app, name);
        app.handle(Action::View).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Basic, "{name}");
        assert_eq!(viewer(&app).data(), &prog[..], "{name}: the data without header or tail");
        let b = draw(&app, 80, 25);
        assert!(row_text(&b, 0).contains(title), "{}", row_text(&b, 0));
        assert_eq!(row_text(&b, 1).trim_end(), first);
        assert_eq!(row_text(&b, 2).trim_end(), "  20 GO TO 10");
        assert_eq!(row_text(&b, 3).trim_end(), "");
        app.handle(Action::Cancel).unwrap();
    }
    for name in ["code.$c!", "CODE.BIN", "boot_bas"] {
        go_to(&mut app, name);
        app.handle(Action::View).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Text, "{name}");
        app.handle(Action::Cancel).unwrap();
    }
    assert_eq!(viewer_text_first(&mut app, "boot_bas"), "100 PRINT \"QL\"");
}

fn viewer_text_first(app: &mut App, name: &str) -> String {
    go_to(app, name);
    app.handle(Action::View).unwrap();
    let r = row_text(&draw(app, 80, 25), 1).trim_end().to_string();
    app.handle(Action::Cancel).unwrap();
    r
}

#[test]
fn basic_from_trd_opens_as_listing() {
    let d = tempfile::tempdir().unwrap();
    let (prog, n) = basic_prog();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 10, 0]); // autostart LINE 10
    body.resize(256, 0);
    let f = ZxFile { name: b"prog".to_vec(), typ: b'B', start: prog.len() as u16, length: n as u16, sectors: 1, line: None, body };
    t.save(&f).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "prog");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic  LINE 10]"), "{}", row_text(&b, 0));
    assert_eq!(row_text(&b, 1).trim_end(), "  10 PRINT \"HI\"");
    assert_eq!(row_text(&b, 2).trim_end(), "  20 GO TO 10");
    assert_eq!(row_text(&b, 3).trim_end(), "", "variables are not listed");
    // F8 does nothing in the listing
    app.handle(Action::Delete).unwrap();
    assert!(row_text(&draw(&app, 80, 25), 0).contains("[Basic  LINE 10]"));
    // F4: Basic -> Text -> Hex -> Basic; Text and Hex show all the data
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    assert_eq!(viewer(&app).data(), &prog[..]);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    app.handle(Action::Cancel).unwrap();
    // Alt+F3 opens as text; F4 still reaches the listing
    app.handle(Action::ViewAlt).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
}

#[test]
fn basic_without_autostart_and_screen_sized_program() {
    // A 6912-byte program is still a listing, never a screen.
    let d = tempfile::tempdir().unwrap();
    let mut text = vec![0xEA];
    text.resize(6912 - 5, b'x');
    let prog = basic_line(1, &text);
    assert_eq!(prog.len(), 6912);
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 0x00, 0x80]); // no autostart
    body.resize(28 * 256, 0);
    let f = ZxFile { name: b"big".to_vec(), typ: b'B', start: 6912, length: 6912, sectors: 28, line: None, body };
    t.save(&f).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "big");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic]"), "{}", row_text(&b, 0));
    assert!(row_text(&b, 1).starts_with("   1 REM xxx"));
    for m in [ViewMode::Text, ViewMode::Hex, ViewMode::Basic] {
        app.handle(Action::EditParams).unwrap();
        assert_eq!(viewer(&app).mode, m);
    }
}

#[test]
fn basic_from_hobeta_tap_and_dsk() {
    use zxsn_core::disk::DskImage;
    use zxsn_core::image::Image;
    use zxsn_core::plus3::{Plus3File, Plus3Header};
    use zxsn_core::tap::Tap;
    use zxsn_core::transfer::Transfer;

    let d = tempfile::tempdir().unwrap();
    let (prog, n) = basic_prog();
    // Hobeta $B on the PC
    let mut body = prog.clone();
    body.extend_from_slice(&[0x80, 0xAA, 20, 0]);
    body.resize(256, 0);
    let f = ZxFile { name: b"prog    ".to_vec(), typ: b'B', start: prog.len() as u16, length: n as u16, sectors: 1, line: None, body };
    let mut file = zxsn_core::hobeta::header(&f).to_vec();
    file.extend_from_slice(&f.body);
    fs::write(d.path().join("prog.$b"), &file).unwrap();
    // TAP: Program header (param1 autostart, param2 program length) and data
    let mut tap = Tap::new();
    let mut f10 = f.clone();
    f10.body[prog.len() + 2] = 10;
    tap.save(&f10).unwrap();
    fs::write(d.path().join("t.tap"), tap.to_bytes()).unwrap();
    // +3DOS: Program header, no autostart
    let mut img = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let h = Plus3Header { typ: 0, length: prog.len() as u16, param1: 0x8000, param2: n as u16 };
    let p3 = Plus3File { name: *b"PROG    ", ext: *b"BAS", user: 0, header: Some(h), data: prog.clone() };
    img.save_transfer(&Transfer::Plus3(p3)).unwrap();
    fs::write(d.path().join("p.dsk"), img.to_bytes()).unwrap();

    let mut app = app_in(d.path());
    go_to(&mut app, "prog.$b");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic  LINE 20]"), "{}", row_text(&b, 0));
    assert_eq!(row_text(&b, 2).trim_end(), "  20 GO TO 10");
    app.handle(Action::Cancel).unwrap();

    go_to(&mut app, "t.tap");
    app.handle(Action::Enter).unwrap();
    // `..`, the header block, the data block
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::View).unwrap();
    assert_ne!(viewer(&app).mode, ViewMode::Basic, "the header block itself is not a program");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic  LINE 10]"), "{}", row_text(&b, 0));
    assert_eq!(row_text(&b, 1).trim_end(), "  10 PRINT \"HI\"");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Parent).unwrap();

    go_to(&mut app, "p.dsk");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Basic]"), "{}", row_text(&b, 0));
    assert_eq!(row_text(&b, 2).trim_end(), "  20 GO TO 10");
    assert_eq!(row_text(&b, 3).trim_end(), "");
}

#[test]
fn non_basic_code_file_keeps_old_modes() {
    let d = tempfile::tempdir().unwrap();
    let (prog, _) = basic_prog();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let mut body = prog.clone();
    body.resize(256, 0);
    t.save(&ZxFile { name: b"code".to_vec(), typ: b'C', start: 0x6000, length: prog.len() as u16, sectors: 1, line: None, body })
        .unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "code");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Text CP866]"));
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
}

#[test]
fn basic_with_zero_program_length_shows_a_note() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let mut body = b"\x61\x00\x00\x01\x00\x00\x80".to_vec(); // only variables
    body.resize(256, 0);
    t.save(&ZxFile { name: b"vars".to_vec(), typ: b'B', start: 0, length: 7, sectors: 1, line: None, body }).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "vars");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert_eq!(row_text(&draw(&app, 80, 25), 1).trim_end(), zxsn::viewer::NO_LINES);
}

#[test]
fn zx_text_view_breaks_only_on_0d() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("t.txt"), b"a\nb\tc\rd").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.txt");
    app.handle(Action::View).unwrap();
    for _ in 0..4 {
        app.handle(Action::Delete).unwrap();
    }
    let b = draw(&app, 80, 25);
    assert!(row_text(&b, 0).contains("[Text ZX]"));
    assert_eq!(row_text(&b, 1).trim_end(), "a.b.c");
    assert_eq!(row_text(&b, 2).trim_end(), "d");
}

// ------------------------------------------------------------------ catalog

mod common;

fn catalog_trd() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"ELITE").unwrap()).unwrap();
    let mut body = b"hello".to_vec();
    body.resize(256, 0);
    t.save(&ZxFile { name: b"elite".to_vec(), typ: b'C', start: 0x6000, length: 5, sectors: 1, line: None, body: body.clone() })
        .unwrap();
    t.save(&ZxFile { name: b"loader".to_vec(), typ: b'B', start: 5, length: 5, sectors: 1, line: None, body }).unwrap();
    t.disk.to_bytes()
}

fn screen_rows(app: &App, w: u16, h: u16) -> Vec<String> {
    let b = draw(app, w, h);
    (0..h).map(|y| row_text(&b, y)).collect()
}

#[test]
fn f3_on_trd_shows_catalog_and_f4_cycles() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), catalog_trd()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let rows = screen_rows(&app, 80, 25);
    assert!(rows[0].contains("[Catalog]"), "{}", rows[0]);
    assert!(rows[1].starts_with("TR-DOS disk (TRD), label ELITE, 2 files"), "{}", rows[1]);
    assert!(rows.iter().any(|r| r.starts_with("elite    C")), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("loader   B")), "{rows:?}");
    assert!(!rows[24].contains("F8"), "no F8 in the catalog: {}", rows[24]);
    // F8 does nothing in the catalog.
    app.handle(Action::Delete).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Cp866);
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    // F4: Catalog -> Text -> Hex -> Catalog; Text and Hex show the raw image.
    for m in [ViewMode::Text, ViewMode::Hex, ViewMode::Catalog] {
        app.handle(Action::EditParams).unwrap();
        assert_eq!(viewer(&app).mode, m);
    }
    assert_eq!(viewer(&app).data().len(), 80 * 2 * 16 * 256);
    app.handle(Action::Cancel).unwrap();
    // Alt+F3 opens as text; F4 still reaches the catalog.
    app.handle(Action::ViewAlt).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
}

#[test]
fn f3_on_non_image_is_unchanged() {
    let d = tempfile::tempdir().unwrap();
    // As long as a TRD, but not one.
    fs::write(d.path().join("big.bin"), vec![0u8; 0x1000]).unwrap();
    fs::write(d.path().join("t.txt"), "plain").unwrap();
    let mut app = app_in(d.path());
    for name in ["big.bin", "t.txt"] {
        go_to(&mut app, name);
        app.handle(Action::View).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Text, "{name}");
        for m in [ViewMode::Hex, ViewMode::Text] {
            app.handle(Action::EditParams).unwrap();
            assert_eq!(viewer(&app).mode, m);
        }
        app.handle(Action::Cancel).unwrap();
    }
}

#[test]
fn f3_on_unreadable_dsk_shows_layout_and_error() {
    use zxsn_core::disk::DskImage;
    // A +3 disk whose directory holds only junk (no CP/M name, blocks past
    // the disk), as copy-protected disks do.
    let mut raw = DskImage::blank_plus3().to_bytes();
    raw[0x1500] = 0;
    raw[0x1501..0x1510].fill(0x01);
    raw[0x1510..0x1520].fill(0xFF);
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("bad.dsk"), &raw).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "bad.dsk");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, zxsn::panel::PanelSource::Pc { .. }), "not openable");
    go_to(&mut app, "bad.dsk");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let rows: Vec<String> = screen_rows(&app, 80, 25).iter().map(|r| r.trim_end().to_string()).collect();
    assert_eq!(rows[1], "DSK image, 40x1 tracks");
    assert!(rows.contains(&"  Tracks  0-39 side 0: 9 x 512, IDs 01-09".to_string()), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("Directory: +3DOS: no readable directory")), "{rows:?}");
}

#[test]
fn f3_on_image_in_zip_shows_catalog() {
    let d = tempfile::tempdir().unwrap();
    let trd = catalog_trd();
    common::write_zip(&d.path().join("g.zip"), &[("games/g.trd", &trd), ("readme.txt", b"hi")]);
    let mut app = app_in(d.path());
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "readme.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "g.trd");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let rows = screen_rows(&app, 80, 25);
    assert!(rows.iter().any(|r| r.starts_with("elite    C")), "{rows:?}");
}

#[test]
fn utf8_text_opens_as_utf8_and_keeps_the_chosen_encoding() {
    let d = tempfile::tempdir().unwrap();
    // "Привет" in UTF-8 and in CP866.
    fs::write(d.path().join("u.txt"), "Привет".as_bytes()).unwrap();
    let cp866: &[u8] = &[0x8F, 0xE0, 0xA8, 0xA2, 0xA5, 0xE2];
    fs::write(d.path().join("c.txt"), cp866).unwrap();
    common::write_zip(&d.path().join("a.zip"), &[("r.txt", cp866)]);
    let mut app = app_in(d.path());
    go_to(&mut app, "u.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Utf8);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("Привет"));
    app.handle(Action::Cancel).unwrap();
    // The kept encoding is still CP866.
    go_to(&mut app, "c.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Cp866);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("Привет"));
    // UTF-8 chosen with F8: CP866 text still opens readable, here from a zip.
    for _ in 0..3 {
        app.handle(Action::Delete).unwrap();
    }
    assert_eq!(viewer(&app).encoding(), Encoding::Utf8);
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "a.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "r.txt");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).encoding(), Encoding::Cp866);
    assert!(row_text(&draw(&app, 80, 25), 1).starts_with("Привет"));
}

// ------------------------------------------------------- catalog fixed header

/// A TRD with 60 files `f00`..`f59`: its catalog is far taller than a window.
fn long_trd() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"BIG").unwrap()).unwrap();
    for i in 0..60 {
        let name = format!("f{i:02}");
        t.save(&ZxFile {
            name: name.into_bytes(),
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

/// The first file row (`fNN`) on screen, below the header rows.
fn first_file(rows: &[String]) -> Option<usize> {
    rows.iter().skip(4).find(|r| r.starts_with('f')).map(|r| r[1..3].parse().unwrap())
}

#[test]
fn catalog_header_stays_while_the_list_scrolls() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("g.trd"), long_trd()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.trd");
    app.handle(Action::View).unwrap();
    let head = |rows: &[String]| {
        assert!(rows[1].starts_with("TR-DOS disk (TRD), label BIG, 60 files"), "{}", rows[1]);
        assert_eq!(rows[2].trim_end(), "", "{}", rows[2]);
        assert!(rows[3].starts_with("Name     T"), "{}", rows[3]);
    };
    let rows = screen_rows(&app, 80, 25);
    head(&rows);
    assert_eq!(first_file(&rows), Some(0), "{rows:?}");
    app.handle(Action::PgDn).unwrap();
    let rows = screen_rows(&app, 80, 25);
    head(&rows);
    // 25 rows: title, 3 header rows, 20 file rows, hint.
    assert_eq!(first_file(&rows), Some(20), "{rows:?}");
    app.handle(Action::Down).unwrap();
    assert_eq!(first_file(&screen_rows(&app, 80, 25)), Some(21));
    app.handle(Action::PgUp).unwrap();
    assert_eq!(first_file(&screen_rows(&app, 80, 25)), Some(1));
    app.handle(Action::End).unwrap();
    let rows = screen_rows(&app, 80, 25);
    head(&rows);
    assert!(rows[23].starts_with("f59"), "the last file is the last body row: {rows:?}");
    assert!(rows[0].contains("100%"), "{}", rows[0]);
    app.handle(Action::Home).unwrap();
    let rows = screen_rows(&app, 80, 25);
    head(&rows);
    assert_eq!(first_file(&rows), Some(0));
    assert!(!rows[0].contains("100%"), "{}", rows[0]);
}

#[test]
fn catalog_tiny_window_does_not_panic() {
    let mut lines: Vec<String> = vec!["Summary".into(), String::new(), "Name  T".into()];
    lines.extend((0..30).map(|i| format!("file{i:02}")));
    let src = ViewSource { name: "x".into(), data: Vec::new(), truncated: false, basic: None, catalog: Some(lines), catalog_header: 3 };
    let mut v = zxsn::viewer::open(src);
    for h in 0..=8u16 {
        for w in [0u16, 1, 5, 40] {
            for a in [Action::PgDn, Action::End, Action::Down, Action::PgUp, Action::Home] {
                v.key(a);
                let area = Rect::new(0, 0, w, h);
                let mut buf = Buffer::empty(area);
                v.draw(&mut buf, area);
                v.draw_body(&mut buf, area);
            }
        }
    }
}
