use std::fs;
use std::path::Path;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Mods};
use zxsn::config::Config;
use zxsn::dialog::Dialog;
use zxsn::keybar;
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::{PanelMode, PanelSource};
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};

fn key(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, mods)
}

fn plain(code: KeyCode) -> KeyEvent {
    key(code, KeyModifiers::NONE)
}

fn ctrl_q() -> KeyEvent {
    key(KeyCode::Char('q'), KeyModifiers::CONTROL)
}

/// A folder with a text file and a TRD image.
fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"hello").unwrap();
    let t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    fs::write(d.path().join("game.trd"), t.disk.to_bytes()).unwrap();
    d
}

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap();
    app.active_mut().move_to(i);
}

fn row(t: &Terminal<TestBackend>, y: u16) -> String {
    let buf = t.backend().buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect()
}

fn term(w: u16, h: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(w, h)).unwrap()
}

/// Column of `s` in row `y`.
fn col_of(t: &Terminal<TestBackend>, y: u16, s: &str) -> u16 {
    let r = row(t, y);
    let byte = r.find(s).unwrap_or_else(|| panic!("{s} not in row {y}: {r}"));
    r[..byte].chars().count() as u16
}

fn click(app: &mut App, col: u16, row: u16) {
    app.mouse(MouseEvent { kind: MouseKind::Click, col, row }).unwrap();
}

fn labels_of(cfg: &Config, src: &PanelSource, layer: Mods) -> Vec<String> {
    keybar::labels(cfg, src, layer).iter().map(|l| l.clone().unwrap_or_default()).collect()
}

fn image_app(dir: &Path) -> App {
    let mut app = app_in(dir);
    go_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Image { .. }));
    app
}

#[test]
fn f10_opens_menu_f9_renames() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::Panel, t), Some(Action::Menu));
    assert_eq!(r.feed(plain(KeyCode::F(9)), &cfg, Ctx::Panel, t), Some(Action::RenameOnly));
    assert_eq!(r.feed(plain(KeyCode::F(6)), &cfg, Ctx::Panel, t), Some(Action::Move));
    assert_eq!(r.feed(key(KeyCode::F(6), KeyModifiers::SHIFT), &cfg, Ctx::Panel, t), None, "rename is on F9 now");
    // Esc 0 is F10, Esc 9 is F9.
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Char('0')), &cfg, Ctx::Panel, t), Some(Action::Menu));
    r.feed(plain(KeyCode::Esc), &cfg, Ctx::Panel, t);
    assert_eq!(r.feed(plain(KeyCode::Char('9')), &cfg, Ctx::Panel, t), Some(Action::RenameOnly));
    // F10 with the focus in a quick view is the menu as well.
    assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::View, t), Some(Action::Menu));
    // It opens the menu and does not quit.
    let d = fixture();
    let mut app = app_in(d.path());
    let a = r.feed(plain(KeyCode::F(10)), &cfg, Ctx::from_mode(&app.mode), t).unwrap();
    app.handle(a).unwrap();
    assert!(matches!(app.mode, Mode::Menu(_)), "{:?}", app.mode);
    assert!(!app.quit);
}

#[test]
fn f2_new_image_alt_l_label() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(key(KeyCode::F(2), KeyModifiers::NONE), &cfg, Ctx::Panel, t), Some(Action::NewImage));
    assert_eq!(r.feed(key(KeyCode::F(4), KeyModifiers::SHIFT), &cfg, Ctx::Panel, t), None);
    assert_eq!(r.feed(key(KeyCode::Char('l'), KeyModifiers::ALT), &cfg, Ctx::Panel, t), Some(Action::Label));
    for (i, m) in [PanelMode::Brief, PanelMode::Medium, PanelMode::Full, PanelMode::Wide].into_iter().enumerate() {
        let c = char::from(b'1' + i as u8);
        assert_eq!(r.feed(key(KeyCode::Char(c), KeyModifiers::CONTROL), &cfg, Ctx::Panel, t), Some(Action::PanelMode(m)));
    }
    assert_eq!(r.feed(key(KeyCode::Char('l'), KeyModifiers::CONTROL), &cfg, Ctx::Panel, t), Some(Action::InfoPanel));
    // The old config name still works.
    let (cfg2, msg) = Config::parse("[keys]\nf2 = \"NewTrd\"\n");
    assert!(msg.is_none());
    assert_eq!(cfg2.keys["f2"], Action::NewImage);

    let d = fixture();
    let mut app = app_in(d.path());
    // A new image on the PC: the format first, then the name.
    app.handle(Action::NewImage).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { .. })));
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { fields, .. }) if fields.len() == 1));
    app.handle(Action::Cancel).unwrap();
    // The label is for images only; on the PC it no longer makes an image.
    assert!(app.handle(Action::Label).is_err());
    assert_eq!(app.mode, Mode::Normal);
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "game.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Label).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { fields, .. }) if fields.len() == 1));
}

#[test]
fn f10_no_longer_quits_ctrl_x_does() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_ne!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::Panel, t), Some(Action::Quit));
    assert_ne!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::Panel, t), Some(Action::ForceQuit));
    assert!(!cfg.keys.values().any(|a| *a == Action::ForceQuit));
    assert!(!cfg.keys.iter().any(|(k, a)| *a == Action::Quit && k.contains("f10")), "no F-key quits");
    assert_eq!(r.feed(key(KeyCode::Char('x'), KeyModifiers::CONTROL), &cfg, Ctx::Panel, t), Some(Action::Quit));
    assert_eq!(r.feed(key(KeyCode::Char('x'), KeyModifiers::ALT), &cfg, Ctx::Panel, t), Some(Action::Quit));
    // F10 is a key of the table now: a config may put another command on it.
    let (remapped, _) = Config::parse("[keys]\nf10 = \"Copy\"\n");
    assert_eq!(r.feed(plain(KeyCode::F(10)), &remapped, Ctx::Panel, t), Some(Action::Copy));
    // Ctrl+X through the app: out of the program; F10: the menu, still in.
    let d = fixture();
    let mut app = app_in(d.path());
    let a = r.feed(plain(KeyCode::F(10)), &cfg, Ctx::from_mode(&app.mode), t).unwrap();
    app.handle(a).unwrap();
    assert!(!app.quit);
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let a = r.feed(key(KeyCode::Char('x'), KeyModifiers::CONTROL), &cfg, Ctx::from_mode(&app.mode), t).unwrap();
    app.handle(a).unwrap();
    assert!(app.quit);
}

#[test]
fn f10_closes_viewer_and_dialog_as_before() {
    let (cfg, _) = Config::parse("[keys]\nf10 = \"Copy\"\n");
    let d = fixture();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    let mut f10 = |app: &mut App| {
        let a = r.feed(plain(KeyCode::F(10)), &cfg, Ctx::from_mode(&app.mode), t).unwrap();
        app.handle(a).unwrap();
    };
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    f10(&mut app);
    assert_eq!(app.mode, Mode::Normal);
    assert!(!app.quit);
    app.handle(Action::Delete).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    f10(&mut app);
    assert_eq!(app.mode, Mode::Normal);
    app.handle(Action::Help).unwrap();
    f10(&mut app);
    assert_eq!(app.mode, Mode::Normal);
    app.handle(Action::LocalFind).unwrap();
    f10(&mut app);
    assert_eq!(app.mode, Mode::Normal);
    assert!(!app.quit);
    assert!(fs::metadata(d.path().join("a.txt")).is_ok());
    // From the panels: the key of the table (here Copy), not out of the program.
    assert_eq!(r.feed(plain(KeyCode::F(10)), &cfg, Ctx::from_mode(&app.mode), t), Some(Action::Copy));
}

#[test]
fn ctrl_q_is_quick_view() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    assert_eq!(r.feed(ctrl_q(), &cfg, Ctx::Panel, t), Some(Action::QuickView));
    let (cfg, _) = Config::parse("[keys]\n\"ctrl+q\" = \"Help\"\n");
    assert_eq!(r.feed(ctrl_q(), &cfg, Ctx::Panel, t), Some(Action::Help));
    let d = fixture();
    let mut app = app_in(d.path());
    app.handle(Action::QuickView).unwrap();
    app.handle(Action::InfoPanel).unwrap();
    app.handle(Action::PanelMode(PanelMode::Brief)).unwrap();
    assert!(!app.quit);
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn ctrl_q_in_modal_is_harmless() {
    let cfg = Config::default();
    let d = fixture();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    let opens: [fn(&mut App); 4] = [
        |a| a.handle(Action::View).unwrap(),
        |a| a.handle(Action::Delete).unwrap(),
        |a| a.handle(Action::Help).unwrap(),
        |a| a.handle(Action::LocalFind).unwrap(),
    ];
    for open in opens {
        open(&mut app);
        let before = app.mode.clone();
        assert_ne!(before, Mode::Normal);
        if let Some(a) = r.feed(ctrl_q(), &cfg, Ctx::from_mode(&app.mode), t) {
            app.handle(a).unwrap();
        }
        assert_eq!(app.mode, before);
        assert!(!app.quit);
        app.handle(Action::Cancel).unwrap();
        assert_eq!(app.mode, Mode::Normal);
    }
    assert!(fs::metadata(d.path().join("a.txt")).is_ok());
}

#[test]
fn keybar_labels_default() {
    let d = fixture();
    let cfg = Config::default();
    let app = app_in(d.path());
    let pc = &app.active().source;
    let l = labels_of(&cfg, pc, Mods::None);
    let want = ["Help", "NewImg", "View", "Edit", "Copy", "Move", "MkFold", "Delete", "Rename", "Menu", "", ""];
    assert_eq!(l, want);
    assert!(!l.iter().any(|s| s == "Quit"), "no F-key quits");
    let img_app = image_app(d.path());
    let img = labels_of(&cfg, &img_app.active().source, Mods::None);
    assert_eq!(img[5], "Move");
    // F7 in an image packs the files together: not a second "Move".
    assert_eq!(img[6], "Pack");
    assert_eq!(img[8], "Rename");
    assert_eq!(img[9], "Menu");
}

#[test]
fn keybar_layers() {
    let d = fixture();
    let cfg = Config::default();
    let app = app_in(d.path());
    let pc = &app.active().source;
    let alt = labels_of(&cfg, pc, Mods::Alt);
    assert_eq!((alt[2].as_str(), alt[6].as_str()), ("AsText", "Find"));
    let shift = labels_of(&cfg, pc, Mods::Shift);
    assert_eq!(shift[3], "", "the new image is on F2 now");
    assert_eq!(shift[5], "", "rename is on F9 now");
    let ctrl = labels_of(&cfg, pc, Mods::Ctrl);
    assert_eq!(&ctrl[2..6], ["Name", "Ext", "Size", "Unsort"]);
    assert_eq!(ctrl[9], "");
}

#[test]
fn keybar_follows_remap() {
    let d = fixture();
    let (cfg, _) = Config::parse("[keys]\nf2 = \"View\"\nf10 = \"Copy\"\n");
    let app = app_in(d.path());
    let pc = &app.active().source;
    let l = labels_of(&cfg, pc, Mods::None);
    assert_eq!(l[1], "View");
    // F10 is a key of the table like the others.
    assert_eq!(l[9], "Copy");
}

#[test]
fn keybar_click_runs_action() {
    let d = fixture();
    let mut app = app_in(d.path());
    go_to(&mut app, "a.txt");
    let mut t = term(80, 25);
    t.draw(|f| app.draw(f)).unwrap();
    let r = row(&t, 24);
    assert!(r.starts_with("1Help"), "{r}");
    for s in ["3View", "5Copy", "6Move", "7MkFold", "8Delete", "9Rename", "10Menu"] {
        assert!(r.contains(s), "{s} not in {r}");
    }
    // The whole slot is the button: the digit and the label.
    click(&mut app, col_of(&t, 24, "8Delete"), 24);
    assert!(matches!(app.mode, Mode::Dialog(Dialog::Confirm { .. })));
    app.handle(Action::Cancel).unwrap();
    // Remapped keys run their new command.
    app.cfg.keys.insert("f3".into(), Action::Help);
    t.draw(|f| app.draw(f)).unwrap();
    click(&mut app, col_of(&t, 24, "3Help") + 2, 24);
    assert!(matches!(app.mode, Mode::Help(_)));
    app.handle(Action::Cancel).unwrap();
    // F2 is a new image.
    t.draw(|f| app.draw(f)).unwrap();
    click(&mut app, col_of(&t, 24, "2NewImg") + 1, 24);
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { .. })));
    app.handle(Action::Cancel).unwrap();
    app.set_modifiers(Mods::None);
    // F10 opens the menu and does not quit.
    t.draw(|f| app.draw(f)).unwrap();
    click(&mut app, col_of(&t, 24, "10Menu") + 3, 24);
    assert!(matches!(app.mode, Mode::Menu(_)), "{:?}", app.mode);
    assert!(!app.quit);
    app.handle(Action::Cancel).unwrap();
    // Remapped, it runs its new command.
    app.cfg.keys.insert("f10".into(), Action::Help);
    t.draw(|f| app.draw(f)).unwrap();
    click(&mut app, col_of(&t, 24, "10Help") + 3, 24);
    assert!(matches!(app.mode, Mode::Help(_)));
    assert!(!app.quit);
}

#[test]
fn keybar_hit_covers_all_slots() {
    for w in [80u16, 81, 100, 200] {
        let area = Rect::new(0, 24, w, 1);
        let mut seen = Vec::new();
        for col in 0..w {
            let k = keybar::hit(area, col, Mods::None).unwrap();
            if seen.last() != Some(&k) {
                seen.push(k);
            }
        }
        let want: Vec<String> = (1..=12).map(|n| format!("f{n}")).collect();
        assert_eq!(seen, want, "width {w}");
        assert_eq!(keybar::hit(area, w, Mods::None), None);
        assert_eq!(keybar::hit(area, 0, Mods::Shift).as_deref(), Some("shift+f1"));
        assert_eq!(keybar::hit(area, w - 1, Mods::Ctrl).as_deref(), Some("ctrl+f12"));
    }
}

#[test]
fn keybar_shows_a_note_in_place() {
    let d = fixture();
    let mut app = app_in(d.path());
    app.last_error = Some("Cancelled: copied 1 of 2".into());
    let mut t = term(80, 25);
    t.draw(|f| app.draw(f)).unwrap();
    let r = row(&t, 24);
    assert!(r.starts_with("Cancelled: copied 1 of 2"), "{r}");
    assert!(!r.contains("Help"));
    // A click only clears the message.
    click(&mut app, 0, 24);
    assert!(app.last_error.is_none());
    assert_eq!(app.mode, Mode::Normal);
    t.draw(|f| app.draw(f)).unwrap();
    assert!(row(&t, 24).starts_with("1Help"));
}

#[test]
fn keybar_renders_without_panic() {
    let d = fixture();
    let mut app = app_in(d.path());
    for layer in [Mods::None, Mods::Shift, Mods::Alt, Mods::Ctrl] {
        app.set_modifiers(layer);
        for (w, h) in [(80, 25), (200, 60), (79, 24), (1, 1), (0, 0)] {
            let mut t = term(w, h);
            t.draw(|f| app.draw(f)).unwrap();
        }
        let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 5, 1));
        let labels = keybar::labels(&app.cfg, &app.active().source, layer);
        keybar::draw(&mut buf, Rect::new(0, 0, 5, 1), &labels, None);
        keybar::draw(&mut buf, Rect::new(0, 0, 0, 1), &labels, Some("err"));
    }
    let mut t = term(200, 60);
    t.draw(|f| app.draw(f)).unwrap();
    assert!(row(&t, 59).contains("12"));
}

/// A zip archive and find results are read-only: the commands they cannot
/// run leave their slots blank.
#[test]
fn read_only_panels_blank_unavailable_keys() {
    let cfg = Config::default();
    let zip = PanelSource::Zip { zip: "x.zip".into(), dir: String::new() };
    let found = PanelSource::Found { root: ".".into(), mask: "*.*".into(), note: String::new() };
    for src in [&zip, &found] {
        let l = labels_of(&cfg, src, Mods::None);
        assert_eq!(&l[..10], ["Help", "", "View", "", "Copy", "", "", "", "", "Menu"]);
        assert_eq!(l[1], "", "no new image");
        assert_eq!(labels_of(&cfg, src, Mods::Alt)[4], "Raw");
    }
    assert_eq!(labels_of(&cfg, &zip, Mods::Alt)[6], "", "no find inside a zip");
    assert_eq!(labels_of(&cfg, &found, Mods::Alt)[6], "Find");
    // A PC folder keeps them all.
    let pc = PanelSource::Pc { dir: ".".into() };
    let l = labels_of(&cfg, &pc, Mods::None);
    assert_eq!(&l[3..10], ["Edit", "Copy", "Move", "MkFold", "Delete", "Rename", "Menu"]);
}
