//! The choice dialog (Overwrite / All / Skip / Cancel): keys, drawing, mouse.

use std::fs;

use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::dialog::{choice, Dialog, Outcome};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::ops::Op;

const BUTTONS: [&str; 4] = ["Overwrite", "All", "Skip", "Cancel"];

fn dlg() -> Dialog {
    choice(["File exists: A.TXT"], &BUTTONS, Op::Delete)
}

#[test]
fn choice_keys() {
    let mut d = dlg();
    assert_eq!(d.key(Action::Right), Outcome::Stay);
    assert_eq!(d.key(Action::Right), Outcome::Stay);
    assert_eq!(d.key(Action::Enter), Outcome::Accept);
    assert_eq!(d.values(), vec!["2".to_string()]);

    // Left wraps, Tab goes on.
    let mut d = dlg();
    d.key(Action::Left);
    assert_eq!(d.values(), vec!["3".to_string()]);
    d.key(Action::Tab);
    assert_eq!(d.values(), vec!["0".to_string()]);

    // First letters, any case; the mask keys are not letters here.
    for (c, i) in [('o', "0"), ('a', "1"), ('S', "2"), ('c', "3")] {
        let mut d = dlg();
        assert_eq!(d.key(Action::Char(c)), Outcome::Accept, "{c}");
        assert_eq!(d.values(), vec![i.to_string()]);
    }
    let mut d = dlg();
    assert_eq!(d.key(Action::Char('x')), Outcome::Stay);
    assert_eq!(d.key(Action::MarkMask), Outcome::Stay);
    assert_eq!(d.values(), vec!["0".to_string()]);

    assert_eq!(dlg().key(Action::Cancel), Outcome::Close);
}

fn screen(t: &Terminal<TestBackend>) -> String {
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn choice_draws_at_80x25() {
    let d = dlg();
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| {
        let a = f.area();
        d.draw(f.buffer_mut(), a);
    })
    .unwrap();
    let s = screen(&t);
    assert!(s.contains("File exists: A.TXT"));
    assert!(s.contains("[ Overwrite ]  [ All ]  [ Skip ]  [ Cancel ]"), "{s}");
    let g = d.geometry(Rect::new(0, 0, 80, 25));
    assert_eq!(g.buttons.len(), 4);
    assert!(g.buttons.iter().all(|r| g.frame.contains((r.x, r.y).into()) && r.width > 0));

    // Narrow areas must not panic.
    for w in [40u16, 20, 8] {
        let mut t = Terminal::new(TestBackend::new(w, 6)).unwrap();
        t.draw(|f| {
            let a = f.area();
        d.draw(f.buffer_mut(), a);
        })
        .unwrap();
        let g = d.geometry(Rect::new(0, 0, w, 6));
        assert!(g.buttons.iter().all(|r| r.right() <= g.frame.right()));
    }
}

#[test]
fn choice_click_button() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("a.txt"), b"hello").unwrap();
    let mut app = App::new(tmp.path().to_path_buf(), tmp.path().to_path_buf()).unwrap();
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let ev = |col, row| MouseEvent { kind: MouseKind::Click, col, row };
    // Mark a.txt for the Delete op that stands in for the real one.
    let y = 2 + app.left.items.iter().position(|i| i.name == "a.txt").unwrap() as u16;
    app.mouse(ev(5, y)).unwrap();
    app.mode = Mode::Dialog(dlg());
    t.draw(|f| app.draw(f)).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!("no dialog") };
    let g = d.geometry(Rect::new(0, 0, 80, 25));

    // A click beside the buttons does nothing.
    app.mouse(ev(g.frame.x + 1, g.frame.y + 1)).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    assert!(tmp.path().join("a.txt").exists());

    // A click on a button accepts: the op ran.
    app.mouse(ev(g.buttons[0].x + 1, g.buttons[0].y)).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    assert!(!tmp.path().join("a.txt").exists());
}
