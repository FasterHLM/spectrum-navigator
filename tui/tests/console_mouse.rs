use std::time::{Duration, Instant};

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use zxsn::config::Config;
use zxsn::mouse::{MouseAction, MouseTranslator};

fn ev(kind: MouseEventKind, col: u16, row: u16) -> MouseEvent {
    MouseEvent { kind, column: col, row, modifiers: KeyModifiers::NONE }
}

fn down(col: u16, row: u16) -> MouseEvent {
    ev(MouseEventKind::Down(MouseButton::Left), col, row)
}

fn up(col: u16, row: u16) -> MouseEvent {
    ev(MouseEventKind::Up(MouseButton::Left), col, row)
}

fn ms(t0: Instant, n: u64) -> Instant {
    t0 + Duration::from_millis(n)
}

#[test]
fn left_down_is_a_click() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    assert_eq!(t.feed(down(3, 4), t0), Some(MouseAction::Click(3, 4)));
    assert_eq!(t.feed(up(3, 4), ms(t0, 10)), None);
}

#[test]
fn second_down_on_the_same_cell_in_time_is_a_double_click() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    t.feed(down(3, 4), t0);
    t.feed(up(3, 4), ms(t0, 20));
    assert_eq!(t.feed(down(3, 4), ms(t0, 400)), Some(MouseAction::DoubleClick(3, 4)));
    // A third press starts afresh: it is not a double click again.
    assert_eq!(t.feed(down(3, 4), ms(t0, 600)), Some(MouseAction::Click(3, 4)));
}

#[test]
fn slow_or_other_cell_is_not_a_double_click() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    t.feed(down(3, 4), t0);
    assert_eq!(t.feed(down(3, 4), ms(t0, 501)), Some(MouseAction::Click(3, 4)));
    assert_eq!(t.feed(down(4, 4), ms(t0, 600)), Some(MouseAction::Click(4, 4)));
    assert_eq!(t.feed(down(4, 5), ms(t0, 700)), Some(MouseAction::Click(4, 5)));
}

#[test]
fn drag_to_another_cell_drops_on_release() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    assert_eq!(t.feed(down(3, 4), t0), Some(MouseAction::Click(3, 4)));
    assert_eq!(t.feed(ev(MouseEventKind::Drag(MouseButton::Left), 20, 4), ms(t0, 10)), None);
    assert_eq!(t.feed(ev(MouseEventKind::Drag(MouseButton::Left), 50, 6), ms(t0, 20)), None);
    assert_eq!(t.feed(up(50, 6), ms(t0, 30)), Some(MouseAction::Drag { from: (3, 4), to: (50, 6) }));
    // The release is spent: no second drop.
    assert_eq!(t.feed(up(50, 6), ms(t0, 40)), None);
}

#[test]
fn drag_that_returns_to_the_start_cell_is_nothing() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    t.feed(down(3, 4), t0);
    t.feed(ev(MouseEventKind::Drag(MouseButton::Left), 9, 4), ms(t0, 10));
    t.feed(ev(MouseEventKind::Drag(MouseButton::Left), 3, 4), ms(t0, 20));
    assert_eq!(t.feed(up(3, 4), ms(t0, 30)), None);
}

#[test]
fn a_drag_does_not_make_the_next_press_a_double_click() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    t.feed(down(3, 4), t0);
    t.feed(up(40, 4), ms(t0, 10));
    assert_eq!(t.feed(down(3, 4), ms(t0, 100)), Some(MouseAction::Click(3, 4)));
}

#[test]
fn release_without_press_is_ignored() {
    let mut t = MouseTranslator::default();
    assert_eq!(t.feed(up(5, 5), Instant::now()), None);
}

#[test]
fn wheel_and_right_click() {
    let (mut t, t0) = (MouseTranslator::default(), Instant::now());
    assert_eq!(t.feed(ev(MouseEventKind::ScrollUp, 7, 8), t0), Some(MouseAction::Wheel(1, 7, 8)));
    assert_eq!(t.feed(ev(MouseEventKind::ScrollDown, 7, 8), t0), Some(MouseAction::Wheel(-1, 7, 8)));
    assert_eq!(t.feed(ev(MouseEventKind::Down(MouseButton::Right), 2, 3), t0), Some(MouseAction::RightClick(2, 3)));
    assert_eq!(t.feed(ev(MouseEventKind::Up(MouseButton::Right), 2, 3), t0), None);
    assert_eq!(t.feed(ev(MouseEventKind::Moved, 2, 3), t0), None);
    assert_eq!(t.feed(ev(MouseEventKind::Down(MouseButton::Middle), 2, 3), t0), None);
}

#[test]
fn config_mouse_defaults_on_and_can_be_turned_off() {
    assert!(Config::default().mouse);
    assert!(Config::parse("").0.mouse);
    // [ui] may come after other tables.
    let text = "[copy]\nauto_move = true\n[keys]\n\"f5\" = \"Copy\"\n[ui]\nmouse = false\n";
    let (cfg, msg) = Config::parse(text);
    assert!(!cfg.mouse);
    assert!(cfg.copy.auto_move);
    assert_eq!(msg, None);
    assert!(Config::parse("[ui]\nmouse = true\n").0.mouse);
    // A top-level `mouse` (before any table) still works; `[ui]` wins.
    assert!(!Config::parse("mouse = false\n[copy]\nauto_move = true\n").0.mouse);
    assert!(Config::parse("mouse = false\n[ui]\nmouse = true\n").0.mouse);
    let (cfg, msg) = Config::parse("[ui]\nmose = 1\n");
    assert!(cfg.mouse);
    assert!(msg.unwrap().contains("ui.mose"));
}
