//! The text cursor of input fields: arrows, Home/End, Backspace/Del at it,
//! typing in the middle, the untouched default, drawing a long text.

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::Action;
use zxsn::dialog::{self, Dialog, Field};
use zxsn::ops::Op;

fn field(text: &str) -> Dialog {
    dialog::input("Find file", vec![Field::new("Mask", text, 20)], Op::MkDir)
}

fn keys(d: &mut Dialog, keys: &[Action]) {
    for k in keys {
        d.key(*k);
    }
}

fn typed(d: &mut Dialog, s: &str) {
    for c in s.chars() {
        d.key(Action::Char(c));
    }
}

#[test]
fn arrows_move_the_cursor_and_typing_goes_in_at_it() {
    let mut d = field("*.*");
    // Moving keeps the default; typing then inserts instead of replacing it.
    keys(&mut d, &[Action::Left, Action::Left]);
    typed(&mut d, "x");
    assert_eq!(d.values(), ["*x.*"]);
    keys(&mut d, &[Action::Home]);
    typed(&mut d, "a");
    assert_eq!(d.values(), ["a*x.*"]);
    keys(&mut d, &[Action::End]);
    typed(&mut d, "z");
    assert_eq!(d.values(), ["a*x.*z"]);
    // Right stops at the end, Left at the start.
    keys(&mut d, &[Action::Right, Action::Right, Action::Home, Action::Left]);
    typed(&mut d, "0");
    assert_eq!(d.values(), ["0a*x.*z"]);
}

#[test]
fn backspace_and_del_erase_before_and_at_the_cursor() {
    let mut d = field("abcdef");
    keys(&mut d, &[Action::Left, Action::Left, Action::Backspace]);
    assert_eq!(d.values(), ["abcef"]);
    keys(&mut d, &[Action::Delete]);
    assert_eq!(d.values(), ["abcf"]);
    keys(&mut d, &[Action::End, Action::Delete, Action::Home, Action::Backspace]);
    assert_eq!(d.values(), ["abcf"]);
}

#[test]
fn an_untouched_default_is_replaced_by_the_first_character() {
    let mut d = field("*.*");
    typed(&mut d, "g");
    assert_eq!(d.values(), ["g"]);
}

#[test]
fn non_ascii_text_edits_by_characters() {
    let mut d = field("Привет");
    keys(&mut d, &[Action::Left, Action::Backspace]);
    typed(&mut d, "ё");
    assert_eq!(d.values(), ["Привёт"]);
}

#[test]
fn a_long_text_scrolls_to_show_the_cursor() {
    let mut d = dialog::input("Find file", vec![Field::new("Mask", "", 200)], Op::MkDir);
    typed(&mut d, &"0123456789".repeat(8));
    keys(&mut d, &[Action::Home]);
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    let mut pos = None;
    t.draw(|f| { let a = f.area(); pos = d.draw(f.buffer_mut(), a); }).unwrap();
    let (x0, y) = pos.expect("a cursor");
    // At Home the cursor is on the first cell of the field, which shows "0123…".
    let row: String = (x0..x0 + 5).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect();
    assert_eq!(row, "01234");
    keys(&mut d, &[Action::End]);
    t.draw(|f| { let a = f.area(); pos = d.draw(f.buffer_mut(), a); }).unwrap();
    let (x1, _) = pos.unwrap();
    assert!(x1 > x0, "the cursor moved right at End");
}

#[test]
fn the_find_file_line_edits_at_the_cursor_too() {
    use zxsn::app::{App, Mode};
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Find).unwrap();
    let Mode::Input(i) = &app.mode else { panic!("no find line") };
    let start = i.text.clone();
    // Home, a character in front, End, Backspace: the old end goes.
    for a in [Action::Home, Action::Char('x'), Action::End, Action::Backspace, Action::Left, Action::Delete] {
        app.handle(a).unwrap();
    }
    let Mode::Input(i) = &app.mode else { panic!("find line closed") };
    let mut want: String = format!("x{start}");
    want.pop();
    want.pop();
    assert_eq!(i.text, want);
}

#[test]
fn find_by_part_of_a_name_and_nothing_found_keeps_the_panel() {
    use zxsn::app::{App, Mode};
    use zxsn::panel::PanelSource;
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("games")).unwrap();
    std::fs::write(d.path().join("games").join("Satisfaction (1989).tap"), b"x").unwrap();
    std::fs::write(d.path().join("other.trd"), b"x").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let find = |app: &mut App, text: &str| {
        app.handle(Action::Find).unwrap();
        app.handle(Action::Home).unwrap();
        for _ in 0..10 {
            app.handle(Action::Delete).unwrap();
        }
        for c in text.chars() {
            app.handle(Action::Char(c)).unwrap();
        }
        app.handle(Action::Enter)
    };
    // No wildcards: names containing the text, whatever the case.
    find(&mut app, "satisf").unwrap();
    assert!(matches!(app.active().source, PanelSource::Found { .. }));
    let names: Vec<String> = app.active().items.iter().map(|i| i.name.clone()).collect();
    assert!(names.iter().any(|n| n.contains("Satisfaction")), "{names:?}");
    // Nothing: the panel stays a folder, the message says what and where.
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let err = find(&mut app, "nosuchgame").unwrap_err();
    assert!(err.starts_with("Nothing found: *nosuchgame* in "), "{err}");
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(app.mode, Mode::Normal);
}
