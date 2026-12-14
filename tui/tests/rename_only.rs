//! F9: renames the row under the cursor in its own folder (marks are ignored,
//! nothing is moved), as FAR does.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App, Mode, Mods};
use zxsn::config::Config;
use zxsn::dialog::Dialog;
use zxsn::keybar;
use zxsn::keymap::{self, Ctx, KeyResolver};
use zxsn::menu;
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn cursor_name(app: &App) -> String {
    app.active().current().unwrap().name.clone()
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// The title and first field (label, text) of the open input dialog.
fn input_dialog(app: &App) -> (String, String, String) {
    match &app.mode {
        Mode::Dialog(Dialog::Input { title, fields, .. }) => {
            (title.clone(), fields[0].label.clone(), fields[0].text.clone())
        }
        m => panic!("no input dialog: {m:?}"),
    }
}

#[test]
fn pc_file_rename() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    fs::write(d.path().join("b.txt"), b"b").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::RenameOnly).unwrap();
    let (title, _, text) = input_dialog(&app);
    assert_eq!(title, "Rename");
    assert_eq!(text, "a.txt");
    type_text(&mut app, "c.txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(names_in(d.path()), ["b.txt", "c.txt"]);
    assert_eq!(fs::read(d.path().join("c.txt")).unwrap(), b"a");
    assert_eq!(cursor_name(&app), "c.txt");
    // An existing name is refused, nothing is overwritten.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "b.txt");
    assert_eq!(app.handle(Action::Enter), Err("b.txt already exists".to_string()));
    assert_eq!(fs::read(d.path().join("b.txt")).unwrap(), b"b");
    assert_eq!(fs::read(d.path().join("c.txt")).unwrap(), b"a");
    // The same name does nothing.
    app.handle(Action::RenameOnly).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(names_in(d.path()), ["b.txt", "c.txt"]);
}

#[test]
fn pc_folder_rename_and_case_only() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("Folder")).unwrap();
    fs::write(d.path().join("Folder").join("in.txt"), b"x").unwrap();
    fs::create_dir(d.path().join("other")).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "Folder");
    // Case only: the folder itself, not a move into it.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "folder");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names_in(d.path()), ["folder", "other"]);
    assert_eq!(cursor_name(&app), "folder");
    // A name of another folder is refused (F6 would move into it).
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "other");
    assert_eq!(app.handle(Action::Enter), Err("other already exists".to_string()));
    assert_eq!(names_in(&d.path().join("other")), Vec::<String>::new());
    // A new name.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "games");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names_in(d.path()), ["games", "other"]);
    assert_eq!(fs::read(d.path().join("games").join("in.txt")).unwrap(), b"x");
    assert_eq!(cursor_name(&app), "games");
}

#[test]
fn pc_path_in_name_is_refused() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    let mut app = app_in(d.path());
    for bad in ["sub/a.txt", "sub\\a.txt", "../a.txt", "/x"] {
        go_to(&mut app, "a.txt");
        app.handle(Action::RenameOnly).unwrap();
        type_text(&mut app, bad);
        assert_eq!(app.handle(Action::Enter), Err("Invalid file name".to_string()), "{bad}");
    }
    assert_eq!(names_in(d.path()), ["a.txt", "sub"]);
    assert!(names_in(&d.path().join("sub")).is_empty());
}

#[test]
fn pc_bad_names_are_refused() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    let mut app = app_in(d.path());
    for bad in [".", "..", "a:b", "x."] {
        go_to(&mut app, "a.txt");
        app.handle(Action::RenameOnly).unwrap();
        type_text(&mut app, bad);
        assert_eq!(app.handle(Action::Enter), Err("Invalid file name".to_string()), "{bad}");
    }
    // Empty: the prefilled name erased.
    go_to(&mut app, "a.txt");
    app.handle(Action::RenameOnly).unwrap();
    for _ in 0.."a.txt".len() {
        app.handle(Action::Backspace).unwrap();
    }
    assert_eq!(input_dialog(&app).2, "");
    assert_eq!(app.handle(Action::Enter), Err("Invalid file name".to_string()));
    assert_eq!(names_in(d.path()), ["a.txt"]);
    assert_eq!(fs::read(d.path().join("a.txt")).unwrap(), b"a");
}

/// A link that points at the renamed file is another name: it is not replaced.
#[cfg(unix)]
#[test]
fn pc_link_to_source_is_not_replaced() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    std::os::unix::fs::symlink(d.path().join("a.txt"), d.path().join("link")).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "link");
    assert_eq!(app.handle(Action::Enter), Err("link already exists".to_string()));
    assert!(fs::symlink_metadata(d.path().join("link")).unwrap().file_type().is_symlink());
    assert_eq!(fs::read(d.path().join("a.txt")).unwrap(), b"a");
}

#[test]
fn marks_are_ignored() {
    let d = tempfile::tempdir().unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(d.path().join(n), n).unwrap();
    }
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "c.txt");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "b.txt");
    app.handle(Action::RenameOnly).unwrap();
    assert_eq!(input_dialog(&app).2, "b.txt");
    type_text(&mut app, "z.txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names_in(d.path()), ["a.txt", "c.txt", "z.txt"]);
    assert_eq!(fs::read(d.path().join("z.txt")).unwrap(), b"b.txt");
    assert_eq!(cursor_name(&app), "z.txt");
}

#[test]
fn parent_row_does_nothing() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "..");
    app.handle(Action::RenameOnly).unwrap();
    assert_eq!(app.mode, Mode::Normal);
}

// ---------------------------------------------------------------- SD image

fn trd_bytes(names: &[&[u8]]) -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    for name in names {
        let f = ZxFile { name: name.to_vec(), typ: b'B', start: 10, length: 10, sectors: 1, line: None, body: vec![0; 256] };
        t.save(&f).unwrap();
    }
    t.disk.to_bytes()
}

/// `t.img` with `readme.txt`, `other.txt` and `games/elite.trd`.
fn sd_fixture() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.mkdir_all("games").unwrap();
    w.write_new("readme.txt", b"hello", SystemTime::now()).unwrap();
    w.write_new("other.txt", b"other", SystemTime::now()).unwrap();
    w.write_new("games/elite.trd", &trd_bytes(&[b"prog    "]), SystemTime::now()).unwrap();
    w.close().unwrap();
    (d, img)
}

fn sd_app(dir: &Path) -> App {
    let mut app = app_in(dir);
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Sd { .. }));
    app
}

fn sd_names(img: &Path, dir: &str) -> Vec<String> {
    let mut v: Vec<String> = sd::list(img, dir).unwrap().into_iter().map(|e| e.name).collect();
    v.sort();
    v
}

fn left_stamp(app: &App) -> sd::SdStamp {
    match &app.left.source {
        PanelSource::Sd { stamp, .. } => stamp.clone(),
        _ => panic!("left panel left the SD image"),
    }
}

#[test]
fn sd_file_rename() {
    let (d, img) = sd_fixture();
    let elite = sd::read_file(&img, "games/elite.trd", 1 << 20).unwrap();
    let mut app = sd_app(d.path());
    go_to(&mut app, "other.txt");
    app.handle(Action::Mark).unwrap();
    go_to(&mut app, "readme.txt");
    app.handle(Action::RenameOnly).unwrap();
    assert_eq!(input_dialog(&app).2, "readme.txt");
    type_text(&mut app, "notes.txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(sd_names(&img, ""), ["games", "notes.txt", "other.txt"]);
    assert_eq!(sd::read_file(&img, "notes.txt", 100).unwrap(), b"hello");
    assert_eq!(sd::read_file(&img, "other.txt", 100).unwrap(), b"other");
    assert_eq!(sd::read_file(&img, "games/elite.trd", 1 << 20).unwrap(), elite);
    assert_eq!(cursor_name(&app), "notes.txt");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
    // No moving: a path is refused.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "games/x.txt");
    assert_eq!(app.handle(Action::Enter), Err("Invalid file name".to_string()));
    assert_eq!(sd_names(&img, "games/"), ["elite.trd"]);
    // An existing name.
    go_to(&mut app, "notes.txt");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "OTHER.txt");
    assert_eq!(app.handle(Action::Enter), Err("OTHER.txt already exists".to_string()));
    assert_eq!(sd::read_file(&img, "other.txt", 100).unwrap(), b"other");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

#[test]
fn sd_folder_rename_and_case_only() {
    let (d, img) = sd_fixture();
    let elite = sd::read_file(&img, "games/elite.trd", 1 << 20).unwrap();
    let mut app = sd_app(d.path());
    go_to(&mut app, "games");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "Games");
    app.handle(Action::Enter).unwrap();
    assert_eq!(sd_names(&img, ""), ["Games", "other.txt", "readme.txt"]);
    assert_eq!(cursor_name(&app), "Games");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "zx");
    app.handle(Action::Enter).unwrap();
    assert_eq!(sd_names(&img, ""), ["other.txt", "readme.txt", "zx"]);
    assert_eq!(sd::read_file(&img, "zx/elite.trd", 1 << 20).unwrap(), elite);
    assert_eq!(sd::read_file(&img, "readme.txt", 100).unwrap(), b"hello");
    assert_eq!(cursor_name(&app), "zx");
    assert_eq!(left_stamp(&app), sd::stamp(&img).unwrap());
}

// ---------------------------------------------------------------- Spectrum images

#[test]
fn trd_entry_rename() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    fs::write(&path, trd_bytes(&[b"one     ", b"two     ", b"three   "])).unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    // Mark `one`, cursor on `two`: only `two` is renamed.
    app.handle(Action::Down).unwrap();
    app.handle(Action::Mark).unwrap();
    assert_eq!(app.active().cursor, 2);
    app.handle(Action::RenameOnly).unwrap();
    let (title, label, text) = input_dialog(&app);
    assert_eq!((title.as_str(), label.as_str(), text.as_str()), ("Rename", "Name", "two"));
    type_text(&mut app, "deux");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "C");
    app.handle(Action::Enter).unwrap();
    let e = Image::open(&path).unwrap().entries();
    assert_eq!((e[0].name.trim_end(), e[0].ext.as_str()), ("one", "B"));
    assert_eq!((e[1].name.trim_end(), e[1].ext.as_str()), ("deux", "C"));
    assert_eq!((e[2].name.trim_end(), e[2].ext.as_str()), ("three", "B"));
    assert_eq!(app.active().cursor, 2);
}

#[test]
fn zip_and_find_results_refuse() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("a.txt", b"a")]);
    let mut app = app_in(d.path());
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Zip { .. }));
    go_to(&mut app, "a.txt");
    assert_eq!(app.handle(Action::RenameOnly), Err("Archive is read-only".to_string()));
    app.handle(Action::Parent).unwrap();
    app.left.open_found(d.path().to_path_buf(), "*".into(), String::new(), vec![d.path().join("g.zip")]);
    go_to(&mut app, "g.zip");
    assert_eq!(app.handle(Action::RenameOnly), Err("Not available in find results".to_string()));
    assert!(d.path().join("g.zip").exists());
}

// ---------------------------------------------------------------- keys, bar, menu, help

#[test]
fn default_key_and_config_name() {
    let cfg = Config::default();
    let a = KeyResolver::new().feed(
        KeyEvent::new(KeyCode::F(9), KeyModifiers::NONE),
        &cfg,
        Ctx::Panel,
        Instant::now(),
    );
    assert_eq!(a, Some(Action::RenameOnly));
    assert_eq!(keymap::action_from_name("RenameOnly"), Some(Action::RenameOnly));
    assert_eq!(keymap::action_name(Action::RenameOnly), Some("RenameOnly"));
    // F6 is the move; Shift+F6 is free.
    let f6 = KeyResolver::new().feed(KeyEvent::new(KeyCode::F(6), KeyModifiers::NONE), &cfg, Ctx::Panel, Instant::now());
    assert_eq!(f6, Some(Action::Move));
    let shift_f6 = KeyResolver::new().feed(KeyEvent::new(KeyCode::F(6), KeyModifiers::SHIFT), &cfg, Ctx::Panel, Instant::now());
    assert_eq!(shift_f6, None);
}

fn f9_label(cfg: &Config, src: &PanelSource) -> String {
    keybar::labels(cfg, src, Mods::None)[8].clone().unwrap_or_default()
}

#[test]
fn key_bar_f9_and_f6() {
    let cfg = Config::default();
    let pc = PanelSource::Pc { dir: ".".into() };
    let zip = PanelSource::Zip { zip: "x.zip".into(), dir: String::new() };
    let found = PanelSource::Found { root: ".".into(), mask: "*.*".into(), note: String::new() };
    assert_eq!(f9_label(&cfg, &pc), "Rename");
    assert_eq!(f9_label(&cfg, &zip), "");
    assert_eq!(f9_label(&cfg, &found), "");
    assert_eq!(keybar::labels(&cfg, &pc, Mods::None)[5].as_deref(), Some("Move"));
    assert_eq!(keybar::labels(&cfg, &pc, Mods::Shift)[5], None, "Shift+F6 is free");
}

#[test]
fn menu_item_and_help_line() {
    let files = menu::entries(1);
    let at = files
        .iter()
        .position(|e| e.cmd == Some(menu::Cmd::Run(Action::RenameOnly)))
        .expect("Files menu has the rename-only item");
    assert_eq!(files[at].text.replace('&', ""), "Rename");
    // Hot letters stay unique.
    let mut hot: Vec<char> = files
        .iter()
        .filter(|e| e.cmd.is_some())
        .filter_map(|e| e.text.split('&').nth(1).and_then(|s| s.chars().next()))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let n = hot.len();
    hot.sort();
    hot.dedup();
    assert_eq!(hot.len(), n, "duplicate hot letters in the Files menu");
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    app.handle(Action::Menu).unwrap();
    assert!(menu::enabled(&app, 1, at));
    let lines = zxsn::help::lines(&Config::default());
    let line = lines.iter().find(|l| l.starts_with("F9 ")).expect("help names F9");
    assert!(line.contains("Rename"), "{line}");
    assert!(line.chars().count() <= 74, "{line}");
    let line = lines.iter().find(|l| l.starts_with("F6 ")).expect("help names F6");
    assert!(line.contains("Move"), "{line}");
    assert!(!lines.iter().any(|l| l.contains("Shift+F6")));
}
