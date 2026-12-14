use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::config::Config;
use zxsn::help;
use zxsn::keymap::{Ctx, KeyResolver, KeySpec};
use zxsn::panel::SortMode;

fn key(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, mods)
}

fn plain(code: KeyCode) -> KeyEvent {
    key(code, KeyModifiers::NONE)
}

fn lookup(cfg: &Config, name: &str) -> Option<Action> {
    cfg.keys.get(&KeySpec::parse(name).unwrap().to_string()).copied()
}

#[test]
fn default_keys() {
    let cfg = Config::default();
    assert_eq!(lookup(&cfg, "F5"), Some(Action::Copy));
    assert_eq!(lookup(&cfg, "alt+f5"), Some(Action::CopyRaw));
    assert_eq!(lookup(&cfg, "alt+c"), Some(Action::TrdClean));
    assert_eq!(lookup(&cfg, "ins"), Some(Action::Mark));
    assert_eq!(lookup(&cfg, "ctrl+t"), Some(Action::Mark));
    assert_eq!(lookup(&cfg, "ctrl+f3"), Some(Action::Sort(SortMode::Name)));
    assert_eq!(lookup(&cfg, "f1"), Some(Action::Help));
}

#[test]
fn key_names_round_trip() {
    for name in zxsn::keymap::default_keys().keys() {
        let spec = KeySpec::parse(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(&spec.to_string(), name);
        assert_eq!(KeySpec::parse(&spec.to_string()), Some(spec));
    }
    assert_eq!(KeySpec::parse("Alt+F5").unwrap().to_string(), "alt+f5");
    assert_eq!(KeySpec::parse("shift+ctrl+alt+f6").unwrap().to_string(), "alt+ctrl+shift+f6");
    assert_eq!(KeySpec::parse("alt++").unwrap().to_string(), "alt++");
    assert_eq!(KeySpec::parse("+").unwrap().code, KeyCode::Char('+'));
    assert!(KeySpec::parse("f13").is_none());
    assert!(KeySpec::parse("nonsense").is_none());
    assert!(KeySpec::parse("").is_none());
    // Events: case and Shift on characters fold into the character.
    let ev = KeySpec::from_event(&key(KeyCode::Char('C'), KeyModifiers::ALT | KeyModifiers::SHIFT)).unwrap();
    assert_eq!(ev.to_string(), "alt+c");
    let bt = KeySpec::from_event(&plain(KeyCode::BackTab)).unwrap();
    assert_eq!(bt.to_string(), "shift+tab");
    assert_eq!(KeySpec::parse("alt+pgdn").unwrap().pretty(), zxsn::keymap::key_text("Alt+PgDn"));
}

#[test]
fn esc_digit_fallback() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t), None);
    assert_eq!(r.feed(plain(KeyCode::Char('5')), &cfg, Ctx::Panel, t), Some(Action::Copy));
    // 0 is F10: the key of the table (the menu).
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Char('0')), &cfg, Ctx::Panel, t), Some(Action::Menu));
    // Esc, letter = Alt+letter.
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Char('c')), &cfg, Ctx::Panel, t), Some(Action::TrdClean));
    // Esc Esc = Cancel.
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t), Some(Action::Cancel));
    // Another key after Esc is handled normally.
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Down), &cfg, Ctx::Panel, t), Some(Action::Down));
}

#[test]
fn esc_prefix_expires() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    let later = t + Duration::from_secs(5);
    assert_eq!(r.feed(plain(KeyCode::Char('5')), &cfg, Ctx::Panel, later), Some(Action::Char('5')));
}

#[test]
fn esc_is_cancel_at_once_in_dialogs_and_viewer() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    for ctx in [Ctx::Modal, Ctx::Viewer] {
        assert_eq!(r.feed(plain(KeyCode::Esc), &cfg, ctx, t), Some(Action::Cancel));
        // The next key is not taken as a prefix.
        assert_eq!(r.feed(plain(KeyCode::Char('5')), &cfg, ctx, t), Some(Action::Char('5')));
    }
}

#[test]
fn viewer_keeps_f4_even_if_remapped() {
    let (cfg, _) = Config::parse("[keys]\nf4 = \"Delete\"\n");
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::F(4)), &cfg, Ctx::Viewer, t), Some(Action::EditParams));
    assert_eq!(r.feed(plain(KeyCode::F(4)), &cfg, Ctx::Panel, t), Some(Action::Delete));
}

#[test]
fn plus_minus_are_text_in_dialogs_and_commands_in_panels() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::Char('+')), &cfg, Ctx::Panel, t), Some(Action::MarkMask));
    assert_eq!(r.feed(plain(KeyCode::Char('-')), &cfg, Ctx::Panel, t), Some(Action::UnmarkMask));
    assert_eq!(r.feed(plain(KeyCode::Char('+')), &cfg, Ctx::Modal, t), Some(Action::Char('+')));
    // Typing with Shift keeps the character.
    assert_eq!(r.feed(key(KeyCode::Char('A'), KeyModifiers::SHIFT), &cfg, Ctx::Modal, t), Some(Action::Char('A')));
    // Alt+letter works in dialogs through the map.
    assert_eq!(r.feed(key(KeyCode::Char('x'), KeyModifiers::ALT), &cfg, Ctx::Modal, t), Some(Action::Quit));
}

#[test]
fn bad_config_falls_back() {
    let (cfg, msg) = Config::parse("this is = = not [toml");
    assert_eq!(cfg, Config { load_failed: true, ..Config::default() });
    assert!(msg.unwrap().starts_with("config:"));
    // Wrong value type: that key keeps its default (and is noted), the rest is read.
    let (cfg, msg) = Config::parse("[copy]\nauto_move = \"yes\"\n");
    assert_eq!(cfg, Config { invalid: ["copy.auto_move".to_string()].into(), ..Config::default() });
    assert!(msg.is_some());
    // No file content: defaults, no message.
    let (cfg, msg) = Config::parse("");
    assert_eq!(cfg, Config::default());
    assert!(msg.is_none());
}

#[test]
fn user_override() {
    let (cfg, msg) = Config::parse("[keys]\n\"f5\" = \"Delete\"\n\"Alt+Q\" = \"Quit\"\n\n[copy]\nhobeta_start_addr = 24000\nauto_move = true\n");
    assert!(msg.is_none());
    assert_eq!(lookup(&cfg, "f5"), Some(Action::Delete));
    assert_eq!(lookup(&cfg, "alt+q"), Some(Action::Quit));
    assert_eq!(lookup(&cfg, "f6"), Some(Action::Move));
    assert_eq!(cfg.copy.hobeta_start_addr, 24000);
    assert!(cfg.copy.auto_move);
    assert_eq!(cfg.copy.no_hob_naming, 1);
    let mut r = KeyResolver::new();
    assert_eq!(r.feed(plain(KeyCode::F(5)), &cfg, Ctx::Panel, Instant::now()), Some(Action::Delete));
}

#[test]
fn unknown_names_are_ignored_with_one_message() {
    let (cfg, msg) = Config::parse("[keys]\n\"f99\" = \"Copy\"\n\"f5\" = \"Explode\"\n\"f6\" = \"Copy\"\n");
    let msg = msg.unwrap();
    assert!(msg.contains("f99") && msg.contains("Explode"), "{msg}");
    assert_eq!(lookup(&cfg, "f5"), Some(Action::Copy));
    assert_eq!(lookup(&cfg, "f6"), Some(Action::Copy));
    assert_eq!(cfg.keys.len(), zxsn::keymap::default_keys().len());
}

#[test]
fn help_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().to_path_buf(), dir.path().to_path_buf()).unwrap();
    app.handle(Action::Help).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.topic == "index" && h.scroll == 0), "{:?}", app.mode);
    // Down takes the next link (the index is a column of them), the text stays.
    app.handle(Action::Down).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.scroll == 0 && h.link == Some(1)));
    app.handle(Action::End).unwrap();
    let max = help::HelpState::new().max_scroll(&app.cfg);
    assert!(max > 0);
    assert!(matches!(&app.mode, Mode::Help(h) if h.scroll == max));
    app.handle(Action::Down).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.scroll == max));

    // The keyboard reference draws within 80x25 and lists the bindings.
    if let Mode::Help(h) = &mut app.mode {
        h.go(&app.cfg, "keys");
    }
    app.handle(Action::Home).unwrap();
    let mut term = Terminal::new(TestBackend::new(80, 25)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    let text: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Keyboard reference"));
    assert!(text.contains("F1") && text.contains("This help"));

    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn help_lists_remapped_keys_and_fits() {
    let (cfg, _) = Config::parse("[keys]\n\"f5\" = \"Delete\"\n");
    let lines = help::lines(&cfg);
    let del = lines.iter().find(|l| l.ends_with("Delete")).unwrap();
    assert!(del.contains("F5") && del.contains("F8") && del.contains("Del"), "{del}");
    assert!(!lines.iter().any(|l| l.ends_with("Copy")));
    assert!(lines.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn f10_and_esc_always_close_windows() {
    let (cfg, _) = Config::parse("[keys]\nf10 = \"Copy\"\n\"alt+x\" = \"Copy\"\nesc = \"Copy\"\n");
    let mut r = KeyResolver::new();
    let t = Instant::now();
    // In the panels F10 is a key of the table; in windows it always closes.
    assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::Panel, t), Some(Action::Copy));
    for ctx in [Ctx::Viewer, Ctx::Modal] {
        assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, ctx, t), Some(Action::Cancel));
    }
    for ctx in [Ctx::Viewer, Ctx::Modal] {
        assert_eq!(r.feed(plain(KeyCode::Esc), &cfg, ctx, t), Some(Action::Cancel));
    }
    // Esc closes a dialog.
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().to_path_buf(), dir.path().to_path_buf()).unwrap();
    app.cfg = cfg.clone();
    app.handle(Action::Help).unwrap();
    let a = r.feed(plain(KeyCode::Esc), &app.cfg, Ctx::Modal, t).unwrap();
    app.handle(a).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    // Esc Esc still cancels in panels.
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t), Some(Action::Cancel));
}

#[test]
fn unknown_settings_are_reported() {
    let (cfg, msg) = Config::parse("[copy]\nauto_mov = true\n");
    assert!(msg.unwrap().contains("auto_mov"));
    assert_eq!(cfg, Config::default());
    let (cfg, msg) = Config::parse("colour = 1\n[keys]\n\"f99\" = \"Copy\"\n");
    let msg = msg.unwrap();
    assert!(msg.contains("colour") && msg.contains("f99"), "{msg}");
    assert_eq!(cfg, Config::default());
}

#[test]
fn default_keys_include_reread_parent_and_space() {
    let keys = zxsn::keymap::default_keys();
    assert_eq!(keys["ctrl+r"], Action::Reread);
    assert_eq!(keys["ctrl+pgup"], Action::Parent);
    assert_eq!(keys["ctrl+pgdn"], Action::Enter);
    assert_eq!(keys["space"], Action::Mark);
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::Char(' ')), &cfg, Ctx::Panel, t), Some(Action::Mark));
    assert_eq!(r.feed(plain(KeyCode::Char(' ')), &cfg, Ctx::Modal, t), Some(Action::Char(' ')));
    assert_eq!(r.feed(key(KeyCode::PageUp, KeyModifiers::CONTROL), &cfg, Ctx::Panel, t), Some(Action::Parent));
}

#[test]
fn help_describes_dsk_and_tzx() {
    let lines = help::lines(&Config::default());
    let text = lines.join("\n");
    for word in ["DSK", "TZX", "+3DOS", "65280", "skipped", ".dsk", ".tzx", "read-only"] {
        assert!(text.contains(word), "{word} missing in help");
    }
    assert!(lines.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn key_context_of_mode() {
    use zxsn::app::Mode;
    assert_eq!(Ctx::from_mode(&Mode::Normal), Ctx::Panel);
    assert_eq!(Ctx::from_mode(&Mode::Help(Default::default())), Ctx::Modal);
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("t.txt"), "x").unwrap();
    let mut app = zxsn::app::App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::End).unwrap();
    app.handle(Action::View).unwrap();
    assert_eq!(Ctx::from_mode(&app.mode), Ctx::Viewer);
}

#[test]
fn help_describes_the_mouse() {
    let text = help::lines(&Config::default()).join("\n");
    for word in ["Mouse", "double click", "right click", "wheel", "drag", "drop", "zoom"] {
        assert!(text.contains(word), "{word} missing in help");
    }
}

#[test]
fn viewer_f8_cycles_encoding_even_if_remapped() {
    let (cfg, _) = Config::parse("[keys]\nf8 = \"Copy\"\n");
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::F(8)), &cfg, Ctx::Viewer, t), Some(Action::Delete));
    assert_eq!(r.feed(plain(KeyCode::F(8)), &cfg, Ctx::Panel, t), Some(Action::Copy));
    let cfg = Config::default();
    assert_eq!(r.feed(plain(KeyCode::F(8)), &cfg, Ctx::Viewer, t), Some(Action::Delete));
}

#[test]
fn help_describes_mdos() {
    let lines = help::lines(&Config::default());
    let text = lines.join("\n");
    for word in ["D80", "D40", "MDOS", ".d80", "Didaktik"] {
        assert!(text.contains(word), "{word} missing in help");
    }
    assert!(lines.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn help_describes_bsdos() {
    let lines = help::lines(&Config::default());
    let text = lines.join("\n");
    for word in ["MBD", "MBH", "BS-DOS", "MB-02", ".mbh", "folder"] {
        assert!(text.contains(word), "{word} missing in help");
    }
    assert!(lines.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn help_describes_mgt() {
    let lines = help::lines(&Config::default());
    let text = lines.join("\n");
    for word in ["MGT", ".mgt", "+D/DISCiPLE", "snapshot", "read-only"] {
        assert!(text.contains(word), "{word} missing in help");
    }
    assert!(lines.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn mac_key_names() {
    use zxsn::keymap::mac_text;
    // The window's font has no option, control or command signs: the Mac gets words.
    let p = |s: &str, mac: bool| KeySpec::parse(s).unwrap().pretty_on(mac);
    assert_eq!(p("alt+f5", true), "Opt+F5");
    assert_eq!(p("ctrl+q", true), "Ctrl+Q");
    assert_eq!(p("shift+f4", true), "Shift+F4");
    assert_eq!(p("alt+ctrl+shift+backspace", true), "Opt+Ctrl+Shift+Backspace");
    assert_eq!(p("alt++", true), "Opt++");
    assert_eq!(p("pgdn", true), "PgDn");
    assert_eq!(p("alt+f5", false), "Alt+F5");
    assert_eq!(p("alt+ctrl+shift+backspace", false), "Alt+Ctrl+Shift+Backspace");
    // Prose: the word Alt, alone or before a key; other words stay.
    assert_eq!(mac_text("Alt+F5 as raw, Alt+letter", true), "Opt+F5 as raw, Opt+letter");
    assert_eq!(mac_text("Hold Shift, Alt or Ctrl: the key bar", true), "Hold Shift, Opt or Ctrl: the key bar");
    assert_eq!(mac_text("ViewAlt, Alternate, AltGr, Alt", true), "ViewAlt, Alternate, AltGr, Opt");
    assert_eq!(mac_text("Alt+F5 as raw", false), "Alt+F5 as raw");
}

#[test]
fn mac_help() {
    let cfg = Config::default();
    let win = help::lines_on(&cfg, false);
    let mac = help::lines_on(&cfg, true);
    // Off the Mac nothing changes.
    if !zxsn::keymap::MAC {
        assert_eq!(help::lines(&cfg), win);
    }
    let word = |l: &str, w: &str| l.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    // Off the Mac no topic speaks of Cmd and Opt.
    for id in help::topic_ids() {
        let p = help::page_on(&cfg, id, false);
        assert!(!p.lines.iter().any(|l| word(l, "Cmd") || word(l, "Opt")), "{id}");
    }
    assert!(mac.iter().any(|l| l.starts_with("Opt+F3")), "{mac:?}");
    assert!(mac.iter().any(|l| word(l, "Shift")), "{mac:?}");
    assert!(mac.iter().any(|l| l.starts_with("Opt+X, Ctrl+X")), "{mac:?}");
    let alt = |l: &str| word(l, "Alt");
    assert!(!mac.iter().any(|l| alt(l)), "{:?}", mac.iter().find(|l| alt(l)));
    assert_eq!(mac.len(), win.len());
    assert!(mac.iter().all(|l| l.chars().count() <= 74), "line too wide");
}

#[test]
fn opt_and_option_are_alt_and_print_as_alt() {
    use zxsn::keymap::KeySpec;
    let alt = KeySpec::parse("alt+f5").unwrap();
    assert_eq!(KeySpec::parse("Opt+F5"), Some(alt));
    assert_eq!(KeySpec::parse("option+f5"), Some(alt));
    assert_eq!(alt.to_string(), "alt+f5");
    assert_eq!(KeySpec::parse("ctrl+opt+x").unwrap().to_string(), "alt+ctrl+x");
}

#[test]
fn default_layout_move_rename_menu_quit() {
    let cfg = Config::default();
    assert_eq!(lookup(&cfg, "f6"), Some(Action::Move));
    assert_eq!(lookup(&cfg, "f9"), Some(Action::RenameOnly));
    assert_eq!(lookup(&cfg, "f10"), Some(Action::Menu));
    assert_eq!(lookup(&cfg, "ctrl+x"), Some(Action::Quit));
    assert_eq!(lookup(&cfg, "alt+x"), Some(Action::Quit));
    assert_eq!(lookup(&cfg, "shift+f6"), None);
    // Quit has no F-key; ctrl+x was free before (one binding only).
    let quits: Vec<&String> = cfg.keys.iter().filter(|(_, a)| **a == Action::Quit).map(|(k, _)| k).collect();
    assert_eq!(quits, ["alt+x", "ctrl+x"]);
    // Ctrl+X quits from the panels and an input line, closes the viewer.
    let mut r = KeyResolver::new();
    let t = Instant::now();
    for ctx in [Ctx::Panel, Ctx::View, Ctx::Viewer, Ctx::Modal] {
        assert_eq!(r.feed(key(KeyCode::Char('x'), KeyModifiers::CONTROL), &cfg, ctx, t), Some(Action::Quit), "{ctx:?}");
    }
}

#[test]
fn move_names_and_the_old_rename_alias() {
    use zxsn::keymap::{action_from_name, action_name};
    assert_eq!(action_from_name("Move"), Some(Action::Move));
    // `Rename` was F6 (rename or move): an old config keeps that key a move.
    assert_eq!(action_from_name("Rename"), Some(Action::Move));
    assert_eq!(action_from_name("RenameOnly"), Some(Action::RenameOnly));
    assert_eq!(action_name(Action::Move), Some("Move"));
    assert_eq!(action_name(Action::RenameOnly), Some("RenameOnly"));
    let (cfg, msg) = Config::parse("[keys]\nf6 = \"Rename\"\n\"shift+f6\" = \"RenameOnly\"\nf9 = \"Menu\"\nf10 = \"Quit\"\n");
    assert!(msg.is_none(), "{msg:?}");
    assert_eq!(lookup(&cfg, "f6"), Some(Action::Move));
    assert_eq!(lookup(&cfg, "shift+f6"), Some(Action::RenameOnly));
    assert_eq!(lookup(&cfg, "f9"), Some(Action::Menu));
    // A config may still put Quit on F10: then F10 quits from the panels.
    let mut r = KeyResolver::new();
    assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::Panel, Instant::now()), Some(Action::Quit));
}
