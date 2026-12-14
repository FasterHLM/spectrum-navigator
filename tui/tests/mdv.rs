//! QL Microdrive cartridges (`.mdv`) in the panels: rows and info line, F3,
//! copying to the PC and back, to and from QL floppies, skipped in Spectrum
//! images, F4/F6/Alt+L/F8, inside an SD card.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::qdos::mdv::Mdv;
use zxsn_core::qdos::{to_pc, Qdos, QdosFile, QlMedium};
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};

fn text() -> Vec<u8> {
    (0..3000).map(|i| b"hello QL\n"[i % 9]).collect()
}

fn cart(label: &[u8], files: &[QdosFile]) -> Vec<u8> {
    let mut m = Mdv::blank(label);
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

fn sample() -> Vec<u8> {
    cart(
        b"GAMES",
        &[
            QdosFile::data(b"boot", b"10 LRUN mdv1_game".to_vec()),
            QdosFile::exec(b"game_exe", 90436, vec![0x4A, 0xFB, 1, 2, 3]),
            QdosFile::data(b"text", text()),
        ],
    )
}

fn ql(path: &Path) -> QlMedium {
    match Image::open(path).unwrap() {
        Image::Qdos(q) => q,
        _ => panic!("not QL"),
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

fn image_to_pc(d: &Path, name: &str, pc: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Image { img: Image::Qdos(q), .. } if q.is_mdv()));
    app
}

fn pc_to_image(pc: &Path, d: &Path, name: &str) -> App {
    let mut app = App::new(pc.to_path_buf(), d.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    app
}

#[test]
fn enter_mdv_shows_rows_and_info() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("games.mdv"), sample()).unwrap();
    let app = image_to_pc(d.path(), "games.mdv", d.path());
    assert_eq!(names(&app), ["<<", "boot", "game_exe", "text"]);
    let s = render(&app, 80, 25);
    for want in ["Typ", "Data", "DAT", "EXE", "90,436", "3,000"] {
        assert!(s.contains(want), "{want}: {s}");
    }
    let free = ql(&d.path().join("games.mdv")).free_bytes() / 1024;
    assert!(s.contains(&format!("Files: 3, free: {free}K")), "{s}");
}

#[test]
fn f3_on_a_file_and_on_the_cartridge() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("games.mdv"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "games.mdv", d.path());
    go_to(&mut app, "text");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    assert!(render(&app, 80, 25).contains("hello QL"));
    app.handle(Action::Cancel).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "games.mdv");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("QL Microdrive cartridge, label GAMES, 3 files"), "{s}");
    assert!(s.contains("game_exe"), "{s}");
}

#[test]
fn copy_to_pc_and_back() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("games.mdv"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "games.mdv", pc.path());
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("game_exe")).unwrap(), to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]));
    assert_eq!(fs::read(pc.path().join("text")).unwrap(), text());
    fs::write(d.path().join("blank.mdv"), cart(b"B", &[])).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "blank.mdv");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    assert_eq!(app.last_error, None);
    let m = ql(&d.path().join("blank.mdv"));
    assert!(m.is_mdv());
    let got: Vec<(Vec<u8>, u8, u32)> = m.entries().into_iter().map(|e| (e.name, e.typ, e.data_space)).collect();
    assert_eq!(got, [(b"boot".to_vec(), 0, 0), (b"game_exe".to_vec(), 1, 90436), (b"text".to_vec(), 0, 0)]);
    assert_eq!(m.read(2).unwrap(), text());
}

#[test]
fn between_cartridge_and_floppy_and_not_into_trd() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("games.mdv"), sample()).unwrap();
    fs::write(d.path().join("b.img"), Qdos::blank(b"B").to_bytes()).unwrap();
    let mut app = two_images(d.path(), "games.mdv", "b.img");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let (a, b) = (ql(&d.path().join("games.mdv")), ql(&d.path().join("b.img")));
    assert!(!b.is_mdv());
    for i in 0..3 {
        assert_eq!(a.entries()[i].name, b.entries()[i].name);
        assert_eq!(a.read(i).unwrap(), b.read(i).unwrap());
    }
    // Floppy -> a fresh cartridge.
    fs::write(d.path().join("c.mdv"), cart(b"C", &[])).unwrap();
    let mut app = two_images(d.path(), "b.img", "c.mdv");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&d.path().join("c.mdv")).entries().len(), 3);
    // Into a TR-DOS disk: skipped.
    let t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    fs::write(d.path().join("t.trd"), t.disk.to_bytes()).unwrap();
    let mut app = two_images(d.path(), "games.mdv", "t.trd");
    go_to(&mut app, "text");
    let err = app.handle(Action::Copy).unwrap_err();
    assert_eq!(err, "Copied 0, skipped 1: text (QL file: not for this image)");
    // F5 of the .mdv file into a QL floppy takes its files.
    fs::write(d.path().join("e.img"), Qdos::blank(b"E").to_bytes()).unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::copy(d.path().join("games.mdv"), pc.path().join("games.mdv")).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "e.img");
    go_to(&mut app, "games.mdv");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&d.path().join("e.img")).entries().len(), 3);
}

#[test]
fn params_rename_label_delete() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("games.mdv");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "games.mdv", d.path());
    go_to(&mut app, "game_exe");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "4096");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).entries()[1].data_space, 4096);
    go_to(&mut app, "text");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "readme_txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).entries()[2].name, b"readme_txt");
    app.handle(Action::Label).unwrap();
    assert!(render(&app, 80, 25).contains("GAMES"));
    type_text(&mut app, "MYCART");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(ql(&path).label(), b"MYCART");
    let free = ql(&path).free_bytes();
    go_to(&mut app, "readme_txt");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let m = ql(&path);
    assert_eq!(m.entries().len(), 2);
    assert_eq!(m.free_bytes(), free + 6 * 512);
    assert!(m.is_mdv());
    assert_eq!(fs::metadata(&path).unwrap().len(), 174930);
}

#[test]
fn mdv_inside_sd_opens_and_files_go_to_sd_as_pc_files() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("games.mdv", &sample(), SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "games.mdv");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Image { img: Image::Qdos(q), loc: ImageLoc::Sd { .. } } if q.is_mdv()));
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "game_exe");
    app.handle(Action::Copy).unwrap();
    if in_dialog(&app) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.last_error, None);
    let got = sd::read_file(&img, "GAME_EXE", 1 << 20).or_else(|_| sd::read_file(&img, "game_exe", 1 << 20)).unwrap();
    assert_eq!(got, to_pc(0, 1, 90436, 0, &[0x4A, 0xFB, 1, 2, 3]));
}
