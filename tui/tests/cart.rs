//! Cartridges: Interface 2 `.rom` (one row) and Timex `.dck` (a row per 8K
//! chunk with data) as read-only images: F3 on the file and on rows,
//! copies to the PC and into Spectrum images, in a zip and on an SD card.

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

fn if2_rom() -> Vec<u8> {
    (0..16384u32).map(|i| (i % 253) as u8).collect()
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
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Cart(_), .. }), "{name} did not open");
    app
}

#[test]
fn rom_enter_lists_one_row() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.rom"), if2_rom()).unwrap();
    let app = opened(d.path(), "game.rom");
    assert_eq!(names(&app), ["rom"]);
    let s = render(&app, 100, 25);
    for want in ["Offset", "Addr", "16,384", "#0000 ROM", "[read-only]"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
}

#[test]
fn other_rom_sizes_are_plain_files() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("48.rom"), vec![0xF3u8; 32768]).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "48.rom");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
}

#[test]
fn rom_f3_on_the_file_and_on_the_row() {
    let d = tempfile::tempdir().unwrap();
    let b = if2_rom();
    fs::write(d.path().join("game.rom"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.rom");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let s = render(&app, 100, 40);
    assert!(s.contains("Interface 2 cartridge, 16,384 bytes, mapped at #0000"), "{s}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "rom");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    assert!(render(&app, 100, 40).contains("mapped at #0000"));
    assert_eq!(viewer(&app).data(), &b[..]);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
}

#[test]
fn rom_copies_to_the_pc_as_it_is() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = if2_rom();
    fs::write(d.path().join("game.rom"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.rom");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "rom");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("cart.rom")).unwrap(), b);
}

#[test]
fn rom_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = if2_rom();
    let path = d.path().join("game.rom");
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "game.rom");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "rom");
    app.handle(Action::Delete).unwrap();
    let r = match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    };
    assert_eq!(r.unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(&path).unwrap(), b);
}

#[test]
fn rom_goes_into_a_trd_as_code_at_0() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.rom"), if2_rom()).unwrap();
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(d.path().join("t.trd"), t.disk.to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.rom");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "rom");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let Image::Trd(t) = Image::open(&d.path().join("t.trd")).unwrap() else { panic!() };
    let got: Vec<(Vec<u8>, u8, u16, u16)> = t.dir.iter().map(|e| (e.name.to_vec(), e.typ, e.start, e.length)).collect();
    assert_eq!(got, [(b"rom     ".to_vec(), b'C', 0, 16384)]);
}

#[test]
fn rom_in_zip_and_on_sd() {
    let d = tempfile::tempdir().unwrap();
    let b = if2_rom();
    common::write_zip(&d.path().join("g.zip"), &[("carts/game.rom", &b)]);
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("GAME.ROM", &b, SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "carts");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game.rom");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["rom"]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "GAME.ROM");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["rom"]);
}

/// A DCK: DOCK with ROM at #8000 and #A000 and RAM without data above,
/// HOME with ROM at #0000; a chunk is filled with `bank ^ index`.
fn dck_file() -> Vec<u8> {
    let mut b = Vec::new();
    for (bank, types) in [(0u8, [0u8, 0, 0, 0, 2, 2, 1, 1]), (255, [2, 0, 0, 0, 0, 0, 0, 0])] {
        b.push(bank);
        b.extend_from_slice(&types);
        for (i, &t) in types.iter().enumerate() {
            if t == 2 || t == 3 {
                b.extend(vec![bank ^ i as u8; 8192]);
            }
        }
    }
    b
}

const DCK_ROWS: [&str; 3] = ["dock 4", "dock 5", "home 0"];

#[test]
fn dck_enter_lists_the_chunks() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.dck"), dck_file()).unwrap();
    let app = opened(d.path(), "game.dck");
    assert_eq!(names(&app), DCK_ROWS);
    let s = render(&app, 100, 25);
    for want in ["Addr", "8,201", "8,192", "#8000 ROM", "#A000 ROM", "#0000 ROM", "[read-only]", "Rows: 3"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
}

#[test]
fn broken_dck_is_a_plain_file() {
    let d = tempfile::tempdir().unwrap();
    let mut b = dck_file();
    b.pop();
    fs::write(d.path().join("cut.dck"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "cut.dck");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
    app.handle(Action::View).unwrap();
    assert_ne!(viewer(&app).mode, ViewMode::Catalog);
}

#[test]
fn dck_f3_on_the_file_and_on_rows() {
    let d = tempfile::tempdir().unwrap();
    let b = dck_file();
    fs::write(d.path().join("game.dck"), &b).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.dck");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let s = render(&app, 100, 40);
    for want in [
        "Timex cartridge (DCK), 24,594 bytes, 2 banks, 3 chunks with data",
        "Bank   #0000    #2000",
        "DOCK   -        -        -        -        ROM      ROM      ram      ram",
        "HOME   ROM      -",
        "dock 5",
    ] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "dock 5");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    let s = render(&app, 100, 40);
    assert!(s.contains("DOCK bank (id 0), chunk 5"), "{s}");
    assert!(s.contains("#A000-#BFFF, ROM, 8,192 bytes at offset 8,201"), "{s}");
    assert_eq!(viewer(&app).data(), &vec![5u8; 8192][..]);
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::EditParams).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Hex);
}

#[test]
fn dck_chunks_copy_to_the_pc_and_into_a_trd() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.dck"), dck_file()).unwrap();
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(pc.path().join("t.trd"), t.disk.to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.dck");
    app.handle(Action::Enter).unwrap();
    for (row, file, fill) in [("dock 4", "dock4.bin", 4u8), ("home 0", "home0.bin", 255)] {
        go_to(&mut app, row);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
        assert_eq!(fs::read(pc.path().join(file)).unwrap(), vec![fill; 8192], "{file}");
    }
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    for row in DCK_ROWS {
        go_to(&mut app, row);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
    }
    let Image::Trd(t) = Image::open(&pc.path().join("t.trd")).unwrap() else { panic!() };
    let got: Vec<(Vec<u8>, u16, u16)> = t.dir.iter().map(|e| (e.name.to_vec(), e.start, e.length)).collect();
    assert_eq!(
        got,
        [(b"dock4   ".to_vec(), 0x8000, 8192), (b"dock5   ".to_vec(), 0xA000, 8192), (b"home0   ".to_vec(), 0, 8192)]
    );
}

#[test]
fn dck_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = dck_file();
    let path = d.path().join("game.dck");
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "game.dck");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "dock 4");
    app.handle(Action::Delete).unwrap();
    let r = match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    };
    assert_eq!(r.unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(&path).unwrap(), b);
}

#[test]
fn dck_in_zip_and_on_sd() {
    let d = tempfile::tempdir().unwrap();
    let b = dck_file();
    common::write_zip(&d.path().join("g.zip"), &[("timex/game.dck", &b)]);
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("GAME.DCK", &b, SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "timex");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game.dck");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), DCK_ROWS);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "GAME.DCK");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), DCK_ROWS);
}
