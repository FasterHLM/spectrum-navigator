//! Selection like FAR: `*` inverts, Ctrl+A selects all files, Shift+arrows select while moving.

use std::fs;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App};
use zxsn::keymap::{Ctx, KeyResolver};

fn app_in(dir: &std::path::Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(d.path().join(n), n).unwrap();
    }
    d
}

/// The names of the marked rows.
fn marked(app: &App) -> Vec<String> {
    let p = app.active();
    p.marked.iter().map(|&i| p.items[i].name.clone()).collect()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap();
    app.active_mut().move_to(i);
}

#[test]
fn keys_resolve_in_panels_and_stay_text_in_dialogs() {
    let cfg = zxsn::config::Config::default();
    let mut r = KeyResolver::new();
    let now = Instant::now();
    let mut key = |code, mods, ctx| r.feed(KeyEvent::new(code, mods), &cfg, ctx, now);
    assert_eq!(key(KeyCode::Char('*'), KeyModifiers::NONE, Ctx::Panel), Some(Action::MarkInvert));
    // The gray * of a keypad is the same character; Shift may come with a typed `*`.
    assert_eq!(key(KeyCode::Char('*'), KeyModifiers::SHIFT, Ctx::Panel), Some(Action::MarkInvert));
    assert_eq!(key(KeyCode::Char('a'), KeyModifiers::CONTROL, Ctx::Panel), Some(Action::MarkAll));
    assert_eq!(key(KeyCode::Up, KeyModifiers::SHIFT, Ctx::Panel), Some(Action::MarkUp));
    assert_eq!(key(KeyCode::Down, KeyModifiers::SHIFT, Ctx::Panel), Some(Action::MarkDown));
    assert_eq!(key(KeyCode::Char('*'), KeyModifiers::NONE, Ctx::Modal), Some(Action::Char('*')));
}

#[test]
fn invert_inverts_files_only() {
    let d = fixture();
    let mut app = app_in(d.path());
    go_to(&mut app, "b.txt");
    app.handle(Action::Mark).unwrap();
    assert_eq!(marked(&app), ["b.txt"]);
    app.handle(Action::MarkInvert).unwrap();
    assert_eq!(marked(&app), ["a.txt", "c.txt"], "files only: not sub, not ..");
    app.handle(Action::MarkInvert).unwrap();
    assert_eq!(marked(&app), ["b.txt"]);
}

#[test]
fn ctrl_a_selects_all_files_and_shift_arrows_mark_while_moving() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::MarkAll).unwrap();
    assert_eq!(marked(&app), ["a.txt", "b.txt", "c.txt"]);
    app.handle(Action::MarkInvert).unwrap();
    assert!(marked(&app).is_empty());
    go_to(&mut app, "a.txt");
    app.handle(Action::MarkDown).unwrap();
    app.handle(Action::MarkDown).unwrap();
    assert_eq!(marked(&app), ["a.txt", "b.txt"]);
    assert_eq!(app.active().current().unwrap().name, "c.txt");
    app.handle(Action::MarkUp).unwrap();
    assert_eq!(marked(&app), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(app.active().current().unwrap().name, "b.txt");
}
