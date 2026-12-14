//! ZX Microdrive cartridges (`.mdr`) in the panels: rows, F3, copying to
//! and from TR-DOS and the PC, F4/F8/F9/Alt+L, F2, the write-protect byte.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::mdr::{Mdr, MdrFile, MdrHeader, MDR_LEN};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, ZxFile};

mod common;

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

/// `run` (a program with 5 bytes of variables, autostart 10) and `code`
/// (1000 bytes at 30000).
fn sample() -> Vec<u8> {
    let mut m = Mdr::blank(b"CART");
    let mut prog = basic();
    prog.extend_from_slice(&[0x61, 1, 0, 0, 0]);
    m.save(&MdrFile {
        name: b"run".to_vec(),
        header: Some(MdrHeader { typ: 0, length: prog.len() as u16, start: 23755, prog: 12, line: 10 }),
        data: prog,
    })
    .unwrap();
    m.save(&MdrFile {
        name: b"code".to_vec(),
        header: Some(MdrHeader { typ: 3, length: 1000, start: 30000, prog: 0xFFFF, line: 0xFFFF }),
        data: vec![7; 1000],
    })
    .unwrap();
    m.to_bytes()
}

fn mdr(path: &Path) -> Mdr {
    match Image::open(path).unwrap() {
        Image::Mdr(m) => m,
        _ => panic!("not a Microdrive cartridge"),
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

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn mark_all_files(app: &mut App) {
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
}

/// Left panel inside image `left`, right panel inside image `right` (both in `d`); focus left.
fn two_images(d: &Path, left: &str, right: &str) -> App {
    let mut app = App::new(d.to_path_buf(), d.to_path_buf()).unwrap();
    go_to(&mut app, left);
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, right);
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app
}

/// Left panel inside image `name` in `d`, right panel on `pc`; focus left.
fn image_to_pc(d: &Path, name: &str, pc: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Mdr(_), .. }));
    app
}

fn zx(name: &[u8], typ: u8, start: u16, data: &[u8], line: Option<u16>) -> ZxFile {
    let mut body = data.to_vec();
    if let Some(l) = line {
        body.extend_from_slice(&[0x80, 0xAA]);
        body.extend_from_slice(&l.to_le_bytes());
    }
    let sectors = body.len().div_ceil(256);
    body.resize(sectors * 256, 0);
    ZxFile { name: name.to_vec(), typ, start, length: data.len() as u16, sectors: sectors as u8, line: None, body }
}

fn trd_with(path: &Path, files: &[ZxFile]) {
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    fs::write(path, t.disk.to_bytes()).unwrap();
}

#[test]
fn enter_mdr_shows_files_columns_and_label() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("games.mdr"), sample()).unwrap();
    let app = image_to_pc(d.path(), "games.mdr", d.path());
    let names: Vec<String> = app.left.items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "code", "run"]);
    let s = render(&app, 80, 25);
    assert!(s.contains("Line"), "{s}");
    assert!(s.contains("30,000"), "{s}");
    assert!(s.contains("Files: 2, free: 125K"), "{s}");
}

#[test]
fn f3_lists_basic_and_the_cartridge() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mdr"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mdr", d.path());
    go_to(&mut app, "run");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("10 CLS"), "{s}");
    assert!(s.contains("20 STOP"), "{s}");
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.mdr");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("ZX Microdrive cartridge, label CART, 2 files"), "{s}");
}

#[test]
fn copy_mdr_to_pc_hobeta_and_raw() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mdr"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mdr", pc.path());
    go_to(&mut app, "run");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let file = fs::read_dir(pc.path()).unwrap().next().unwrap().unwrap().path();
    let h = hobeta::parse(&fs::read(&file).unwrap()).unwrap();
    // whole length 17 (program 12 and variables 5), autostart 10 kept
    assert_eq!((h.typ, h.start, h.length), (b'B', 17, 12));
    assert_eq!(&h.body[17..21], &[0x80, 0xAA, 10, 0]);
    go_to(&mut app, "code");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("code.$c!")).unwrap(), vec![7; 1000]);
}

#[test]
fn copy_trd_to_mdr_and_back_keeps_basic() {
    let d = tempfile::tempdir().unwrap();
    let mut prog = basic();
    prog.extend_from_slice(&[0x61, 1, 0, 0, 0]);
    let mut boot = zx(b"boot    ", b'B', 17, &prog, Some(20));
    boot.length = 12;
    trd_with(&d.path().join("a.trd"), &[boot, zx(b"pic     ", b'C', 16384, &[5; 6912], None)]);
    trd_with(&d.path().join("c.trd"), &[]);
    fs::write(d.path().join("b.mdr"), Mdr::blank(b"B").to_bytes()).unwrap();
    let mut app = two_images(d.path(), "a.trd", "b.mdr");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let m = mdr(&d.path().join("b.mdr"));
    let e = m.entries();
    let h = e[0].header.unwrap();
    assert_eq!((&e[0].name[..4], h.typ, h.length, h.prog, h.line), (&b"boot"[..], 0, 17, 12, 20));
    assert_eq!(m.read(0).unwrap(), prog);
    assert_eq!((e[1].header.unwrap().typ, e[1].header.unwrap().start, e[1].length), (3, 16384, 6912));
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "c.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let back = Image::open(&d.path().join("c.trd")).unwrap();
    let b = back.load(0, &Default::default()).unwrap();
    assert_eq!((b.typ, b.start, b.length, &b.body[17..21]), (b'B', 17, 12, &[0x80, 0xAA, 20, 0][..]));
}

#[test]
fn delete_rename_params_label() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.mdr");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mdr", d.path());
    go_to(&mut app, "code");
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(mdr(&path).entries()[0].header.unwrap().start, 40000);
    go_to(&mut app, "run");
    app.handle(Action::EditParams).unwrap();
    assert!(render(&app, 80, 25).contains("Line"));
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "30");
    app.handle(Action::Enter).unwrap();
    assert_eq!(mdr(&path).entries()[1].header.unwrap().line, 30);
    go_to(&mut app, "code");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "screen-one");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(mdr(&path).entries().iter().any(|e| &e.name == b"screen-one"));
    app.handle(Action::Label).unwrap();
    type_text(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    assert_eq!(mdr(&path).label(), b"GAMES");
    let free = mdr(&path).free_bytes();
    go_to(&mut app, "run");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let m = mdr(&path);
    assert_eq!(m.entries().len(), 1);
    assert_eq!(m.free_bytes(), free + 512);
}

#[test]
fn write_protected_cartridge_refuses_with_a_message() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("wp.mdr");
    let mut b = sample();
    *b.last_mut().unwrap() = 1;
    fs::write(&path, &b).unwrap();
    let mut app = image_to_pc(d.path(), "wp.mdr", d.path());
    assert!(render(&app, 120, 25).contains("write-protected"));
    go_to(&mut app, "run");
    app.handle(Action::Delete).unwrap();
    let r = app.handle(Action::Enter);
    let msg = r.err().or(app.last_error.clone()).unwrap_or_default();
    assert!(msg.contains("write-protected"), "{msg:?}");
    assert_eq!(fs::read(&path).unwrap(), b);
}

#[test]
fn f2_makes_a_blank_cartridge() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("MDR  - ZX Microdrive cartridge"), "{s}");
    for _ in 0..5 {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "blank");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let p = d.path().join("blank.mdr");
    assert_eq!(fs::read(&p).unwrap(), Mdr::blank(b"blank").to_bytes());
    assert_eq!(fs::metadata(&p).unwrap().len(), MDR_LEN as u64);
    let m = mdr(&p);
    assert_eq!((m.label(), m.entries().len(), m.free_bytes()), (b"blank".to_vec(), 0, 254 * 512));
    assert_eq!(app.left.items[app.left.cursor].name, "blank.mdr");
    // and it takes a file from the other panel
    trd_with(&d.path().join("s.trd"), &[zx(b"pic     ", b'C', 16384, &[5; 6912], None)]);
    app.focus = Side::Right;
    app.handle(Action::Home).unwrap();
    let mut app = two_images(d.path(), "s.trd", "blank.mdr");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(mdr(&p).entries().len(), 1);
}

#[test]
fn mdr_inside_zip_opens() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("cart.mdr", &sample())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "cart.mdr");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Mdr(_), .. }));
    let names: Vec<String> = app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "code", "run"]);
}
