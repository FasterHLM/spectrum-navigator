//! Key names, the default key map and the key-to-action resolver.
//!
//! Key names are lowercase, modifiers joined with `+` in the order `alt`, `ctrl`, `shift`:
//! `f5`, `alt+f5`, `ctrl+e`, `shift+f4`, `enter`, `esc`, `tab`, `ins`, `del`, `pgdn`, `+`.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::app::{Action, App, Mode, Side};
use crate::config::Config;
use crate::panel::{PanelMode, SortMode};

/// A key with modifiers. For characters the code is lowercase and `SHIFT` is not kept
/// (the case of the character already says it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpec {
    pub code: KeyCode,
    pub mods: KeyModifiers,
}

const NAMED: &[(&str, KeyCode)] = &[
    ("enter", KeyCode::Enter),
    ("esc", KeyCode::Esc),
    ("tab", KeyCode::Tab),
    ("backspace", KeyCode::Backspace),
    ("ins", KeyCode::Insert),
    ("del", KeyCode::Delete),
    ("up", KeyCode::Up),
    ("down", KeyCode::Down),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
    ("home", KeyCode::Home),
    ("end", KeyCode::End),
    ("pgup", KeyCode::PageUp),
    ("pgdn", KeyCode::PageDown),
    ("space", KeyCode::Char(' ')),
];

/// Modifier prefixes a key name may start with; `opt+` and `option+` are the Mac names of Alt.
const MOD_NAMES: [(KeyModifiers, &str); 5] =
    [
        (KeyModifiers::ALT, "alt+"),
        (KeyModifiers::ALT, "opt+"),
        (KeyModifiers::ALT, "option+"),
        (KeyModifiers::CONTROL, "ctrl+"),
        (KeyModifiers::SHIFT, "shift+"),
    ];

impl KeySpec {
    pub fn new(code: KeyCode, mods: KeyModifiers) -> KeySpec {
        KeySpec { code, mods }
    }

    /// Parses a key name (case-insensitive); `None` for an unknown name.
    pub fn parse(s: &str) -> Option<KeySpec> {
        let mut rest = s.trim().to_lowercase();
        let mut mods = KeyModifiers::NONE;
        // A modifier prefix is taken only when something follows it (`alt++` is Alt and `+`).
        while let Some((m, name)) = MOD_NAMES.iter().find(|(_, n)| rest.len() > n.len() && rest.starts_with(n)) {
            mods |= *m;
            rest.drain(..name.len());
        }
        let code = if let Some((_, c)) = NAMED.iter().find(|(n, _)| *n == rest) {
            *c
        } else if let Some(n) = rest.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()).filter(|n| (1..=12).contains(n)) {
            KeyCode::F(n)
        } else {
            let mut it = rest.chars();
            match (it.next(), it.next()) {
                (Some(c), None) if !c.is_control() => KeyCode::Char(c),
                _ => return None,
            }
        };
        if matches!(code, KeyCode::Char(_)) {
            mods.remove(KeyModifiers::SHIFT);
        }
        Some(KeySpec { code, mods })
    }

    /// The key of a terminal event; `None` for keys that cannot be bound.
    pub fn from_event(ev: &KeyEvent) -> Option<KeySpec> {
        let mut mods = ev.modifiers & (KeyModifiers::ALT | KeyModifiers::CONTROL | KeyModifiers::SHIFT);
        let code = match ev.code {
            KeyCode::BackTab => {
                mods |= KeyModifiers::SHIFT;
                KeyCode::Tab
            }
            KeyCode::Char(c) if !c.is_control() => {
                mods.remove(KeyModifiers::SHIFT);
                KeyCode::Char(c.to_lowercase().next().unwrap_or(c))
            }
            c @ (KeyCode::F(_)
            | KeyCode::Enter
            | KeyCode::Esc
            | KeyCode::Tab
            | KeyCode::Backspace
            | KeyCode::Insert
            | KeyCode::Delete
            | KeyCode::Up
            | KeyCode::Down
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown) => c,
            _ => return None,
        };
        Some(KeySpec { code, mods })
    }

    fn base_name(&self) -> String {
        match self.code {
            KeyCode::F(n) => format!("f{n}"),
            KeyCode::Char(' ') => "space".into(),
            KeyCode::Char(c) => c.to_string(),
            c => NAMED.iter().find(|(_, k)| *k == c).map(|(n, _)| n.to_string()).unwrap_or_default(),
        }
    }

    /// Name for the help window: `Alt+F5`, `Ctrl+E`, `PgDn` (on the Mac `Opt+F5`).
    pub fn pretty(&self) -> String {
        self.pretty_on(MAC)
    }

    /// [`KeySpec::pretty`] with the Mac's modifier names when `mac`: `Opt+F5`.
    pub fn pretty_on(&self, mac: bool) -> String {
        mac_text(&self.pretty_pc(), mac)
    }

    fn pretty_pc(&self) -> String {
        let mut s = String::new();
        for (m, n) in [(KeyModifiers::ALT, "Alt+"), (KeyModifiers::CONTROL, "Ctrl+"), (KeyModifiers::SHIFT, "Shift+")] {
            if self.mods.contains(m) {
                s += n;
            }
        }
        let base = match self.code {
            KeyCode::Char(c) => c.to_uppercase().collect::<String>(),
            KeyCode::PageUp => "PgUp".into(),
            KeyCode::PageDown => "PgDn".into(),
            _ => {
                let b = self.base_name();
                let mut cs = b.chars();
                cs.next().map(|f| f.to_uppercase().chain(cs).collect()).unwrap_or_default()
            }
        };
        s + &base
    }
}

impl fmt::Display for KeySpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Each modifier once, by its first (canonical) name.
        for (i, (m, n)) in MOD_NAMES.iter().enumerate() {
            if self.mods.contains(*m) && !MOD_NAMES[..i].iter().any(|(p, _)| p == m) {
                f.write_str(n)?;
            }
        }
        f.write_str(&self.base_name())
    }
}

/// Whether key names are shown the Mac's way (`Opt` for Alt).
pub const MAC: bool = cfg!(target_os = "macos");

/// The modifier names in text and their names on the Mac. The signs (option,
/// control, command) are not in the window's font, so the Mac gets words;
/// Ctrl and Shift are the same there.
const MAC_WORDS: [(&str, &str); 1] = [("Alt", "Opt")];

/// `s` with the Mac's modifier names when `mac`: the word `Alt` becomes `Opt`
/// (`Alt+F5` -> `Opt+F5`, `Shift, Alt or Ctrl` -> `Shift, Opt or Ctrl`); other
/// words, such as `Alternate`, stay.
pub fn mac_text(s: &str, mac: bool) -> String {
    if !mac {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let mut prev: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        let at_word = !prev.is_some_and(char::is_alphanumeric);
        let hit = MAC_WORDS
            .iter()
            .find(|(w, _)| at_word && rest.starts_with(w) && !rest[w.len()..].chars().next().is_some_and(char::is_alphanumeric));
        if let Some((w, mac_word)) = hit {
            out.push_str(mac_word);
            rest = &rest[w.len()..];
            prev = w.chars().last();
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
        prev = Some(c);
    }
    out
}

/// [`mac_text`] for this system: the Mac's names on macOS, `s` as it is elsewhere.
pub fn key_text(s: &str) -> String {
    mac_text(s, MAC)
}

/// Names of the actions in the config file (`"f5" = "Copy"`).
pub const ACTION_NAMES: &[(&str, Action)] = &[
    ("Up", Action::Up),
    ("Down", Action::Down),
    ("Left", Action::Left),
    ("Right", Action::Right),
    ("PgUp", Action::PgUp),
    ("PgDn", Action::PgDn),
    ("Home", Action::Home),
    ("End", Action::End),
    ("Enter", Action::Enter),
    ("Parent", Action::Parent),
    ("Reread", Action::Reread),
    ("Tab", Action::Tab),
    ("Mark", Action::Mark),
    ("SwapPanels", Action::SwapPanels),
    ("History", Action::History),
    ("ComparePanels", Action::ComparePanels),
    ("MarkInvert", Action::MarkInvert),
    ("MarkAll", Action::MarkAll),
    ("MarkUp", Action::MarkUp),
    ("MarkDown", Action::MarkDown),
    ("MarkMask", Action::MarkMask),
    ("UnmarkMask", Action::UnmarkMask),
    ("SortName", Action::Sort(SortMode::Name)),
    ("SortExt", Action::Sort(SortMode::Ext)),
    ("SortSize", Action::Sort(SortMode::Size)),
    ("SortDate", Action::Sort(SortMode::Date)),
    ("SortUnsorted", Action::Sort(SortMode::Unsorted)),
    ("Find", Action::Find),
    ("LocalFind", Action::LocalFind),
    ("FindNext", Action::FindNext),
    ("RunEmulator", Action::RunEmulator),
    ("View", Action::View),
    ("ViewAlt", Action::ViewAlt),
    ("Copy", Action::Copy),
    ("CopyRaw", Action::CopyRaw),
    ("Move", Action::Move),
    // The name of earlier versions for F6 (rename or move): a config written for
    // them keeps its key a move; `action_name` finds `Move` first.
    ("Rename", Action::Move),
    ("RenameOnly", Action::RenameOnly),
    ("Compact", Action::Compact),
    ("Delete", Action::Delete),
    ("Label", Action::Label),
    ("EditParams", Action::EditParams),
    ("NewImage", Action::NewImage),
    // The name of earlier versions; `action_name` finds `NewImage` first.
    ("NewTrd", Action::NewImage),
    ("TrdClean", Action::TrdClean),
    ("TrdPack", Action::TrdPack),
    ("ToggleHobeta", Action::ToggleHobeta),
    ("MkDir", Action::MkDir),
    ("Quit", Action::Quit),
    ("Help", Action::Help),
    ("Menu", Action::Menu),
    ("QuickView", Action::QuickView),
    ("InfoPanel", Action::InfoPanel),
    ("DriveLeft", Action::Drives(Side::Left)),
    ("DriveRight", Action::Drives(Side::Right)),
    ("ModeBrief", Action::PanelMode(PanelMode::Brief)),
    ("ModeMedium", Action::PanelMode(PanelMode::Medium)),
    ("ModeFull", Action::PanelMode(PanelMode::Full)),
    ("ModeWide", Action::PanelMode(PanelMode::Wide)),
    ("SaveSetup", Action::SaveSetup),
    ("Colors", Action::Colors),
    ("Backspace", Action::Backspace),
    ("Cancel", Action::Cancel),
];

pub fn action_from_name(name: &str) -> Option<Action> {
    ACTION_NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).map(|(_, a)| *a)
}

pub fn action_name(a: Action) -> Option<&'static str> {
    ACTION_NAMES.iter().find(|(_, x)| *x == a).map(|(n, _)| *n)
}

/// The default key map: SN's keys (`LoadDefaultKBD`) plus the cursor keys and the
/// commands SN reads outside the key table.
pub fn default_keys() -> BTreeMap<String, Action> {
    use Action::*;
    let table: &[(&str, Action)] = &[
        ("up", Up),
        ("down", Down),
        ("left", Left),
        ("right", Right),
        ("pgup", PgUp),
        ("pgdn", PgDn),
        ("home", Home),
        ("end", End),
        ("enter", Enter),
        ("tab", Tab),
        ("ins", Mark),
        ("ctrl+t", Mark),
        ("space", Mark),
        ("*", MarkInvert),
        ("ctrl+u", SwapPanels),
        ("alt+f12", History),
        ("alt+f11", ComparePanels),
        ("ctrl+a", MarkAll),
        ("shift+up", MarkUp),
        ("shift+down", MarkDown),
        ("ctrl+pgup", Parent),
        ("ctrl+pgdn", Enter),
        ("ctrl+r", Reread),
        ("esc", Cancel),
        ("backspace", Backspace),
        ("f1", Help),
        ("alt+f1", Drives(Side::Left)),
        ("alt+f2", Drives(Side::Right)),
        ("f3", View),
        ("alt+f3", ViewAlt),
        ("ctrl+f3", Sort(SortMode::Name)),
        ("f4", EditParams),
        ("f2", NewImage),
        ("ctrl+f4", Sort(SortMode::Ext)),
        ("f5", Copy),
        ("alt+f5", CopyRaw),
        ("ctrl+f5", Sort(SortMode::Size)),
        ("f6", Move),
        ("ctrl+f6", Sort(SortMode::Unsorted)),
        ("ctrl+f8", Sort(SortMode::Date)),
        ("f7", Compact),
        ("alt+f7", Find),
        ("shift+f7", FindNext),
        ("shift+enter", RunEmulator),
        ("f8", Delete),
        ("del", Delete),
        ("f9", RenameOnly),
        ("f10", Menu),
        ("shift+f9", SaveSetup),
        ("ctrl+x", Quit),
        ("alt+x", Quit),
        ("alt+l", Label),
        ("ctrl+q", QuickView),
        ("ctrl+l", InfoPanel),
        ("ctrl+1", PanelMode(crate::panel::PanelMode::Brief)),
        ("ctrl+2", PanelMode(crate::panel::PanelMode::Medium)),
        ("ctrl+3", PanelMode(crate::panel::PanelMode::Full)),
        ("ctrl+4", PanelMode(crate::panel::PanelMode::Wide)),
        ("alt+c", TrdClean),
        ("alt+p", TrdPack),
        ("alt+r", ToggleHobeta),
        ("alt+s", LocalFind),
        ("+", MarkMask),
        ("-", UnmarkMask),
    ];
    table.iter().map(|(k, a)| (k.to_string(), *a)).collect()
}

/// Where the key goes; decides the Esc-prefix and plain-character handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctx {
    /// Panels: Esc starts a prefix (`Esc 5` = F5, `Esc c` = Alt+C, `Esc Esc` = Cancel).
    Panel,
    /// The viewer: F4 always cycles modes, F8 encodings; plain characters are passed as text.
    Viewer,
    /// Dialogs, input lines, help: plain characters are text; Esc cancels at once.
    Modal,
    /// The focus in the quick view or info panel (Tab): keys as in the panels,
    /// but Esc is Cancel at once (back to the files), with no Esc prefix.
    View,
}

impl Ctx {
    /// Where keys go in `mode`.
    pub fn from_mode(mode: &Mode) -> Ctx {
        match mode {
            Mode::Normal => Ctx::Panel,
            Mode::Viewer(_) => Ctx::Viewer,
            _ => Ctx::Modal,
        }
    }

    /// Where keys go in `app` now: as [`Ctx::from_mode`], but [`Ctx::View`]
    /// while the focus is in the quick view or info panel, [`Ctx::Modal`] while the error
    /// window is open.
    pub fn of(app: &App) -> Ctx {
        if app.error_window().is_some() {
            return Ctx::Modal;
        }
        match Ctx::from_mode(&app.mode) {
            Ctx::Panel if app.view_focused() => Ctx::View,
            ctx => ctx,
        }
    }
}

/// How long an Esc prefix waits for the next key.
pub const ESC_TIMEOUT: Duration = Duration::from_secs(1);

/// Turns terminal key events into actions; keeps the pending Esc prefix.
#[derive(Default)]
pub struct KeyResolver {
    esc: Option<Instant>,
}

impl KeyResolver {
    pub fn new() -> KeyResolver {
        KeyResolver::default()
    }

    /// Drops a pending Esc prefix (a mouse action comes in between).
    pub fn reset(&mut self) {
        self.esc = None;
    }

    pub fn feed(&mut self, ev: KeyEvent, cfg: &Config, ctx: Ctx, now: Instant) -> Option<Action> {
        let spec = KeySpec::from_event(&ev);
        let plain = |s: &KeySpec| s.mods.is_empty();
        // Hard-wired so that no config can leave a window without a way out: plain
        // F10 and Esc close the viewer, the menu, dialogs, input lines and the help.
        // In the panels F10 is a key of the table (the menu by default).
        if let Some(s) = spec {
            if matches!(ctx, Ctx::Viewer | Ctx::Modal) && s.code == KeyCode::F(10) && plain(&s) {
                self.esc = None;
                return Some(Action::Cancel);
            }
            if ctx != Ctx::Panel && s.code == KeyCode::Esc && plain(&s) {
                self.esc = None;
                return Some(Action::Cancel);
            }
        }
        if let Some(t) = self.esc.take() {
            if now.saturating_duration_since(t) <= ESC_TIMEOUT && ctx == Ctx::Panel {
                if let Some(s) = spec.filter(plain) {
                    let target = match s.code {
                        KeyCode::Esc => return Some(Action::Cancel),
                        KeyCode::Char(d @ '1'..='9') => Some(KeySpec::new(KeyCode::F(d as u8 - b'0'), KeyModifiers::NONE)),
                        KeyCode::Char('0') => Some(KeySpec::new(KeyCode::F(10), KeyModifiers::NONE)),
                        KeyCode::Char(c) if c.is_alphabetic() => Some(KeySpec::new(KeyCode::Char(c), KeyModifiers::ALT)),
                        _ => None,
                    };
                    if let Some(t) = target {
                        return cfg.keys.get(&t.to_string()).copied();
                    }
                }
            }
        }
        let spec = spec?;
        if ctx == Ctx::Panel && spec.code == KeyCode::Esc && plain(&spec) {
            self.esc = Some(now);
            return None;
        }
        if ctx == Ctx::Viewer && spec.code == KeyCode::F(4) && plain(&spec) {
            return Some(Action::EditParams);
        }
        // F7 (FAR's search key): the viewer takes `Compact` as the search.
        if ctx == Ctx::Viewer && spec.code == KeyCode::F(7) && plain(&spec) {
            return Some(Action::Compact);
        }
        // F8 (FAR's encoding key): the viewer takes `Delete` as the next encoding.
        if ctx == Ctx::Viewer && spec.code == KeyCode::F(8) && plain(&spec) {
            return Some(Action::Delete);
        }
        if matches!(ctx, Ctx::Viewer | Ctx::Modal) && plain(&spec) {
            if let KeyCode::Char(c) = ev.code {
                return Some(Action::Char(c));
            }
        }
        if let Some(a) = cfg.keys.get(&spec.to_string()) {
            return Some(*a);
        }
        match ev.code {
            KeyCode::Char(c) if plain(&spec) => Some(Action::Char(c)),
            _ => None,
        }
    }
}
