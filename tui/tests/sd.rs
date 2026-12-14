//! SD card images (`.img`) shown as a folder: browsing, images inside, F3, quick
//! view, title, totals, info and the menu.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App, Mode};
use zxsn::dialog::Dialog;
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::menu;
use zxsn::panel::{ItemKind, PanelSource};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{Encoding, ZxFile};

const TEXT: &str = "Привет, SD\n";

/// A TRD with BASIC files `prog` and `prog2`.
fn trd_bytes() -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    for name in [&b"prog    "[..], b"prog2   "] {
        let f = ZxFile { name: name.to_vec(), typ: b'B', start: 10, length: 10, sectors: 1, line: None, body: vec![0; 256] };
        t.save(&f).unwrap();
    }
    t.disk.to_bytes()
}

/// A folder with `t.img`: `readme.txt` (UTF-8 text) and `games/elite.trd`.
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("games").unwrap();
    w.write_new("readme.txt", TEXT.as_bytes(), SystemTime::now()).unwrap();
    w.write_new("games/elite.trd", &trd_bytes(), SystemTime::now()).unwrap();
    w.close().unwrap();
    (d, img)
}

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().map(|i| i.name.clone()).collect()
}

fn cursor_name(app: &App) -> String {
    app.active().current().unwrap().name.clone()
}

/// The active panel inside `t.img` (its root).
fn sd_app(dir: &Path) -> App {
    let mut app = app_in(dir);
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app
}

fn frame(app: &mut App, w: u16, h: u16) -> Buffer {
    app.tick(Instant::now());
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    term.backend().buffer().clone()
}

fn rows(b: &Buffer) -> Vec<String> {
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect()).collect()
}

/// Rows of the right half of the screen (the right panel).
fn right_text(b: &Buffer) -> String {
    let half = b.area.width / 2;
    (0..b.area.height)
        .map(|y| (half..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn enter_sd_shows_folders() {
    let (d, _img) = fixture();
    let mut app = sd_app(d.path());
    assert!(matches!(&app.active().source, PanelSource::Sd { dir, .. } if dir.is_empty()));
    assert_eq!(names(&app), ["..", "games", "readme.txt"]);
    assert!(app.active().items[1].is_dir());
    assert!(matches!(app.active().items[1].kind, ItemKind::SdDir { .. }));
    assert!(matches!(app.active().items[2].kind, ItemKind::SdFile { size, .. } if size == TEXT.len() as u64));
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Sd { dir, .. } if dir == "games/"));
    assert_eq!(names(&app), ["..", "elite.trd"]);
    // `..`: back to the root, cursor on the folder.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app), ["..", "games", "readme.txt"]);
    assert_eq!(cursor_name(&app), "games");
    // `..` at the root: the PC folder, cursor on the image.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Pc { dir } if dir == d.path()));
    assert_eq!(cursor_name(&app), "t.img");
    // Ctrl+PgUp goes up the same way.
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Parent).unwrap();
    assert_eq!(cursor_name(&app), "games");
}

#[test]
fn f3_views_sd_file_utf8() {
    let (d, _img) = fixture();
    let mut app = sd_app(d.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::View).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("viewer is not open") };
    assert_eq!(v.encoding(), Encoding::Utf8);
    assert_eq!(v.title(), "readme.txt [Text UTF-8]");
    let b = frame(&mut app, 80, 25);
    assert!(rows(&b)[1].starts_with("Привет, SD"), "{:?}", rows(&b));
}

#[test]
fn f3_views_head_of_big_sd_file() {
    let (d, img) = fixture();
    let big = vec![b'x'; 5 * 1024 * 1024];
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("big.txt", &big, SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = sd_app(d.path());
    go_to(&mut app, "big.txt");
    app.handle(Action::View).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("viewer is not open") };
    assert!(v.title().contains("(first 4 MiB)"), "{}", v.title());
}

#[test]
fn enter_trd_inside_sd() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "elite.trd");
    app.handle(Action::Enter).unwrap();
    match &app.active().source {
        PanelSource::Image { loc: ImageLoc::Sd { img: i, path, .. }, .. } => {
            assert_eq!(i, &img);
            assert_eq!(path, "games/elite.trd");
        }
        _ => panic!("not in the image"),
    }
    assert!(names(&app).iter().any(|n| n.trim_end() == "prog"), "{:?}", names(&app));
    let b = frame(&mut app, 80, 25);
    assert!(rows(&b)[0].contains("games/elite.trd"), "{:?}", rows(&b)[0]);
    // `<<`: the SD folder, cursor on the image.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Sd { dir, .. } if dir == "games/"));
    assert_eq!(cursor_name(&app), "elite.trd");
}

#[test]
fn two_saves_into_trd_inside_sd() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "elite.trd");
    app.handle(Action::Enter).unwrap();
    // Each delete commits into the SD image; the second must not see a stale stamp.
    for row in [1, 2] {
        app.active_mut().move_to(row);
        app.handle(Action::Delete).unwrap();
        app.handle(Action::Enter).unwrap();
        assert_eq!(app.last_error, None);
    }
    let t = Image::from_bytes(sd::read_file(&img, "games/elite.trd", 1 << 20).unwrap(), "trd").unwrap();
    assert!(t.entries().iter().all(|e| e.deleted), "{:?}", t.entries());
}

#[test]
fn not_fat_img_enter_does_nothing() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("junk.img"), vec![0u8; 1 << 20]).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "junk.img");
    let before = names(&app);
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(names(&app), before);
    assert_eq!(cursor_name(&app), "junk.img");
    assert_eq!(app.last_error, None);
}

#[test]
fn sd_title_and_totals() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    let b = frame(&mut app, 80, 25);
    assert!(rows(&b)[0].contains(" t.img/ "), "{:?}", rows(&b)[0]);
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    let b = frame(&mut app, 80, 25);
    let r = rows(&b);
    assert!(r[0].contains("t.img/games/"), "{:?}", r[0]);
    let free = sd::info(&img).unwrap().free;
    let bottom = &r[23];
    assert!(bottom.contains("Free: "), "{bottom:?}");
    let shown = format!("{:.1}M", free as f64 / 1024.0 / 1024.0);
    assert!(bottom.contains(&shown), "{bottom:?} has no {shown}");
    assert!(bottom.contains("files: 1"), "{bottom:?}");
}

#[test]
fn info_panel_on_sd() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    // On `..`: the folder and the volume.
    app.handle(Action::Home).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("ZXNEXT"), "{text}");
    assert!(text.contains("FAT16"), "{text}");
    assert!(text.contains("Free:"), "{text}");
    // On a file: its name and size.
    go_to(&mut app, "readme.txt");
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("readme.txt"), "{text}");
    assert!(text.contains(&format!("{} bytes", TEXT.len())), "{text}");
    // On the image file in the PC folder: the volume too.
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(cursor_name(&app), "t.img");
    app.handle(Action::InfoPanel).unwrap();
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("SD image"), "{text}");
    assert!(text.contains("FAT16"), "{text}");
    assert!(img.exists());
}

#[test]
fn quick_view_on_sd_file() {
    let (d, _img) = fixture();
    let mut app = sd_app(d.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::QuickView).unwrap();
    let text = right_text(&frame(&mut app, 80, 25));
    assert!(text.contains("Привет, SD"), "{text}");
    assert!(text.contains("[Text UTF-8]"), "{text}");
}

#[test]
fn menu_greys_find_in_sd() {
    let (d, _img) = fixture();
    let app = sd_app(d.path());
    let src = &app.active().source;
    for a in [
        Action::Find,
        Action::Compact,
        Action::Label,
        Action::EditParams,
        Action::TrdClean,
        Action::TrdPack,
        Action::ToggleHobeta,
    ] {
        assert!(!menu::source_allows(src, a), "{a:?}");
    }
    for a in [Action::Move, Action::Delete, Action::MkDir, Action::NewImage, Action::Copy, Action::View] {
        assert!(menu::source_allows(src, a), "{a:?}");
    }
    let commands = 2;
    let find = menu::entries(commands).iter().position(|e| e.cmd.is_some() && menu::label(e) == "Find files").unwrap();
    assert!(!menu::enabled(&app, commands, find));
    let files = 1;
    let item = |label: &str| menu::entries(files).iter().position(|e| e.cmd.is_some() && menu::label(e) == label).unwrap();
    // F7 makes a folder here, as on the PC; the TR-DOS-only items are grey.
    assert!(menu::enabled(&app, files, item("Make folder")));
    assert!(menu::enabled(&app, files, item("Delete")));
    assert!(!menu::enabled(&app, files, item("Disk label")));
    assert!(!menu::enabled(&app, files, item("Hobeta <-> raw")));
    let labels = zxsn::keybar::labels(&app.cfg, src, zxsn::app::Mods::None);
    assert!(labels[6].is_some(), "{labels:?}");
}

#[test]
fn sd_find_not_available() {
    let (d, img) = fixture();
    let before = fs::read(&img).unwrap();
    let mut app = sd_app(d.path());
    go_to(&mut app, "readme.txt");
    assert_eq!(app.handle(Action::Find), Err("Not available in an SD image".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read(&img).unwrap(), before);
}

// ---------------------------------------------------------------- copy out of the SD image

/// Left panel inside `t.img` of `src` (its root), right panel the PC folder `dst`.
fn sd_to(src: &Path, dst: &Path) -> App {
    let mut app = App::new(src.to_path_buf(), dst.to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app
}

fn sd_write(img: &Path, files: &[(&str, &[u8])]) {
    let mut w = SdWriter::open(img, None).unwrap();
    for (path, data) in files {
        if let Some((dir, _)) = path.rsplit_once('/') {
            w.mkdir_all(dir).unwrap();
        }
        w.write_new(path, data, SystemTime::now()).unwrap();
    }
    w.close().unwrap();
}

/// A Hobeta file of CODE `hob` (one sector).
fn hobeta_bytes() -> Vec<u8> {
    let f = ZxFile { name: b"hob     ".to_vec(), typ: b'C', start: 0x6000, length: 246, sectors: 1, line: None, body: vec![7; 256] };
    let mut d = zxsn_core::hobeta::header(&f).to_vec();
    d.extend_from_slice(&f.body);
    d
}

#[test]
fn copy_sd_file_to_pc() {
    let (d, _img) = fixture();
    let dst = tempfile::tempdir().unwrap();
    let mut app = sd_to(d.path(), dst.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read(dst.path().join("readme.txt")).unwrap(), TEXT.as_bytes());
    assert!(app.right.items.iter().any(|i| i.name == "readme.txt"), "target panel refreshed");
}

#[test]
fn copy_big_sd_file_to_pc() {
    // Larger than a Spectrum image may be: goes to the PC whole.
    let (d, img) = fixture();
    let big: Vec<u8> = (0..zxsn_core::image::MAX_IMAGE_BYTES + 4097).map(|i| (i % 251) as u8).collect();
    sd_write(&img, &[("big.bin", &big)]);
    let dst = tempfile::tempdir().unwrap();
    let mut app = sd_to(d.path(), dst.path());
    go_to(&mut app, "big.bin");
    app.handle(Action::Copy).unwrap();
    assert!(fs::read(dst.path().join("big.bin")).unwrap() == big);
}

#[test]
fn copy_sd_folder_to_pc_recursive() {
    let (d, img) = fixture();
    sd_write(&img, &[("games/a.nex", b"NEX!"), ("games/sub/b.tap", b"tape")]);
    let dst = tempfile::tempdir().unwrap();
    let mut app = sd_to(d.path(), dst.path());
    go_to(&mut app, "games");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let g = dst.path().join("games");
    assert_eq!(fs::read(g.join("a.nex")).unwrap(), b"NEX!");
    assert_eq!(fs::read(g.join("sub").join("b.tap")).unwrap(), b"tape");
    assert_eq!(fs::read(g.join("elite.trd")).unwrap(), trd_bytes());
    // Again: the folders are reused, the files in them get new names.
    app.handle(Action::Copy).unwrap();
    assert!(!dst.path().join("games000").exists());
    assert_eq!(fs::read(g.join("a000.nex")).unwrap(), b"NEX!");
    assert_eq!(fs::read(g.join("sub").join("b000.tap")).unwrap(), b"tape");
    assert_eq!(fs::read_dir(&g).unwrap().count(), 5, "a, a000, elite, elite000, sub");
}

#[test]
fn copy_sd_to_pc_existing_name_gets_counter() {
    let (d, _img) = fixture();
    let dst = tempfile::tempdir().unwrap();
    fs::write(dst.path().join("readme.txt"), b"mine").unwrap();
    let mut app = sd_to(d.path(), dst.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(dst.path().join("readme.txt")).unwrap(), b"mine");
    assert_eq!(fs::read(dst.path().join("readm000.txt")).unwrap(), TEXT.as_bytes());
}

#[test]
fn copy_sd_hobeta_into_trd() {
    let (d, img) = fixture();
    sd_write(&img, &[("x.$c", &hobeta_bytes())]);
    let dst = tempfile::tempdir().unwrap();
    fs::write(dst.path().join("t.trd"), TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap().disk.to_bytes()).unwrap();
    let mut app = sd_to(d.path(), dst.path());
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    // The Hobeta file and a folder: no block-size question, the folder is named.
    go_to(&mut app, "x.$c");
    let x = app.active().cursor;
    go_to(&mut app, "games");
    let g = app.active().cursor;
    app.active_mut().marked.extend([x, g]);
    assert_eq!(app.handle(Action::Copy), Err("Copied 1, skipped 1: games (folder)".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    let t = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(t.file_count(), 1);
    assert_eq!(t.entries()[0].name.trim_end(), "hob");
    assert_eq!(t.entries()[0].ext, "C");
    // A plain file asks for the block size.
    app.active_mut().marked.clear();
    go_to(&mut app, "readme.txt");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let t = Image::open(&dst.path().join("t.trd")).unwrap();
    assert_eq!(t.file_count(), 2);
    assert_eq!(t.entries()[1].name.trim_end(), "readme");
}

#[test]
fn copy_from_changed_sd_reloads_panel() {
    let (d, img) = fixture();
    let dst = tempfile::tempdir().unwrap();
    let mut app = sd_to(d.path(), dst.path());
    // Someone else adds a file: the panel's stamp is out of date.
    sd_write(&img, &[("new.txt", b"new")]);
    fs::File::options().write(true).open(&img).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
    go_to(&mut app, "readme.txt");
    assert_eq!(app.handle(Action::Copy), Err("Image changed on disk".to_string()));
    assert!(!dst.path().join("readme.txt").exists());
    assert!(names(&app).contains(&"new.txt".to_string()), "panel re-read: {:?}", names(&app));
    let PanelSource::Sd { stamp, .. } = &app.active().source else { panic!("left the SD image") };
    assert_eq!(stamp, &sd::stamp(&img).unwrap());
}

// ---------------------------------------------------------------- copy into the SD image

/// Left panel inside `t.img` of `d` (its root), right panel the PC folder `d` active,
/// re-read so files written there by the test show.
fn pc_to_sd(d: &Path) -> App {
    let mut app = sd_app(d);
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    app
}

/// Marks the rows named `names` of the active panel.
fn mark(app: &mut App, names: &[&str]) {
    for n in names {
        go_to(app, n);
        let i = app.active().cursor;
        app.active_mut().marked.insert(i);
    }
}

fn sd_names(app: &App) -> Vec<String> {
    app.left.items.iter().map(|i| i.name.clone()).collect()
}

/// The lines of the open choice dialog.
fn choice_lines(app: &App) -> Vec<String> {
    match &app.mode {
        Mode::Dialog(Dialog::Choice { lines, .. }) => lines.clone(),
        m => panic!("no choice dialog: {m:?}"),
    }
}

fn left_stamp(app: &App) -> sd::SdStamp {
    match &app.left.source {
        PanelSource::Sd { stamp, .. } => stamp.clone(),
        _ => panic!("left panel left the SD image"),
    }
}

/// Feeds key `c` through the real key path (resolver, then the app).
fn press(app: &mut App, c: char) -> Result<(), String> {
    let cfg = app.cfg.clone();
    let a = KeyResolver::new()
        .feed(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), &cfg, Ctx::from_mode(&app.mode), Instant::now())
        .unwrap_or_else(|| panic!("key {c} gave no action"));
    app.handle(a)
}

#[test]
fn copy_pc_file_into_sd() {
    let (d, img) = fixture();
    fs::write(d.path().join("game.nex"), b"NEX1").unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "game.nex");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "game.nex", 100).unwrap(), b"NEX1");
    assert!(sd_names(&app).contains(&"game.nex".to_string()), "{:?}", sd_names(&app));
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // The time of the PC file is kept.
    let e = sd::list(&img, "").unwrap().into_iter().find(|e| e.name == "game.nex").unwrap();
    let pc = fs::metadata(d.path().join("game.nex")).unwrap().modified().unwrap();
    let diff = e.modified.unwrap().duration_since(pc).unwrap_or_else(|e| e.duration());
    assert!(diff.as_secs() <= 2, "{diff:?}");
}

#[test]
fn copy_pc_folder_into_sd_recursive() {
    let (d, img) = fixture();
    let src = d.path().join("src");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), b"A").unwrap();
    fs::write(src.join("sub").join("b.txt"), b"B").unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "src");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert_eq!(sd::read_file(&img, "src/a.txt", 10).unwrap(), b"A");
    assert_eq!(sd::read_file(&img, "src/sub/b.txt", 10).unwrap(), b"B");
    assert!(sd_names(&app).contains(&"src".to_string()));
}

#[test]
fn copy_trd_file_into_sd_as_hobeta_and_raw() {
    let (d, img) = fixture();
    fs::write(d.path().join("disk.trd"), trd_bytes()).unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "disk.trd");
    app.handle(Action::Enter).unwrap();
    let i = app.active().items.iter().position(|it| it.name.trim_end() == "prog").unwrap();
    app.active_mut().move_to(i);
    assert_eq!(app.handle(Action::Copy), Ok(()));
    let hob = sd::read_file(&img, "prog.$b", 1000).unwrap();
    assert_eq!(hob.len(), 17 + 256);
    assert!(zxsn_core::hobeta::parse(&hob).is_some());
    assert_eq!(app.handle(Action::CopyRaw), Ok(()));
    // BASIC: the length and the 4 autostart bytes.
    assert_eq!(sd::read_file(&img, "prog.$b!", 1000).unwrap().len(), 14);
}

#[test]
fn overwrite_prompt_overwrite() {
    let (d, img) = fixture();
    sd_write(&img, &[("game.nex", b"OLD")]);
    fs::write(d.path().join("GAME.NEX"), b"NEW!").unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "GAME.NEX");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert_eq!(choice_lines(&app), ["File exists: GAME.NEX"]);
    let Mode::Dialog(Dialog::Choice { buttons, .. }) = &app.mode else { unreachable!() };
    assert_eq!(buttons, &["Overwrite", "All", "Skip", "Cancel"]);
    // Nothing is written while the question is open.
    assert_eq!(sd::read_file(&img, "game.nex", 10).unwrap(), b"OLD");
    assert_eq!(press(&mut app, 'o'), Ok(()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "game.nex", 10).unwrap(), b"NEW!");
    let same = sd::list(&img, "").unwrap().iter().filter(|e| e.name.eq_ignore_ascii_case("game.nex")).count();
    assert_eq!(same, 1);
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[test]
fn overwrite_prompt_skip_and_all() {
    let (d, img) = fixture();
    sd_write(&img, &[("a.txt", b"old a"), ("b.txt", b"old b"), ("c.txt", b"old c")]);
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(d.path().join(n), format!("new {n}")).unwrap();
    }
    let mut app = pc_to_sd(d.path());
    mark(&mut app, &["a.txt", "b.txt", "c.txt"]);
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: a.txt"]);
    assert_eq!(press(&mut app, 's'), Ok(()));
    assert_eq!(choice_lines(&app), ["File exists: b.txt"]);
    assert_eq!(press(&mut app, 'a'), Ok(()));
    // Asked twice: All answered for c.txt too.
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "a.txt", 10).unwrap(), b"old a");
    assert_eq!(sd::read_file(&img, "b.txt", 10).unwrap(), b"new b.txt");
    assert_eq!(sd::read_file(&img, "c.txt", 10).unwrap(), b"new c.txt");
}

#[test]
fn overwrite_prompt_cancel_writes_nothing() {
    let (d, img) = fixture();
    sd_write(&img, &[("b.txt", b"old b")]);
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(d.path().join(n), b"new").unwrap();
    }
    let before = fs::read(&img).unwrap();
    // `c` (as a click on Cancel: Accept with 3) and Esc (Close).
    for by_key in [true, false] {
        let mut app = pc_to_sd(d.path());
        mark(&mut app, &["a.txt", "b.txt", "c.txt"]);
        app.handle(Action::Copy).unwrap();
        assert_eq!(choice_lines(&app), ["File exists: b.txt"]);
        if by_key {
            assert_eq!(press(&mut app, 'c'), Ok(()));
        } else {
            app.handle(Action::Cancel).unwrap();
        }
        assert_eq!(app.mode, Mode::Normal);
        assert!(fs::read(&img).unwrap() == before, "image changed (by key: {by_key})");
        assert!(sd::read_file(&img, "a.txt", 10).is_err());
        // The panel still matches the file.
        assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    }
}

#[test]
fn folder_merge_asks_per_file() {
    let (d, img) = fixture();
    sd_write(&img, &[("src/a.txt", b"old"), ("src/keep.txt", b"keep")]);
    let src = d.path().join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.txt"), b"new a").unwrap();
    fs::write(src.join("b.txt"), b"new b").unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "src");
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: src/a.txt"]);
    assert_eq!(press(&mut app, 'o'), Ok(()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "src/a.txt", 10).unwrap(), b"new a");
    assert_eq!(sd::read_file(&img, "src/b.txt", 10).unwrap(), b"new b");
    assert_eq!(sd::read_file(&img, "src/keep.txt", 10).unwrap(), b"keep");
    // A file onto a folder, a folder onto a file: left out.
    fs::write(d.path().join("games"), b"file").unwrap();
    sd_write(&img, &[("dir2", b"file")]);
    fs::create_dir(d.path().join("dir2")).unwrap();
    fs::write(d.path().join("dir2").join("x.txt"), b"x").unwrap();
    app.left.reload().unwrap();
    app.handle(Action::Reread).unwrap();
    app.active_mut().marked.clear();
    mark(&mut app, &["dir2", "games"]);
    assert_eq!(app.handle(Action::Copy), Err("Copied 0, skipped 2: dir2 (exists), games (exists)".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "dir2", 10).unwrap(), b"file");
    assert!(sd::list(&img, "games/").unwrap().iter().all(|e| e.name == "elite.trd"));
}

#[test]
fn sd_changed_on_disk_refuses_copy() {
    let (d, img) = fixture();
    fs::write(d.path().join("x.txt"), b"x").unwrap();
    let mut app = pc_to_sd(d.path());
    // Someone else changes the image behind the panel.
    sd_write(&img, &[("new.txt", b"new")]);
    fs::File::options().write(true).open(&img).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
    go_to(&mut app, "x.txt");
    assert_eq!(app.handle(Action::Copy), Err("Image changed on disk".to_string()));
    assert!(sd::read_file(&img, "x.txt", 10).is_err());
    assert!(sd_names(&app).contains(&"new.txt".to_string()), "SD panel re-read: {:?}", sd_names(&app));
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // Changed while the question is open: nothing written on the answer.
    sd_write(&img, &[("x.txt", b"old")]);
    app.left.reload().unwrap();
    go_to(&mut app, "x.txt");
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: x.txt"]);
    sd_write(&img, &[("other.txt", b"o")]);
    fs::File::options().write(true).open(&img).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
    assert_eq!(press(&mut app, 'o'), Err("Image changed on disk".to_string()));
    assert_eq!(sd::read_file(&img, "x.txt", 10).unwrap(), b"old");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[test]
fn copy_into_full_sd_reports_skipped() {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 32).unwrap();
    let free = sd::info(&img).unwrap().free;
    let part = (free / 5 * 2) as usize;
    for (n, b) in [("a.bin", 1u8), ("b.bin", 2), ("c.bin", 3)] {
        fs::write(d.path().join(n), vec![b; part]).unwrap();
    }
    let mut app = pc_to_sd(d.path());
    mark(&mut app, &["a.bin", "b.bin", "c.bin"]);
    assert_eq!(app.handle(Action::Copy), Err("Copied 2, skipped 1: c.bin (disk full)".to_string()));
    assert_eq!(sd::read_file(&img, "a.bin", u64::MAX).unwrap().len(), part);
    assert_eq!(sd::read_file(&img, "b.bin", u64::MAX).unwrap().len(), part);
    assert!(sd::read_file(&img, "c.bin", 10).is_err());
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[test]
fn copy_sd_to_other_sd() {
    let (d, img) = fixture();
    let other = d.path().join("u.img");
    sd::create_image(&other, 32).unwrap();
    sd_write(&img, &[("games/sub/b.tap", b"tape")]);
    let mut app = sd_app(d.path());
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    go_to(&mut app, "u.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    // Folder `games` of t.img into the root of u.img.
    go_to(&mut app, "games");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert_eq!(sd::read_file(&other, "games/elite.trd", 1 << 20).unwrap(), trd_bytes());
    assert_eq!(sd::read_file(&other, "games/sub/b.tap", 10).unwrap(), b"tape");
    // The same SD, another folder: right panel to t.img/games/, readme.txt into it.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "readme.txt");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert_eq!(sd::read_file(&img, "games/readme.txt", 100).unwrap(), TEXT.as_bytes());
    // Onto itself (both panels the root of t.img): left out, the file kept.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Sd { dir, .. } if dir.is_empty()));
    go_to(&mut app, "readme.txt");
    assert_eq!(app.handle(Action::Copy), Err("Copied 0, skipped 1: readme.txt (same file)".to_string()));
    assert_eq!(sd::read_file(&img, "readme.txt", 100).unwrap(), TEXT.as_bytes());
}

/// Points every FAT16 chain link of `img` at cluster 1 (reserved): a file longer than a
/// cluster reads its first cluster, then fatfs fails (a debug build panics on it).
fn break_chains(img: &Path) {
    use std::io::{Read, Seek, SeekFrom, Write};
    let sd::SdLayout { start, .. } = sd::probe(img).unwrap();
    let mut f = fs::OpenOptions::new().read(true).write(true).open(img).unwrap();
    let mut boot = [0u8; 512];
    f.seek(SeekFrom::Start(start)).unwrap();
    f.read_exact(&mut boot).unwrap();
    let u16_at = |o: usize| u64::from(u16::from_le_bytes([boot[o], boot[o + 1]]));
    let (bps, reserved, fats, fat_sectors) = (u16_at(11), u16_at(14), u64::from(boot[16]), u16_at(22));
    assert!(fat_sectors > 0, "FAT16 expected");
    for n in 0..fats {
        let at = start + (reserved + n * fat_sectors) * bps;
        let mut fat = vec![0u8; (fat_sectors * bps) as usize];
        f.seek(SeekFrom::Start(at)).unwrap();
        f.read_exact(&mut fat).unwrap();
        for e in fat.as_chunks_mut::<2>().0.iter_mut().skip(2) {
            if (3..0xFFF7).contains(&u16::from_le_bytes(*e)) {
                *e = 1u16.to_le_bytes();
            }
        }
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&fat).unwrap();
    }
}

#[test]
fn copy_from_corrupt_other_sd_leaves_nothing() {
    let (d, img) = fixture();
    let src = d.path().join("u.img");
    sd::create_image(&src, 32).unwrap();
    let data: Vec<u8> = (0..100_000u32).map(|i| (i % 249) as u8).collect();
    sd_write(&src, &[("big.bin", &data), ("new.bin", &data)]);
    break_chains(&src);
    sd_write(&img, &[("big.bin", b"old")]);
    // Left panel: the root of t.img (the target); right: the corrupt u.img.
    let mut app = sd_app(d.path());
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    go_to(&mut app, "u.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "new.bin");
    assert_eq!(app.handle(Action::Copy), Err("new.bin: SD image u.img is corrupt".to_string()));
    assert!(sd::read_file(&img, "new.bin", u64::MAX).is_err());
    go_to(&mut app, "big.bin");
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: big.bin"]);
    assert_eq!(press(&mut app, 'o'), Err("big.bin: SD image u.img is corrupt".to_string()));
    assert_eq!(sd::read_file(&img, "big.bin", 10).unwrap(), b"old");
    let mut left: Vec<String> = sd::list(&img, "").unwrap().into_iter().map(|e| e.name).collect();
    left.sort();
    assert_eq!(left, ["big.bin", "games", "readme.txt"]);
}

#[test]
fn copy_sd_file_gone_into_trd_reloads_panel() {
    let (d, img) = fixture();
    fs::write(d.path().join("x.trd"), trd_bytes()).unwrap();
    let mut app = sd_app(d.path());
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    go_to(&mut app, "x.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "readme.txt");
    // readme.txt goes behind the panel; the image keeps its size and time (same stamp).
    let was = fs::metadata(&img).unwrap().modified().unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.remove_all("readme.txt").unwrap();
    w.close().unwrap();
    fs::OpenOptions::new().write(true).open(&img).unwrap().set_modified(was).unwrap();
    assert!(app.handle(Action::Copy).is_err());
    assert!(!names(&app).contains(&"readme.txt".to_string()), "panel shows the SD image as it is now");
}

#[test]
fn drop_pc_files_onto_sd_panel() {
    let (d, img) = fixture();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("drop.txt"), b"dropped").unwrap();
    let mut app = sd_app(d.path());
    assert_eq!(app.drop_files(vec![outside.path().join("drop.txt")], None), Ok(()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "drop.txt", 10).unwrap(), b"dropped");
    assert!(names(&app).contains(&"drop.txt".to_string()));
}

#[test]
fn f5_into_image_inside_same_sd() {
    let (d, img) = fixture();
    sd_write(&img, &[("x.$c", &hobeta_bytes())]);
    let mut app = sd_app(d.path());
    // Right panel: games/elite.trd inside the same SD image.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "elite.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    let count = |app: &App| match &app.right.source {
        PanelSource::Image { img, .. } => img.file_count(),
        _ => panic!("right panel left the image"),
    };
    let image_stamp = |app: &App| match &app.right.source {
        PanelSource::Image { loc: ImageLoc::Sd { stamp, .. }, .. } => stamp.clone(),
        _ => panic!("right panel left the image"),
    };
    assert_eq!(count(&app), 2);
    for n in [3, 4] {
        go_to(&mut app, "x.$c");
        assert_eq!(app.handle(Action::Copy), Ok(()), "copy {n}");
        assert_eq!(count(&app), n);
        let now = sd::stamp(&img).unwrap();
        assert_eq!(left_stamp(&app), now);
        assert_eq!(image_stamp(&app), now);
    }
}

#[test]
fn sd_image_itself_is_not_copied_into_it() {
    // d/box/t.img shown on the left; the right panel is d.
    let (d, _) = fixture();
    let bx = d.path().join("box");
    fs::create_dir(&bx).unwrap();
    let img = bx.join("t.img");
    fs::rename(d.path().join("t.img"), &img).unwrap();
    fs::write(bx.join("x.txt"), b"x").unwrap();
    let mut app = App::new(bx.clone(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    // Found while going through a folder.
    go_to(&mut app, "box");
    sd::reset_bytes_read();
    assert_eq!(app.handle(Action::Copy), Err("Copied 1, skipped 1: box/t.img (same file)".to_string()));
    app.handle(Action::Cancel).unwrap(); // closes the error window
    assert_eq!(sd::read_file(&img, "box/x.txt", 10).unwrap(), b"x");
    assert!(sd::read_file(&img, "box/t.img", 10).is_err());
    // Marked itself.
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "t.img");
    let before = fs::read(&img).unwrap();
    sd::reset_bytes_read();
    assert_eq!(app.handle(Action::Copy), Err("Copied 0, skipped 1: t.img (same file)".to_string()));
    assert!(fs::read(&img).unwrap() == before);
    assert!(sd::bytes_read() < 1 << 20, "read {}", sd::bytes_read());
}

#[test]
fn error_stops_copy_and_says_what_landed() {
    let (d, img) = fixture();
    sd_write(&img, &[("b.txt", b"old b")]);
    for n in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        fs::write(d.path().join(n), b"new").unwrap();
    }
    let mut app = pc_to_sd(d.path());
    mark(&mut app, &["a.txt", "b.txt", "c.txt", "d.txt"]);
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: b.txt"]);
    // A source that cannot be read is not skipped: the copy stops there.
    fs::remove_file(d.path().join("c.txt")).unwrap();
    let r = press(&mut app, 'o');
    assert!(matches!(&r, Err(m) if m.starts_with("Copied 2, then: ")), "{r:?}");
    assert_eq!(sd::read_file(&img, "a.txt", 10).unwrap(), b"new");
    assert_eq!(sd::read_file(&img, "b.txt", 10).unwrap(), b"new");
    assert!(sd::read_file(&img, "c.txt", 10).is_err());
    assert!(sd::read_file(&img, "d.txt", 10).is_err());
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[test]
fn big_files_stream_into_sd_byte_exact() {
    let (d, img) = fixture();
    let big: Vec<u8> = (0..3 * 1024 * 1024 + 4097u32).map(|i| (i % 251) as u8).collect();
    fs::write(d.path().join("big.bin"), &big).unwrap();
    let mut app = pc_to_sd(d.path());
    go_to(&mut app, "big.bin");
    assert_eq!(app.handle(Action::Copy), Ok(()));
    assert!(sd::read_file(&img, "big.bin", u64::MAX).unwrap() == big);
    // SD to another SD, and overwriting there.
    let other = d.path().join("u.img");
    sd::create_image(&other, 32).unwrap();
    sd_write(&other, &[("big.bin", b"old")]);
    app.handle(Action::Reread).unwrap();
    go_to(&mut app, "u.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.left.reload().unwrap();
    go_to(&mut app, "big.bin");
    app.handle(Action::Copy).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: big.bin"]);
    assert_eq!(press(&mut app, 'o'), Ok(()));
    assert!(sd::read_file(&other, "big.bin", u64::MAX).unwrap() == big);
}

// ---------------------------------------------------------------- F6, F7, F8 in the SD image

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

/// Both panels inside `t.img` (its root), the left one active.
fn sd_both(dir: &Path) -> App {
    let mut app = sd_app(dir);
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app
}

fn sd_exists(img: &Path, dir: &str, name: &str) -> bool {
    sd::list(img, dir).unwrap().iter().any(|e| e.name == name)
}

/// The right panel enters `name`; the left one stays active.
fn right_into(app: &mut App, name: &str) {
    app.handle(Action::Tab).unwrap();
    go_to(app, name);
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
}

#[test]
fn sd_rename_file() {
    let (d, img) = fixture();
    let mut app = sd_both(d.path());
    go_to(&mut app, "readme.txt");
    // F9 renames in place.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "notes.txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(sd_exists(&img, "", "notes.txt") && !sd_exists(&img, "", "readme.txt"));
    assert_eq!(sd::read_file(&img, "notes.txt", 100).unwrap(), TEXT.as_bytes());
    assert_eq!(cursor_name(&app), "notes.txt");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // F6 with both panels on one folder: nothing to move to.
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same folder; F9 renames".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    // The other panel in a folder: F6 moves there, the name stays; a path
    // to a file name is not a folder.
    right_into(&mut app, "games");
    go_to(&mut app, "notes.txt");
    app.handle(Action::Move).unwrap();
    type_text(&mut app, "games/new.txt");
    assert_eq!(app.handle(Action::Enter), Err("No such folder: games/new.txt".to_string()));
    assert!(sd_exists(&img, "", "notes.txt"));
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(sd_exists(&img, "games/", "notes.txt") && !sd_exists(&img, "", "notes.txt"));
    // `..` from inside a folder.
    right_into(&mut app, "..");
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "notes.txt");
    app.handle(Action::Move).unwrap();
    type_text(&mut app, "..");
    app.handle(Action::Enter).unwrap();
    assert!(sd_exists(&img, "", "notes.txt") && !sd_exists(&img, "games/", "notes.txt"));
}

#[test]
fn sd_move_marked_to_folder() {
    let (d, img) = fixture();
    sd_write(&img, &[("a.txt", b"a"), ("b.txt", b"b"), ("dst/.keep", b"")]);
    let mut app = sd_both(d.path());
    right_into(&mut app, "dst");
    mark(&mut app, &["a.txt", "b.txt"]);
    app.handle(Action::Move).unwrap();
    let Mode::Dialog(Dialog::Input { title, fields, .. }) = &app.mode else { panic!("no input dialog") };
    assert_eq!((title.as_str(), fields[0].label.as_str(), fields[0].text.as_str()), ("Move", "Move to", "/dst/"));
    type_text(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    assert!(sd_exists(&img, "games/", "a.txt") && sd_exists(&img, "games/", "b.txt"));
    assert!(!sd_exists(&img, "", "a.txt") && !sd_exists(&img, "", "b.txt"));
    // A folder moves with its content, into the other panel's folder.
    app.active_mut().marked.clear();
    go_to(&mut app, "games");
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(sd_exists(&img, "dst/games/", "a.txt"));
    // Several into something that is not a folder.
    sd_write(&img, &[("p.txt", b"p"), ("q.txt", b"q"), ("file", b"f")]);
    app.handle(Action::Reread).unwrap();
    app.active_mut().marked.clear();
    mark(&mut app, &["p.txt", "q.txt"]);
    app.handle(Action::Move).unwrap();
    type_text(&mut app, "file");
    assert_eq!(app.handle(Action::Enter), Err("No such folder: file".to_string()));
    assert!(sd_exists(&img, "", "p.txt"));
}

#[test]
fn sd_rename_existing_fails() {
    let (d, img) = fixture();
    sd_write(&img, &[("other.txt", b"other")]);
    let mut app = sd_both(d.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "OTHER.txt");
    assert_eq!(app.handle(Action::Enter), Err("OTHER.txt already exists".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd::read_file(&img, "other.txt", 100).unwrap(), b"other");
    assert_eq!(sd::read_file(&img, "readme.txt", 100).unwrap(), TEXT.as_bytes());
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // A path is refused (no moving).
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "../x");
    assert!(app.handle(Action::Enter).is_err());
    // Out of the image by F6.
    right_into(&mut app, "games");
    app.handle(Action::Move).unwrap();
    type_text(&mut app, "../x");
    assert_eq!(app.handle(Action::Enter), Err("Outside the image".to_string()));
}

#[test]
fn sd_mkdir() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    // F7 on a PC panel is MkDir; the key goes the same way here.
    app.handle(Action::Compact).unwrap();
    let Mode::Dialog(Dialog::Input { title, .. }) = &app.mode else { panic!("no input dialog") };
    assert_eq!(title, "Make directory");
    type_text(&mut app, "saves");
    app.handle(Action::Enter).unwrap();
    assert!(sd::list(&img, "").unwrap().iter().any(|e| e.name == "saves" && e.is_dir));
    assert_eq!(cursor_name(&app), "saves");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // Exists; a path; a bad name.
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "GAMES");
    assert_eq!(app.handle(Action::Enter), Err("GAMES already exists".to_string()));
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "a/b");
    assert_eq!(app.handle(Action::Enter), Err("Invalid file name".to_string()));
    app.handle(Action::Cancel).unwrap(); // closes the error window
    // Inside a folder; the name is cleaned as a FAT name.
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "v1?");
    app.handle(Action::Enter).unwrap();
    assert!(sd::list(&img, "games/").unwrap().iter().any(|e| e.name == "v1_" && e.is_dir));
}

#[test]
fn sd_delete_folder_recursive() {
    let (d, img) = fixture();
    sd_write(&img, &[("games/deep/big.bin", &[7u8; 200_000]), ("keep.txt", b"k")]);
    let free = sd::info(&img).unwrap().free;
    let mut app = sd_app(d.path());
    go_to(&mut app, "games");
    app.handle(Action::Delete).unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines, &["Do you wish to delete", "directory games ?"]);
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(!sd_names(&app).contains(&"games".to_string()));
    assert!(sd::info(&img).unwrap().free > free, "space freed");
    assert!(sd_exists(&img, "", "keep.txt"));
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // One file asks by name, several by count; Cancel deletes nothing.
    go_to(&mut app, "keep.txt");
    app.handle(Action::Delete).unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines, &["Do you wish to delete", "file keep.txt ?"]);
    app.handle(Action::Cancel).unwrap();
    assert!(sd_exists(&img, "", "keep.txt"));
    mark(&mut app, &["keep.txt", "readme.txt"]);
    app.handle(Action::Delete).unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines, &["Do you wish to delete", "this files ?"]);
    app.handle(Action::Enter).unwrap();
    assert!(sd::list(&img, "").unwrap().is_empty());
}

#[test]
fn sd_changed_on_disk_refuses_edits() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    sd_write(&img, &[("new.txt", b"new")]);
    fs::File::options().write(true).open(&img).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
    go_to(&mut app, "readme.txt");
    app.handle(Action::Delete).unwrap();
    assert_eq!(app.handle(Action::Enter), Err("Image changed on disk".to_string()));
    assert!(sd_exists(&img, "", "readme.txt"));
    assert!(sd_names(&app).contains(&"new.txt".to_string()));
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[cfg(windows)]
#[test]
fn sd_delete_busy_reports() {
    use std::os::windows::fs::OpenOptionsExt;
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::Delete).unwrap();
    // An emulator holding the image open for writing.
    let held = fs::File::options().read(true).write(true).share_mode(1).open(&img).unwrap();
    assert_eq!(app.handle(Action::Enter), Err("Image is in use (close the file)".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    drop(held);
    assert!(sd_exists(&img, "", "readme.txt"));
}

// ---------------------------------------------------------------- new images in the SD image

fn new_named(app: &mut App, name: &str) -> Result<(), String> {
    app.handle(Action::NewImage).unwrap();
    common::pick_format_ext(app, name);
    app.handle(Action::Enter).unwrap();
    for c in name.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter)
}

/// A TRD: the name, then the second window (label and tracks) as it is.
fn new_trd_named(app: &mut App, name: &str) -> Result<(), String> {
    new_named(app, name)?;
    let Mode::Dialog(Dialog::Input { title, fields, .. }) = &app.mode else { panic!("no second window") };
    assert_eq!(title, "New TRD");
    assert_eq!(fields.len(), 2);
    app.handle(Action::Enter)
}

fn sd_size(img: &Path, name: &str) -> Option<u64> {
    sd::list(img, "").unwrap().into_iter().find(|e| e.name == name).map(|e| e.size)
}

#[test]
fn new_trd_inside_sd() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    new_trd_named(&mut app, "fresh").unwrap();
    assert_eq!(sd_size(&img, "fresh.trd"), Some(655360));
    assert_eq!(cursor_name(&app), "fresh.trd");
    for (n, len) in [("t.tap", Some(0)), ("a.scl", None), ("d.dsk", None), ("x.tzx", None)] {
        new_named(&mut app, n).unwrap();
        let got = sd_size(&img, n);
        assert!(got.is_some() && len.is_none_or(|l| got == Some(l)), "{n}: {got:?}");
    }
    go_to(&mut app, "fresh.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
}

#[test]
fn new_trd_inside_sd_label_and_tracks() {
    let (d, img) = fixture();
    let mut app = sd_app(d.path());
    new_named(&mut app, "side.trd").unwrap();
    let Mode::Dialog(Dialog::Input { fields, .. }) = &app.mode else { panic!("no second window") };
    assert_eq!((fields[0].text.as_str(), fields[1].text.as_str()), ("side", "80"));
    for c in "Side B 2026".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Tab).unwrap();
    for c in "40".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let data = sd::read_file(&img, "side.trd", 1 << 20).unwrap();
    assert_eq!(data.len(), 327680);
    assert_eq!(&data[0x8F5..0x900], b"Side B 2026");
}

#[test]
fn new_image_overwrite_inside_sd_asks() {
    let (d, img) = fixture();
    sd_write(&img, &[("x.trd", b"keep")]);
    let mut app = sd_app(d.path());
    new_trd_named(&mut app, "x").unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines[0], "File x.trd already exists.");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(sd_size(&img, "x.trd"), Some(4));
    new_trd_named(&mut app, "x").unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd_size(&img, "x.trd"), Some(655360));
    assert_eq!(cursor_name(&app), "x.trd");
}

#[test]
fn new_image_named_like_sd_folder_refused() {
    let (d, img) = fixture();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("box.trd").unwrap();
    w.close().unwrap();
    let before = fs::read(&img).unwrap();
    let mut app = sd_app(d.path());
    assert_eq!(new_trd_named(&mut app, "box"), Err("box.trd already exists".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert!(fs::read(&img).unwrap() == before);
}

#[test]
fn new_image_in_sd_has_no_sd_img_row() {
    let (d, _img) = fixture();
    let mut app = sd_app(d.path());
    app.handle(Action::NewImage).unwrap();
    let Mode::Dialog(Dialog::List { items, .. }) = &app.mode else {
        panic!("no format list")
    };
    let names: Vec<&str> = items.iter().map(|i| i.0.as_str()).collect();
    // The IMG row is the QL disk; there is no SD card image row.
    assert_eq!(
        names,
        ["TRD", "SCL", "TAP", "TZX", "PZX", "MDR", "DSK", "D80", "D40", "MBD", "MBH", "MGT", "OPD", "KDI", "SAD", "DSK", "IMG", "MDV", "WIN"]
    );
    assert!(items[16].1.contains("QL"), "{items:?}");
    // The last row still maps to the last format (the QL hard disk).
    app.handle(Action::End).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(format!("{:?}", app.mode).contains("Input"), "{:?}", app.mode);
}

/// The active panel's app with the zxart.ee cache in `dir` (nested copies go there).
fn with_cache(app: &mut App, dir: &Path) {
    use zxsn::zxart::{cache::FileCache, ZxArt};
    app.zxart = ZxArt::with(std::sync::Arc::new(zxsn::zxart::net::Http::new()), FileCache::new(dir.join("cache"), 1 << 26));
}

/// An SD image and a zip inside an SD image open read-only from a copy;
/// `..` at their top goes back to the folder of the outer image, cursor on them.
#[test]
fn an_sd_image_and_a_zip_in_an_sd_image_open_read_only() {
    let (d, img) = fixture();
    let inner = d.path().join("inner.tmp");
    sd::create_image(&inner, 32).unwrap();
    let mut w = SdWriter::open(&inner, None).unwrap();
    w.mkdir_all("HOLYTOW2").unwrap();
    w.write_new("HOLYTOW2/game.trd", &trd_bytes(), SystemTime::now()).unwrap();
    w.close().unwrap();
    let zip = common::zip_stored(&[("x/readme.txt", b"hi")]);
    sd_write(&img, &[("games/sd_zesarux.mmc", &fs::read(&inner).unwrap()), ("games/pack.zip", &zip)]);
    fs::remove_file(&inner).unwrap();
    let mut app = sd_app(d.path());
    with_cache(&mut app, d.path());
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    // The SD image in the SD image.
    go_to(&mut app, "sd_zesarux.mmc");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Sd { img: i, .. } if *i != img), "a copy");
    assert_eq!(names(&app), ["..", "HOLYTOW2"]);
    assert_eq!(app.active().pc_dir(), d.path(), "it belongs to the outer image's folder");
    // Read-only: no new folder, no delete.
    for a in [Action::MkDir, Action::Delete] {
        assert_eq!(app.handle(a).unwrap_err(), zxsn::zxart::CACHE_COPY, "{a:?}");
    }
    app.last_error = None;
    // Its folders and an image in them keep the way back.
    go_to(&mut app, "HOLYTOW2");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
    for _ in 0..3 {
        app.handle(Action::Parent).unwrap();
    }
    assert!(matches!(&app.active().source, PanelSource::Sd { img: i, dir, .. } if *i == img && dir == "games/"), "back in the outer image");
    assert_eq!(cursor_name(&app), "sd_zesarux.mmc");
    assert!(app.active().zx_return.is_none(), "the outer image is writable again");
    // The zip in the SD image.
    go_to(&mut app, "pack.zip");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Zip { .. }));
    assert_eq!(names(&app), ["..", "x"]);
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Sd { img: i, .. } if *i == img));
    assert_eq!(cursor_name(&app), "pack.zip");
    // An image in it still opens in place (writable), as before.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "elite.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { loc: ImageLoc::Sd { .. }, .. }));
    assert!(app.active().zx_return.is_none());
}
