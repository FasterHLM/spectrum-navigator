//! Ctrl+U swaps the panels; Alt+F12 lists the folders and images visited.

use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App, HistEntry, Mode, Side, HISTORY_MAX};
use zxsn::dialog::Dialog;
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::panel::{PanelMode, PanelSource};
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap();
    app.active_mut().move_to(i);
}

fn dir_of(app: &App, side: Side) -> std::path::PathBuf {
    match &app.panel(side).source {
        PanelSource::Pc { dir } => dir.clone(),
        _ => panic!("not a folder"),
    }
}

/// `root` with folders `a`, `b`, `c` and a TRD image `disk.trd` in `a`.
fn tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c"] {
        fs::create_dir(d.path().join(n)).unwrap();
    }
    let t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    fs::write(d.path().join("a").join("disk.trd"), t.disk.to_bytes()).unwrap();
    d
}

fn app_in(root: &Path) -> App {
    App::new(root.join("a"), root.join("b")).unwrap()
}

#[test]
fn keys_and_names() {
    let cfg = zxsn::config::Config::default();
    let mut r = KeyResolver::new();
    let now = Instant::now();
    let a = r.feed(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL), &cfg, Ctx::Panel, now);
    assert_eq!(a, Some(Action::SwapPanels));
    let a = r.feed(KeyEvent::new(KeyCode::F(12), KeyModifiers::ALT), &cfg, Ctx::Panel, now);
    assert_eq!(a, Some(Action::History));
    assert_eq!(cfg.keys.get("ctrl+u"), Some(&Action::SwapPanels));
}

#[test]
fn ctrl_u_swaps_everything_and_keeps_the_focus_side() {
    let d = tree();
    let mut app = app_in(d.path());
    go_to(&mut app, "disk.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    app.handle(Action::End).unwrap();
    let cur = app.left.cursor;
    app.right.mode = PanelMode::Brief;
    app.handle(Action::SwapPanels).unwrap();
    assert_eq!(dir_of(&app, Side::Left), d.path().join("b"));
    assert_eq!(app.right.mode, PanelMode::Full);
    assert_eq!(app.left.mode, PanelMode::Brief);
    assert!(matches!(app.right.source, PanelSource::Image { .. }));
    assert_eq!(app.right.cursor, cur);
    assert_eq!(app.focus, Side::Left);
    app.handle(Action::SwapPanels).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    assert_eq!(dir_of(&app, Side::Right), d.path().join("b"));
}

fn list(app: &App) -> (Vec<(String, String)>, usize) {
    match &app.mode {
        Mode::Dialog(Dialog::List { items, focus, .. }) => (items.clone(), *focus),
        m => panic!("{m:?}"),
    }
}

#[test]
fn history_lists_latest_first_without_duplicates_and_goes_there() {
    let d = tree();
    let mut app = app_in(d.path());
    // a and b are the start (the left panel is noted last: the latest first).
    go_to(&mut app, "..");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "c");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "a");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.history[0], HistEntry::Folder(d.path().join("a")));
    let places: Vec<_> = app.history.iter().filter(|h| matches!(h, HistEntry::Folder(p) if p == &d.path().join("a"))).collect();
    assert_eq!(places.len(), 1, "no duplicates: {:?}", app.history);
    app.handle(Action::History).unwrap();
    let (items, focus) = list(&app);
    assert_eq!(items.len(), app.history.len());
    assert_eq!(items[0].0, d.path().join("a").display().to_string());
    assert_eq!(focus, 1, "the cursor on the place before");
    // Enter goes to the row under the cursor.
    let want = app.history[1].clone();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(HistEntry::of(app.active()), Some(want));
}

#[test]
fn history_returns_to_an_image_and_is_capped() {
    let d = tree();
    let mut app = app_in(d.path());
    go_to(&mut app, "disk.trd");
    app.handle(Action::Enter).unwrap();
    let image = d.path().join("a").join("disk.trd");
    assert_eq!(app.history[0], HistEntry::Image(image.clone()));
    // Away to b, then back through the history.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Parent).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
    app.handle(Action::History).unwrap();
    let (items, _) = list(&app);
    let at = items.iter().position(|i| i.1 == "image").expect("the image is listed");
    for _ in 0..at {
        app.handle(Action::Down).unwrap();
    }
    // The list starts on row 1; move to the image row.
    let (_, focus) = list(&app);
    for _ in 0..focus.saturating_sub(at) {
        app.handle(Action::Up).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }), "{:?}", app.left.cursor);
    // Capped.
    for i in 0..HISTORY_MAX + 5 {
        let sub = d.path().join(format!("n{i}"));
        fs::create_dir(&sub).unwrap();
        app.active_mut().open_dir(sub, None).unwrap();
        app.handle(Action::Cancel).unwrap();
    }
    assert_eq!(app.history.len(), HISTORY_MAX);
}

#[test]
fn an_empty_history_says_so() {
    let d = tree();
    let mut app = app_in(d.path());
    app.history.clear();
    assert!(app.handle(Action::History).is_err());
}
