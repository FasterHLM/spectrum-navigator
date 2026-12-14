//! Writing QL hard disks (QXL.WIN) from the panels: PC files and folders in
//! (Q-emuLator headers), F7 folders, F6/F9 renames of folders, F8 folders
//! with all they hold, F4, Alt+L, files from a QL floppy and another hard
//! disk, a large disk written in place, F2 blank disks (also in an SD image),
//! a disk in a zip stays read only.

use std::fs;
use std::path::Path;


use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::dialog::Dialog;
use zxsn::panel::PanelSource;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::qdos::{to_pc, Qdos, QdosFile, QlMedium, QlWin};
use zxsn_core::sd;

mod common;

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
        .unwrap_or_else(|| panic!("{name} not in panel: {:?}", names(app)));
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

/// Answers a question the copy may ask (none for a QL disk).
fn answer(app: &mut App) {
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
}

/// A 1 MB blank disk holding `boot` and folder `docs` (`docs_readme_txt`).
fn disk() -> Vec<u8> {
    let mut w = QlWin::blank(b"Work", 1).unwrap();
    w.save(&QdosFile::data(b"boot", b"10 PRINT 1\n".to_vec())).unwrap();
    let docs = w.mkdir(b"docs").unwrap();
    w.set_folder(Some(docs)).unwrap();
    w.save(&QdosFile::data(b"readme_txt", b"hello".to_vec())).unwrap();
    w.to_bytes().unwrap()
}

fn open(path: &Path) -> QlWin {
    match Image::open(path).unwrap() {
        Image::Qdos(QlMedium::Win(w)) => w,
        _ => panic!("not a QL hard disk"),
    }
}

/// `w` in folder `name` of the directory shown.
fn enter(w: &mut QlWin, name: &str) {
    let i = w.entries().iter().position(|e| e.name == name.as_bytes()).unwrap_or_else(|| panic!("{name}"));
    assert!(w.enter(i).unwrap());
}

fn row_names(w: &QlWin) -> Vec<String> {
    w.entries().iter().map(|e| String::from_utf8_lossy(&e.name).into_owned()).collect()
}

/// The disk checks whole, no group lost.
fn whole(w: &QlWin) {
    let u = w.group_use().unwrap();
    assert_eq!(u.lost, 0, "{u:?}");
}

/// Left panel on `pc`, right inside `QXL.WIN` of `d`; focus left.
fn pc_to_win(pc: &Path, d: &Path) -> App {
    let mut app = App::new(pc.to_path_buf(), d.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Image { img: Image::Qdos(QlMedium::Win(_)), .. }));
    app.focus = Side::Left;
    app
}

#[test]
fn pc_files_and_folders_go_in() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, disk()).unwrap();
    fs::write(pc.path().join("notes.txt"), b"some notes").unwrap();
    fs::write(pc.path().join("tool"), to_pc(0, 1, 4096, 0, &[0x4A, 0xFB, 1, 2])).unwrap();
    fs::create_dir_all(pc.path().join("src").join("lib")).unwrap();
    fs::write(pc.path().join("src").join("main.c"), vec![7; 5000]).unwrap();
    fs::write(pc.path().join("src").join("lib").join("x.h"), b"#define X").unwrap();
    let mut app = pc_to_win(pc.path(), d.path());
    for n in ["notes.txt", "tool", "src"] {
        go_to(&mut app, n);
        app.handle(Action::Mark).unwrap();
    }
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    let mut w = open(&path);
    whole(&w);
    assert_eq!(row_names(&w), ["boot", "docs", "tool", "notes.txt", "src"]);
    let e = &w.entries()[2];
    assert_eq!((e.typ, e.data_space), (1, 4096), "the Q-emuLator header gives type and data space");
    assert_eq!(w.read(2).unwrap(), [0x4A, 0xFB, 1, 2]);
    assert_eq!(w.read(3).unwrap(), b"some notes");
    enter(&mut w, "src");
    assert_eq!(row_names(&w), ["lib", "main.c"]);
    assert_eq!(w.read(1).unwrap(), vec![7; 5000]);
    enter(&mut w, "lib");
    assert_eq!(row_names(&w), ["x.h"]);
    assert_eq!(w.path_text(), "src/lib/");
    // The panel shows them; a second copy merges into the folder and refuses the names.
    app.focus = Side::Right;
    assert!(names(&app).contains(&"src".to_string()));
    app.focus = Side::Left;
    go_to(&mut app, "notes.txt");
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("File exists"), "{err}");
}

#[test]
fn f7_folders_renamed_and_deleted() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, disk()).unwrap();
    fs::write(pc.path().join("letter"), b"Dear QL").unwrap();
    let free0 = open(&path).free_groups();
    let mut app = pc_to_win(pc.path(), d.path());
    app.focus = Side::Right;
    // F7: a level-2 directory, the cursor on it.
    assert!(render(&app, 100, 25).contains("7MkFold"), "{}", render(&app, 100, 25));
    app.handle(Action::MkDir).unwrap();
    let Mode::Dialog(Dialog::Input { title, .. }) = &app.mode else { panic!("no name window") };
    assert_eq!(title, "Make directory");
    type_text(&mut app, "papers");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(app.right.items[app.right.cursor].name.trim_end(), "papers");
    app.handle(Action::Enter).unwrap();
    assert!(render(&app, 100, 25).contains("QXL.WIN/papers/"));
    // A file into it from the PC.
    app.focus = Side::Left;
    go_to(&mut app, "letter");
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    let mut w = open(&path);
    enter(&mut w, "papers");
    assert_eq!(w.read(0).unwrap(), b"Dear QL");
    // F9 on the folder: everything in it renamed with it.
    app.focus = Side::Right;
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "papers");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "mail");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(names(&app).contains(&"mail".to_string()));
    let mut w = open(&path);
    whole(&w);
    enter(&mut w, "mail");
    assert_eq!(row_names(&w), ["letter"]);
    let b = w.to_bytes().unwrap();
    assert!(b.windows(11).any(|x| x == b"mail_letter"), "the whole name rewritten");
    // F8: the folder with all it holds; the groups come back.
    go_to(&mut app, "mail");
    app.handle(Action::Delete).unwrap();
    assert!(render(&app, 100, 25).contains("folder \"mail\" with all it holds"));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(!names(&app).contains(&"mail".to_string()));
    let w = open(&path);
    whole(&w);
    assert_eq!(w.free_groups(), free0);
}

#[test]
fn params_and_volume_name() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, disk()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "boot");
    app.handle(Action::EditParams).unwrap();
    type_text(&mut app, "exe");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "2048");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let e = &open(&path).entries()[0];
    assert_eq!((e.typ, e.data_space), (1, 2048));
    // A folder has no parameters.
    go_to(&mut app, "docs");
    assert!(app.handle(Action::EditParams).unwrap_err().contains("no parameters"));
    // Alt+L: 20 characters.
    app.handle(Action::Label).unwrap();
    assert!(render(&app, 80, 25).contains("Work"));
    type_text(&mut app, "A volume name that is long");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(open(&path).label(), b"A volume name that i");
    whole(&open(&path));
}

#[test]
fn ql_floppy_files_and_hard_disk_folders_go_in() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, QlWin::blank(b"Empty", 1).unwrap().to_bytes().unwrap()).unwrap();
    fs::write(d.path().join("other.win"), disk()).unwrap();
    let mut q = Qdos::blank(b"FLOP");
    q.save(&QdosFile::exec(b"game_exe", 9000, vec![3; 3000])).unwrap();
    fs::write(d.path().join("f.img"), q.to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "f.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game_exe");
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    // Another hard disk: a folder with what it holds.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "other.win");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    let mut w = open(&path);
    whole(&w);
    assert_eq!(row_names(&w), ["game_exe", "docs"]);
    let f = w.load(0).unwrap();
    assert_eq!((f.typ, f.data_space, f.data), (1, 9000, vec![3; 3000]));
    enter(&mut w, "docs");
    assert_eq!(w.read(0).unwrap(), b"hello");
}

#[test]
fn a_large_disk_is_written_in_place() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    let mut b = disk();
    b.resize(MAX_IMAGE_BYTES as usize + 64 * 1024, 0);
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("big"), vec![5; 40000]).unwrap();
    let mut app = pc_to_win(pc.path(), d.path());
    let PanelSource::Image { img: Image::Qdos(QlMedium::Win(w)), .. } = &app.right.source else { panic!() };
    assert!(!w.in_memory());
    go_to(&mut app, "big");
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    assert_eq!(fs::metadata(&path).unwrap().len(), b.len() as u64);
    let w = open(&path);
    assert!(!w.in_memory());
    whole(&w);
    assert_eq!(w.read(2).unwrap(), vec![5; 40000]);
    // F8 there too.
    app.focus = Side::Right;
    go_to(&mut app, "big");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(open(&path).entries().len(), 2);
}

/// F2 → the WIN row (after MDV) → name → volume name → size.
fn new_win(app: &mut App, name: &str, label: &str) -> Vec<String> {
    app.handle(Action::NewImage).unwrap();
    let Mode::Dialog(Dialog::List { items, .. }) = &app.mode else { panic!("no format list") };
    let row = items.iter().position(|i| i.0 == "WIN").unwrap();
    assert_eq!(items[row - 1].0, "MDV");
    assert_eq!(items[row].1, "Sinclair QL hard disk (QXL.WIN)");
    common::pick_format(app, "WIN", "");
    app.handle(Action::Enter).unwrap();
    type_text(app, name);
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Input { title, .. }) = &app.mode else { panic!("no volume name window") };
    assert_eq!(title, "New QL hard disk");
    type_text(app, label);
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Choice { buttons, focus, lines, .. }) = &app.mode else { panic!("no size window") };
    assert_eq!(lines, &["Disk size"]);
    assert_eq!(*focus, 2, "16M first");
    let b = buttons.clone();
    app.handle(Action::Enter).unwrap();
    b
}

#[test]
fn f2_makes_a_blank_hard_disk() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let sizes = new_win(&mut app, "hd", "My Hard Disk");
    assert_eq!(sizes, ["1M", "4M", "16M", "32M", "64M"]);
    assert_eq!(app.last_error, None);
    let path = d.path().join("hd.win");
    assert_eq!(fs::metadata(&path).unwrap().len(), 16 << 20);
    assert_eq!(app.left.items[app.left.cursor].name, "hd.win");
    let w = open(&path);
    assert_eq!((w.label(), w.groups(), w.sectors_per_group()), (b"My Hard Disk".to_vec(), 8192, 4));
    assert!(w.entries().is_empty() && !w.read_only());
    whole(&w);
    // It opens and takes a folder.
    go_to(&mut app, "hd.win");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "new");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(row_names(&open(&path)), ["new"]);
}

#[test]
fn f2_in_an_sd_image_offers_what_it_can_open() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    let sizes = new_win(&mut app, "QXL", "SD disk");
    assert_eq!(sizes, ["1M", "4M", "16M", "32M"], "64M would not open from an SD image");
    assert_eq!(app.last_error, None);
    let bytes = sd::read_file(&img, "QXL.win", MAX_IMAGE_BYTES).unwrap();
    assert_eq!(bytes.len(), 16 << 20);
    // Opened inside the SD image and written there.
    go_to(&mut app, "QXL.win");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "sd_dir");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let w = QlWin::parse(sd::read_file(&img, "QXL.win", MAX_IMAGE_BYTES).unwrap()).unwrap();
    assert_eq!(row_names(&w), ["sd_dir"]);
    whole(&w);
}

#[test]
fn a_hard_disk_in_a_zip_stays_read_only() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("ql.zip"), &[("QXL.WIN", &disk())]);
    let zip = fs::read(d.path().join("ql.zip")).unwrap();
    fs::write(pc.path().join("new"), b"data").unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "ql.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    assert!(render(&app, 100, 25).contains("read-only"));
    go_to(&mut app, "boot");
    for a in [Action::Delete, Action::RenameOnly, Action::EditParams, Action::Label, Action::MkDir] {
        assert_eq!(app.handle(a).unwrap_err(), "Image is read-only");
        assert!(!matches!(app.mode, Mode::Dialog(_)), "no question asked");
    }
    app.focus = Side::Left;
    go_to(&mut app, "new");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(d.path().join("ql.zip")).unwrap(), zip);
}

#[test]
fn moves_by_name_are_reported_and_folders_merge_into_subfolders() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, disk()).unwrap();
    fs::create_dir(pc.path().join("docs_extra")).unwrap();
    fs::write(pc.path().join("docs_extra").join("one"), b"1").unwrap();
    let mut app = pc_to_win(pc.path(), d.path());
    // A PC folder whose name starts with docs_ goes into docs, and a second copy merges there.
    go_to(&mut app, "docs_extra");
    app.handle(Action::Copy).unwrap();
    answer(&mut app);
    assert_eq!(app.last_error, None);
    fs::write(pc.path().join("docs_extra").join("two"), b"2").unwrap();
    go_to(&mut app, "docs_extra");
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("File exists"), "{err}");
    let mut w = open(&path);
    assert_eq!(row_names(&w), ["boot", "docs"]);
    enter(&mut w, "docs");
    enter(&mut w, "extra");
    assert_eq!(row_names(&w), ["one"]);
    // F9 that moves an entry into a folder by its name: the status says so.
    app.focus = Side::Right;
    go_to(&mut app, "boot");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "docs_boot");
    let msg = app.handle(Action::Enter).unwrap_err();
    assert!(msg.contains("moved 1"), "{msg}");
    let mut w = open(&path);
    assert_eq!(row_names(&w), ["docs"]);
    enter(&mut w, "docs");
    assert!(row_names(&w).contains(&"boot".to_string()));
    whole(&w);
}
