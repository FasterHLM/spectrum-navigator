//! ZX Spectrum Next `.nex` files: a read-only image of rows (header,
//! palette, screens, banks, extra), F3 on the file and on its rows, copies
//! to the PC and into Spectrum images, in a zip and on an SD card.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn::viewer::{ViewMode, Viewer};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};

mod common;

/// V1.2: Layer 2 with a palette and a ULA screen, banks 5 and 2 (filled
/// with their numbers), then `extra`.
fn nex_file(extra: &[u8]) -> Vec<u8> {
    let mut h = vec![0u8; 512];
    h[..8].copy_from_slice(b"NextV1.2");
    h[9] = 2;
    h[10] = 0x01 | 0x02;
    h[12..14].copy_from_slice(&0xFFFEu16.to_le_bytes());
    h[14..16].copy_from_slice(&0x8000u16.to_le_bytes());
    h[18 + 5] = 1;
    h[18 + 2] = 1;
    h[135..138].copy_from_slice(&[3, 0, 5]);
    let mut b = h;
    // palette: entry i is colour i
    for i in 0..256u32 {
        b.push(i as u8);
        b.push(0);
    }
    b.extend((0..49152u32).map(|i| (i % 256) as u8));
    let mut scr = vec![0u8; 6912];
    scr[6144..].fill(0x38);
    b.extend(scr);
    b.extend(vec![5u8; 16384]);
    b.extend(vec![2u8; 16384]);
    b.extend_from_slice(extra);
    b
}

const ROWS: [&str; 7] = ["header", "palette", "screen L2", "screen ULA", "bank 5", "bank 2", "extra"];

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

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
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

fn opened(d: &Path, name: &str) -> App {
    let mut app = App::new(d.to_path_buf(), d.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Nex(_), .. }));
    app
}

#[test]
fn enter_lists_the_rows() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.nex"), nex_file(b"more")).unwrap();
    let app = opened(d.path(), "game.nex");
    assert_eq!(names(&app), ROWS);
    let s = render(&app, 100, 25);
    assert!(s.contains("Offset"), "{s}");
    assert!(s.contains("bank 5"), "{s}");
    assert!(s.contains("16,384"), "{s}");
    assert!(s.contains("read-only"), "{s}");
}

#[test]
fn f3_on_the_file_and_on_rows() {
    let d = tempfile::tempdir().unwrap();
    let b = nex_file(&[]);
    fs::write(d.path().join("game.nex"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.nex");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let s = render(&app, 100, 40);
    for want in ["ZX Spectrum Next program (NEX V1.2)", "PC #8000", "3.0.5", "Layer 2 256x192, ULA", "bank 2"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    // The header row: its fields as text; F4 then text and hex of the 512 bytes.
    go_to(&mut app, "header");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    assert!(render(&app, 100, 40).contains("SP #FFFE"));
    assert_eq!(viewer(&app).data(), &b[..512]);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    app.handle(Action::Cancel).unwrap();
    // Screens are data like the banks: text, F4 hex, never a picture.
    for (row, len) in [("screen ULA", 6912), ("screen L2", 49152)] {
        go_to(&mut app, row);
        app.handle(Action::View).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Text, "{row}");
        assert_eq!(viewer(&app).data().len(), len, "{row}");
        app.handle(Action::EditParams).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Hex, "{row}");
        app.handle(Action::EditParams).unwrap();
        assert_eq!(viewer(&app).mode, ViewMode::Text, "{row}");
        app.handle(Action::Cancel).unwrap();
    }
    go_to(&mut app, "bank 5");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Text);
    assert_eq!(viewer(&app).data(), &vec![5u8; 16384][..]);
}

#[test]
fn rows_copy_to_the_pc_as_raw_bytes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = nex_file(b"tail");
    fs::write(d.path().join("game.nex"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.nex");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "bank 5");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("bank05.bin")).unwrap(), vec![5u8; 16384]);
    go_to(&mut app, "header");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("header.bin")).unwrap(), &b[..512]);
    for (row, file) in [("screen L2", "screen_l2.bin"), ("screen ULA", "screen_ula.scr"), ("extra", "extra.bin")] {
        go_to(&mut app, row);
        app.handle(Action::Copy).unwrap();
        assert!(pc.path().join(file).exists(), "{file}");
    }
    assert_eq!(fs::read(pc.path().join("extra.bin")).unwrap(), b"tail");
}

#[test]
fn read_only_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = nex_file(&[]);
    let path = d.path().join("game.nex");
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "game.nex");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "bank 2");
    app.handle(Action::Delete).unwrap();
    let r = match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    };
    assert_eq!(r.unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(&path).unwrap(), b);
}

#[test]
fn rows_go_into_a_trd_as_code() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.nex"), nex_file(&[])).unwrap();
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(d.path().join("t.trd"), t.disk.to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.nex");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    for row in ["bank 5", "screen ULA"] {
        go_to(&mut app, row);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
    }
    let Image::Trd(t) = Image::open(&d.path().join("t.trd")).unwrap() else { panic!() };
    let got: Vec<(Vec<u8>, u8, u16, u16)> = t.dir.iter().map(|e| (e.name.to_vec(), e.typ, e.start, e.length)).collect();
    assert_eq!(got, [(b"bank05  ".to_vec(), b'C', 16384, 16384), (b"scr_ula ".to_vec(), b'C', 16384, 6912)]);
}

#[test]
fn nex_in_zip_and_on_sd() {
    let d = tempfile::tempdir().unwrap();
    let b = nex_file(&[]);
    common::write_zip(&d.path().join("g.zip"), &[("next/game.nex", &b)]);
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("GAME.NEX", &b, SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "next");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game.nex");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), &ROWS[..6]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "GAME.NEX");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), &ROWS[..6]);
}

#[test]
fn cut_file_lists_what_it_has() {
    let d = tempfile::tempdir().unwrap();
    let b = nex_file(&[]);
    let cut = &b[..b.len() - 16384 - 1000];
    fs::write(d.path().join("cut.nex"), cut).unwrap();
    let mut app = opened(d.path(), "cut.nex");
    assert_eq!(names(&app), &ROWS[..5]);
    assert!(render(&app, 100, 25).contains("short"));
    go_to(&mut app, "header");
    app.handle(Action::View).unwrap();
    let s = render(&app, 100, 40);
    assert!(s.contains("Note: bank 5 is cut"), "{s}");
    assert!(s.contains("missing banks: 2"), "{s}");
}
