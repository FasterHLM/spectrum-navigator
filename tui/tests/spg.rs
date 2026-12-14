//! TS-Config `.spg` programs: a read-only image of rows (header, blocks),
//! F3 on the file and on its rows (packed blocks unpacked), copies to the PC
//! and into Spectrum images, in a zip and on an SD card.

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

/// MegaLZ: 7, then 256 copies of it (257 bytes).
const MLZ: [u8; 6] = [7, 0x60, 0x7F, 0x18, 0xFF, 0x04];

/// SPG 1.0: block 0 page 5 at #5A00 (512 bytes of 5), block 1 page #10 at
/// #C000 packed MegaLZ, then `extra`.
fn spg_file(extra: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 1024];
    b[..4].copy_from_slice(b"Demo");
    b[0x20..0x2C].copy_from_slice(b"SpectrumProg");
    b[0x2C] = 0x10;
    b[0x2D..0x30].copy_from_slice(&[1, 2, 20]);
    b[0x30..0x32].copy_from_slice(&0x8000u16.to_le_bytes());
    b[0x32..0x34].copy_from_slice(&0x5FFFu16.to_le_bytes());
    b[0x35] = 2;
    b[0x38..0x3A].copy_from_slice(&0x5B00u16.to_le_bytes());
    b[0x3A] = 2;
    b[0x50..0x58].copy_from_slice(b"Built by");
    b[0x100..0x106].copy_from_slice(&[0x0D, 0x00, 0x05, 0x80, 0x40, 0x10]);
    b.extend([5u8; 512]);
    let mut m = MLZ.to_vec();
    m.resize(512, 0);
    b.extend(m);
    b.extend_from_slice(extra);
    b
}

const ROWS: [&str; 4] = ["header", "block 0", "block 1", "extra"];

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
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Spg(_), .. }));
    app
}

#[test]
fn enter_lists_the_rows() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("demo.spg"), spg_file(b"more")).unwrap();
    let app = opened(d.path(), "demo.spg");
    assert_eq!(names(&app), ROWS);
    let s = render(&app, 100, 25);
    for want in ["Pack", "block 1  │10│#C000│      257│MLZ", "block 0  │05│#5A00│      512│-", "[read-only]"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
}

#[test]
fn f3_on_the_file_and_on_rows() {
    let d = tempfile::tempdir().unwrap();
    let b = spg_file(&[]);
    fs::write(d.path().join("demo.spg"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "demo.spg");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let s = render(&app, 100, 40);
    for want in ["TS-Config program (SPG 1.0)", "Name:          Demo", "PC #8000", "14 MHz, interrupts off", "block 1"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    // The header row: its fields; F4 text, then hex of the 1024 bytes.
    go_to(&mut app, "header");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    assert!(render(&app, 100, 40).contains("SP #5FFF"));
    assert_eq!(viewer(&app).data(), &b[..1024]);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
    app.handle(Action::Cancel).unwrap();
    // A packed block: what it is, and its data unpacked.
    go_to(&mut app, "block 1");
    app.handle(Action::View).unwrap();
    let s = render(&app, 100, 40);
    assert!(s.contains("Packing:       MegaLZ, 257 bytes unpacked"), "{s}");
    assert_eq!(viewer(&app).data(), &[7u8; 257][..]);
}

#[test]
fn rows_copy_to_the_pc_unpacked() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = spg_file(b"tail");
    fs::write(d.path().join("demo.spg"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "demo.spg");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "block 1");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("block001_p10_c000.bin")).unwrap(), vec![7u8; 257]);
    go_to(&mut app, "block 0");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("block000_p05_5a00.bin")).unwrap(), vec![5u8; 512]);
    go_to(&mut app, "header");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(pc.path().join("header.bin")).unwrap(), &b[..1024]);
    go_to(&mut app, "extra");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(pc.path().join("extra.bin")).unwrap(), b"tail");
}

#[test]
fn read_only_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = spg_file(&[]);
    let path = d.path().join("demo.spg");
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "demo.spg");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "block 0");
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
    fs::write(d.path().join("demo.spg"), spg_file(&[])).unwrap();
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(d.path().join("t.trd"), t.disk.to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "demo.spg");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    for row in ["block 0", "block 1"] {
        go_to(&mut app, row);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
    }
    let Image::Trd(t) = Image::open(&d.path().join("t.trd")).unwrap() else { panic!() };
    let got: Vec<(Vec<u8>, u8, u16, u16)> = t.dir.iter().map(|e| (e.name.to_vec(), e.typ, e.start, e.length)).collect();
    assert_eq!(got, [(b"block000".to_vec(), b'C', 0x5A00, 512), (b"block001".to_vec(), b'C', 0xC000, 257)]);
}

#[test]
fn spg_in_zip_and_on_sd() {
    let d = tempfile::tempdir().unwrap();
    let b = spg_file(&[]);
    common::write_zip(&d.path().join("g.zip"), &[("ts/demo.spg", &b)]);
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("DEMO.SPG", &b, SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "ts");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "demo.spg");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), &ROWS[..3]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "DEMO.SPG");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), &ROWS[..3]);
}

#[test]
fn cut_file_lists_what_it_has() {
    let d = tempfile::tempdir().unwrap();
    let b = spg_file(&[]);
    fs::write(d.path().join("cut.spg"), &b[..1024 + 300]).unwrap();
    let mut app = opened(d.path(), "cut.spg");
    assert_eq!(names(&app), &ROWS[..2]);
    go_to(&mut app, "header");
    app.handle(Action::View).unwrap();
    let s = render(&app, 100, 40);
    assert!(s.contains("Note: block 0 is cut: 300 of 512 bytes"), "{s}");
}
