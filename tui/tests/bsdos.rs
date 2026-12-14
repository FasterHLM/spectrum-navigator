//! BS-DOS (MB-02) images in the panels: folders inside the image, F3,
//! copying both ways (folders too), F4/F6/F7/F8/Alt+L, F2, a hard
//! disk, inside zip and SD.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::bsdos::{Bsdos, BsdosFile, Loc, SLOT_BYTES};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::mdos::Mdos;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, ZxFile};

mod common;

const ROOT: Loc = Loc { disk: 0, dir: 0 };

fn bf(typ: u8, name: &[u8], p1: u16, p2: u16, data: Vec<u8>) -> BsdosFile {
    BsdosFile { typ, name: name.to_vec(), param1: p1, param2: p2, has_header: true, data }
}

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

/// `run` (program, line 10), `code` (30000, 1000 bytes), folder `GAMES` with
/// `inner` and folder `deep` with `x`.
fn sample() -> Vec<u8> {
    let mut b = Bsdos::blank(b"DiskName").unwrap();
    let prog = basic();
    b.save(ROOT, &bf(0, b"run", 10, prog.len() as u16, prog)).unwrap();
    b.save(ROOT, &bf(3, b"code", 30000, 32768, vec![7; 1000])).unwrap();
    let games = b.mkdir(ROOT, b"GAMES").unwrap();
    b.save(games, &bf(3, b"inner", 25000, 32768, vec![1, 2, 3])).unwrap();
    let deep = b.mkdir(games, b"deep").unwrap();
    b.save(deep, &bf(3, b"x", 1, 32768, vec![9; 10])).unwrap();
    b.to_bytes()
}

fn blank() -> Vec<u8> {
    Bsdos::blank(b"B").unwrap().to_bytes()
}

fn bsdos(path: &Path) -> Bsdos {
    Bsdos::parse(&fs::read(path).unwrap()).unwrap()
}

fn names_in(b: &Bsdos, loc: Loc) -> Vec<String> {
    b.list(loc).unwrap().iter().filter(|e| !e.deleted).map(|e| zxsn_core::bsdos::view::shown(&e.name)).collect()
}

/// The folder called `name` in `loc`.
fn sub(b: &Bsdos, loc: Loc, name: &str) -> Loc {
    let e = b.list(loc).unwrap().into_iter().find(|e| e.is_dir && zxsn_core::bsdos::view::shown(&e.name) == name).unwrap();
    Loc { disk: loc.disk, dir: e.dir }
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

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect()
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn in_dialog(app: &App) -> bool {
    matches!(app.mode, Mode::Dialog(_))
}

/// Left panel inside image `name` in `d`, right panel on `pc`; focus left.
fn image_to_pc(d: &Path, name: &str, pc: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Bsdos(_), .. }));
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

#[test]
fn folders_enter_leave_title_and_totals() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mbd"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mbd", d.path());
    assert_eq!(names(&app), ["<<", "GAMES", "run", "code"]);
    let s = render(&app, 80, 25);
    assert!(s.contains("SUB-DIR"), "{s}");
    assert!(s.contains("30,000"), "{s}");
    assert!(s.contains("Files: 2, folders: 1, free:"), "{s}");
    go_to(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "deep", "inner"]);
    assert!(render(&app, 80, 25).contains("a.mbd/GAMES/"), "title has the folder");
    go_to(&mut app, "deep");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "x"]);
    // F3 inside a folder.
    go_to(&mut app, "x");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    app.handle(Action::Cancel).unwrap();
    // `<<` goes up, cursor on the folder left.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.active().current().unwrap().name, "deep");
    // Reread keeps the folder.
    app.handle(Action::Reread).unwrap();
    assert_eq!(names(&app), ["<<", "deep", "inner"]);
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.active().current().unwrap().name, "GAMES");
    app.handle(Action::Parent).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
    assert_eq!(app.active().current().unwrap().name, "a.mbd");
}

#[test]
fn f3_on_program_and_on_mbd_file() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mbd"), sample()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.mbd");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("BS-DOS floppy (MB-02), label DiskName, 2 files, 1 folder"), "{s}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "run");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("LINE 10"), "{s}");
    assert!(s.contains("20 STOP"), "{s}");
}

#[test]
fn copy_files_and_folder_to_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mbd"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mbd", pc.path());
    go_to(&mut app, "run");
    app.handle(Action::Copy).unwrap();
    let h = hobeta::parse(&fs::read(pc.path().join("run.$b")).unwrap()).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'B', 12, 12));
    assert_eq!(&h.body[12..16], &[0x80, 0xAA, 10, 0], "autostart line kept");
    go_to(&mut app, "GAMES");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let inner = hobeta::parse(&fs::read(pc.path().join("GAMES").join("inner.$c")).unwrap()).unwrap();
    assert_eq!((inner.start, inner.length), (25000, 3));
    assert!(pc.path().join("GAMES").join("deep").join("x.$c").is_file());
}

#[test]
fn copy_pc_folder_into_image_and_move_it_back() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let tree = pc.path().join("Tools");
    fs::create_dir_all(tree.join("sub")).unwrap();
    hob_file(&tree, "game.$c", &zx(b"game    ", b'C', 25000, &[3; 300], None));
    fs::write(tree.join("sub").join("pic.scr"), vec![1u8; 6912]).unwrap();
    fs::write(pc.path().join("plain.bin"), vec![2u8; 70000]).unwrap();
    let path = d.path().join("t.mbd");
    fs::write(&path, blank()).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.mbd");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "Tools");
    app.active_mut().toggle_mark();
    go_to(&mut app, "plain.bin");
    app.active_mut().toggle_mark();
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "BS-DOS takes PC files whole: no block-size question");
    assert_eq!(app.last_error, None);
    let b = bsdos(&path);
    assert_eq!(names_in(&b, ROOT), ["Tools", "plain"]);
    let plain = b.load(ROOT, 1).unwrap();
    assert_eq!((plain.typ, plain.param1, plain.data.len()), (3, 32768, 70000), "whole, past 64K");
    let tools = sub(&b, ROOT, "Tools");
    assert_eq!(names_in(&b, tools), ["sub", "game"]);
    let g = b.load(tools, 1).unwrap();
    assert_eq!((g.typ, g.param1, g.data.len()), (3, 25000, 300));
    assert_eq!(names_in(&b, sub(&b, tools, "sub")), ["pic"]);
    // F6 of the folder back to an empty PC folder: there, and gone from the image.
    let back = tempfile::tempdir().unwrap();
    let mut app = image_to_pc(d.path(), "t.mbd", back.path());
    go_to(&mut app, "Tools");
    app.handle(Action::Move).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(back.path().join("Tools").join("sub").join("pic.$c").is_file());
    assert_eq!(names_in(&bsdos(&path), ROOT), ["plain"]);
}

#[test]
fn copy_between_images_keeps_types_and_folders() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mbd"), sample()).unwrap();
    fs::write(d.path().join("b.mbd"), blank()).unwrap();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    t.save(&zx(b"boot    ", b'B', 12, &basic(), Some(20))).unwrap();
    fs::write(d.path().join("c.trd"), t.disk.to_bytes()).unwrap();
    fs::write(d.path().join("e.d80"), Mdos::blank(80, b"M").unwrap().to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.mbd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "b.mbd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    // Everything (folder too) into b.mbd.
    for n in ["GAMES", "run", "code"] {
        go_to(&mut app, n);
        app.active_mut().toggle_mark();
    }
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let b = bsdos(&d.path().join("b.mbd"));
    assert_eq!(names_in(&b, ROOT), ["GAMES", "run", "code"]);
    let games = sub(&b, ROOT, "GAMES");
    assert_eq!(names_in(&b, games), ["deep", "inner"]);
    assert_eq!(names_in(&b, sub(&b, games, "deep")), ["x"]);
    let run = b.load(ROOT, 1).unwrap();
    assert_eq!((run.typ, run.param1, run.param2, run.data), (0, 10, 12, basic()));
    // Into a TRD: the files go, the folder is left out and named.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "c.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    for n in ["GAMES", "run", "code"] {
        go_to(&mut app, n);
        app.active_mut().toggle_mark();
    }
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("GAMES (folder)"), "{err}");
    let trd = Image::open(&d.path().join("c.trd")).unwrap();
    let cfg = Default::default();
    let r = trd.load(1, &cfg).unwrap();
    assert_eq!((r.typ, r.start, r.length, &r.body[12..16]), (b'B', 12, 12, &[0x80, 0xAA, 10, 0][..]));
    // TRD -> BS-DOS folder: a program with autostart and length without variables.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "boot");
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let a = bsdos(&d.path().join("a.mbd"));
    let games = sub(&a, ROOT, "GAMES");
    let i = names_in(&a, games).iter().position(|n| n == "boot").unwrap();
    let f = a.load(games, i).unwrap();
    assert_eq!((f.typ, f.param1, f.param2, f.data), (0, 20, 12, basic()));
    // BS-DOS -> MDOS: P with both parameters.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "e.d80");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "run");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let Image::Mdos(m) = Image::open(&d.path().join("e.d80")).unwrap() else { panic!() };
    let e = &m.entries()[0];
    assert_eq!((e.typ, e.param1, e.param2), (b'P', 10, 12));
}

#[test]
fn f4_f6_f7_f8_alt_l() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.mbd");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mbd", d.path());
    // F4 on code: Type, Start, Param 2.
    go_to(&mut app, "code");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let e = &bsdos(&path).list(ROOT).unwrap()[2];
    assert_eq!((e.typ, e.param1, e.param2), (3, 40000, 32768));
    // F4 on the program: Line.
    go_to(&mut app, "run");
    app.handle(Action::EditParams).unwrap();
    assert!(render(&app, 80, 25).contains("Line"));
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "30");
    app.handle(Action::Enter).unwrap();
    assert_eq!(bsdos(&path).list(ROOT).unwrap()[1].param1, 30);
    // F9: a file name, then a folder name.
    go_to(&mut app, "code");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "screen-one");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    go_to(&mut app, "GAMES");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "Games and demos");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(names_in(&bsdos(&path), ROOT), ["Games and demos", "run", "screen-one"]);
    // F7: a new folder, cursor on it.
    app.handle(Action::Compact).unwrap();
    assert!(in_dialog(&app), "F7 makes a folder in a BS-DOS image");
    type_text(&mut app, "NEW");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(app.active().current().unwrap().name, "NEW");
    assert!(names_in(&bsdos(&path), ROOT).contains(&"NEW".to_string()));
    // Alt+L: the disk name.
    app.handle(Action::Label).unwrap();
    type_text(&mut app, "Work disk");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&bsdos(&path).label()[..10], b"Work disk\0");
    // F8 on a folder: gone with what it holds, space back.
    let free = bsdos(&path).free_bytes();
    go_to(&mut app, "Games and demos");
    app.handle(Action::Delete).unwrap();
    assert!(render(&app, 80, 25).contains("folder"), "the question names a folder");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let b = bsdos(&path);
    assert!(!names_in(&b, ROOT).contains(&"Games and demos".to_string()));
    assert!(b.free_bytes() > free);
}

#[test]
fn shift_f4_makes_mbd() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    assert!(render(&app, 80, 25).contains("MBD  - BS-DOS disk (MB-02)"));
    for _ in 0..9 {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "work");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let b = bsdos(&d.path().join("work.mbd"));
    assert_eq!(&b.label()[..5], b"work\0");
    assert!(b.list(ROOT).unwrap().is_empty());
    assert_eq!(app.left.items[app.left.cursor].name, "work.mbd");
}

#[test]
fn hard_disk_shows_disks_and_f5_unpacks_mbd() {
    let d = tempfile::tempdir().unwrap();
    let mut two = Bsdos::blank(b"Second").unwrap();
    two.save(ROOT, &bf(3, b"two", 1, 2, vec![2; 5])).unwrap();
    let mut h = sample();
    h.resize(SLOT_BYTES, 0xFF);
    let mut s2 = two.to_bytes();
    s2.resize(SLOT_BYTES, 0xFF);
    h.extend_from_slice(&s2);
    let path = d.path().join("hd.mbh");
    fs::write(&path, &h).unwrap();
    fs::write(d.path().join("src.mbd"), sample()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "hd.mbh");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "disk 0: DiskName", "disk 1: Second"]);
    go_to(&mut app, "disk 1: Second");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "two"]);
    assert!(render(&app, 100, 25).contains("hd.mbh/disk 1/"));
    // F5 of an .mbd file into the disk takes its top files apart.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "src.mbd");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let b = Bsdos::parse(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(names_in(&b, Loc { disk: 1, dir: 0 }), ["two", "run", "code"]);
    assert_eq!(names_in(&b, ROOT), ["GAMES", "run", "code"], "disk 0 untouched");
    assert_eq!(fs::read(&path).unwrap()[..SLOT_BYTES], h[..SLOT_BYTES]);
}

#[test]
fn mbd_inside_zip_and_sd() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("a.mbd", &sample())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "a.mbd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Bsdos(_), loc: ImageLoc::Zip { .. } }));
    go_to(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "deep", "inner"]);

    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("a.mbd", &sample(), SystemTime::now()).unwrap();
    w.close().unwrap();
    hob_file(pc.path(), "new.$c", &zx(b"new     ", b'C', 1, &[1; 10], None));
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "a.mbd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Bsdos(_), loc: ImageLoc::Sd { .. } }));
    go_to(&mut app, "GAMES");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "new.$c");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let b = Bsdos::parse(&sd::read_file(&img, "a.mbd", 4 << 20).unwrap()).unwrap();
    assert_eq!(names_in(&b, sub(&b, ROOT, "GAMES")), ["deep", "inner", "new"]);
    // A BS-DOS folder into the SD image: a folder there, files as Hobeta.
    fs::write(pc.path().join("b.mbd"), sample()).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "b.mbd");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "GAMES");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let list = sd::list(&img, "GAMES/").unwrap();
    assert!(list.iter().any(|e| e.name.eq_ignore_ascii_case("inner.$c")), "{list:?}");
    assert!(list.iter().any(|e| e.is_dir && e.name.eq_ignore_ascii_case("deep")), "{list:?}");
}

/// Manual check, scripted: the user's samples (temp copies; the originals are
/// only read) through the App: panels, F3, copy out and in, F7, delete.
#[test]
#[ignore]
fn samples_via_app() {
    let soft = Path::new(r"C:\zxdev\tools\emuls\Unreal\soft");
    for name in ["docs.mbd", "formatted_hdd.mbh"] {
        let src = soft.join(name);
        if !src.exists() {
            eprintln!("{name} not found, skipped");
            continue;
        }
        let d = tempfile::tempdir().unwrap();
        let pc = tempfile::tempdir().unwrap();
        let img = d.path().join(name);
        fs::copy(&src, &img).unwrap();
        let before = fs::read(&img).unwrap();
        let mut app = image_to_pc(d.path(), name, pc.path());
        eprintln!("{}", render(&app, 100, 25));
        if name.ends_with("mbh") {
            app.handle(Action::Down).unwrap();
            app.handle(Action::Down).unwrap();
            app.handle(Action::Down).unwrap();
            app.handle(Action::Enter).unwrap();
            eprintln!("{}", render(&app, 100, 25));
            go_to(&mut app, "autoexe");
            app.handle(Action::View).unwrap();
            let s = render(&app, 100, 25);
            eprintln!("{s}");
            app.handle(Action::Cancel).unwrap();
        }
        // Everything out as Hobeta and raw.
        app.handle(Action::MarkMask).unwrap();
        app.handle(Action::Enter).unwrap();
        let r = app.handle(Action::Copy);
        eprintln!("F5: {r:?}");
        app.handle(Action::MarkMask).unwrap();
        app.handle(Action::Enter).unwrap();
        app.handle(Action::CopyRaw).unwrap();
        let out: Vec<String> = fs::read_dir(pc.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        eprintln!("PC: {out:?}");
        assert!(!out.is_empty());
        // A folder and a Hobeta file into it, then the folder deleted.
        app.handle(Action::Compact).unwrap();
        type_text(&mut app, "zxsnchk");
        app.handle(Action::Enter).unwrap();
        assert_eq!(app.last_error, None);
        app.handle(Action::Enter).unwrap();
        hob_file(pc.path(), "zxsnchk.$c", &zx(b"zxsnchk ", b'C', 30000, &[0x55; 1500], None));
        app.handle(Action::Tab).unwrap();
        app.right.reload().unwrap();
        go_to(&mut app, "zxsnchk.$c");
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
        app.handle(Action::Tab).unwrap();
        eprintln!("{}", render(&app, 100, 25));
        app.handle(Action::Parent).unwrap();
        go_to(&mut app, "zxsnchk");
        app.handle(Action::Delete).unwrap();
        app.handle(Action::Enter).unwrap();
        assert_eq!(app.last_error, None);
        let after = fs::read(&img).unwrap();
        assert_eq!(after.len(), before.len());
        let changed = before.chunks(1024).zip(after.chunks(1024)).filter(|(a, b)| a != b).count();
        eprintln!("{name}: {changed} sectors differ after add+delete (FAT, directory, erased data)");
        assert_eq!(fs::read(&src).unwrap(), before, "original untouched");
    }
}
