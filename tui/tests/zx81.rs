//! ZX81 programs (`.p`, `.z81`): F3 shows the ZX81 BASIC listing under a
//! header, on the PC, in a zip, in an SD image and as CODE at 16393 in an image.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::viewer::{ViewMode, Viewer};
use zxsn_core::disk::SectorDisk;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

mod common;

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
}

fn rows(app: &App, w: u16, h: u16) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    let b: Buffer = term.backend().buffer().clone();
    (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol().to_string()).collect::<String>().trim_end().to_string()).collect()
}

/// A ZX81 line: number (big-endian), length, text, NEWLINE.
fn line(n: u16, text: &[u8]) -> Vec<u8> {
    let mut v = n.to_be_bytes().to_vec();
    v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
    v.extend_from_slice(text);
    v.push(0x76);
    v
}

/// `10 PRINT "HI"` / `20 SAVE "X"` / `30 GOTO 10` (`[MAX]` lines more when
/// `extra`), saved by line 20 when `autorun`: NXTLIN then points at line 30.
fn p_file(autorun: bool, extra: usize) -> Vec<u8> {
    let mut prog = line(10, &[0xF5, 0x0B, 0x2D, 0x2E, 0x0B]);
    prog.extend(line(20, &[0xF8, 0x0B, 0x3D, 0x0B]));
    let at30 = prog.len();
    prog.extend(line(30, &[0xEC, 0x1D, 0x1C, 0x7E, 0x84, 0x20, 0, 0, 0]));
    for i in 0..extra {
        prog.extend(line(40 + i as u16, &[0xEA]));
    }
    let mut p = vec![0u8; 0x74];
    let d_file = 0x407D + prog.len() as u16;
    let vars = d_file + 25;
    let e_line = vars + 1;
    p[3..5].copy_from_slice(&d_file.to_le_bytes());
    p[7..9].copy_from_slice(&vars.to_le_bytes());
    p[11..13].copy_from_slice(&e_line.to_le_bytes());
    let next = if autorun { 0x407D + at30 as u16 } else { d_file };
    p[0x20..0x22].copy_from_slice(&next.to_le_bytes());
    p.extend(prog);
    p.extend_from_slice(&[0x76; 25]);
    p.push(0x80);
    assert_eq!(p.len(), (e_line - 0x4009) as usize);
    p
}

const LISTING: [&str; 3] = ["  10 PRINT \"HI\"", "  20 SAVE \"X\"", "  30 GOTO 10"];

#[test]
fn f3_on_p_file_shows_the_zx81_listing() {
    let d = tempfile::tempdir().unwrap();
    let p = p_file(false, 0);
    fs::write(d.path().join("game.p"), &p).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "game.p");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let r = rows(&app, 80, 25);
    assert!(r[0].contains("game.p [ZX81 Basic]"), "{}", r[0]);
    assert_eq!(r[1], format!("ZX81 program: {} bytes, BASIC {} bytes", p.len(), p.len() - 0x74 - 26));
    assert!(r[2].starts_with("D_FILE ") && r[2].contains("VARS ") && r[2].contains("E_LINE "), "{}", r[2]);
    assert_eq!(r[3], "");
    assert_eq!(&r[4..7], LISTING);
    // F4: Basic -> Text -> Hex -> Basic; the hex view shows the whole file
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    assert_eq!(viewer(&app).data(), &p[..]);
    assert!(rows(&app, 80, 25)[1].starts_with("00000000"), "{}", rows(&app, 80, 25)[1]);
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
}

#[test]
fn autorun_goes_in_the_title_and_header_stays_while_scrolling() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("RUN.P"), p_file(true, 60)).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "RUN.P");
    app.handle(Action::View).unwrap();
    let r = rows(&app, 80, 25);
    assert!(r[0].contains("[ZX81 Basic  LINE 30]"), "{}", r[0]);
    assert!(r[2].ends_with("  runs on load at line 30"), "{}", r[2]);
    app.handle(Action::PgDn).unwrap();
    let r = rows(&app, 80, 25);
    assert!(r[1].starts_with("ZX81 program:"), "{}", r[1]);
    assert!(r[4].starts_with("  ") && !LISTING.contains(&r[4].as_str()), "{}", r[4]);
    app.handle(Action::End).unwrap();
    assert_eq!(rows(&app, 80, 25)[23], "  99 REM");
}

#[test]
fn p_file_in_zip_and_z81_snapshot() {
    let d = tempfile::tempdir().unwrap();
    let p = p_file(false, 0);
    common::write_zip(&d.path().join("g.zip"), &[("zx81/game.p", &p)]);
    // an EightyOne snapshot holding the same program
    let mut z = String::from("[CPU]\r\nPC 0000\r\n\r\n[MEMORY]\r\nMEMRANGE 4000 7FFF\r\n*0009 00 ");
    for b in &p {
        z += &format!("{b:02X} ");
    }
    z += "\r\n\r\n[EOF]\r\n";
    fs::write(d.path().join("snap.z81"), &z).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "zx81");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game.p");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert_eq!(&rows(&app, 80, 25)[4..7], LISTING);
    app.handle(Action::Cancel).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "snap.z81");
    app.handle(Action::View).unwrap();
    let r = rows(&app, 80, 25);
    assert!(r[0].contains("[ZX81 Basic]"), "{}", r[0]);
    assert!(r[1].starts_with(&format!("ZX81 snapshot (.z81): {} bytes; program {} bytes", z.len(), p.len())), "{}", r[1]);
    assert_eq!(&r[4..7], LISTING);
    // the text view shows the snapshot file itself
    app.handle(Action::EditParams).unwrap();
    assert!(rows(&app, 80, 25)[1].starts_with("[CPU]"));
}

#[test]
fn p_file_in_sd_image() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("GAME.P", &p_file(false, 0), SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "GAME.P");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert_eq!(&rows(&app, 80, 25)[4..7], LISTING);
}

#[test]
fn not_a_zx81_program_stays_text() {
    let d = tempfile::tempdir().unwrap();
    // a .p whose system variables are not sane, and a program under another name
    let mut bad = p_file(false, 0);
    bad[3..5].copy_from_slice(&0x1000u16.to_le_bytes());
    bad[11..13].copy_from_slice(&0x1000u16.to_le_bytes()); // E_LINE below the program too: not even a loadable file
    fs::write(d.path().join("bad.p"), &bad).unwrap();
    fs::write(d.path().join("game.bin"), p_file(false, 0)).unwrap();
    let mut app = app_in(d.path());
    for name in ["bad.p", "game.bin"] {
        go_to(&mut app, name);
        app.handle(Action::View).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Text, "{name}");
        app.handle(Action::Cancel).unwrap();
    }
}

#[test]
fn code_at_16393_in_an_image_lists_as_zx81() {
    let d = tempfile::tempdir().unwrap();
    let p = p_file(false, 0);
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for (name, start) in [(&b"game    "[..], 16393u16), (b"other   ", 32768)] {
        let sectors = p.len().div_ceil(256);
        let mut body = p.clone();
        body.resize(sectors * 256, 0);
        let f = ZxFile { name: name.to_vec(), typ: b'C', start, length: p.len() as u16, sectors: sectors as u8, line: None, body };
        t.save(&f).unwrap();
    }
    fs::write(d.path().join("d.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "d.trd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert_eq!(&rows(&app, 80, 25)[4..7], LISTING);
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "other");
    app.handle(Action::View).unwrap();
    assert_ne!(viewer(&app).mode, ViewMode::Basic);
}
