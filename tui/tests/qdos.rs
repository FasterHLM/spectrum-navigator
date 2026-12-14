//! Sinclair QL (QDOS) disks in the panels: rows, F3, copying both ways and
//! between images, F4/F6/F8/Alt+L, F2, inside zip and SD, SD `.img`
//! files left to the SD panel, the read-only case, Esc.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn::progress::ProgressCtx;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::qdos::{to_pc, Qdos, QdosFile, DD_LEN};
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

mod common;

fn text() -> Vec<u8> {
    (0..3000).map(|i| b"hello QL\n"[i % 9]).collect()
}

fn ql_bytes(label: &[u8], files: &[QdosFile]) -> Vec<u8> {
    let mut q = Qdos::blank(label);
    for f in files {
        q.save(f).unwrap();
    }
    q.to_bytes()
}

/// `e1_dat` (text), `prog_obj` (executable, data space 90436), `lib_rel` (relocatable).
fn sample() -> Vec<u8> {
    ql_bytes(
        b"PICOLE2",
        &[
            QdosFile::data(b"e1_dat", text()),
            QdosFile::exec(b"prog_obj", 90436, vec![0x4A, 0xFB, 1, 2, 3]),
            QdosFile { typ: 2, ..QdosFile::data(b"lib_rel", vec![7; 600]) },
        ],
    )
}

/// A level-2 directory entry (type 255) makes the disk read-only.
fn read_only() -> Vec<u8> {
    let mut b = ql_bytes(b"RO", &[QdosFile::data(b"a", vec![1; 10]), QdosFile::data(b"sub", vec![0; 64])]);
    let s = (0..b.len() / 512).find(|&s| b[s * 512 + 128 + 0x10..s * 512 + 128 + 0x13] == *b"sub").unwrap();
    b[s * 512 + 128 + 5] = 255;
    b
}

fn ql(path: &Path) -> Qdos {
    match Image::open(path).unwrap() {
        Image::Qdos(q) => q.disk().expect("a QL floppy").clone(),
        _ => panic!("not QDOS"),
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

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect()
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
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Qdos(_), .. }));
    app
}

/// Left panel on `pc`, right panel inside image `name` in `d`; focus left.
fn pc_to_image(pc: &Path, d: &Path, name: &str) -> App {
    let mut app = App::new(pc.to_path_buf(), d.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    app
}

fn zx(name: &[u8], typ: u8, start: u16, data: &[u8]) -> ZxFile {
    let sectors = data.len().div_ceil(256);
    let mut body = data.to_vec();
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
fn enter_ql_img_shows_rows_info_and_totals() {
    let d = tempfile::tempdir().unwrap();
    let long = "a_rather_long_ql_file_name_of_36_chr";
    assert_eq!(long.len(), 36);
    let mut b = sample();
    let mut q = Qdos::parse(&b).unwrap();
    q.save(&QdosFile::data(long.as_bytes(), vec![1; 10])).unwrap();
    b = q.to_bytes();
    fs::write(d.path().join("ql.img"), &b).unwrap();
    let app = image_to_pc(d.path(), "ql.img", d.path());
    assert_eq!(names(&app), ["<<", "e1_dat", "prog_obj", "lib_rel", long]);
    let s = render(&app, 80, 25);
    for want in ["Typ", "Data", "DAT", "EXE", "REL", "90,436", "3,000"] {
        assert!(s.contains(want), "{want}: {s}");
    }
    let free = ql(&d.path().join("ql.img")).free_bytes() / 1024;
    assert!(s.contains(&format!("Files: 4, free: {free}K")), "{s}");
    // A wide panel shows the whole name.
    let s = render(&app, 160, 25);
    assert!(s.contains(long), "{s}");
}

#[test]
fn sd_img_stays_an_sd_card_and_ql_img_is_a_ql_disk() {
    let d = tempfile::tempdir().unwrap();
    let card = d.path().join("card.img");
    sd::create_image(&card, 64).unwrap();
    fs::write(d.path().join("ql.img"), sample()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "card.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Sd { .. }));
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "ql.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Qdos(_), .. }));
}

#[test]
fn f3_on_files_and_on_the_disk_file() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.img"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.img", d.path());
    go_to(&mut app, "e1_dat");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("hello QL"), "{s}");
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "prog_obj");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    app.handle(Action::Cancel).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.img");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("QL disk (QDOS), label PICOLE2, 3 files"), "{s}");
    assert!(s.contains("prog_obj"), "{s}");
}

#[test]
fn copy_ql_to_pc_f5_and_alt_f5_alike_and_back() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let pc2 = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.img"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.img", pc.path());
    go_to(&mut app, "prog_obj");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let want = to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]);
    assert_eq!(fs::read(pc.path().join("prog_obj")).unwrap(), want);
    go_to(&mut app, "e1_dat");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("e1_dat")).unwrap(), text());
    let mut app = image_to_pc(d.path(), "a.img", pc2.path());
    go_to(&mut app, "prog_obj");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc2.path().join("prog_obj")).unwrap(), want);
    // Back into a blank disk: no block-size question, type and data space restored.
    fs::write(d.path().join("b.img"), ql_bytes(b"B", &[])).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "b.img");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "a QL disk takes PC files whole");
    assert_eq!(app.last_error, None);
    let q = ql(&d.path().join("b.img"));
    let e = q.entries();
    let got: Vec<(&[u8], u8, u32)> = e.iter().map(|e| (e.name.as_slice(), e.typ, e.data_space)).collect();
    assert_eq!(got, [(&b"e1_dat"[..], 0, 0), (&b"prog_obj"[..], 1, 90436)]);
    assert_eq!(q.read(0).unwrap(), text());
    assert_eq!(app.right.items.len(), 3, "the image panel was refreshed");
}

#[test]
fn ql_files_are_skipped_in_spectrum_images_and_zx_files_go_in_as_data() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.img"), sample()).unwrap();
    trd_with(&d.path().join("t.trd"), &[zx(b"game    ", b'C', 30000, &[5; 700])]);
    let before = fs::read(d.path().join("t.trd")).unwrap();
    let mut app = two_images(d.path(), "a.img", "t.trd");
    go_to(&mut app, "e1_dat");
    let err = app.handle(Action::Copy).unwrap_err();
    assert_eq!(err, "Copied 0, skipped 1: e1_dat (QL file: not for this image)");
    assert_eq!(fs::read(d.path().join("t.trd")).unwrap(), before);
    // TR-DOS into QL: the raw bytes as data, named name_type.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "game");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let q = ql(&d.path().join("a.img"));
    let e = q.entries().into_iter().find(|e| e.name == b"game_c").expect("game_c");
    assert_eq!((e.typ, e.length), (0, 700));
}

#[test]
fn copy_between_ql_disks_keeps_types() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.img"), sample()).unwrap();
    fs::write(d.path().join("b.img"), ql_bytes(b"B", &[])).unwrap();
    let mut app = two_images(d.path(), "a.img", "b.img");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let (a, b) = (ql(&d.path().join("a.img")), ql(&d.path().join("b.img")));
    for i in 0..3 {
        let (x, y) = (&a.entries()[i], &b.entries()[i]);
        assert_eq!((&x.name, x.typ, x.data_space, x.length), (&y.name, y.typ, y.data_space, y.length));
        assert_eq!(a.read(i).unwrap(), b.read(i).unwrap());
    }
}

#[test]
fn f5_of_a_ql_disk_file_into_a_ql_disk_takes_its_files() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(pc.path().join("other.img"), sample()).unwrap();
    fs::write(d.path().join("b.img"), ql_bytes(b"B", &[])).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "b.img");
    go_to(&mut app, "other.img");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&d.path().join("b.img")).entries().len(), 3);
    // Alt+F5 puts the disk file in whole: 720K do not fit on a 720K disk.
    let before = fs::read(d.path().join("b.img")).unwrap();
    assert_eq!(app.handle(Action::CopyRaw).unwrap_err(), "Disk full");
    assert_eq!(fs::read(d.path().join("b.img")).unwrap(), before);
}

#[test]
fn move_from_ql_to_pc_removes_the_file() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.img"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.img", pc.path());
    go_to(&mut app, "lib_rel");
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert!(pc.path().join("lib_rel").exists());
    assert_eq!(ql(&d.path().join("a.img")).entries().len(), 2);
}

#[test]
fn params_rename_label_delete() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.img");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.img", d.path());
    // F4 on the executable: Type and Data space.
    go_to(&mut app, "prog_obj");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    let s = render(&app, 80, 25);
    assert!(s.contains("Data space"), "{s}");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "4096");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).entries()[1].data_space, 4096);
    // Data file made executable by name or by number.
    go_to(&mut app, "e1_dat");
    app.handle(Action::EditParams).unwrap();
    type_text(&mut app, "exe");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "512");
    app.handle(Action::Enter).unwrap();
    let e = &ql(&path).entries()[0];
    assert_eq!((e.typ, e.data_space), (1, 512));
    go_to(&mut app, "e1_dat");
    app.handle(Action::EditParams).unwrap();
    type_text(&mut app, "0");
    app.handle(Action::Enter).unwrap();
    assert_eq!(ql(&path).entries()[0].typ, 0);
    // A bad type is refused.
    go_to(&mut app, "lib_rel");
    app.handle(Action::EditParams).unwrap();
    type_text(&mut app, "Q");
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.contains("DAT, EXE or REL"), "{err}");
    // F9: up to 36 characters, no type field.
    go_to(&mut app, "lib_rel");
    app.handle(Action::RenameOnly).unwrap();
    let s = render(&app, 80, 25);
    assert!(!s.contains("Type"), "{s}");
    type_text(&mut app, "x_a_name_that_is_longer_than_thirty_six");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).entries()[2].name, b"x_a_name_that_is_longer_than_thirty_");
    // Alt+L: 10 characters.
    app.handle(Action::Label).unwrap();
    assert!(in_dialog(&app));
    assert!(render(&app, 80, 25).contains("PICOLE2"), "the label window shows the old label");
    type_text(&mut app, "NEW LABEL!!");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).label(), b"NEW LABEL!");
    assert!(zxsn::layout::totals(app.active()).contains("Files:"));
    // F8: gone, space back.
    let free = ql(&path).free_bytes();
    go_to(&mut app, "e1_dat");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let q = ql(&path);
    assert_eq!(q.entries().len(), 2);
    assert_eq!(q.free_bytes(), free + 2 * 1536);
}

#[test]
fn read_only_disk_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let b = read_only();
    let path = d.path().join("ro.img");
    fs::write(&path, &b).unwrap();
    fs::write(pc.path().join("new"), b"data").unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "ro.img");
    assert!(render(&app, 80, 25).contains("read-only"));
    go_to(&mut app, "new");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "a");
    app.handle(Action::Delete).unwrap();
    assert_eq!(app.handle(Action::Enter).unwrap_err(), "Image is read-only");
    go_to(&mut app, "sub");
    assert!(app.handle(Action::EditParams).unwrap_err().contains("no parameters"));
    assert_eq!(fs::read(&path).unwrap(), b);
    // Files still copy out.
    go_to(&mut app, "a");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(pc.path().join("a")).unwrap(), vec![1; 10]);
}

/// F2 rows by button and a part of the description (IMG and DSK are used twice).
const QL_ROW: (&str, &str) = ("IMG", "QL disk");
const MDV_ROW: (&str, &str) = ("MDV", "");

fn new_ql(app: &mut App, name: &str, label: Option<&str>) {
    new_ql_on(app, QL_ROW, "New QL disk", name, label)
}

fn new_ql_on(app: &mut App, row: (&str, &str), window: &str, name: &str, label: Option<&str>) {
    app.handle(Action::NewImage).unwrap();
    common::pick_format(app, row.0, row.1);
    app.handle(Action::Enter).unwrap();
    type_text(app, name);
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(zxsn::dialog::Dialog::Input { title, fields, .. }) = &app.mode else { panic!("no label window") };
    assert_eq!(title, window);
    assert_eq!(fields.len(), 1);
    if let Some(l) = label {
        type_text(app, l);
    }
    app.handle(Action::Enter).unwrap();
}

#[test]
fn shift_f4_makes_a_blank_ql_disk_with_a_label() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("IMG  - Sinclair QL disk (QDOS)"), "{s}");
    app.handle(Action::Cancel).unwrap();
    // The label is the name unless changed.
    new_ql(&mut app, "games", None);
    assert_eq!(app.last_error, None);
    assert_eq!(app.left.items[app.left.cursor].name, "games.img");
    let q = ql(&d.path().join("games.img"));
    assert_eq!((q.label(), q.entries().len()), (b"games".to_vec(), 0));
    assert_eq!(fs::metadata(d.path().join("games.img")).unwrap().len(), DD_LEN as u64);
    new_ql(&mut app, "other.IMG", Some("MY DISK"));
    assert_eq!(ql(&d.path().join("other.IMG")).label(), b"MY DISK");
    // The new disk opens and takes files.
    go_to(&mut app, "games.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Qdos(_), .. }));
}

#[test]
fn shift_f4_makes_a_blank_ql_cartridge_with_a_label() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("MDV  - Sinclair QL Microdrive cartridge"), "{s}");
    app.handle(Action::Cancel).unwrap();
    new_ql_on(&mut app, MDV_ROW, "New QL cartridge", "tape", Some("MY CART"));
    assert_eq!(app.last_error, None);
    assert_eq!(app.left.items[app.left.cursor].name, "tape.mdv");
    let bytes = fs::read(d.path().join("tape.mdv")).unwrap();
    assert_eq!(bytes.len(), 174930);
    let Image::Qdos(m) = Image::from_bytes(bytes, "mdv").unwrap() else { panic!("not a QL cartridge") };
    assert!(matches!(m, zxsn_core::qdos::QlMedium::Mdv(_)));
    // It opens and takes a file from the PC.
    let pc = tempfile::tempdir().unwrap();
    fs::write(pc.path().join("prog_bas"), b"10 PRINT 1\n").unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "tape.mdv");
    assert!(matches!(app.right.source, PanelSource::Image { img: Image::Qdos(_), .. }));
    go_to(&mut app, "prog_bas");
    app.handle(Action::Copy).unwrap();
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.last_error, None);
    let Image::Qdos(m) = Image::from_bytes(fs::read(d.path().join("tape.mdv")).unwrap(), "mdv").unwrap() else {
        panic!()
    };
    assert_eq!(Image::Qdos(m).file_count(), 1);
}

#[test]
fn ql_inside_zip_opens() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("disk.img", &sample())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "disk.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Qdos(_), loc: ImageLoc::Zip { .. } }));
    assert_eq!(names(&app), ["<<", "e1_dat", "prog_obj", "lib_rel"]);
}

#[test]
fn ql_inside_sd_takes_copies_and_files_go_to_sd_as_pc_files() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("disk.img", &sample(), SystemTime::now()).unwrap();
    w.write_new("exe", &to_pc(0, 1, 777, 0, b"code"), SystemTime::now()).unwrap();
    w.close().unwrap();
    fs::write(pc.path().join("new_dat"), b"pc data").unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "disk.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Qdos(_), loc: ImageLoc::Sd { .. } }));
    app.focus = Side::Left;
    go_to(&mut app, "new_dat");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let q = Qdos::parse(&sd::read_file(&img, "disk.img", 1 << 20).unwrap()).unwrap();
    assert_eq!(q.entries().len(), 4);
    // QL -> the SD folder: a PC file (Q-emuLator header for the executable).
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "disk.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "prog_obj");
    app.handle(Action::Copy).unwrap();
    if in_dialog(&app) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.last_error, None);
    let got = sd::read_file(&img, "PROG_OBJ", 1 << 20).or_else(|_| sd::read_file(&img, "prog_obj", 1 << 20)).unwrap();
    assert_eq!(got, to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]));
    // SD -> QL: the header is taken back.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "exe");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let q = Qdos::parse(&sd::read_file(&img, "disk.img", 1 << 20).unwrap()).unwrap();
    let e = q.entries().into_iter().find(|e| e.name.eq_ignore_ascii_case(b"exe")).expect("exe");
    assert_eq!((e.typ, e.data_space, e.length), (1, 777, 4));
    // F2 in the SD folder: the QL row is there (no SD IMG row).
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Sd { .. }));
    new_ql(&mut app, "blank", None);
    assert_eq!(app.last_error, None);
    let b = sd::read_file(&img, "BLANK.IMG", 1 << 20).or_else(|_| sd::read_file(&img, "blank.img", 1 << 20)).unwrap();
    assert_eq!(Qdos::parse(&b).unwrap().label(), b"blank");
}

/// PC files into a QL disk, cancelled at the second file: the image is not touched.
#[test]
fn cancelled_copy_into_ql_leaves_it_unchanged() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    for (i, n) in ["one", "two", "three"].iter().enumerate() {
        fs::write(pc.path().join(n), vec![i as u8; 700]).unwrap();
    }
    let path = d.path().join("t.img");
    fs::write(&path, sample()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "t.img");
    mark_all_files(&mut app);
    let pg = ProgressCtx::new();
    pg.watch(|p| p.file_no >= 2);
    app.progress = pg;
    assert_eq!(app.handle(Action::Copy), Err("Cancelled: copied 0 of 3".to_string()));
    assert_eq!(fs::read(&path).unwrap(), before, "not committed");
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1, "no temp file");
}

/// Manual check, scripted, on temp copies of the user's samples (the
/// originals are only read): PICole2.img listed, F3 on e1_dat, picole2_obj
/// to the PC and back, OldTower into a new QL disk made with F2 and out
/// again byte for byte, rename, delete, label.
#[test]
#[ignore]
fn samples_via_app() {
    let soft = Path::new(r"C:\zxdev\tools\emuls\Unreal\soft");
    let src = soft.join("PICole2.img");
    if !src.exists() {
        eprintln!("sample not found, skipped");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("PICole2.img");
    fs::copy(&src, &img).unwrap();
    let before = ql(&img);
    let mut app = image_to_pc(d.path(), "PICole2.img", pc.path());
    let s = render(&app, 80, 25);
    eprintln!("{s}");
    assert!(s.contains("PICOLE2"), "{s}");
    go_to(&mut app, "e1_dat");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    eprintln!("{s}");
    app.handle(Action::Cancel).unwrap();
    // picole2_obj to the PC and back into a blank disk.
    go_to(&mut app, "picole2_obj");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let i = before.entries().iter().position(|e| e.name == b"picole2_obj").unwrap();
    let obj = before.entries()[i].clone();
    let on_pc = fs::read(pc.path().join("picole2_obj")).unwrap();
    assert_eq!(on_pc, before.load(i).unwrap().to_pc());
    // F2 in the image folder: a new QL disk.
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    new_ql(&mut app, "new", Some("TEST"));
    assert_eq!(app.last_error, None);
    let new = d.path().join("new.img");
    let mut app = pc_to_image(pc.path(), d.path(), "new.img");
    go_to(&mut app, "picole2_obj");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let q = ql(&new);
    let e = &q.entries()[0];
    assert_eq!((e.typ, e.data_space, e.length), (obj.typ, obj.data_space, obj.length));
    assert_eq!(q.read(0).unwrap(), before.read(i).unwrap());
    // OldTower and OldTower_M (PC files with a Q-emuLator header) in and out.
    let towers: Vec<&str> = ["OldTower", "OldTower_M"].into_iter().filter(|n| soft.join(n).exists()).collect();
    for n in &towers {
        fs::copy(soft.join(n), pc.path().join(n)).unwrap();
    }
    let mut app = pc_to_image(pc.path(), d.path(), "new.img");
    for n in &towers {
        go_to(&mut app, n);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
    }
    let out = tempfile::tempdir().unwrap();
    let mut app = image_to_pc(d.path(), "new.img", out.path());
    eprintln!("{}", render(&app, 80, 25));
    for n in &towers {
        go_to(&mut app, n);
        app.handle(Action::Copy).unwrap();
        assert_eq!(app.last_error, None);
        assert_eq!(fs::read(out.path().join(n)).unwrap(), fs::read(soft.join(n)).unwrap(), "{n} byte for byte");
    }
    // Rename, delete, label on the copy of PICole2.
    let mut app = image_to_pc(d.path(), "PICole2.img", pc.path());
    go_to(&mut app, "e1_dat");
    app.handle(Action::RenameOnly).unwrap();
    for _ in 0..6 {
        app.handle(Action::Backspace).unwrap();
    }
    type_text(&mut app, "e1_text");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    app.handle(Action::Label).unwrap();
    type_text(&mut app, "ZXSN");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "e1_text");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let after = ql(&img);
    assert_eq!(after.label(), b"ZXSN");
    assert_eq!(after.entries().len(), before.entries().len() - 1);
    let gone = before.entries().iter().position(|e| e.name == b"e1_dat").unwrap();
    let mut k = 0;
    for (j, e) in before.entries().iter().enumerate() {
        if j == gone {
            continue;
        }
        assert_eq!(after.entries()[k].name, e.name);
        assert_eq!(after.read(k).unwrap(), before.read(j).unwrap(), "{j}");
        k += 1;
    }
    assert!(after.free_bytes() > before.free_bytes());
    eprintln!("{}", render(&app, 80, 25));
    assert_eq!(fs::read(&src).unwrap().len(), DD_LEN, "original untouched");
}

/// `a` (data), `sub` (a level-2 directory) and `bad` (an entry whose length
/// is below the header: damaged).
fn with_dir_and_damaged() -> Vec<u8> {
    let mut b = ql_bytes(
        b"ODD",
        &[QdosFile::data(b"a", vec![1; 10]), QdosFile::data(b"sub", vec![0; 64]), QdosFile::data(b"bad", vec![2; 10])],
    );
    let at = |b: &[u8], slot: usize, name: &[u8]| {
        let s = (0..b.len() / 512).find(|&s| b[s * 512 + slot * 64 + 0x10..s * 512 + slot * 64 + 0x10 + name.len()] == *name);
        s.map(|s| s * 512 + slot * 64).unwrap()
    };
    let sub = at(&b, 2, b"sub");
    b[sub + 5] = 255;
    let bad = at(&b, 3, b"bad");
    b[bad..bad + 4].copy_from_slice(&10u32.to_be_bytes());
    b
}

fn mark(app: &mut App, names: &[&str]) {
    for n in names {
        go_to(app, n);
        app.handle(Action::Mark).unwrap();
    }
}

const SKIPPED_DIR_AND_BAD: &str = "Copied 1, skipped 2: sub (folder), bad (damaged)";

#[test]
fn ql_directories_and_damaged_files_are_skipped_in_copies() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("o.img"), with_dir_and_damaged()).unwrap();
    // QL -> PC.
    let mut app = image_to_pc(d.path(), "o.img", pc.path());
    mark(&mut app, &["a", "sub", "bad"]);
    assert_eq!(app.handle(Action::Copy).unwrap_err(), SKIPPED_DIR_AND_BAD);
    let got: Vec<String> = fs::read_dir(pc.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(got, ["a"]);
    // QL -> QL.
    fs::write(d.path().join("b.img"), ql_bytes(b"B", &[])).unwrap();
    let mut app = two_images(d.path(), "o.img", "b.img");
    mark(&mut app, &["a", "sub", "bad"]);
    assert_eq!(app.handle(Action::Copy).unwrap_err(), SKIPPED_DIR_AND_BAD);
    let names: Vec<Vec<u8>> = ql(&d.path().join("b.img")).entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, [b"a".to_vec()]);
    // QL -> SD.
    let card = d.path().join("card.img");
    sd::create_image(&card, 64).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "o.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "card.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    mark(&mut app, &["a", "sub", "bad"]);
    let r = app.handle(Action::Copy);
    let r = if in_dialog(&app) { app.handle(Action::Enter) } else { r };
    assert_eq!(r.unwrap_err(), SKIPPED_DIR_AND_BAD);
    let got: Vec<String> = sd::list(&card, "").unwrap().into_iter().map(|e| e.name.to_lowercase()).collect();
    assert_eq!(got, ["a"]);
    // F5 of the disk file into a QL disk: its folder and damaged file are left out.
    fs::write(pc.path().join("o.img"), with_dir_and_damaged()).unwrap();
    fs::write(d.path().join("c.img"), ql_bytes(b"C", &[])).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "c.img");
    go_to(&mut app, "o.img");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let names: Vec<Vec<u8>> = ql(&d.path().join("c.img")).entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, [b"a".to_vec()]);
}

#[test]
fn sort_by_extension_groups_ql_rows_by_type() {
    let d = tempfile::tempdir().unwrap();
    let rel = |n: &[u8]| QdosFile { typ: 2, ..QdosFile::data(n, vec![1]) };
    let b = ql_bytes(
        b"S",
        &[
            QdosFile::data(b"z_dat", vec![1]),
            QdosFile::exec(b"a.bas", 100, vec![1]),
            rel(b"m"),
            QdosFile::data(b"c.txt", vec![1]),
            QdosFile::exec(b"b", 100, vec![1]),
        ],
    );
    fs::write(d.path().join("s.img"), b).unwrap();
    let mut app = image_to_pc(d.path(), "s.img", d.path());
    app.handle(Action::Sort(zxsn::panel::SortMode::Ext)).unwrap();
    assert_eq!(names(&app), ["<<", "c.txt", "z_dat", "a.bas", "b", "m"]);
}
