//! Shift+Enter: run the file in the emulator of `[emulator]` in sn.toml.
//! Nothing is started here: only the failures and the pure parts are tested.

use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App};
use zxsn::cfgloc::ConfigLoc;
use zxsn::config::Config;
use zxsn::emulator::{COPY_FIRST, NOT_SET};
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::menu;
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::new_trd;

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if app.active().items[app.active().cursor].name.trim_end() == name {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("{name} not in panel");
}

#[test]
fn config_is_read_with_defaults() {
    let (cfg, msg) = Config::parse("");
    assert_eq!(msg, None);
    assert_eq!(cfg.emulator.command, None);
    assert_eq!(cfg.emulator.args, ["%f"]);
    assert!(cfg.emulator.ext.is_empty());

    let text = "[emulator]\ncommand = \"C:\\\\Emul\\\\Unreal\\\\unreal.exe\"\nargs = [\"/disk\", \"%f\"]\n[emulator.ext]\ntrd = \"C:\\\\Emul\\\\a.exe\"\n\".NEX\" = \"cspect\"\n";
    let (cfg, msg) = Config::parse(text);
    assert_eq!(msg, None, "[emulator] is a known section");
    assert_eq!(cfg.emulator.command.as_deref(), Some("C:\\Emul\\Unreal\\unreal.exe"));
    assert_eq!(cfg.emulator.args, ["/disk", "%f"]);
    assert_eq!(cfg.emulator.ext.get("trd").map(String::as_str), Some("C:\\Emul\\a.exe"));
    assert_eq!(cfg.emulator.ext.get("nex").map(String::as_str), Some("cspect"), "dot and case ignored");

    let (cfg, msg) = Config::parse("[emulator]\ncommand = 5\nargs = [1]\nwho = 1\n[emulator.ext]\ntrd = 2\n");
    assert_eq!(cfg.emulator.command, None);
    assert_eq!(cfg.emulator.args, ["%f"]);
    let msg = msg.unwrap();
    assert!(msg.contains("emulator.command") && msg.contains("emulator.args") && msg.contains("emulator.ext.trd") && msg.contains("emulator.who"), "{msg}");
}

#[test]
fn the_section_survives_a_save() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("sn.toml");
    let text = "# mine\n[emulator]\ncommand = \"unreal\"  # my emulator\nargs = [\"%f\"]\n[emulator.ext]\nnex = \"cspect\"\n";
    fs::write(&path, text).unwrap();
    let (cfg, _) = Config::load(&ConfigLoc::at(&path));
    let mut app = app_in(t.path());
    app.config = Some(ConfigLoc::at(&path));
    app.cfg = cfg;
    app.handle(Action::SaveSetup).unwrap();
    let out = fs::read_to_string(&path).unwrap();
    for kept in ["# mine", "command = \"unreal\"  # my emulator", "args = [\"%f\"]", "[emulator.ext]", "nex = \"cspect\""] {
        assert!(out.contains(kept), "{kept:?} lost: {out}");
    }
    assert!(Config::parse(&out).0.emulator.command.is_some());
}

#[test]
fn not_set_says_how_to_set_it() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.trd"), b"x").unwrap();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.trd");
    assert_eq!(app.handle(Action::RunEmulator), Err(NOT_SET.to_string()));
    assert_eq!(NOT_SET, "No emulator set: add [emulator] command to sn.toml");
}

#[test]
fn shift_enter_is_the_key_and_the_menu_item() {
    let cfg = Config::default();
    let ev = KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(KeyResolver::new().feed(ev, &cfg, Ctx::Panel, Instant::now()), Some(Action::RunEmulator));
    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(KeyResolver::new().feed(enter, &cfg, Ctx::Panel, Instant::now()), Some(Action::Enter));
    let d = tempfile::tempdir().unwrap();
    let app = app_in(d.path());
    let e = menu::entries(1).iter().find(|e| menu::label(e) == "Run in emulator").expect("Files > Run in emulator");
    assert_eq!(menu::key_of(&app.cfg, e.cmd.unwrap()).as_deref(), Some("Shift+Enter"));
}

#[test]
fn a_file_a_folder_and_a_missing_program() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("game.sna"), b"x").unwrap();
    let mut app = app_in(d.path());
    app.cfg.emulator.command = Some(d.path().join("no-such-emulator").to_string_lossy().into_owned());
    go_to(&mut app, "sub");
    assert_eq!(app.handle(Action::RunEmulator), Err("Not a file".to_string()));
    go_to(&mut app, "..");
    assert_eq!(app.handle(Action::RunEmulator), Err("Not a file".to_string()));
    go_to(&mut app, "game.sna");
    assert_eq!(app.emulator_file().unwrap(), d.path().join("game.sna"));
    // The program does not exist: nothing starts and the reason is told.
    let e = app.handle(Action::RunEmulator).unwrap_err();
    assert!(e.starts_with("Cannot run "), "{e}");
}

#[test]
fn inside_an_image_the_image_file_runs() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.trd"), new_trd(80, b"DISK").unwrap().to_bytes()).unwrap();
    let mut app = app_in(d.path());
    app.cfg.emulator.command = Some("whatever".into());
    go_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, zxsn::panel::PanelSource::Image { .. }));
    assert_eq!(app.emulator_file().unwrap(), d.path().join("game.trd"));
    assert_eq!(COPY_FIRST, "Copy the image to a PC folder to run it");
}
