//! egui input events -> terminal key events (the form `KeyResolver` takes).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit};

/// A zoom command (Ctrl+`+`/`=`, Ctrl+`-`, Ctrl+`0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

/// The key event of `ev`, if it is one `zxsn` takes. Printable characters come
/// from `Event::Text`; `Event::Key` gives them only with Ctrl or Alt, so a key
/// press that also types a character yields one event. `mods` are the
/// modifiers held at a `Text` event (a `Key` event carries its own).
pub fn to_key_events(ev: &Event, mods: Modifiers) -> Option<KeyEvent> {
    match ev {
        Event::Key { key, pressed: true, modifiers, .. } => {
            let m = crossterm_mods(*modifiers);
            if let Some(code) = named(*key) {
                return Some(KeyEvent::new(code, m));
            }
            // Without Ctrl or Alt the character comes as `Event::Text`.
            if !(modifiers.ctrl || modifiers.alt) {
                return None;
            }
            key_char(*key).map(|c| KeyEvent::new(KeyCode::Char(c), m))
        }
        Event::Text(s) if !(mods.ctrl || mods.alt) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) if !c.is_control() => Some(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)),
                _ => None,
            }
        }
        // egui-winit turns these keys into clipboard commands and sends no key
        // event; give them back as the keys they are on Windows (Ctrl+C and
        // Ctrl+V come the same way). Cut with Ctrl held (and no Shift) is
        // Ctrl+X, which quits; otherwise Shift+Del. An empty clipboard sends
        // no `Paste`.
        Event::Copy => Some(KeyEvent::new(KeyCode::Insert, KeyModifiers::CONTROL)),
        Event::Cut if mods.ctrl && !mods.shift => Some(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL)),
        Event::Cut => Some(KeyEvent::new(KeyCode::Delete, KeyModifiers::SHIFT)),
        Event::Paste(_) => Some(KeyEvent::new(KeyCode::Insert, KeyModifiers::SHIFT)),
        _ => None,
    }
}

/// Whether the Mac's Cmd keys apply (Cmd+1..Cmd+0 as F1..F10, Cmd+Q).
pub const MAC: bool = cfg!(target_os = "macos");

/// What a key does in the window: a key for the app, or leave the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key(KeyEvent),
    /// Cmd+Q on the Mac: close the window (as its close button does).
    Quit,
}

/// [`to_key_events`] plus, when `mac`, the Cmd keys: Cmd+1..Cmd+9, Cmd+0 are F1..F10 (Shift, Opt, Ctrl
/// held as well give Shift/Alt/Ctrl+F-key) and Cmd+Q quits; other Cmd keys do nothing
/// (Cmd+C/X/V come as clipboard events). The digit is the physical key: with Shift the
/// logical one is the shifted character.
pub fn to_input(ev: &Event, mods: Modifiers, mac: bool) -> Option<Input> {
    if let (true, Event::Key { key, physical_key, pressed, modifiers, .. }) = (mac, ev) {
        if modifiers.mac_cmd {
            if !pressed {
                return None;
            }
            let f = match physical_key.unwrap_or(*key) {
                Key::Num1 => 1,
                Key::Num2 => 2,
                Key::Num3 => 3,
                Key::Num4 => 4,
                Key::Num5 => 5,
                Key::Num6 => 6,
                Key::Num7 => 7,
                Key::Num8 => 8,
                Key::Num9 => 9,
                Key::Num0 => 10,
                Key::Q if !(modifiers.shift || modifiers.alt || modifiers.ctrl) => return Some(Input::Quit),
                _ => return None,
            };
            return Some(Input::Key(KeyEvent::new(KeyCode::F(f), crossterm_mods(*modifiers))));
        }
    }
    to_key_events(ev, mods).map(Input::Key)
}

/// The zoom command of `ev`, if it is one (these keys do not go to the app).
pub fn zoom_key(ev: &Event) -> Option<Zoom> {
    let Event::Key { key, pressed: true, modifiers, .. } = ev else { return None };
    // Ctrl+Cmd+0 on the Mac is Ctrl+F10.
    if !modifiers.ctrl || modifiers.alt || modifiers.mac_cmd {
        return None;
    }
    match key {
        Key::Plus | Key::Equals => Some(Zoom::In),
        Key::Minus => Some(Zoom::Out),
        Key::Num0 => Some(Zoom::Reset),
        _ => None,
    }
}

/// Wheel distance in points that counts as one step (touchpads send points).
const WHEEL_POINTS_PER_STEP: f32 = 50.0;

/// Steps of a wheel movement `dy` (above 0: up; with Ctrl, zoom in). A notch is one
/// step; point distances add up in `acc` until they make whole steps.
pub fn wheel_steps(acc: &mut f32, unit: MouseWheelUnit, dy: f32) -> i32 {
    if !dy.is_finite() {
        return 0;
    }
    match unit {
        MouseWheelUnit::Point => {
            *acc += dy;
            let s = (*acc / WHEEL_POINTS_PER_STEP).trunc();
            *acc -= s * WHEEL_POINTS_PER_STEP;
            s.clamp(-100.0, 100.0) as i32
        }
        // `signum` would count 0.0 (a sideways move) as up.
        MouseWheelUnit::Line | MouseWheelUnit::Page => i32::from(dy > 0.0) - i32::from(dy < 0.0),
    }
}

fn crossterm_mods(m: Modifiers) -> KeyModifiers {
    let mut out = KeyModifiers::NONE;
    for (on, k) in [(m.ctrl, KeyModifiers::CONTROL), (m.alt, KeyModifiers::ALT), (m.shift, KeyModifiers::SHIFT)] {
        if on {
            out |= k;
        }
    }
    out
}

/// Keys that type no character.
fn named(k: Key) -> Option<KeyCode> {
    Some(match k {
        Key::Escape => KeyCode::Esc,
        Key::Tab => KeyCode::Tab,
        Key::Backspace => KeyCode::Backspace,
        Key::Enter => KeyCode::Enter,
        Key::Insert => KeyCode::Insert,
        Key::Delete => KeyCode::Delete,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::ArrowUp => KeyCode::Up,
        Key::ArrowDown => KeyCode::Down,
        Key::ArrowLeft => KeyCode::Left,
        Key::ArrowRight => KeyCode::Right,
        Key::F1 => KeyCode::F(1),
        Key::F2 => KeyCode::F(2),
        Key::F3 => KeyCode::F(3),
        Key::F4 => KeyCode::F(4),
        Key::F5 => KeyCode::F(5),
        Key::F6 => KeyCode::F(6),
        Key::F7 => KeyCode::F(7),
        Key::F8 => KeyCode::F(8),
        Key::F9 => KeyCode::F(9),
        Key::F10 => KeyCode::F(10),
        Key::F11 => KeyCode::F(11),
        Key::F12 => KeyCode::F(12),
        _ => return None,
    })
}

/// The character of a character key (lowercase letter), for Ctrl/Alt combinations.
fn key_char(k: Key) -> Option<char> {
    Some(match k {
        Key::Space => ' ',
        Key::Minus => '-',
        Key::Plus => '+',
        Key::Equals => '=',
        Key::Colon => ':',
        Key::Comma => ',',
        Key::Period => '.',
        Key::Semicolon => ';',
        Key::Backslash => '\\',
        Key::Slash => '/',
        Key::Pipe => '|',
        Key::Questionmark => '?',
        Key::Exclamationmark => '!',
        Key::OpenBracket => '[',
        Key::CloseBracket => ']',
        Key::OpenCurlyBracket => '{',
        Key::CloseCurlyBracket => '}',
        Key::Backtick => '`',
        Key::Quote => '\'',
        _ => {
            // Letters and digits: their name is the character (`A`, `7`).
            let mut it = k.name().chars();
            match (it.next(), it.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
                _ => return None,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: Key, modifiers: Modifiers) -> Event {
        Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn ke(code: KeyCode, mods: KeyModifiers) -> Option<KeyEvent> {
        Some(KeyEvent::new(code, mods))
    }

    #[test]
    fn function_keys() {
        assert_eq!(to_key_events(&key(Key::F5, Modifiers::NONE), Modifiers::NONE), ke(KeyCode::F(5), KeyModifiers::NONE));
        assert_eq!(to_key_events(&key(Key::F5, Modifiers::ALT), Modifiers::ALT), ke(KeyCode::F(5), KeyModifiers::ALT));
        assert_eq!(to_key_events(&key(Key::F1, Modifiers::NONE), Modifiers::NONE), ke(KeyCode::F(1), KeyModifiers::NONE));
        assert_eq!(to_key_events(&key(Key::F12, Modifiers::SHIFT), Modifiers::SHIFT), ke(KeyCode::F(12), KeyModifiers::SHIFT));
    }

    #[test]
    fn ctrl_letter() {
        assert_eq!(to_key_events(&key(Key::R, Modifiers::CTRL), Modifiers::CTRL), ke(KeyCode::Char('r'), KeyModifiers::CONTROL));
        assert_eq!(to_key_events(&key(Key::X, Modifiers::ALT), Modifiers::ALT), ke(KeyCode::Char('x'), KeyModifiers::ALT));
    }

    #[test]
    fn text_is_a_char() {
        assert_eq!(to_key_events(&Event::Text("ж".into()), Modifiers::NONE), ke(KeyCode::Char('ж'), KeyModifiers::NONE));
        assert_eq!(to_key_events(&Event::Text("+".into()), Modifiers::SHIFT), ke(KeyCode::Char('+'), KeyModifiers::NONE));
        assert_eq!(to_key_events(&Event::Text(" ".into()), Modifiers::NONE), ke(KeyCode::Char(' '), KeyModifiers::NONE));
    }

    #[test]
    fn plain_key_and_text_give_one_event() {
        let evs = [key(Key::A, Modifiers::NONE), Event::Text("a".into())];
        let got: Vec<_> = evs.iter().filter_map(|e| to_key_events(e, Modifiers::NONE)).collect();
        assert_eq!(got, [KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)]);
        let evs = [key(Key::Space, Modifiers::NONE), Event::Text(" ".into())];
        assert_eq!(evs.iter().filter_map(|e| to_key_events(e, Modifiers::NONE)).count(), 1);
        // Alt+X: the platform may also send the text "x"; only the key counts.
        let evs = [key(Key::X, Modifiers::ALT), Event::Text("x".into())];
        let got: Vec<_> = evs.iter().filter_map(|e| to_key_events(e, Modifiers::ALT)).collect();
        assert_eq!(got, [KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT)]);
    }

    #[test]
    fn named_keys() {
        let n = Modifiers::NONE;
        for (k, code) in [
            (Key::Escape, KeyCode::Esc),
            (Key::Tab, KeyCode::Tab),
            (Key::Backspace, KeyCode::Backspace),
            (Key::Insert, KeyCode::Insert),
            (Key::Delete, KeyCode::Delete),
            (Key::PageUp, KeyCode::PageUp),
            (Key::PageDown, KeyCode::PageDown),
            (Key::Home, KeyCode::Home),
            (Key::End, KeyCode::End),
            (Key::Enter, KeyCode::Enter),
            (Key::ArrowUp, KeyCode::Up),
            (Key::ArrowDown, KeyCode::Down),
            (Key::ArrowLeft, KeyCode::Left),
            (Key::ArrowRight, KeyCode::Right),
        ] {
            assert_eq!(to_key_events(&key(k, n), n), ke(code, KeyModifiers::NONE), "{k:?}");
        }
        assert_eq!(
            to_key_events(&key(Key::PageUp, Modifiers::CTRL), Modifiers::CTRL),
            ke(KeyCode::PageUp, KeyModifiers::CONTROL)
        );
        assert_eq!(
            to_key_events(&key(Key::Tab, Modifiers::SHIFT), Modifiers::SHIFT),
            ke(KeyCode::Tab, KeyModifiers::SHIFT)
        );
    }

    #[test]
    fn releases_and_other_events_are_ignored() {
        let up = Event::Key { key: Key::F5, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
        assert_eq!(to_key_events(&up, Modifiers::NONE), None);
        assert_eq!(to_key_events(&Event::Text("ab".into()), Modifiers::NONE), None);
        assert_eq!(to_key_events(&Event::Text("я".into()), Modifiers::CTRL), None);
    }

    #[test]
    fn clipboard_events_are_their_keys() {
        // egui-winit sends these instead of the key events of Ctrl+Ins / Ctrl+C,
        // Shift+Del / Ctrl+X and Shift+Ins / Ctrl+V.
        let n = Modifiers::NONE;
        assert_eq!(to_key_events(&Event::Copy, n), ke(KeyCode::Insert, KeyModifiers::CONTROL));
        assert_eq!(to_key_events(&Event::Cut, n), ke(KeyCode::Delete, KeyModifiers::SHIFT));
        assert_eq!(to_key_events(&Event::Paste("x".into()), n), ke(KeyCode::Insert, KeyModifiers::SHIFT));
        // A user binding `shift+del` gets it, as for the key itself.
        let mut cfg = zxsn::config::Config::default();
        cfg.keys.insert("shift+del".into(), zxsn::app::Action::Move);
        let mut r = zxsn::keymap::KeyResolver::new();
        let k = to_key_events(&Event::Cut, n).unwrap();
        let got = r.feed(k, &cfg, zxsn::keymap::Ctx::Panel, std::time::Instant::now());
        assert_eq!(got, Some(zxsn::app::Action::Move));
    }

    #[test]
    fn ctrl_x_quits_although_it_comes_as_cut() {
        // On Windows and Linux egui-winit sends Ctrl+X as `Cut`; with Ctrl held it is Ctrl+X.
        let k = to_key_events(&Event::Cut, Modifiers::CTRL).unwrap();
        assert_eq!(k, KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        let cfg = zxsn::config::Config::default();
        let got = zxsn::keymap::KeyResolver::new().feed(k, &cfg, zxsn::keymap::Ctx::Panel, std::time::Instant::now());
        assert_eq!(got, Some(zxsn::app::Action::Quit));
        // Shift+Del (Shift held) stays Shift+Del, also with Ctrl.
        let shift_ctrl = Modifiers { shift: true, ctrl: true, ..Modifiers::NONE };
        for m in [Modifiers::SHIFT, shift_ctrl] {
            assert_eq!(to_key_events(&Event::Cut, m), ke(KeyCode::Delete, KeyModifiers::SHIFT));
        }
        // A Ctrl+X key event (the Mac, where Cut is Cmd+X) is Ctrl+X as well.
        let ev = Event::Key { key: Key::X, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL };
        assert_eq!(to_key_events(&ev, Modifiers::CTRL), ke(KeyCode::Char('x'), KeyModifiers::CONTROL));
    }

    #[test]
    fn wheel_zoom() {
        let mut acc = 0.0;
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Line, 1.0), 1);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Line, -3.0), -1);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Line, 0.0), 0);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Point, 30.0), 0);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Point, 30.0), 1);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Point, -10.0), 0);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Point, -100.0), -2);
        assert_eq!(wheel_steps(&mut acc, MouseWheelUnit::Line, f32::NAN), 0);
    }

    #[test]
    fn zoom_keys() {
        assert_eq!(zoom_key(&key(Key::Plus, Modifiers::CTRL)), Some(Zoom::In));
        assert_eq!(zoom_key(&key(Key::Equals, Modifiers::CTRL)), Some(Zoom::In));
        assert_eq!(zoom_key(&key(Key::Minus, Modifiers::CTRL)), Some(Zoom::Out));
        assert_eq!(zoom_key(&key(Key::Num0, Modifiers::CTRL)), Some(Zoom::Reset));
        // Plain `+` and `-` are mark/unmark by mask.
        assert_eq!(zoom_key(&key(Key::Plus, Modifiers::NONE)), None);
        assert_eq!(zoom_key(&key(Key::Minus, Modifiers::NONE)), None);
        assert_eq!(zoom_key(&Event::Text("+".into())), None);
    }

    fn cmd_key(k: Key, physical: Option<Key>, extra: Modifiers) -> Event {
        let modifiers = Modifiers { mac_cmd: true, command: true, ..extra };
        Event::Key { key: k, physical_key: physical, pressed: true, repeat: false, modifiers }
    }

    fn input_key(code: KeyCode, mods: KeyModifiers) -> Option<Input> {
        Some(Input::Key(KeyEvent::new(code, mods)))
    }

    #[test]
    fn mac_command_digits_are_f_keys() {
        let n = Modifiers::NONE;
        for (k, f) in [(Key::Num1, 1), (Key::Num5, 5), (Key::Num9, 9), (Key::Num0, 10)] {
            assert_eq!(to_input(&cmd_key(k, Some(k), n), n, true), input_key(KeyCode::F(f), KeyModifiers::NONE), "{k:?}");
        }
        // With Shift the logical key is the shifted character; the physical key counts.
        let ev = cmd_key(Key::Exclamationmark, Some(Key::Num1), Modifiers::SHIFT);
        assert_eq!(to_input(&ev, Modifiers::SHIFT, true), input_key(KeyCode::F(1), KeyModifiers::SHIFT));
        let ev = cmd_key(Key::Num5, None, Modifiers::ALT);
        assert_eq!(to_input(&ev, Modifiers::ALT, true), input_key(KeyCode::F(5), KeyModifiers::ALT));
        let ev = cmd_key(Key::Num3, Some(Key::Num3), Modifiers::CTRL);
        assert_eq!(to_input(&ev, Modifiers::CTRL, true), input_key(KeyCode::F(3), KeyModifiers::CONTROL));
        // Ctrl+Cmd+0 is Ctrl+F10, not the zoom reset.
        assert_eq!(zoom_key(&cmd_key(Key::Num0, Some(Key::Num0), Modifiers::CTRL)), None);
        // Cmd+Q quits; other Cmd keys do nothing (Cmd+C/X/V come as clipboard events).
        assert_eq!(to_input(&cmd_key(Key::Q, Some(Key::Q), n), n, true), Some(Input::Quit));
        assert_eq!(to_input(&cmd_key(Key::Q, Some(Key::Q), Modifiers::SHIFT), Modifiers::SHIFT, true), None);
        assert_eq!(to_input(&cmd_key(Key::R, Some(Key::R), n), n, true), None);
        assert_eq!(to_input(&cmd_key(Key::X, Some(Key::X), Modifiers::ALT), Modifiers::ALT, true), None);
        assert_eq!(to_input(&Event::Copy, n, true), input_key(KeyCode::Insert, KeyModifiers::CONTROL));
        // Elsewhere the keys are as before.
        assert_eq!(to_input(&key(Key::Num1, Modifiers::CTRL), Modifiers::CTRL, false), input_key(KeyCode::Char('1'), KeyModifiers::CONTROL));
        assert_eq!(to_input(&key(Key::F5, n), n, true), input_key(KeyCode::F(5), KeyModifiers::NONE));
        assert_eq!(to_input(&key(Key::Q, Modifiers::CTRL), Modifiers::CTRL, true), input_key(KeyCode::Char('q'), KeyModifiers::CONTROL));
    }

    #[test]
    fn mac_option_letter_is_alt_letter() {
        // Option+W types "∑" on a Mac: egui-winit sends the key (the physical W,
        // as the logical key is no egui key) and the text; only the key counts.
        let w = Event::Key { key: Key::W, physical_key: Some(Key::W), pressed: true, repeat: false, modifiers: Modifiers::ALT };
        let evs = [w, Event::Text("∑".into())];
        let got: Vec<_> = evs.iter().filter_map(|e| to_input(e, Modifiers::ALT, true)).collect();
        assert_eq!(got, [Input::Key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::ALT))]);
    }
}
