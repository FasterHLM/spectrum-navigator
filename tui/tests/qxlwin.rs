//! QL hard disks (QXL.WIN, QLWA) in the panels: rows, folders (Enter, `<<`),
//! F3, copying out (files and folders to the PC, the SD card, a QL floppy),
//! read-only refusals before any question (a damaged disk, a zip), inside zip
//! and SD, a large file. Writes into a disk: `tui/tests/qxlwrite.rs`.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::bsdos::Bsdos;
use zxsn_core::qdos::{to_pc, Qdos, QlMedium};
use zxsn_core::sd::{self, SdWriter};

mod common;

const GB: usize = 4 * 512;

/// A QLWA image of 64 groups of 4 sectors: group 0 the header and map,
/// chains given out from 1 up.
struct Build {
    b: Vec<u8>,
    map: Vec<u16>,
    next: usize,
}

fn entry(name: &[u8], typ: u8, len: usize, first: u16, data_space: u32) -> [u8; 64] {
    let mut e = [0u8; 64];
    e[0..4].copy_from_slice(&(len as u32).to_be_bytes());
    e[5] = typ;
    e[6..10].copy_from_slice(&data_space.to_be_bytes());
    e[0x0E..0x10].copy_from_slice(&(name.len() as u16).to_be_bytes());
    e[0x10..0x10 + name.len()].copy_from_slice(name);
    e[0x3A..0x3C].copy_from_slice(&first.to_be_bytes());
    e
}

impl Build {
    fn new() -> Build {
        Build { b: vec![0u8; 64 * GB], map: vec![0; 64], next: 1 }
    }

    fn put(&mut self, bytes: &[u8]) -> u16 {
        let n = bytes.len().div_ceil(GB).max(1);
        let first = self.next;
        for i in 0..n {
            let g = first + i;
            let part = &bytes[(i * GB).min(bytes.len())..((i + 1) * GB).min(bytes.len())];
            self.b[g * GB..g * GB + part.len()].copy_from_slice(part);
            self.map[g] = if i + 1 < n { g as u16 + 1 } else { 0 };
        }
        self.next += n;
        first as u16
    }

    fn file(&mut self, name: &[u8], typ: u8, data: &[u8]) -> [u8; 64] {
        let mut stored = vec![0u8; 64];
        stored.extend_from_slice(data);
        let first = self.put(&stored);
        entry(name, typ, stored.len(), first, if typ == 1 { 5000 } else { 0 })
    }

    fn dir(&mut self, name: &[u8], entries: &[[u8; 64]]) -> [u8; 64] {
        let bytes = dir_bytes(entries);
        let first = self.put(&bytes);
        entry(name, 255, bytes.len(), first, 0)
    }

    fn finish(mut self, label: &[u8], root: &[[u8; 64]]) -> Vec<u8> {
        let bytes = dir_bytes(root);
        let first = self.put(&bytes);
        let free = 64 - self.next;
        let b = &mut self.b;
        b[0..4].copy_from_slice(b"QLWA");
        b[4..6].copy_from_slice(&(label.len() as u16).to_be_bytes());
        b[6..26].fill(b' ');
        b[6..6 + label.len()].copy_from_slice(label);
        b[0x22..0x24].copy_from_slice(&4u16.to_be_bytes());
        b[0x30..0x32].copy_from_slice(&1u16.to_be_bytes());
        b[0x2A..0x2C].copy_from_slice(&64u16.to_be_bytes());
        b[0x2C..0x2E].copy_from_slice(&(free as u16).to_be_bytes());
        b[0x34..0x36].copy_from_slice(&first.to_be_bytes());
        b[0x36..0x3A].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
        // The free groups chained from the first free one, as SMSQ/E keeps them.
        if free > 0 {
            b[0x32..0x34].copy_from_slice(&(self.next as u16).to_be_bytes());
        }
        for g in self.next..64 {
            self.map[g] = if g < 63 { g as u16 + 1 } else { 0 };
        }
        for (g, &n) in self.map.iter().enumerate() {
            b[0x40 + 2 * g..0x42 + 2 * g].copy_from_slice(&n.to_be_bytes());
        }
        self.b
    }
}

fn dir_bytes(entries: &[[u8; 64]]) -> Vec<u8> {
    let mut d = vec![0u8; 64];
    for e in entries {
        d.extend_from_slice(e);
    }
    d
}

fn text() -> Vec<u8> {
    (0..5000).map(|i| b"QL hard disk text\n"[i % 18]).collect()
}

const EXE: [u8; 6] = [0x4A, 0xFB, 0, 1, 2, 3];

/// Root `boot`, `prog_exe`, folder `docs` (`docs_readme_txt`, `docs_old`
/// holding `docs_old_a`).
fn sample() -> Vec<u8> {
    build(false)
}

/// [`sample`]; with `damaged` `docs` also holds `docs_bad` whose first group is past the disk.
fn build(damaged: bool) -> Vec<u8> {
    let mut b = Build::new();
    let boot = b.file(b"boot", 0, b"10 PRINT 1\n");
    let prog = b.file(b"prog_exe", 1, &EXE);
    let readme = b.file(b"docs_readme_txt", 0, &text());
    let a = b.file(b"docs_old_a", 0, &[9; 70]);
    let old = b.dir(b"docs_old", &[a]);
    let bad = entry(b"docs_bad", 0, 100, 500, 0);
    let docs = if damaged { b.dir(b"docs", &[readme, bad, old]) } else { b.dir(b"docs", &[readme, old]) };
    b.finish(b"Test Volume", &[boot, prog, docs])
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

fn current(app: &App) -> String {
    app.active().current().map(|i| i.name.trim_end().to_string()).unwrap_or_default()
}

fn is_win(src: &PanelSource) -> bool {
    matches!(src, PanelSource::Image { img: Image::Qdos(QlMedium::Win(_)), .. })
}

/// Left panel inside `QXL.WIN` in `d`, right panel on `pc`; focus left.
fn win_to_pc(d: &Path, pc: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    assert!(is_win(&app.left.source));
    app
}

#[test]
fn rows_folders_in_and_out() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), sample()).unwrap();
    let mut app = win_to_pc(d.path(), d.path());
    assert_eq!(names(&app), ["<<", "boot", "prog_exe", "docs"]);
    let s = render(&app, 100, 25);
    for want in ["Typ", "EXE", "DIR", "5,000", "folders: 1"] {
        assert!(s.contains(want), "{want}: {s}");
    }
    assert!(!s.contains("read-only"), "a whole disk is written: {s}");
    go_to(&mut app, "docs");
    app.handle(Action::Enter).unwrap();
    // Folders first, as in a BS-DOS folder.
    assert_eq!(names(&app), ["<<", "old", "readme_txt"]);
    assert!(render(&app, 100, 25).contains("QXL.WIN/docs/"));
    go_to(&mut app, "old");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["<<", "a"]);
    assert!(render(&app, 100, 25).contains("docs/old/"));
    // `<<` goes up a folder, the cursor on the folder it came from.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(current(&app), "old");
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(current(&app), "docs");
    // From the root it leaves the image.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
    assert_eq!(current(&app), "QXL.WIN");
}

#[test]
fn f3_shows_a_file_and_the_disk_catalog() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), sample()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::View).unwrap();
    let s = render(&app, 100, 30);
    assert!(s.contains("QL hard disk (QXL.WIN, QLWA)"), "{s}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "readme_txt");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    assert!(render(&app, 80, 25).contains("QL hard disk text"));
}

#[test]
fn files_and_folders_go_to_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), sample()).unwrap();
    let mut app = win_to_pc(d.path(), pc.path());
    go_to(&mut app, "prog_exe");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Copy).unwrap();
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("prog_exe")).unwrap(), to_pc(0, 1, 5000, 0, &EXE));
    assert_eq!(fs::read(pc.path().join("docs").join("readme_txt")).unwrap(), text());
    assert_eq!(fs::read(pc.path().join("docs").join("old").join("a")).unwrap(), vec![9; 70]);
    // F6 out of it: copied, then gone from the disk.
    go_to(&mut app, "boot");
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("boot")).unwrap(), b"10 PRINT 1
");
    assert!(!names(&app).contains(&"boot".to_string()), "{:?}", names(&app));
}

#[test]
fn files_go_to_a_ql_floppy_folders_are_skipped() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), sample()).unwrap();
    fs::write(d.path().join("b.img"), Qdos::blank(b"B").to_bytes()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "b.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "boot");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("docs (folder)"), "{err}");
    let q = Qdos::parse(&fs::read(d.path().join("b.img")).unwrap()).unwrap();
    let e = q.entries();
    assert_eq!(e.iter().map(|e| e.name.clone()).collect::<Vec<_>>(), [b"boot".to_vec()]);
    assert_eq!(q.read(0).unwrap(), b"10 PRINT 1\n");
}

#[test]
fn writes_into_a_damaged_disk_are_refused_before_any_question() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("QXL.WIN");
    fs::write(&path, build(true)).unwrap();
    fs::write(pc.path().join("new"), b"data").unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    go_to(&mut app, "new");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "boot");
    for a in [Action::Delete, Action::RenameOnly, Action::EditParams, Action::Label, Action::MkDir] {
        assert_eq!(app.handle(a).unwrap_err(), "Image is read-only");
        assert!(!matches!(app.mode, Mode::Dialog(_)), "no question asked");
    }
    assert_eq!(fs::read(&path).unwrap(), build(true));
    assert!(render(&app, 100, 25).contains("read-only"));
}

#[test]
fn inside_zip_and_sd() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("ql.zip"), &[("disk/QXL.WIN", &sample())]);
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("SMSQE.WIN", &sample(), SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "ql.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "disk");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    assert!(is_win(&app.left.source));
    go_to(&mut app, "docs");
    app.handle(Action::Enter).unwrap();
    let mut got = names(&app);
    got.sort();
    assert_eq!(got, ["<<", "old", "readme_txt"]);
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "SMSQE.WIN");
    app.handle(Action::Enter).unwrap();
    assert!(is_win(&app.right.source));
    assert_eq!(names(&app), ["<<", "boot", "prog_exe", "docs"]);
}

#[test]
fn a_large_image_is_read_in_place() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("big.win");
    fs::write(&path, sample()).unwrap();
    fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(MAX_IMAGE_BYTES + 4096).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "big.win");
    app.handle(Action::Enter).unwrap();
    let PanelSource::Image { img: Image::Qdos(QlMedium::Win(w)), .. } = &app.left.source else { panic!("not opened") };
    assert!(!w.in_memory());
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Copy).unwrap();
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("docs").join("readme_txt")).unwrap(), text());
}

#[test]
fn a_damaged_file_in_a_folder_is_skipped_the_rest_copied() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), build(true)).unwrap();
    let mut app = win_to_pc(d.path(), pc.path());
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("bad (damaged)"), "{err}");
    assert_eq!(fs::read(pc.path().join("docs").join("readme_txt")).unwrap(), text());
    assert_eq!(fs::read(pc.path().join("docs").join("old").join("a")).unwrap(), vec![9; 70]);
    assert!(!pc.path().join("docs").join("bad").exists());
}

#[test]
fn folders_are_not_copied_into_a_bsdos_disk() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), sample()).unwrap();
    let mbd = Bsdos::blank(b"B").unwrap().to_bytes();
    fs::write(d.path().join("b.mbd"), &mbd).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "QXL.WIN");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "b.mbd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("docs (folder)"), "{err}");
    assert_eq!(fs::read(d.path().join("b.mbd")).unwrap(), mbd, "no empty folder made");
}

#[test]
fn f6_out_of_a_damaged_disk_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), build(true)).unwrap();
    let mut app = win_to_pc(d.path(), pc.path());
    go_to(&mut app, "boot");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "docs");
    app.handle(Action::Mark).unwrap();
    assert_eq!(app.handle(Action::Move).unwrap_err(), "Image is read-only");
    assert!(!matches!(app.mode, Mode::Dialog(_)), "no question asked");
    assert_eq!(fs::read_dir(pc.path()).unwrap().count(), 0, "nothing copied");
    assert_eq!(fs::read(d.path().join("QXL.WIN")).unwrap(), build(true));
}

#[test]
fn files_dropped_onto_a_damaged_disk_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("QXL.WIN"), build(true)).unwrap();
    fs::write(pc.path().join("new"), b"data").unwrap();
    let mut app = win_to_pc(d.path(), pc.path());
    assert_eq!(app.drop_files(vec![pc.path().join("new")], None).unwrap_err(), "Image is read-only");
    assert_eq!(app.last_error.as_deref(), Some("Image is read-only"));
    assert!(!matches!(app.mode, Mode::Dialog(_)));
    assert_eq!(fs::read(d.path().join("QXL.WIN")).unwrap(), build(true));
}
