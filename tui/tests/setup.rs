//! Save setup (Shift+F9) and Auto save setup: what goes into sn.toml and
//! what in it stays.

mod common;

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Side};
use zxsn::config::Config;
use zxsn::panel::{PanelMode, PanelView, SortMode};
use zxsn_core::Encoding;

/// A sn.toml with comments, a key binding and settings the program does not know.
const USER_CFG: &str = "\
# my settings
[copy]
hobeta_start_addr = 32768   # start address
auto_move = false           # compact after delete

[keys]                      # my keys
\"alt+q\" = \"Quit\"
# \"alt+w\" = \"Help\"

[mine]
answer = 42
";

fn app_in(dir: &Path) -> App {
    let (l, r) = (dir.join("l"), dir.join("r"));
    fs::create_dir_all(&l).unwrap();
    fs::create_dir_all(&r).unwrap();
    let mut app = App::new(l, r).unwrap();
    app.config = Some(zxsn::cfgloc::ConfigLoc::at(dir.join("sn.toml")));
    app
}

#[test]
fn save_setup_keeps_comments_keys_and_unknown_settings() {
    let t = tempfile::tempdir().unwrap();
    let cfg_path = t.path().join("sn.toml");
    fs::write(&cfg_path, USER_CFG).unwrap();
    let mut app = app_in(t.path());
    let (cfg, _) = Config::load_from(&cfg_path);
    app.cfg = cfg;
    app.handle(Action::PanelMode(PanelMode::Brief)).unwrap();
    app.handle(Action::Sort(SortMode::Size)).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::PanelMode(PanelMode::Wide)).unwrap();
    app.handle(Action::QuickView).unwrap();
    app.cfg.setup.window.width = Some(1000);
    app.cfg.setup.window.zoom = Some(120);
    // Shift+F9 is Save setup.
    assert_eq!(app.cfg.keys.get("shift+f9"), Some(&Action::SaveSetup));
    app.handle(Action::SaveSetup).unwrap();

    let text = fs::read_to_string(&cfg_path).unwrap();
    // Everything that was there is there, word for word, in its place.
    assert!(text.starts_with("# my settings\n[copy]\nhobeta_start_addr = 32768   # start address\n"), "{text}");
    assert!(text.contains("auto_move = false           # compact after delete\n"), "{text}");
    assert!(text.contains("[keys]                      # my keys\n\"alt+q\" = \"Quit\"\n# \"alt+w\" = \"Help\"\n"), "{text}");
    assert!(text.contains("[mine]\nanswer = 42\n"), "{text}");
    assert!(fs::read_dir(t.path()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));

    // It reads back as the setup it was saved from.
    let (back, msg) = Config::parse(&text);
    assert_eq!(msg.as_deref(), Some("config: ignored unknown setting \"mine\""));
    assert_eq!(back.keys.get("alt+q"), Some(&Action::Quit));
    let s = &back.setup;
    assert_eq!(s.left.dir.as_deref(), Some(t.path().join("l").as_path()));
    assert_eq!(s.right.dir.as_deref(), Some(t.path().join("r").as_path()));
    assert_eq!((s.left.mode, s.left.sort), (Some(PanelMode::Brief), Some(SortMode::Size)));
    assert_eq!(s.right.mode, Some(PanelMode::Wide));
    assert_eq!((s.active, s.view), (Some(Side::Right), Some(PanelView::QuickView)));
    assert_eq!(s.encoding, Some(Encoding::Cp866));
    assert_eq!((s.window.width, s.window.zoom), (Some(1000), Some(120)));
    assert!(back.autosave);

    // A second save with nothing changed leaves the text as it is.
    app.handle(Action::SaveSetup).unwrap();
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), text);

    // The next start: the panels as saved.
    let (l, r) = back.setup.start_dirs(t.path());
    let mut next = App::new(l, r).unwrap();
    next.cfg = back;
    next.apply_setup();
    assert_eq!((next.left.mode, next.left.sort, next.right.mode), (PanelMode::Brief, SortMode::Size, PanelMode::Wide));
    assert_eq!((next.focus, next.view_of(Side::Left)), (Side::Right, PanelView::QuickView));
}

#[test]
fn autosave_on_quit_and_off() {
    let t = tempfile::tempdir().unwrap();
    let cfg_path = t.path().join("sn.toml");
    let mut app = app_in(t.path());
    app.handle(Action::PanelMode(PanelMode::Medium)).unwrap();
    assert!(!cfg_path.exists());
    app.handle(Action::Quit).unwrap();
    assert!(app.quit);
    let (cfg, msg) = Config::load_from(&cfg_path);
    assert_eq!(msg, None, "{}", fs::read_to_string(&cfg_path).unwrap());
    assert_eq!(cfg.setup.left.mode, Some(PanelMode::Medium));
    assert_eq!(cfg.setup.left.dir.as_deref(), Some(t.path().join("l").as_path()));
    // The window's own close: saved once only.
    fs::write(&cfg_path, "[ui]\nautosave = true\n").unwrap();
    app.exit_save();
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), "[ui]\nautosave = true\n");

    // Auto save turned off in the menu: on exit only that is written.
    let mut app = app_in(t.path());
    app.cfg.autosave = true;
    app.handle(Action::Menu).unwrap();
    for _ in 0..3 {
        app.handle(Action::Right).unwrap();
    }
    app.handle(Action::Char('t')).unwrap();
    assert!(!app.cfg.autosave);
    app.handle(Action::PanelMode(PanelMode::Wide)).unwrap();
    app.handle(Action::ForceQuit).unwrap();
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), "[ui]\nautosave = false\n");
}

#[test]
fn a_panel_in_an_archive_saves_the_folder_holding_it() {
    let t = tempfile::tempdir().unwrap();
    let mut app = app_in(t.path());
    common::write_zip(&t.path().join("l").join("a.zip"), &[("x.txt", b"x")]);
    app.left.reload().unwrap();
    let i = app.left.items.iter().position(|i| i.name == "a.zip").unwrap();
    app.left.move_to(i);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, zxsn::panel::PanelSource::Zip { .. }));
    app.capture_setup();
    assert_eq!(app.cfg.setup.left.dir.as_deref(), Some(t.path().join("l").as_path()));
}

#[test]
fn a_missing_saved_folder_falls_back_to_the_start_folder() {
    let t = tempfile::tempdir().unwrap();
    let text = format!("[panels]\nleft = {:?}\nright = {:?}\n", t.path().join("gone").display().to_string(), t.path().display().to_string());
    let (cfg, msg) = Config::parse(&text);
    assert_eq!(msg, None);
    let start = Path::new("start");
    assert_eq!(cfg.setup.start_dirs(start), (start.to_path_buf(), t.path().to_path_buf()));
}

#[test]
fn bad_setup_values_are_ignored_with_a_message() {
    let (cfg, msg) = Config::parse("[panels]\nleft_mode = \"huge\"\nright_sort = \"size\"\n[window]\nzoom = 5\nwidth = 800\n[viewer]\nencoding = \"KOI8-R\"\n");
    assert_eq!(msg.as_deref(), Some("config: ignored invalid panels.left_mode, window.zoom"));
    assert_eq!((cfg.setup.left.mode, cfg.setup.right.sort), (None, Some(SortMode::Size)));
    assert_eq!((cfg.setup.window.zoom, cfg.setup.window.width), (None, Some(800)));
    assert_eq!(cfg.setup.encoding, Some(Encoding::Koi8r));
}

#[test]
fn a_read_only_config_gives_a_message_on_shift_f9_and_none_on_exit() {
    let t = tempfile::tempdir().unwrap();
    let cfg_path = t.path().join("sn.toml");
    fs::write(&cfg_path, USER_CFG).unwrap();
    let mut perm = fs::metadata(&cfg_path).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&cfg_path, perm.clone()).unwrap();

    let mut app = app_in(t.path());
    let e = app.handle(Action::SaveSetup).unwrap_err();
    assert!(e.starts_with("Cannot save setup: ") && e.ends_with("is read-only"), "{e}");
    assert_eq!(app.last_error.as_deref(), Some(e.as_str()));
    app.last_error = None;
    app.handle(Action::Quit).unwrap();
    assert_eq!(app.last_error, None, "autosave is silent");
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), USER_CFG);

    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&cfg_path, perm).unwrap();
}

#[test]
fn a_broken_config_is_not_overwritten() {
    let t = tempfile::tempdir().unwrap();
    let cfg_path = t.path().join("sn.toml");
    fs::write(&cfg_path, "[copy\nauto_move = 1\n").unwrap();
    let mut app = app_in(t.path());
    let e = app.handle(Action::SaveSetup).unwrap_err();
    assert!(e.contains("sn.toml has errors"), "{e}");
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), "[copy\nauto_move = 1\n");
}

#[test]
fn shipped_config_takes_the_setup_without_losing_its_comments() {
    let t = tempfile::tempdir().unwrap();
    let cfg_path = t.path().join("sn.toml");
    let shipped = include_str!("../../assets/sn.toml").replace("\r\n", "\n");
    fs::write(&cfg_path, &shipped).unwrap();
    let mut app = app_in(t.path());
    app.handle(Action::SaveSetup).unwrap();
    let text = fs::read_to_string(&cfg_path).unwrap();
    let comments = |s: &str| s.lines().filter(|l| l.trim_start().starts_with('#')).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(comments(&text), comments(&shipped));
    assert_eq!(Config::parse(&text).1, None);
}

#[test]
fn help_names_save_setup_and_colors() {
    let lines = zxsn::help::lines(&Config::default());
    assert!(lines.iter().any(|l| l.starts_with("Shift+F9") && l.contains("Save setup")), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("Options > Colors")));
    assert!(lines.iter().all(|l| l.chars().count() <= 74));
}
