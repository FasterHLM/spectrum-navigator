//! Options > Colors: keys and mouse in the dialog, applying a colour, schemes,
//! and the `[colors]` section of sn.toml.

use std::fs;
use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::colors::{ColorsDlg, Focus, Sub};
use zxsn::config::{Colors, Config};
use zxsn::menu;
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::theme::{self, dos, El, Pair, Scheme};

fn app_in(dir: &Path) -> App {
    let mut app = App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap();
    app.config = Some(zxsn::cfgloc::ConfigLoc::at(dir.join("sn.toml")));
    app
}

fn frame(app: &App) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    t.backend().buffer().clone()
}

fn dlg(app: &App) -> ColorsDlg {
    match &app.mode {
        Mode::Colors(d) => *d,
        m => panic!("not the Colors dialog: {m:?}"),
    }
}

fn screen_text(b: &Buffer) -> String {
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect()
}

#[test]
fn options_menu_has_colors_and_save_setup() {
    let t = tempfile::tempdir().unwrap();
    let app = app_in(t.path());
    let labels: Vec<String> = menu::entries(3).iter().map(menu::label).collect();
    assert!(labels.contains(&"Colors...".to_string()) && labels.contains(&"Auto save setup".to_string()), "{labels:?}");
    let save = menu::entries(3).iter().find(|e| menu::label(e) == "Save setup").unwrap();
    assert_eq!(menu::key_of(&app.cfg, save.cmd.unwrap()).as_deref(), Some("Shift+F9"));
}

#[test]
fn keys_pick_a_colour_and_it_is_applied_and_saved() {
    let t = tempfile::tempdir().unwrap();
    let mut app = app_in(t.path());
    app.handle(Action::Colors).unwrap();
    assert!(screen_text(&frame(&app)).contains("Info/Quick view"));
    // Panel > Normal text: the window starts at its colours (light cyan on blue).
    app.handle(Action::Enter).unwrap();
    assert_eq!(dlg(&app).sub, Some(Sub::Elements { group: 0, focus: 0 }));
    app.handle(Action::Enter).unwrap();
    let p = dlg(&app).pick.unwrap();
    assert_eq!((p.el, p.pair, p.focus), (El::PanelText, Pair::new(11, 1), Focus::Fg));
    assert!(screen_text(&frame(&app)).contains("Panel: Normal text"));
    // Text: one left (light green); Tab, background: one down (magenta).
    app.handle(Action::Left).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Down).unwrap();
    assert_eq!(dlg(&app).pick.unwrap().pair, Pair::new(10, 5));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.cfg.colors.get(El::PanelText), Pair::new(10, 5));
    assert_eq!(dlg(&app).pick, None, "back in the list");
    // Esc twice: out of the dialog; the panels are drawn in the new colour.
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let b = frame(&app);
    assert_eq!(b[(45, 12)].bg, dos(5), "{}", screen_text(&b));
    let text = fs::read_to_string(t.path().join("sn.toml")).unwrap();
    assert!(text.contains("[colors]\nscheme = \"sn\"\npanel_text = \"lightgreen on magenta\"\n"), "{text}");
    let (back, msg) = Config::parse(&text);
    assert_eq!((msg, back.colors), (None, app.cfg.colors.clone()));
}

#[test]
fn cancel_keeps_the_colour() {
    let t = tempfile::tempdir().unwrap();
    let mut app = app_in(t.path());
    app.handle(Action::Colors).unwrap();
    app.handle(Action::Char('m')).unwrap();
    assert_eq!(dlg(&app).top, 2, "a letter goes to the group");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Enter).unwrap();
    app.handle(Action::End).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.cfg.colors, Colors::default());
    // Tab to Cancel, Enter: the same.
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..3 {
        app.handle(Action::Tab).unwrap();
    }
    assert_eq!(dlg(&app).pick.unwrap().focus, Focus::Cancel);
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.cfg.colors, Colors::default());
    assert!(!t.path().join("sn.toml").exists());
}

#[test]
fn schemes_switch_all_colours() {
    let t = tempfile::tempdir().unwrap();
    let mut app = app_in(t.path());
    app.cfg.colors.set(El::PanelText, Pair::new(0, 0));
    app.handle(Action::Colors).unwrap();
    // Up from the first group: Schemes, the last row.
    app.handle(Action::Up).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(dlg(&app).sub, Some(Sub::Schemes { focus: 0 }));
    app.handle(Action::Down).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.cfg.colors, Colors::of(Scheme::Far));
    let _ = frame(&app);
    assert_eq!(theme::palette(), Scheme::Far.palette(), "drawn in the FAR colours");
    assert_eq!(theme::menu_text(), Pair::new(15, 3).style());
    let text = fs::read_to_string(t.path().join("sn.toml")).unwrap();
    assert!(text.contains("scheme = \"far\"") && !text.contains("panel_text"), "{text}");
    assert!(screen_text(&frame(&app)).contains("\u{221a} FAR (blue)"));
    // Black, then back to SN.
    app.handle(Action::Down).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.cfg.colors.get(El::PanelText), Pair::new(7, 0));
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.cfg.colors, Colors::default());
}

#[test]
fn mouse_opens_groups_picks_swatches_and_closes() {
    let t = tempfile::tempdir().unwrap();
    let mut app = app_in(t.path());
    let area = Rect::new(0, 0, 80, 25);
    let _ = frame(&app);
    app.handle(Action::Colors).unwrap();
    let click = |app: &mut App, x: u16, y: u16, kind: MouseKind| {
        let _ = frame(app);
        app.mouse(MouseEvent { kind, col: x, row: y }).unwrap();
    };
    // A click on Dialog opens its colours; one on List cursor opens the window.
    let g = dlg(&app).geometry(area);
    click(&mut app, g.top.rows[1].x + 2, g.top.rows[1].y, MouseKind::Click);
    assert_eq!(dlg(&app).sub, Some(Sub::Elements { group: 1, focus: 0 }));
    let g = dlg(&app).geometry(area);
    let row = g.sub.unwrap().rows[4];
    click(&mut app, row.x + 1, row.y, MouseKind::Click);
    assert_eq!(dlg(&app).pick.unwrap().el, El::DialogListCursor);
    // A text swatch, then a double click on a background swatch: OK.
    let pg = dlg(&app).geometry(area).pick.unwrap();
    click(&mut app, pg.fg[14].x + 1, pg.fg[14].y, MouseKind::Click);
    assert_eq!(dlg(&app).pick.unwrap().pair.fg, 14);
    click(&mut app, pg.bg[4].x, pg.bg[4].y, MouseKind::DoubleClick);
    assert_eq!(app.cfg.colors.get(El::DialogListCursor), Pair::new(14, 4));
    assert_eq!(dlg(&app).pick, None);
    // The wheel moves in the list; a click outside goes back, and again closes.
    click(&mut app, 0, 0, MouseKind::Wheel(-1));
    assert_eq!(dlg(&app).sub, Some(Sub::Elements { group: 1, focus: 0 }), "round the list");
    click(&mut app, 79, 24, MouseKind::Click);
    assert_eq!(dlg(&app).sub, None);
    click(&mut app, 79, 24, MouseKind::Click);
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn colors_section_errors_are_reported_and_skipped() {
    let text = "[colors]\nscheme = \"pink\"\npanel_text = \"green on nothing\"\nmenu_text = \"White on Blue\"\nfoo = \"red on blue\"\ndialog_text = 3\nkeybar_label = \"light grey on 4\"\n";
    let (cfg, msg) = Config::parse(text);
    assert_eq!(
        msg.as_deref(),
        Some("config: ignored unknown setting \"colors.foo\"; invalid colors.scheme, colors.dialog_text, colors.panel_text")
    );
    assert_eq!(cfg.colors.scheme, Scheme::Sn);
    assert_eq!(cfg.colors.get(El::MenuText), Pair::new(15, 1));
    assert_eq!(cfg.colors.get(El::KeybarLabel), Pair::new(7, 4));
    assert_eq!(cfg.colors.get(El::PanelText), Scheme::Sn.palette()[El::PanelText as usize]);
    // A scheme with a colour over it.
    let (cfg, msg) = Config::parse("[colors]\nscheme = \"Black\"\nmenu_text = \"0 on 15\"\n");
    assert_eq!(msg, None);
    assert_eq!(cfg.colors.scheme, Scheme::Black);
    assert_eq!(cfg.colors.changed().collect::<Vec<_>>(), [(El::MenuText, Pair::new(0, 15))]);
}

