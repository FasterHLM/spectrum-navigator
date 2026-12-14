//! MDOS (Didaktik D80/D40) images in the panels: rows, F3, copying both
//! ways, F4/F6/F8/Alt+L, F2, inside zip and SD.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::mdos::{Mdos, MdosFile};
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::tap::Tap;
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, ZxFile};

mod common;

fn mf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> MdosFile {
    MdosFile { name: name.to_vec(), typ, param1: p1, param2: p2, attr: 0x0F, data }
}

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

fn d80_bytes(files: &[MdosFile]) -> Vec<u8> {
    let mut m = Mdos::blank(80, b"DISK").unwrap();
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

/// `run` (P, autostart 10) and `code` (B at 30000, 1000 bytes).
fn sample() -> Vec<u8> {
    let prog = basic();
    d80_bytes(&[mf(b'P', b"run", 10, prog.len() as u16, prog), mf(b'B', b"code", 30000, 0x8000, vec![7; 1000])])
}

fn mdos(path: &Path) -> Mdos {
    match Image::open(path).unwrap() {
        Image::Mdos(m) => m,
        _ => panic!("not MDOS"),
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

fn in_dialog(app: &App) -> bool {
    matches!(app.mode, Mode::Dialog(_))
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
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Mdos(_), .. }));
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

fn hob_file(dir: &Path, name: &str, f: &ZxFile) {
    let mut d = hobeta::header(f).to_vec();
    d.extend_from_slice(&f.body);
    fs::write(dir.join(name), d).unwrap();
}

fn trd_with(path: &Path, files: &[ZxFile]) {
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    fs::write(path, t.disk.to_bytes()).unwrap();
}

#[test]
fn enter_d80_shows_files_columns_and_totals() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("ufo.d80"), sample()).unwrap();
    let app = image_to_pc(d.path(), "ufo.d80", d.path());
    let names: Vec<String> = app.left.items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "run", "code"]);
    let s = render(&app, 80, 25);
    assert!(s.contains("Line"), "{s}");
    assert!(s.contains("30,000"), "{s}");
    assert!(s.contains("Files: 2, free: 711K"), "{s}");
}

#[test]
fn f3_on_program_lists_basic() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.d80"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.d80", d.path());
    go_to(&mut app, "run");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("LINE 10"), "{s}");
    assert!(s.contains("10 CLS"), "{s}");
    assert!(s.contains("20 STOP"), "{s}");
}

#[test]
fn f3_on_d80_file_shows_catalog() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.d80"), sample()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.d80");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("MDOS disk (D80), label DISK, 2 files"), "{s}");
    assert!(s.contains("run"), "{s}");
}

#[test]
fn copy_d80_to_pc_hobeta_and_raw() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.d80"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.d80", pc.path());
    go_to(&mut app, "run");
    app.handle(Action::Copy).unwrap();
    let h = hobeta::parse(&fs::read(pc.path().join("run.$b")).unwrap()).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'B', 12, 12));
    assert_eq!(&h.body[12..16], &[0x80, 0xAA, 10, 0], "autostart line kept");
    go_to(&mut app, "code");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("code.$c!")).unwrap(), vec![7; 1000]);
}

#[test]
fn copy_pc_to_d80_hobeta_and_plain() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    hob_file(pc.path(), "game.$c", &zx(b"game    ", b'C', 25000, &[3; 300], None));
    fs::write(pc.path().join("picture.scr"), vec![1u8; 6912]).unwrap();
    fs::write(d.path().join("t.d80"), d80_bytes(&[])).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.d80");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "MDOS takes PC files whole: no block-size question");
    assert_eq!(app.last_error, None);
    let m = mdos(&d.path().join("t.d80"));
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!((&e[0].name[..4], e[0].typ, e[0].param1, e[0].length), (&b"game"[..], b'B', 25000, 300));
    assert_eq!((&e[1].name[..7], e[1].typ, e[1].param1, e[1].length), (&b"picture"[..], b'B', 32768, 6912));
    assert_eq!(app.right.items.len(), 3, "the image panel was refreshed");
}

#[test]
fn copy_trd_to_d80_and_back_keeps_types() {
    let d = tempfile::tempdir().unwrap();
    let prog = basic();
    trd_with(
        &d.path().join("a.trd"),
        &[zx(b"boot    ", b'B', 12, &prog, Some(20)), zx(b"pic     ", b'C', 16384, &[5; 6912], None)],
    );
    trd_with(&d.path().join("c.trd"), &[]);
    fs::write(d.path().join("b.d80"), d80_bytes(&[])).unwrap();
    let mut app = two_images(d.path(), "a.trd", "b.d80");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let m = mdos(&d.path().join("b.d80"));
    let e = m.entries();
    assert_eq!((e[0].typ, e[0].param1, e[0].param2, e[0].length), (b'P', 20, 12, 12), "program, autostart, no tail");
    assert_eq!(m.read(0).unwrap(), prog);
    assert_eq!((e[1].typ, e[1].param1, e[1].length), (b'B', 16384, 6912));
    // Back: D80 into the empty c.trd.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "c.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let back = Image::open(&d.path().join("c.trd")).unwrap();
    let cfg = Default::default();
    let b = back.load(0, &cfg).unwrap();
    assert_eq!((b.typ, b.start, b.length, &b.body[12..16]), (b'B', 12, 12, &[0x80, 0xAA, 20, 0][..]));
    let c = back.load(1, &cfg).unwrap();
    assert_eq!((c.typ, c.start, c.length), (b'C', 16384, 6912));
}

#[test]
fn copy_tap_and_dsk_to_d80() {
    let d = tempfile::tempdir().unwrap();
    let mut tap = Tap::new();
    tap.save(&zx(b"loader", b'B', 12, &basic(), Some(10))).unwrap();
    tap.save(&zx(b"data", b'C', 40000, &[9; 100], None)).unwrap();
    fs::write(d.path().join("a.tap"), tap.to_bytes()).unwrap();
    fs::write(d.path().join("b.d80"), d80_bytes(&[])).unwrap();
    let mut app = two_images(d.path(), "a.tap", "b.d80");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    let m = mdos(&d.path().join("b.d80"));
    let e = m.entries();
    let kinds: Vec<(u8, u16)> = e.iter().map(|e| (e.typ, e.param1)).collect();
    assert!(kinds.contains(&(b'P', 10)), "{kinds:?}");
    assert!(kinds.contains(&(b'B', 40000)), "{kinds:?}");
    // D80 -> DSK: a +3 Program with its autostart.
    let mut dsk = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    let src = Image::open(&d.path().join("b.d80")).unwrap();
    let i = e.iter().position(|e| e.typ == b'P').unwrap();
    let t = dsk.accept(src.load_transfer(i, &Default::default()).unwrap(), &Default::default()).unwrap().unwrap();
    assert!(matches!(&t, Transfer::Plus3(p) if p.header.is_some_and(|h| h.typ == 0 && h.param1 == 10)));
    dsk.save_transfer(&t).unwrap();
}

#[test]
fn copy_same_name_is_file_exists_and_image_unchanged() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    hob_file(pc.path(), "code.$c", &zx(b"code    ", b'C', 1, &[1; 10], None));
    let path = d.path().join("t.d80");
    fs::write(&path, sample()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.d80");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "code.$c");
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("File exists"), "{err}");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn delete_rename_params_label() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.d80");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.d80", d.path());
    // F4 on code: Type, Start, Param2.
    go_to(&mut app, "code");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let e = mdos(&path).entries();
    assert_eq!((e[1].typ, e[1].param1, e[1].param2), (b'B', 40000, 0x8000));
    // F4 on the program: Type, Line, Prog length.
    go_to(&mut app, "run");
    app.handle(Action::EditParams).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("Line"), "{s}");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "30");
    app.handle(Action::Enter).unwrap();
    assert_eq!(mdos(&path).entries()[0].param1, 30);
    // F9: a 10-character name and the type.
    go_to(&mut app, "code");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "screen-one");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "C");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let e = mdos(&path).entries();
    assert_eq!((&e[1].name, e[1].typ), (b"screen-one", b'C'));
    // Alt+L: the label, up to 10 characters.
    app.handle(Action::Label).unwrap();
    assert!(in_dialog(&app));
    type_text(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&mdos(&path).label()[..6], b"GAMES\0");
    // F8: deleted, space back.
    let free = mdos(&path).free_bytes();
    go_to(&mut app, "run");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let m = mdos(&path);
    assert!(m.entries()[0].deleted);
    assert_eq!(m.free_bytes(), free + 512);
}

/// F2 rows: TRD SCL TAP TZX MDR DSK D80 D40 IMG.
fn new_named(app: &mut App, row: usize, name: &str) {
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..row {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(app, name);
    app.handle(Action::Enter).unwrap();
}

#[test]
fn shift_f4_makes_d80_and_d40() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("D80  - MDOS disk (Didaktik 80)"), "{s}");
    assert!(s.contains("D40  - MDOS disk (Didaktik 40)"), "{s}");
    app.handle(Action::Cancel).unwrap();
    new_named(&mut app, 7, "games");
    assert_eq!(app.last_error, None);
    let m = mdos(&d.path().join("games.d80"));
    assert_eq!(m.geometry().tracks, 80);
    assert_eq!(&m.label()[..6], b"games\0");
    assert!(m.entries().is_empty());
    assert_eq!(app.left.items[app.left.cursor].name, "games.d80");
    new_named(&mut app, 8, "small.D40");
    let m = mdos(&d.path().join("small.D40"));
    assert_eq!(m.geometry().tracks, 40);
}

#[test]
fn d80_inside_zip_opens_read_only() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("ufo.d80", &sample())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "ufo.d80");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Mdos(_), loc: ImageLoc::Zip { .. } }));
    let names: Vec<String> = app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "run", "code"]);
}

#[test]
fn d80_inside_sd_takes_copies_and_new_d80() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("ufo.d80", &sample(), SystemTime::now()).unwrap();
    w.close().unwrap();
    hob_file(pc.path(), "new.$c", &zx(b"new     ", b'C', 1, &[1; 10], None));
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "ufo.d80");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Mdos(_), loc: ImageLoc::Sd { .. } }));
    app.focus = Side::Left;
    go_to(&mut app, "new.$c");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let m = Mdos::parse(&sd::read_file(&img, "ufo.d80", 1 << 20).unwrap()).unwrap();
    assert_eq!(m.entries().len(), 3);
    // F2 in the SD folder offers D80 too (no IMG row there).
    app.focus = Side::Right;
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Sd { .. }));
    new_named(&mut app, 7, "blank");
    assert_eq!(app.last_error, None);
    let b = sd::read_file(&img, "BLANK.D80", 1 << 20).or_else(|_| sd::read_file(&img, "blank.d80", 1 << 20)).unwrap();
    assert!(zxsn_core::mdos::is_mdos(&b));
}

/// Manual check, scripted: the user's samples (temp copies, read-only
/// originals) through the App: panel, F3, copy out and in, delete.
#[test]
#[ignore]
fn samples_via_app() {
    let soft = Path::new(r"C:\zxdev\tools\emuls\Unreal\soft");
    for (name, first) in [("ufo-2.d80", "run"), ("EIM.d40", "run")] {
        let src = soft.join(name);
        if !src.exists() {
            eprintln!("{name} not found, skipped");
            continue;
        }
        let d = tempfile::tempdir().unwrap();
        let pc = tempfile::tempdir().unwrap();
        let img = d.path().join(name);
        fs::copy(&src, &img).unwrap();
        let before = mdos(&img);
        let mut app = image_to_pc(d.path(), name, pc.path());
        eprintln!("{}", render(&app, 80, 25));
        go_to(&mut app, first);
        app.handle(Action::View).unwrap();
        let s = render(&app, 80, 25);
        eprintln!("{s}");
        assert!(s.contains("Basic"), "{s}");
        app.handle(Action::Cancel).unwrap();
        // Everything out as Hobeta (files over 65280 bytes are skipped), then raw.
        mark_all_files(&mut app);
        let r = app.handle(Action::Copy);
        eprintln!("F5: {r:?}");
        mark_all_files(&mut app);
        app.handle(Action::CopyRaw).unwrap();
        let out: Vec<String> = fs::read_dir(pc.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        eprintln!("PC: {out:?}");
        // A Hobeta file back in under a new name, then deleted: free space returns.
        let f = zx(b"zxsnchk ", b'C', 30000, &[0x55; 1500], None);
        hob_file(pc.path(), "zxsnchk.$c", &f);
        app.handle(Action::Tab).unwrap();
        app.right.reload().unwrap();
        go_to(&mut app, "zxsnchk.$c");
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
        let mid = mdos(&img);
        assert_eq!(mid.free_bytes(), before.free_bytes() - 3 * 512);
        app.handle(Action::Tab).unwrap();
        go_to(&mut app, "zxsnchk");
        app.handle(Action::Delete).unwrap();
        app.handle(Action::Enter).unwrap();
        let after = mdos(&img);
        assert_eq!(after.free_bytes(), before.free_bytes());
        for (i, e) in before.entries().iter().enumerate() {
            assert_eq!(after.read(i).unwrap(), before.read(i).unwrap(), "{name}: {i}");
            assert_eq!(after.entries()[i].name, e.name);
        }
        assert!(fs::read(&src).unwrap().len() == fs::read(&img).unwrap().len());
    }
}
