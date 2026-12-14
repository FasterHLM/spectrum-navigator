//! The error window: a failed command's message on red with `[ OK ]`; notes stay in the
//! status line.

use std::path::Path;

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App};
use zxsn::errbox::{self, geometry, wrap};
use zxsn::keymap::Ctx;
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::theme::{self, dos, El, Scheme};

fn app_in(dir: &Path) -> App {
    App::new(dir.to_path_buf(), dir.to_path_buf()).unwrap()
}

fn frame(app: &App) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    t.backend().buffer().clone()
}

fn screen(b: &Buffer) -> String {
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect()
}

const MSG: &str = "I/O error: SD image is corrupt (too many reads)";

#[test]
fn a_failure_opens_the_window_and_enter_esc_space_close_it() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    std::fs::write(d.path().join("a.txt"), b"x").unwrap();
    let mut app = app_in(d.path());
    app.last_error = Some(MSG.into());
    let b = frame(&app);
    let s = screen(&b);
    assert!(s.contains(" Error ") && s.contains(MSG) && s.contains("[ OK ]"), "{s}");
    // Not in the status line.
    assert!(!s.lines().last().unwrap().contains("I/O error"));
    // Red background, white text, a yellow title.
    let g = geometry(MSG, b.area);
    let inside = &b[(g.frame.x + 1, g.frame.y + 1)];
    assert_eq!((inside.bg, inside.fg), (dos(4), dos(15)));
    let title_x = s.lines().nth(g.frame.y as usize).unwrap().chars().position(|c| c == 'E').unwrap() as u16;
    assert_eq!(b[(title_x, g.frame.y)].fg, dos(14));
    assert_eq!(Ctx::of(&app), Ctx::Modal);
    // Enter, Esc, Space only close it: Enter opens nothing (the cursor is on `..`).
    let here = app.left.pc_dir();
    for close in [Action::Enter, Action::Cancel, Action::Char(' ')] {
        app.last_error = Some(MSG.into());
        app.handle(close).unwrap();
        assert_eq!(app.error_window(), None, "{close:?}");
        assert_eq!(app.left.pc_dir(), here);
    }
    assert_eq!(Ctx::of(&app), Ctx::Panel);
    // Another key does nothing: the window stays, the panel too (as in FAR).
    app.last_error = Some(MSG.into());
    let cursor = app.left.cursor;
    for a in [Action::Down, Action::Delete, Action::Char('x'), Action::Tab] {
        assert!(app.error_key(a), "{a:?} taken by the window");
        assert_eq!(app.error_window(), Some(MSG), "{a:?}");
        assert_eq!((app.left.cursor, app.focus, &app.mode), (cursor, zxsn::app::Side::Left, &zxsn::app::Mode::Normal), "{a:?}");
    }
    // Enter closes it; quitting goes on to the program.
    assert!(!app.error_key(Action::Quit));
    app.handle(Action::Quit).unwrap();
    assert!(app.quit);
}

#[test]
fn a_click_closes_the_window_and_does_nothing_else() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.txt"), b"x").unwrap();
    let mut app = app_in(d.path());
    app.last_error = Some(MSG.into());
    let b = frame(&app);
    let g = geometry(MSG, b.area);
    let wheel = MouseEvent { kind: MouseKind::Wheel(-1), col: 5, row: 5 };
    app.mouse(wheel).unwrap();
    assert!(app.error_window().is_some());
    let cursor = app.left.cursor;
    app.mouse(MouseEvent { kind: MouseKind::Click, col: g.button.x + 1, row: g.button.y }).unwrap();
    assert_eq!(app.error_window(), None);
    // A click elsewhere closes it too, without moving the cursor.
    app.last_error = Some(MSG.into());
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 3, row: 3 }).unwrap();
    assert_eq!((app.error_window(), app.left.cursor), (None, cursor));
}

#[test]
fn long_messages_wrap_inside_the_window() {
    let long = format!("Cannot copy {}: the disk is full", "very-long-name/".repeat(12));
    let lines = wrap(&long, 40);
    assert!(lines.len() > 2 && lines.iter().all(|l| l.chars().count() <= 40), "{lines:?}");
    assert_eq!(lines.concat().replace(' ', ""), long.replace(' ', ""));
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("a\nb", 10), ["a", "b"]);
    let area = Rect::new(0, 0, 80, 25);
    let g = geometry(&long, area);
    assert!(g.frame.width <= 80 && g.frame.x + g.frame.width <= 80);
    assert_eq!(g.frame.height as usize, g.lines.len() + 4);
    // Far too many lines for the screen: cut, with `...`.
    let huge = "word ".repeat(2000);
    let g = geometry(&huge, area);
    assert!(g.frame.height <= 25 && g.lines.last().unwrap().ends_with("..."));
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    app.last_error = Some(long.clone());
    let s = screen(&frame(&app));
    assert!(s.contains("the disk is full"), "{s}");
}

#[test]
fn notes_stay_in_the_status_line() {
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    for note in ["Cancelled: copied 2 of 5", "Cancelled", "Showing 500 of 1200"] {
        assert!(errbox::is_note(note));
        app.last_error = Some(note.into());
        assert_eq!((app.error_window(), app.status_note()), (None, Some(note)));
        let s = screen(&frame(&app));
        assert!(s.lines().last().unwrap().starts_with(note) && !s.contains("[ OK ]"), "{s}");
        // The next key clears it and runs.
        app.handle(Action::Down).unwrap();
        assert_eq!(app.last_error, None);
    }
    assert!(!errbox::is_note("Copied 3, skipped 1: a.tap (exists)"));
}

#[test]
fn the_latest_failure_is_the_one_shown() {
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    app.last_error = Some("first".into());
    app.last_error = Some("second".into());
    let s = screen(&frame(&app));
    assert!(s.contains("second") && !s.contains("first"));
}

#[test]
fn the_colours_are_in_every_scheme_and_the_dialog() {
    for (scheme, _, _) in theme::SCHEMES {
        let p = scheme.palette();
        for el in [El::ErrorText, El::ErrorTitle] {
            let c = p[el as usize];
            assert_eq!(c.bg, 4, "{scheme:?} {el:?}");
            assert!(matches!(c.fg, 14 | 15), "{scheme:?} {el:?}");
        }
    }
    assert_eq!(Scheme::default().palette()[El::ErrorButton as usize].fg, 0);
    assert!(theme::GROUPS.iter().any(|g| g.1 == "Error message"));
    assert_eq!(El::by_key("error_text"), Some(El::ErrorText));
    let d = tempfile::tempdir().unwrap();
    let mut app = app_in(d.path());
    app.handle(Action::Colors).unwrap();
    assert!(screen(&frame(&app)).contains("Error message"));
}
