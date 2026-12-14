//! The settings file sn.toml: the shipped one, where it is, what is read in its
//! place, bad values, and SN's colours.

use std::fs;

use zxsn::app::{Action, App};
use zxsn::cfgloc::{self, ConfigLoc};
use zxsn::config::Config;
use zxsn::theme::{self, dos, Pair};

#[test]
fn shipped_config_parses_cleanly_and_matches_defaults() {
    let (cfg, msg) = Config::parse(include_str!("../../assets/sn.toml"));
    assert_eq!(msg, None, "the shipped config must not warn");
    assert_eq!(cfg, Config::default());
}

#[test]
fn settings_of_this_program_are_an_sn_toml() {
    let l = cfgloc::locate().unwrap();
    assert_eq!(l.file.file_name().unwrap(), "sn.toml");
}

fn app_with(loc: ConfigLoc) -> App {
    let d = std::env::temp_dir();
    let mut app = App::new(d.clone(), d).unwrap();
    app.config = Some(loc);
    app
}

#[test]
fn old_config_cfg_is_read_and_sn_toml_written_beside_it() {
    let t = tempfile::tempdir().unwrap();
    let old = "# mine\n[keys]\n\"alt+q\" = \"Quit\"\n";
    fs::write(t.path().join("config.cfg"), old).unwrap();
    let loc = ConfigLoc { file: t.path().join("sn.toml"), legacy: Some(t.path().join("config.cfg")), template: None };
    let (cfg, msg) = Config::load(&loc);
    assert_eq!((cfg.keys.get("alt+q"), msg), (Some(&Action::Quit), None));
    let mut app = app_with(loc);
    app.cfg = cfg;
    app.handle(Action::SaveSetup).unwrap();
    let new = fs::read_to_string(t.path().join("sn.toml")).unwrap();
    assert!(new.starts_with(old), "{new}");
    assert_eq!(fs::read_to_string(t.path().join("config.cfg")).unwrap(), old, "config.cfg is left as it was");
}

#[test]
fn a_new_file_starts_from_the_template_in_a_new_folder() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("tpl.toml"), "# the template\n[copy]\nauto_move = true # yes\n").unwrap();
    let file = t.path().join("user").join("Spectrum Navigator").join("sn.toml");
    let loc = ConfigLoc { file: file.clone(), legacy: None, template: Some(t.path().join("tpl.toml")) };
    let (cfg, _) = Config::load(&loc);
    assert!(cfg.copy.auto_move, "read from the template while there is no file");
    let mut app = app_with(loc);
    app.cfg = cfg;
    app.handle(Action::SaveSetup).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# the template\n[copy]\nauto_move = true # yes\n"), "{text}");
    assert_eq!(fs::read_to_string(t.path().join("tpl.toml")).unwrap().lines().count(), 3, "the template is not written");
}

#[test]
fn a_bad_value_skips_only_its_key_and_is_kept_on_save() {
    let t = tempfile::tempdir().unwrap();
    let text = "[copy]\nhobeta_start_addr = 70000\nauto_move = \"yes\"\nno_hob_naming = 0\n[keys]\n\"alt+q\" = \"Quit\"\n\"alt+w\" = 5\n[colors]\npanel_text = \"pink on blue\"\nmenu_text = \"white on red\"\n";
    let (cfg, msg) = Config::parse(text);
    assert_eq!(
        msg.as_deref(),
        Some("config: ignored unknown action \"5\"; invalid copy.auto_move, copy.hobeta_start_addr, colors.panel_text")
    );
    assert!(!cfg.load_failed);
    assert_eq!((cfg.copy.no_hob_naming, cfg.copy.hobeta_start_addr, cfg.copy.auto_move), (0, 32768, false));
    assert_eq!(cfg.keys.get("alt+q"), Some(&Action::Quit));
    assert_eq!(cfg.colors.get(theme::El::MenuText), Pair::new(15, 4));
    // Autosave keeps the user's (bad) text for him to fix, and saves the rest.
    let path = t.path().join("sn.toml");
    fs::write(&path, text).unwrap();
    let mut app = app_with(ConfigLoc::at(&path));
    app.cfg = cfg;
    app.handle(Action::Quit).unwrap();
    let out = fs::read_to_string(&path).unwrap();
    for kept in ["hobeta_start_addr = 70000\n", "auto_move = \"yes\"\n", "panel_text = \"pink on blue\"\n", "menu_text = \"white on red\"\n"] {
        assert!(out.contains(kept), "{kept:?} lost: {out}");
    }
    assert!(out.contains("[panels]"));
    // Changed in the program, a value is written over the bad one.
    let (cfg, _) = Config::parse(&out);
    let mut app = app_with(ConfigLoc::at(&path));
    app.cfg = cfg;
    app.cfg.copy.auto_move = true;
    app.handle(Action::SaveSetup).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("auto_move = true\n"));
}

#[test]
fn a_broken_file_is_never_saved_over() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("sn.toml");
    let broken = "[copy\nauto_move = true\n";
    fs::write(&path, broken).unwrap();
    let (cfg, msg) = Config::load(&ConfigLoc::at(&path));
    assert!(cfg.load_failed && msg.unwrap().ends_with("using defaults"));
    let mut app = app_with(ConfigLoc::at(&path));
    app.cfg = cfg;
    assert_eq!(app.handle(Action::SaveSetup).unwrap_err(), "Cannot save setup: sn.toml has errors; not saved");
    app.handle(Action::Colors).unwrap();
    app.handle(Action::Up).unwrap();
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    assert_eq!(app.handle(Action::Enter).unwrap_err(), "Cannot save colors: sn.toml has errors; not saved");
    app.handle(Action::ForceQuit).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), broken);
    assert!(!ConfigLoc::at(&path).failure_note().exists(), "an expected refusal is not a failure");
}

#[test]
fn byte_order_mark_is_read_and_kept() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("sn.toml");
    fs::write(&path, "\u{feff}[copy]\nauto_move = true\n").unwrap();
    let (cfg, msg) = Config::load(&ConfigLoc::at(&path));
    assert_eq!((msg, cfg.copy.auto_move), (None, true));
    let mut app = app_with(ConfigLoc::at(&path));
    app.cfg = cfg;
    app.handle(Action::SaveSetup).unwrap();
    let out = fs::read_to_string(&path).unwrap();
    assert!(out.starts_with("\u{feff}[copy]\nauto_move = true\n"), "{out:?}");
}

#[test]
fn cyrillic_and_apostrophe_folders_round_trip() {
    let t = tempfile::tempdir().unwrap();
    let (l, r) = (t.path().join("Игры ZX"), t.path().join("Bob's 'disks' x"));
    fs::create_dir_all(&l).unwrap();
    fs::create_dir_all(&r).unwrap();
    let path = t.path().join("sn.toml");
    let mut app = App::new(l.clone(), r.clone()).unwrap();
    app.config = Some(ConfigLoc::at(&path));
    app.handle(Action::SaveSetup).unwrap();
    let (cfg, msg) = Config::load(&ConfigLoc::at(&path));
    assert_eq!(msg, None);
    assert_eq!(cfg.setup.start_dirs(t.path()), (l, r));
}

#[test]
fn an_exit_save_that_failed_is_told_at_the_next_start() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("sn.toml");
    fs::write(&path, "[ui]\nautosave = true\n").unwrap();
    let mut perm = fs::metadata(&path).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&path, perm.clone()).unwrap();
    let loc = ConfigLoc::at(&path);
    let mut app = app_with(loc.clone());
    app.handle(Action::Quit).unwrap();
    assert_eq!(app.last_error, None);
    let note = zxsn::cfgfile::take_failure(&loc).unwrap();
    assert!(note.ends_with("is read-only"), "{note}");
    assert_eq!(zxsn::cfgfile::take_failure(&loc), None, "told once");
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&path, perm).unwrap();
}

#[cfg(unix)]
#[test]
fn a_linked_file_is_written_where_it_points() {
    let t = tempfile::tempdir().unwrap();
    let real = t.path().join("real.toml");
    fs::write(&real, "# real\n").unwrap();
    let link = t.path().join("sn.toml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut app = app_with(ConfigLoc::at(&link));
    app.handle(Action::SaveSetup).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("[panels]"));
}

type StyleFn = fn() -> ratatui::style::Style;

/// SN's palette (`PALETTE.PAS`) as the program had it: (text, background).
#[test]
fn the_sn_scheme_is_the_old_palette() {
    let old: [(StyleFn, u8, u8); 34] = [
        (theme::panel_text, 11, 1),
        (theme::panel_selected, 14, 1),
        (theme::panel_cursor, 0, 3),
        (theme::panel_selected_cursor, 14, 3),
        (theme::panel_frame, 11, 1),
        (theme::panel_title, 0, 3),
        (theme::panel_title_passive, 11, 1),
        (theme::panel_columns, 14, 1),
        (theme::panel_info, 11, 1),
        (theme::panel_info_highlight, 14, 1),
        (theme::dialog_text, 0, 7),
        (theme::dialog_input, 0, 3),
        (theme::dialog_list_item, 4, 7),
        (theme::dialog_list_cursor, 0, 3),
        (theme::menu_text, 0, 3),
        (theme::menu_hotkey, 14, 3),
        (theme::menu_selected, 15, 0),
        (theme::menu_selected_hotkey, 14, 0),
        (theme::menu_disabled, 8, 3),
        (theme::menu_selected_disabled, 8, 0),
        (theme::menu_frame, 15, 3),
        (theme::viewer_text, 11, 1),
        (theme::viewer_title, 0, 3),
        (theme::viewer_status, 0, 3),
        (theme::viewer_status_highlight, 14, 3),
        (theme::keybar_number, 15, 0),
        (theme::keybar_label, 0, 3),
        (theme::keybar_message, 15, 4),
        (theme::qview_text, 11, 1),
        (theme::qview_frame, 11, 1),
        (theme::qview_title, 0, 3),
        (theme::qview_title_passive, 11, 1),
        (theme::progress_text, 0, 7),
        (theme::progress_button, 0, 3),
    ];
    theme::set_palette(&theme::SN);
    for (i, (f, fg, bg)) in old.iter().enumerate() {
        assert_eq!(f(), ratatui::style::Style::new().bg(dos(*bg)).fg(dos(*fg)), "element {i}");
    }
    // Files keep their group colours; one of no group has the text colour.
    assert_eq!(theme::file_color("asm", 1), Some(dos(11)));
    assert_eq!(theme::file_color("trd", 1), Some(dos(15)));
    assert_eq!(theme::file_color("xyz", 1), None);
}

/// The `[ui] last_new_image` key older versions kept is accepted and ignored: F2
/// always opens on TRD, and nothing is written to the file.
#[test]
fn an_old_last_new_image_key_is_ignored() {
    let d = tempfile::tempdir().unwrap();
    let cfg = d.path().join("sn.toml");
    fs::write(&cfg, "[ui]\nlast_new_image = \"OPD\"\n").unwrap();
    let (_, msg) = Config::load_from(&cfg);
    assert!(msg.as_deref().is_none_or(|m| !m.contains("last_new_image")), "{msg:?}");
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.config = Some(ConfigLoc::at(cfg.clone()));
    app.handle(Action::NewImage).unwrap();
    let zxsn::app::Mode::Dialog(zxsn::dialog::Dialog::List { items, focus, .. }) = &app.mode else { panic!("no list") };
    assert_eq!(items[*focus].0, "TRD");
    app.handle(Action::Enter).unwrap();
    assert_eq!(fs::read_to_string(&cfg).unwrap(), "[ui]\nlast_new_image = \"OPD\"\n");
}
