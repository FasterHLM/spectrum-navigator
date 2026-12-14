//! The F10 menu bar: keys, mouse, contents, checks and greyed items.

use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::KeyEvent;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::keymap::{Ctx, KeyResolver, KeySpec};
use zxsn::menu::{self, Cmd, MenuState};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::{PanelMode, PanelSource, PanelView, SortMode};
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

const LEFT: usize = 0;
const FILES: usize = 1;
const OPTIONS: usize = 3;
const RIGHT: usize = 4;

/// A folder with a text file and a TRD image holding one BASIC file.
fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fill(d.path());
    d
}

/// Puts the fixture files into the empty folder `dir`.
fn fill(dir: &Path) {
    fs::write(dir.join("a.txt"), b"hello").unwrap();
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    let f = ZxFile { name: b"prog    ".to_vec(), typ: b'B', start: 10, length: 10, sectors: 1, line: None, body: vec![0; 256] };
    t.save(&f).unwrap();
    fs::write(dir.join("game.trd"), t.disk.to_bytes()).unwrap();
}

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap();
    app.active_mut().move_to(i);
}

/// The left panel inside `game.trd`, cursor on its file.
fn image_app(dir: &Path) -> App {
    let mut app = app_in(dir);
    go_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
    app.handle(Action::End).unwrap();
    app
}

fn term(w: u16, h: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(w, h)).unwrap()
}

fn draw(app: &App, t: &mut Terminal<TestBackend>) {
    t.draw(|f| app.draw(f)).unwrap();
}

fn row(t: &Terminal<TestBackend>, y: u16) -> String {
    let buf = t.backend().buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect()
}

/// Column of `s` in row `y`.
fn col_of(t: &Terminal<TestBackend>, y: u16, s: &str) -> u16 {
    let r = row(t, y);
    let byte = r.find(s).unwrap_or_else(|| panic!("{s} not in row {y}: {r}"));
    r[..byte].chars().count() as u16
}

/// Index of the item labelled `label` in menu `top`.
fn item(top: usize, label: &str) -> usize {
    menu::entries(top)
        .iter()
        .position(|e| e.cmd.is_some() && menu::label(e) == label)
        .unwrap_or_else(|| panic!("no {label} in menu {top}"))
}

/// Index of the item labelled `label` in the list of `top` as shown now.
fn vitem(app: &App, top: usize, label: &str) -> usize {
    menu::visible_entries(app, top)
        .iter()
        .position(|e| e.cmd.is_some() && menu::label(e) == label)
        .unwrap_or_else(|| panic!("no {label} shown in menu {top}"))
}

fn has_item(app: &App, top: usize, label: &str) -> bool {
    menu::visible_entries(app, top).iter().any(|e| e.cmd.is_some() && menu::label(e) == label)
}

fn menu_state(app: &App) -> MenuState {
    match &app.mode {
        Mode::Menu(s) => *s,
        m => panic!("not in the menu: {m:?}"),
    }
}

fn click(app: &mut App, col: u16, row: u16) {
    app.mouse(MouseEvent { kind: MouseKind::Click, col, row }).unwrap();
}

#[test]
fn f10_opens_and_esc_closes() {
    let d = fixture();
    let mut app = app_in(d.path());
    let cfg = app.cfg.clone();
    let mut r = KeyResolver::new();
    let now = Instant::now();
    let f10 = KeyEvent::from(crossterm::event::KeyCode::F(10));
    let a = r.feed(f10, &cfg, Ctx::from_mode(&app.mode), now).unwrap();
    app.handle(a).unwrap();
    // It opens on the active panel's menu.
    assert_eq!(menu_state(&app).top, LEFT);
    let mut t = term(80, 25);
    draw(&app, &mut t);
    let bar = row(&t, 0);
    for title in ["Left", "Files", "Commands", "Options", "Right"] {
        assert!(bar.contains(title), "{bar}");
    }
    // Esc closes; F10 closes too (below).
    let esc = KeyEvent::from(crossterm::event::KeyCode::Esc);
    let a = r.feed(esc, &cfg, Ctx::from_mode(&app.mode), now).unwrap();
    app.handle(a).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    draw(&app, &mut t);
    assert!(!row(&t, 0).contains("Commands"), "the bar shows only while open");
    // F10 closes the menu as it closes other windows; it never quits.
    app.handle(Action::Menu).unwrap();
    let a = r.feed(f10, &cfg, Ctx::from_mode(&app.mode), now).unwrap();
    app.handle(a).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(!app.quit);
    // The menu command (a key bound to Menu) closes it too.
    app.handle(Action::Menu).unwrap();
    app.handle(Action::Menu).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    // F9 is rename now, not the menu.
    let f9 = KeyEvent::from(crossterm::event::KeyCode::F(9));
    assert_eq!(r.feed(f9, &cfg, Ctx::Panel, now), Some(Action::RenameOnly));
    // From the right panel it opens on Right.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Menu).unwrap();
    assert_eq!(menu_state(&app).top, RIGHT);
}

#[test]
fn menu_keyboard_navigation() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::Menu).unwrap();
    assert_eq!(menu_state(&app), MenuState { top: LEFT, item: 0 });
    app.handle(Action::Right).unwrap();
    assert_eq!(menu_state(&app), MenuState { top: FILES, item: 0 });
    app.handle(Action::Left).unwrap();
    app.handle(Action::Left).unwrap();
    assert_eq!(menu_state(&app).top, RIGHT, "wraps");
    app.handle(Action::Right).unwrap();
    assert_eq!(menu_state(&app).top, LEFT);
    // Down skips separators; Up from the first wraps to the last.
    for _ in 0..4 {
        app.handle(Action::Down).unwrap();
    }
    assert_eq!(menu_state(&app).item, item(LEFT, "Info panel"));
    app.handle(Action::Home).unwrap();
    app.handle(Action::Up).unwrap();
    assert_eq!(menu_state(&app).item, item(LEFT, "Change drive"));
    app.handle(Action::Down).unwrap();
    assert_eq!(menu_state(&app).item, 0);
    // Enter runs the item and closes the menu: Brief on the left panel.
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.left.mode, PanelMode::Brief);
    // The Right menu acts on the right panel.
    app.handle(Action::Menu).unwrap();
    app.handle(Action::Left).unwrap();
    while menu_state(&app).item != item(RIGHT, "Size") {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.right.sort, SortMode::Size);
    assert_eq!(app.left.sort, SortMode::Ext);
    assert_eq!(app.focus, Side::Left);
}

#[test]
fn menu_hotkey_letters() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    // The hot letter is highlighted: `B` of Brief.
    let y = 2 + item(LEFT, "Brief") as u16;
    let x = col_of(&t, y, "Brief");
    let buf = t.backend().buffer();
    assert_ne!(buf[(x, y)].fg, buf[(x + 1, y)].fg, "hot letter not highlighted");
    // A letter runs its item: `w` is Wide, in either case.
    app.handle(Action::Char('W')).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.left.mode, PanelMode::Wide);
    // `m` in Files is Mark by mask; Options letters too.
    app.handle(Action::Menu).unwrap();
    app.handle(Action::Right).unwrap();
    app.handle(Action::Char('m')).unwrap();
    assert!(matches!(app.mode, Mode::Input(_)), "{:?}", app.mode);
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Menu).unwrap();
    for _ in 0..3 {
        app.handle(Action::Right).unwrap();
    }
    assert_eq!(menu_state(&app).top, OPTIONS);
    assert!(app.cfg.autosave);
    app.handle(Action::Char('t')).unwrap();
    assert!(!app.cfg.autosave);
    // An unknown letter does nothing.
    app.handle(Action::Menu).unwrap();
    app.handle(Action::Char('j')).unwrap();
    assert!(matches!(app.mode, Mode::Menu(_)));
}

/// What a command left behind, for comparing the menu with the key; the
/// fixture folder (the right panel's) reads `<dir>`.
fn snap(app: &App) -> String {
    let mode = match &app.mode {
        Mode::Viewer(v) => format!("viewer {}", v.title()),
        // The drive rows come from a background probe that may finish between
        // the two runs (C: alone, then C: and D:): compare the menu, not its rows.
        Mode::Drives(d) => format!("drives {:?}", d.side),
        m => format!("{m:?}"),
    };
    let panel = |s: Side| {
        let p = app.panel(s);
        let names: Vec<&str> = p.items.iter().map(|i| i.name.as_str()).collect();
        format!("{:?} {:?} {} {:?} {:?} {:?}", p.sort, p.mode, p.cursor, p.marked, names, app.view_of(s))
    };
    let text = format!(
        "{mode}\n{:?} {} {:?}\n{}\n{}\n{:?}",
        app.focus,
        app.quit,
        app.last_error,
        panel(Side::Left),
        panel(Side::Right),
        app.cfg.copy
    );
    let dir = app.right.pc_dir().display().to_string();
    text.replace(&dir.replace('\\', "\\\\"), "<dir>").replace(&dir, "<dir>")
}

/// Every item that shows a key does what that key does, on a PC panel and
/// in an image; a panel item does it to its own panel (the view items: in
/// the other panel, as Ctrl+Q/Ctrl+L show them in the inactive one).
#[test]
fn every_menu_item_matches_its_key() {
    let d = fixture();
    let setups: [fn(&Path) -> App; 2] = [
        |p| {
            let mut a = app_in(p);
            go_to(&mut a, "game.trd");
            a
        },
        image_app,
    ];
    let mut checked = 0;
    for setup in setups {
        for top in 0..5 {
            let base0 = setup(d.path());
            for (i, e) in menu::visible_entries(&base0, top).iter().enumerate() {
                let Some(cmd) = e.cmd else { continue };
                let base = setup(d.path());
                let Some(key) = menu::key_of(&base.cfg, cmd) else { continue };
                // A grey item does nothing; its key may report why.
                if !menu::enabled(&base, top, i) {
                    continue;
                }
                // A panel item shows on its panel; Left with the focus on the left.
                if let Cmd::Side(a) = cmd {
                    let view = matches!(a, Action::QuickView | Action::InfoPanel);
                    if (top == LEFT) == view {
                        continue;
                    }
                }
                // Fresh folders: F5 may copy, and Windows may still list a
                // removed file while something holds it.
                let d1 = fixture();
                let mut by_menu = setup(d1.path());
                by_menu.mode = Mode::Menu(MenuState { top, item: i });
                let _ = by_menu.handle(Action::Enter);
                let d2 = fixture();
                let mut by_key = setup(d2.path());
                let spec = KeySpec::parse(&key).unwrap_or_else(|| panic!("bad key {key}"));
                let ev = KeyEvent::new(spec.code, spec.mods);
                let a = KeyResolver::new().feed(ev, &by_key.cfg, Ctx::Panel, Instant::now()).unwrap();
                let _ = by_key.handle(a);
                assert_eq!(snap(&by_menu), snap(&by_key), "menu {top} item {} ({key})", menu::label(e));
                checked += 1;
            }
        }
    }
    assert!(checked >= 40, "{checked}");
}

#[test]
fn menu_shows_current_bindings() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.cfg.keys.remove("f3");
    app.cfg.keys.insert("alt+v".into(), Action::View);
    app.cfg.keys.remove("alt+l");
    let mut t = term(80, 25);
    app.handle(Action::Menu).unwrap();
    app.handle(Action::Right).unwrap();
    draw(&app, &mut t);
    let y = 2 + vitem(&app, FILES, "View") as u16;
    assert!(row(&t, y).contains(&zxsn::keymap::key_text("Alt+V")), "{}", row(&t, y));
    assert!(!row(&t, y).contains("F3 "));
    // An unbound command shows no key.
    let y = 2 + vitem(&app, FILES, "Disk label") as u16;
    assert!(!row(&t, y).contains(&zxsn::keymap::key_text("Alt+L")), "{}", row(&t, y));
    assert_eq!(menu::key_of(&app.cfg, Cmd::Run(Action::Label)), None);
    // The default keys.
    let cfg = zxsn::config::Config::default();
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::Delete)).as_deref(), Some("F8"));
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::NewImage)).as_deref(), Some(zxsn::keymap::key_text("F2").as_str()));
    // Exit shows Quit's key: Ctrl+X (before Alt+X), no F-key.
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::ForceQuit)).as_deref(), Some("Ctrl+X"));
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::Move)).as_deref(), Some("F6"));
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::RenameOnly)).as_deref(), Some("F9"));
    assert_eq!(menu::key_of(&cfg, Cmd::Side(Action::PanelMode(PanelMode::Brief))).as_deref(), Some(zxsn::keymap::key_text("Ctrl+1").as_str()));
    assert_eq!(menu::key_of(&cfg, Cmd::CopySettings), None);
}

#[test]
fn menu_checks_and_disabled_items() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::Menu).unwrap();
    let st = menu_state(&app);
    assert!(menu::checked(&app, st.top, item(LEFT, "Full")));
    assert!(menu::checked(&app, st.top, item(LEFT, "Extension")));
    assert!(!menu::checked(&app, st.top, item(LEFT, "Brief")));
    let mut t = term(80, 25);
    draw(&app, &mut t);
    let full = row(&t, 2 + item(LEFT, "Full") as u16);
    let brief = row(&t, 2 + item(LEFT, "Brief") as u16);
    assert!(full.contains('\u{221a}'), "{full}");
    assert!(!brief.contains('\u{221a}'), "{brief}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::PanelMode(PanelMode::Brief)).unwrap();
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    assert!(menu::checked(&app, LEFT, item(LEFT, "Brief")));
    assert!(menu::checked(&app, LEFT, item(LEFT, "Name")));
    assert!(menu::checked(&app, RIGHT, item(RIGHT, "Info panel")));
    assert!(!menu::checked(&app, LEFT, item(LEFT, "Info panel")));

    // On a PC panel (not on a TRD file) the TR-DOS commands are hidden.
    go_to(&mut app, "a.txt");
    assert!(!has_item(&app, FILES, "TRD: clean unused sectors"));
    assert!(!has_item(&app, FILES, "TRD: pack and truncate"));
    let list = menu::visible_entries(&app, FILES);
    assert!(list.first().is_some_and(|e| e.cmd.is_some()) && list.last().is_some_and(|e| e.cmd.is_some()));
    assert!(!list.windows(2).any(|w| w[0].cmd.is_none() && w[1].cmd.is_none()), "no doubled separators");
    assert!(!menu::enabled(&app, FILES, vitem(&app, FILES, "Disk label")));
    assert!(menu::enabled(&app, FILES, vitem(&app, FILES, "New image")));
    // The hot letter of a hidden item does nothing: `s` is not TRD: clean here.
    assert_eq!(menu::by_letter(&app, FILES, 's'), None);
    // On a TRD file they are shown and available.
    go_to(&mut app, "game.trd");
    let clean = vitem(&app, FILES, "TRD: clean unused sectors");
    assert!(menu::enabled(&app, FILES, clean));
    assert_eq!(menu::by_letter(&app, FILES, 's'), Some(clean));
    app.mode = Mode::Menu(MenuState { top: FILES, item: clean });
    draw(&app, &mut t);
    let y = 2 + clean as u16;
    assert!(row(&t, y).contains("TRD: clean unused sectors"));
    // The mouse hits the row of the filtered list.
    let pack = vitem(&app, FILES, "TRD: pack and truncate");
    let x = col_of(&t, 2 + pack as u16, "TRD: pack and truncate");
    click(&mut app, x, 2 + pack as u16);
    assert!(!matches!(app.mode, Mode::Menu(_)), "clicking a shown item runs it");

    // In a TR-DOS image: label and clean yes, new image and Hobeta no.
    let app = image_app(d.path());
    assert!(menu::enabled(&app, FILES, vitem(&app, FILES, "Disk label")));
    assert!(menu::enabled(&app, FILES, vitem(&app, FILES, "TRD: clean unused sectors")));
    assert!(!menu::enabled(&app, FILES, vitem(&app, FILES, "New image")));
    assert!(!menu::enabled(&app, FILES, vitem(&app, FILES, "Hobeta <-> raw")));
}

#[test]
fn menu_mouse_open_run_close() {
    let d = fixture();
    let mut app = app_in(d.path());
    let mut t = term(80, 25);
    draw(&app, &mut t);
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    // A title opens its list.
    let x = col_of(&t, 0, "Options");
    click(&mut app, x, 0);
    assert_eq!(menu_state(&app).top, OPTIONS);
    draw(&app, &mut t);
    // An item runs.
    let y = 2 + item(OPTIONS, "Auto save setup") as u16;
    let x = col_of(&t, y, "Auto save");
    click(&mut app, x, y);
    assert_eq!(app.mode, Mode::Normal);
    assert!(!app.cfg.autosave);
    // A click outside closes and does nothing else.
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    let cursor = app.left.cursor;
    click(&mut app, 70, 20);
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.focus, Side::Left);
    assert_eq!(app.left.cursor, cursor);
    // A grey item does nothing.
    go_to(&mut app, "a.txt");
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    click(&mut app, col_of(&t, 0, "Files"), 0);
    draw(&app, &mut t);
    let y = 2 + vitem(&app, FILES, "Disk label") as u16;
    click(&mut app, col_of(&t, y, "Disk label"), y);
    assert!(matches!(app.mode, Mode::Menu(_)));
    // The view items of the Right menu: the right panel shows the left one.
    click(&mut app, col_of(&t, 0, "Right"), 0);
    draw(&app, &mut t);
    let y = 2 + item(RIGHT, "Quick view") as u16;
    click(&mut app, col_of(&t, y, "Quick view"), y);
    assert_eq!(app.view_of(Side::Right), PanelView::QuickView);
    assert_eq!(app.focus, Side::Left);
}

/// The list of the right-hand title stays on the screen at 80x25, also
/// when a long key name makes it wider than the space to its right.
#[test]
fn menu_fits_at_80x25() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.cfg.keys.remove("ctrl+r");
    app.cfg.keys.insert("alt+ctrl+shift+backspace".into(), Action::Reread);
    let area = Rect::new(0, 0, 80, 25);
    let mut t = term(80, 25);
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    let st = menu_state(&app);
    assert_eq!(st.top, RIGHT);
    let g = menu::geometry(&app, st, area);
    assert!(g.frame.right() <= 80 && g.frame.bottom() <= 25, "{:?}", g.frame);
    assert!(g.frame.x < g.tops[RIGHT].x, "shifted left: {:?}", g.frame);
    let y = 2 + item(RIGHT, "Re-read") as u16;
    assert!(row(&t, y).contains(&zxsn::keymap::key_text("Alt+Ctrl+Shift+Backspace")), "{}", row(&t, y));
    // Every list fits, and the hit areas are what is drawn.
    for top in 0..5 {
        app.mode = Mode::Menu(MenuState { top, item: 0 });
        draw(&app, &mut t);
        let g = menu::geometry(&app, MenuState { top, item: 0 }, area);
        assert!(g.frame.right() <= 80 && g.frame.bottom() <= 25);
        let first = menu::label(&menu::entries(top)[0]);
        assert!(row(&t, g.rows[0].y).contains(first.as_str()));
        assert!(g.rows[0].x > g.frame.x && g.rows[0].right() < g.frame.right());
    }
    // Wider screens and a too small one do not panic.
    for (w, h) in [(200, 60), (79, 24), (20, 5)] {
        let mut t = term(w, h);
        draw(&app, &mut t);
        click(&mut app, 1, 1);
        app.mode = Mode::Menu(MenuState { top: RIGHT, item: 0 });
    }
}

#[test]
fn options_change_copy_cfg() {
    let d = fixture();
    let mut app = app_in(d.path());
    let run = |app: &mut App, label: &str| {
        app.mode = Mode::Menu(MenuState { top: OPTIONS, item: item(OPTIONS, label) });
        app.handle(Action::Enter)
    };
    // Defaults: Hobeta naming on, auto-move off, address 32768.
    assert_eq!((app.cfg.copy.no_hob_naming, app.cfg.copy.auto_move, app.cfg.copy.hobeta_start_addr), (1, false, 32768));
    run(&mut app, "Copy settings...").unwrap();
    let Mode::Dialog(dlg) = &app.mode else { panic!("{:?}", app.mode) };
    assert_eq!(dlg.values(), ["0", "1", "32768"].map(String::from).to_vec());
    // Space toggles the box under the cursor (the first: auto-move), Down moves on.
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Down).unwrap();
    for c in "24576".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!((app.cfg.copy.no_hob_naming, app.cfg.copy.auto_move, app.cfg.copy.hobeta_start_addr), (0, true, 24576));
    // The dialog shows the new state; Esc changes nothing.
    run(&mut app, "Copy settings...").unwrap();
    let Mode::Dialog(dlg) = &app.mode else { panic!("{:?}", app.mode) };
    assert_eq!(dlg.values(), ["1", "0", "24576"].map(String::from).to_vec());
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert!(app.cfg.copy.auto_move);
    // Out of range: an error, nothing changes (not even the boxes).
    run(&mut app, "Copy settings...").unwrap();
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    for c in "70000".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    assert!(app.handle(Action::Enter).is_err());
    assert_eq!((app.cfg.copy.no_hob_naming, app.cfg.copy.auto_move, app.cfg.copy.hobeta_start_addr), (0, true, 24576));
    assert!(app.last_error.is_some());
}

/// The window sends a double click as a Click then a DoubleClick: the
/// Click runs the item and closes the menu, the DoubleClick that follows
/// does not open the row (here `..`) now under the pointer.
#[test]
fn menu_double_click_runs_once() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fill(&sub);
    let mut app = app_in(&sub);
    let mut t = term(80, 25);
    go_to(&mut app, "a.txt");
    app.handle(Action::Mark).unwrap();
    app.handle(Action::End).unwrap();
    let (source, cursor, marked) = (pc_dir(&app.left), app.left.cursor, app.left.marked.clone());
    app.handle(Action::Menu).unwrap();
    draw(&app, &mut t);
    let y = 2 + item(LEFT, "Brief") as u16;
    let x = col_of(&t, y, "Brief");
    assert_eq!(y, 2, "the item lies over `..`");
    click(&mut app, x, y);
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.left.mode, PanelMode::Brief);
    draw(&app, &mut t);
    app.mouse(MouseEvent { kind: MouseKind::DoubleClick, col: x, row: y }).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(pc_dir(&app.left), source);
    assert_eq!(app.left.cursor, cursor);
    assert_eq!(app.left.marked, marked);
    // Only the one DoubleClick right after is swallowed.
    app.mouse(MouseEvent { kind: MouseKind::DoubleClick, col: x, row: y }).unwrap();
    assert_ne!(pc_dir(&app.left), source, "a later double click opens `..`");
}

/// The folder a PC panel shows; `None` for any other source.
fn pc_dir(p: &zxsn::panel::Panel) -> Option<std::path::PathBuf> {
    match &p.source {
        PanelSource::Pc { dir } => Some(dir.clone()),
        _ => None,
    }
}

/// Plain Esc cancels whatever the key table says, so the menu never shows
/// it as an item's key; plain F10 is a key of the table now and is shown.
#[test]
fn menu_never_shows_plain_esc() {
    let (cfg, msg) = zxsn::config::Config::parse("[keys]\n\"f5\" = \"View\"\n\"esc\" = \"Copy\"\n");
    assert_eq!(msg, None);
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::Copy)), None);
    let (cfg, _) = zxsn::config::Config::parse("[keys]\n\"f5\" = \"View\"\n\"f10\" = \"Copy\"\n\"alt+f10\" = \"Copy\"\n");
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::Copy)).as_deref(), Some("F10"));
    // Exit follows Quit: a config that puts Quit on F10 shows F10.
    let (cfg, _) = zxsn::config::Config::parse("[keys]\n\"f10\" = \"Quit\"\n");
    assert_eq!(menu::key_of(&cfg, Cmd::Run(Action::ForceQuit)).as_deref(), Some("F10"));
}

fn screen(t: &Terminal<TestBackend>) -> String {
    (0..t.backend().buffer().area.height).map(|y| row(t, y)).collect::<Vec<_>>().join("\n")
}

#[test]
fn files_menu_names_f7_by_the_panel() {
    let d = fixture();
    let mut t = term(80, 25);
    let mut pc = app_in(d.path());
    pc.mode = Mode::Menu(MenuState { top: FILES, item: 0 });
    draw(&pc, &mut t);
    let s = screen(&t);
    assert!(s.contains("Make folder") && !s.contains("Move files together"), "{s}");
    let mut img = image_app(d.path());
    img.mode = Mode::Menu(MenuState { top: FILES, item: 0 });
    draw(&img, &mut t);
    let s = screen(&t);
    assert!(s.contains("Move files together") && !s.contains("Make folder"), "{s}");
}

#[test]
fn copy_settings_dialog_draws_boxes_and_a_click_toggles() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.mode = Mode::Dialog(zxsn::dialog::copy_settings(true, false, 32768));
    let mut t = term(80, 25);
    draw(&app, &mut t);
    let s = screen(&t);
    assert!(s.contains("[ ] Auto-move after delete") && s.contains("[x] Hobeta naming of pieces"), "{s}");
    let y = (0..25).find(|&y| row(&t, y).contains("Auto-move")).unwrap();
    let x = col_of(&t, y, "Auto-move");
    click(&mut app, x, y);
    draw(&app, &mut t);
    assert!(screen(&t).contains("[x] Auto-move after delete"));
    app.handle(Action::Enter).unwrap();
    assert!(app.cfg.copy.auto_move);
}
