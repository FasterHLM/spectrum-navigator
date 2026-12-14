//! Modal dialogs (`cquestion`, input windows): state, keys and drawing.

use std::cell::Cell;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::Action;
use crate::layout::{clean, draw_frame, tail, truncate, width};
use crate::ops::Op;
use crate::theme;

const HINT_CONFIRM: &str = "Enter - Yes   Esc - No";
const HINT_INPUT: &str = "Enter - OK   Esc - Cancel";
const BUTTON_GAP: u16 = 2;

fn button_label(name: &str) -> String {
    format!("[ {name} ]")
}

/// Width of the whole button row.
fn buttons_width(names: &[String]) -> usize {
    let n = names.len();
    names.iter().map(|b| width(&button_label(b))).sum::<usize>() + n.saturating_sub(1) * BUTTON_GAP as usize
}

/// One line of an input dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub label: String,
    pub text: String,
    /// Longest text in characters.
    pub max: usize,
    /// Untouched default: the first typed character replaces it.
    fresh: bool,
    /// The text cursor: a character index, 0..=chars (at the end at first).
    pos: usize,
    /// A check box row (`[x] label`) instead of a text: its state; Space or a
    /// click toggles it, its value is `1` or `0`.
    pub check: Option<bool>,
}

impl Field {
    pub fn new(label: &str, text: &str, max: usize) -> Field {
        Field { label: label.to_string(), text: text.to_string(), max, fresh: true, pos: text.chars().count(), check: None }
    }

    /// A check box row.
    pub fn check(label: &str, on: bool) -> Field {
        Field { check: Some(on), ..Field::new(label, "", 0) }
    }

    /// The text cursor (a character index), kept within the text.
    pub fn cursor(&self) -> usize {
        self.pos.min(self.text.chars().count())
    }

    /// Editing keys of a field: arrows, Home/End move the cursor (and keep the
    /// default text), Backspace/Del erase before/at it, a character goes in at
    /// it (replacing an untouched default). `false`: not an editing key.
    fn edit(&mut self, a: &Action) -> bool {
        if let Some(on) = &mut self.check {
            let hit = matches!(a, Action::Char(' '));
            if hit {
                *on = !*on;
            }
            return hit;
        }
        if matches!(a, Action::Char(c) if !c.is_control()) && std::mem::take(&mut self.fresh) {
            self.text.clear();
            self.pos = 0;
        }
        let done = edit_text(&mut self.text, &mut self.pos, self.max, a);
        if done {
            self.fresh = false;
        }
        done
    }
}

/// Edits one line of text at cursor `pos` (a character index, clamped first):
/// Left/Right/Home/End move it, Backspace/Del erase before/at it, a character
/// goes in at it while the text is shorter than `max` characters.
/// `false`: `a` is not an editing key (the text and the cursor are unchanged).
pub fn edit_text(text: &mut String, pos: &mut usize, max: usize, a: &Action) -> bool {
    let n = text.chars().count();
    let p = (*pos).min(n);
    let byte_at = |t: &String, i: usize| t.char_indices().nth(i).map_or(t.len(), |(b, _)| b);
    match a {
        Action::Left => *pos = p.saturating_sub(1),
        Action::Right => *pos = (p + 1).min(n),
        Action::Home => *pos = 0,
        Action::End => *pos = n,
        Action::Char(c) if !c.is_control() => {
            if n < max {
                let at = byte_at(text, p);
                text.insert(at, *c);
                *pos = p + 1;
            }
        }
        Action::Backspace => {
            if p > 0 {
                let at = byte_at(text, p - 1);
                text.remove(at);
                *pos = p - 1;
            }
        }
        Action::Delete => {
            if p < n {
                let at = byte_at(text, p);
                text.remove(at);
            }
        }
        _ => return false,
    }
    true
}

/// The part of `text` a field `w` cells wide shows with the cursor at character
/// `pos`: the end of the text before the cursor (room left for the cursor cell)
/// and what follows; and the cells before the cursor.
pub fn caret_view(text: &str, pos: usize, w: usize) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let pos = pos.min(chars.len());
    let before = tail(&chars[..pos].iter().collect::<String>(), w.saturating_sub(1));
    let after: String = chars[pos..].iter().collect();
    (truncate(&format!("{before}{after}"), w), width(&before))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    Confirm { lines: Vec<String>, op: Op },
    Input { title: String, fields: Vec<Field>, focus: usize, op: Op },
    /// Text lines and a row of buttons (`Overwrite / All / Skip / Cancel`, the last one
    /// Cancel; or the sizes of a new SD image). Esc closes it without an answer.
    /// `pick_by_letter`: a typed first letter takes its button at once (the size window: no).
    Choice { title: String, lines: Vec<String>, buttons: Vec<String>, focus: usize, pick_by_letter: bool, op: Op },
    /// A vertical menu list (SN style): `(name, description)` rows, one focused. Up/Down/Home/End
    /// move, a letter jumps to the next name starting with it, Enter takes, Esc closes.
    /// `heads[i]` marks row `i` as a group header (not selectable, no description; empty: none).
    List { title: String, items: Vec<(String, String)>, heads: Vec<bool>, focus: usize, top: Cell<usize>, op: Op },
}

pub fn confirm<S: Into<String>>(lines: impl IntoIterator<Item = S>, op: Op) -> Dialog {
    Dialog::Confirm { lines: lines.into_iter().map(Into::into).collect(), op }
}

pub fn choice<S: Into<String>>(lines: impl IntoIterator<Item = S>, buttons: &[&str], op: Op) -> Dialog {
    Dialog::Choice {
        title: "Confirmation".to_string(),
        lines: lines.into_iter().map(Into::into).collect(),
        buttons: buttons.iter().map(|b| b.to_string()).collect(),
        focus: 0,
        pick_by_letter: true,
        op,
    }
}

/// A choice under its own title, the cursor on button `focus` (a value the size window
/// starts at), not the first one. Only arrows/Tab + Enter or the mouse answer it: typed
/// characters do nothing (a stray digit must not make a 32 GB image).
pub fn choice_titled<S: Into<String>>(
    title: &str,
    lines: impl IntoIterator<Item = S>,
    buttons: &[&str],
    focus: usize,
    op: Op,
) -> Dialog {
    let mut d = choice(lines, buttons, op);
    if let Dialog::Choice { title: t, focus: f, buttons, pick_by_letter, .. } = &mut d {
        *pick_by_letter = false;
        *t = title.to_string();
        *f = focus.min(buttons.len().saturating_sub(1));
    }
    d
}

/// A list dialog, the cursor on the first row.
pub fn list(title: &str, items: Vec<(String, String)>, op: Op) -> Dialog {
    list_at(title, items, 0, op)
}

/// A list dialog, the cursor on row `focus` (the last row at most).
pub fn list_at(title: &str, items: Vec<(String, String)>, focus: usize, op: Op) -> Dialog {
    let focus = focus.min(items.len().saturating_sub(1));
    Dialog::List { title: title.to_string(), items, heads: Vec::new(), focus, top: Cell::new(0), op }
}

/// A list with group headers: `rows` are `(name, description, is_header)`. The cursor skips the
/// headers; it starts on row `focus`, or the next selectable row when that is a header.
pub fn list_grouped(title: &str, rows: Vec<(String, String, bool)>, focus: usize, op: Op) -> Dialog {
    let heads: Vec<bool> = rows.iter().map(|r| r.2).collect();
    let items = rows.into_iter().map(|r| (r.0, r.1)).collect();
    let mut d = list_at(title, items, focus, op);
    if let Dialog::List { heads: h, focus, .. } = &mut d {
        *h = heads;
        if h.get(*focus).copied().unwrap_or(false) {
            *focus = (*focus..h.len()).find(|&i| !h[i]).or_else(|| (0..*focus).rev().find(|&i| !h[i])).unwrap_or(0);
        }
    }
    d
}

pub fn input(title: &str, fields: Vec<Field>, op: Op) -> Dialog {
    Dialog::Input { title: title.to_string(), fields, focus: 0, op }
}

/// Commands > About: the program, its version and copyrights; OK or Esc closes.
pub fn about() -> Dialog {
    choice_titled("About", crate::help::about_lines(), &["OK"], 0, Op::About)
}

/// Options > Copy settings: Hobeta naming and auto-move (check boxes) and the
/// Hobeta start address (0-65535).
pub fn copy_settings(no_hob_naming: bool, auto_move: bool, addr: u16) -> Dialog {
    input(
        "Copy settings",
        vec![
            Field::check("Auto-move after delete", auto_move),
            Field::check("Hobeta naming of pieces", no_hob_naming),
            Field::new("Hobeta start address", &addr.to_string(), 5),
        ],
        Op::CopySettings,
    )
}

/// Screen places of a dialog drawn in an area (see [`Dialog::geometry`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogGeom {
    pub frame: Rect,
    /// One row per input field: where its text goes.
    pub fields: Vec<Rect>,
    /// `Enter - Yes` / `Enter - OK`.
    pub accept: Rect,
    /// `Esc - No` / `Esc - Cancel`.
    pub cancel: Rect,
    /// One rect per button of a choice dialog (empty for the others).
    pub buttons: Vec<Rect>,
    /// One full-width rect per row of a list dialog (empty for the others).
    pub rows: Vec<Rect>,
    /// Index of the item shown in `rows[0]` (a clipped list scrolls).
    pub first: usize,
}

/// What a key did to the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    Accept,
}

/// The text of a list row: the name padded to `name_w`, then ` - description`.
fn list_row(name: &str, desc: &str, name_w: usize) -> String {
    format!("{name:<name_w$}  - {desc}")
}

/// Frame and row rects of a list dialog: one blank column inside each border, the rows
/// right under the top border.
fn list_geometry(title: &str, items: &[(String, String)], heads: &[bool], focus: usize, top: &Cell<usize>, area: Rect) -> DialogGeom {
    let head = |i: usize| heads.get(i).copied().unwrap_or(false);
    let name_w = items.iter().enumerate().filter(|(i, _)| !head(*i)).map(|(_, i)| width(&i.0)).max().unwrap_or(0);
    let text_w = items.iter().enumerate().map(|(k, i)| if head(k) { width(&i.0) + 1 } else { width(&list_row(&i.0, &i.1, name_w)) }).max().unwrap_or(0);
    let w = (text_w.max(width(title) + 2) + 4).min(area.width as usize) as u16;
    let visible = items.len().min(area.height.saturating_sub(2) as usize);
    let h = (visible as u16 + 2).min(area.height);
    let frame = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    let inner = Rect::new(frame.x + 1, frame.y + 1, w.saturating_sub(2), h.saturating_sub(2));
    // The window keeps the focus in view and stays put while it does.
    let first = top.get().min(items.len() - visible);
    let first = if focus < first { focus } else if focus >= first + visible { focus + 1 - visible } else { first };
    top.set(first);
    let rows = (0..visible as u16).map(|i| Rect::new(inner.x, inner.y + i, inner.width, 1).intersection(inner)).collect();
    DialogGeom { frame, fields: Vec::new(), accept: Rect::default(), cancel: Rect::default(), buttons: Vec::new(), rows, first }
}

impl Dialog {
    pub fn op(&self) -> &Op {
        match self {
            Dialog::Confirm { op, .. } | Dialog::Input { op, .. } | Dialog::Choice { op, .. } | Dialog::List { op, .. } => op,
        }
    }

    /// Texts of the input fields (empty for a question).
    pub fn values(&self) -> Vec<String> {
        match self {
            Dialog::Confirm { .. } => Vec::new(),
            Dialog::Choice { focus, .. } | Dialog::List { focus, .. } => vec![focus.to_string()],
            Dialog::Input { fields, .. } => fields
                .iter()
                .map(|f| match f.check {
                    Some(on) => u8::from(on).to_string(),
                    None => f.text.clone(),
                })
                .collect(),
        }
    }

    pub fn key(&mut self, a: Action) -> Outcome {
        // `+` and `-` arrive as the mask commands; in a text field they are characters.
        let a = match a {
            Action::MarkMask => Action::Char('+'),
            Action::UnmarkMask => Action::Char('-'),
            a => a,
        };
        match a {
            Action::Enter => return Outcome::Accept,
            Action::Cancel => return Outcome::Close,
            _ => {}
        }
        if let Dialog::List { items, heads, focus, .. } = self {
            let head = |i: usize| heads.get(i).copied().unwrap_or(false);
            let n = items.len();
            match a {
                Action::Down => {
                    if let Some(i) = (*focus + 1..n).find(|&i| !head(i)) {
                        *focus = i;
                    }
                }
                Action::Up => {
                    if let Some(i) = (0..*focus).rev().find(|&i| !head(i)) {
                        *focus = i;
                    }
                }
                Action::Home | Action::PgUp => *focus = (0..n).find(|&i| !head(i)).unwrap_or(0),
                Action::End | Action::PgDn => *focus = (0..n).rev().find(|&i| !head(i)).unwrap_or(0),
                // A letter moves to the next name starting with it (cycling), no accept.
                Action::Char(c) => {
                    let c = c.to_lowercase().next();
                    let first = |i: usize| items[i].0.chars().next().and_then(|f| f.to_lowercase().next());
                    if let Some(i) = (1..=n).map(|k| (*focus + k) % n).find(|&i| !head(i) && first(i) == c) {
                        *focus = i;
                    }
                }
                _ => {}
            }
            return Outcome::Stay;
        }
        if let Dialog::Choice { buttons, focus, pick_by_letter, .. } = self {
            let n = buttons.len();
            if n == 0 {
                return Outcome::Stay;
            }
            match a {
                Action::Right | Action::Tab => *focus = (*focus + 1) % n,
                Action::Left => *focus = (*focus + n - 1) % n,
                // A first letter picks its button at once, whatever the case.
                Action::Char(c) if *pick_by_letter => {
                    let c = c.to_lowercase().next();
                    let hit = buttons.iter().position(|b| b.chars().next().and_then(|f| f.to_lowercase().next()) == c);
                    if let Some(i) = hit {
                        *focus = i;
                        return Outcome::Accept;
                    }
                }
                _ => {}
            }
            return Outcome::Stay;
        }
        let Dialog::Input { fields, focus, .. } = self else { return Outcome::Stay };
        let n = fields.len();
        match a {
            Action::Tab | Action::Down => *focus = (*focus + 1) % n,
            Action::Up => *focus = (*focus + n - 1) % n,
            a => {
                fields[*focus].edit(&a);
            }
        }
        Outcome::Stay
    }

    /// Makes field `i` the current one (a click on it); a check box also toggles.
    pub fn focus_field_click(&mut self, i: usize) {
        if let Dialog::Input { fields, focus, .. } = self {
            if let Some(f) = fields.get_mut(i) {
                *focus = i;
                if let Some(on) = &mut f.check {
                    *on = !*on;
                }
            }
        }
    }

/// Makes field `i` the current one (a click on it).
    pub fn focus_field(&mut self, i: usize) {
        if let Dialog::Input { fields, focus, .. } = self {
            if i < fields.len() {
                *focus = i;
            }
        }
    }

    /// Makes button `i` the current one (a click on it).
    pub fn focus_button(&mut self, i: usize) {
        if let Dialog::Choice { buttons, focus, .. } = self {
            if i < buttons.len() {
                *focus = i;
            }
        }
    }

    /// Makes row `i` of a list the current one (a click on it); false for a group header,
    /// which cannot be.
    pub fn focus_row(&mut self, i: usize) -> bool {
        if let Dialog::List { items, heads, focus, .. } = self {
            if i < items.len() && !heads.get(i).copied().unwrap_or(false) {
                *focus = i;
                return true;
            }
        }
        false
    }

    fn title_hint(&self) -> (&str, &'static str) {
        match self {
            Dialog::Choice { title, .. } | Dialog::List { title, .. } => (title.as_str(), ""),
            Dialog::Confirm { .. } => ("Confirmation", HINT_CONFIRM),
            Dialog::Input { title, .. } => (title.as_str(), HINT_INPUT),
        }
    }

    /// Where [`Dialog::draw`] puts the dialog centred in `area`: its frame,
    /// the input fields (one row each) and the two key hints.
    pub fn geometry(&self, area: Rect) -> DialogGeom {
        if let Dialog::List { title, items, heads, focus, top, .. } = self {
            return list_geometry(title, items, heads, *focus, top, area);
        }
        let (title, hint) = self.title_hint();
        let label_w = match self {
            Dialog::Input { fields, .. } => fields.iter().filter(|f| f.check.is_none()).map(|f| width(&f.label)).max().unwrap_or(0),
            _ => 0,
        };
        let field_w = match self {
            Dialog::Input { fields, .. } => fields.iter().map(|f| f.max + 1).max().unwrap_or(1).clamp(12, 40),
            _ => 0,
        };
        let body_w = match self {
            Dialog::Confirm { lines, .. } | Dialog::Choice { lines, .. } => {
                let text = lines.iter().map(|l| width(&clean(l))).max().unwrap_or(0);
                match self {
                    Dialog::Choice { buttons, .. } => text.max(buttons_width(buttons)),
                    _ => text,
                }
            }
            Dialog::Input { fields, .. } => {
                let checks = fields.iter().filter(|f| f.check.is_some()).map(|f| width(&f.label) + 4).max().unwrap_or(0);
                (label_w + 1 + field_w).max(checks)
            }
            Dialog::List { .. } => 0,
        };
        let rows = match self {
            Dialog::Confirm { lines, .. } | Dialog::Choice { lines, .. } => lines.len(),
            Dialog::List { items, .. } => items.len(),
            Dialog::Input { fields, .. } => fields.len(),
        };
        let w = (body_w.max(width(hint)).max(width(title) + 4) + 6).min(area.width as usize) as u16;
        let h = (rows as u16 + 4).min(area.height);
        let frame = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
        let fx = frame.x + 2 + label_w as u16 + 1;
        let fw = (frame.x + w - 2).saturating_sub(fx);
        let n_fields = match self {
            Dialog::Confirm { .. } | Dialog::Choice { .. } | Dialog::List { .. } => 0,
            Dialog::Input { fields, .. } => fields.len(),
        };
        let fields = (0..n_fields)
            .map(|i| {
                let check = matches!(self, Dialog::Input { fields, .. } if fields[i].check.is_some());
                if check {
                    Rect::new(frame.x + 2, frame.y + 1 + i as u16, w.saturating_sub(4), 1)
                } else {
                    Rect::new(fx, frame.y + 1 + i as u16, fw, 1)
                }
            })
            .collect();
        // The hint line, centred and cut to the inner width.
        let inner = (w - 4) as usize;
        let shown = truncate(hint, inner);
        let pad = inner.saturating_sub(width(&shown)) / 2;
        let (hx, hy) = (frame.x + 2 + pad as u16, frame.y + h - 2);
        let visible = Rect::new(hx, hy, width(shown.trim_end()) as u16, 1);
        let part = |text: &str| {
            // A label renamed in HINT_* but not here must not silently become
            // a hit area at the start of the hint.
            debug_assert!(hint.contains(text), "{text:?} is not in the hint {hint:?}");
            let Some(at) = hint.find(text) else { return Rect::default() };
            Rect::new(hx + width(&hint[..at]) as u16, hy, width(text) as u16, 1).intersection(visible)
        };
        let (accept, cancel) = match self {
            Dialog::Confirm { .. } => (part("Enter - Yes"), part("Esc - No")),
            Dialog::Input { .. } => (part("Enter - OK"), part("Esc - Cancel")),
            Dialog::Choice { .. } | Dialog::List { .. } => (Rect::default(), Rect::default()),
        };
        let mut buttons = Vec::new();
        if let Dialog::Choice { buttons: names, .. } = self {
            let right = frame.x + w - 2;
            let mut x = frame.x + 2 + (inner.saturating_sub(buttons_width(names)) / 2) as u16;
            for b in names {
                let bw = width(&button_label(b)) as u16;
                let r = Rect::new(x.min(right), hy, bw, 1).intersection(Rect::new(frame.x + 2, hy, inner as u16, 1));
                buttons.push(r);
                x = x.saturating_add(bw + BUTTON_GAP);
            }
        }
        DialogGeom { frame, fields, accept, cancel, buttons, rows: Vec::new(), first: 0 }
    }

    /// Draws the dialog centred in `area`; returns the text cursor of an input dialog.
    pub fn draw(&self, buf: &mut Buffer, area: Rect) -> Option<(u16, u16)> {
        let (title, hint) = self.title_hint();
        let g = self.geometry(area);
        let r = g.frame;
        draw_frame(buf, r, title);
        if let Dialog::List { items, heads, focus, .. } = self {
            let head = |i: usize| heads.get(i).copied().unwrap_or(false);
            let name_w = items.iter().enumerate().filter(|(i, _)| !head(*i)).map(|(_, i)| width(&i.0)).max().unwrap_or(0);
            for (k, (rr, (name, desc))) in g.rows.iter().zip(items.iter().skip(g.first)).enumerate() {
                if head(g.first + k) {
                    buf.set_string(rr.x, rr.y, " ".repeat(rr.width as usize), theme::dialog_text());
                    buf.set_string(rr.x + 1, rr.y, truncate(name, (rr.width as usize).saturating_sub(2)), theme::dialog_list_item());
                    continue;
                }
                let focused = g.first + k == *focus;
                let (base, accent) = if focused { (theme::dialog_list_cursor(), theme::dialog_list_cursor()) } else { (theme::dialog_text(), theme::dialog_list_item()) };
                buf.set_string(rr.x, rr.y, " ".repeat(rr.width as usize), base);
                let text = truncate(&list_row(name, desc, name_w), (rr.width as usize).saturating_sub(2));
                let name_len = width(name).min(width(&text));
                let head: String = text.chars().take(name_len).collect();
                let tail_part: String = text.chars().skip(name_len).collect();
                buf.set_string(rr.x + 1, rr.y, head, accent);
                buf.set_string(rr.x + 1 + name_len as u16, rr.y, tail_part, base);
            }
            return None;
        }
        let inner = (r.width - 4) as usize;
        let mut cursor = None;
        match self {
            Dialog::List { .. } => {}
            Dialog::Confirm { lines, .. } | Dialog::Choice { lines, .. } => {
                for (i, l) in lines.iter().enumerate() {
                    let l = truncate(&clean(l), inner);
                    let pad = inner.saturating_sub(width(&l)) / 2;
                    buf.set_string(r.x + 2 + pad as u16, r.y + 1 + i as u16, l.trim_end(), theme::dialog_text());
                }
            }
            Dialog::Input { fields, focus, .. } => {
                for (i, (f, fr)) in fields.iter().zip(&g.fields).enumerate() {
                    if let Some(on) = f.check {
                        let box_ = if on { "[x]" } else { "[ ]" };
                        buf.set_string(r.x + 2, fr.y, format!("{box_} {}", f.label), theme::dialog_text());
                        if i == *focus {
                            buf.set_string(r.x + 2, fr.y, box_, theme::dialog_input());
                            cursor = Some((r.x + 3, fr.y));
                        }
                        continue;
                    }
                    buf.set_string(r.x + 2, fr.y, &f.label, theme::dialog_text());
                    let fw = fr.width as usize;
                    let (shown, at) = caret_view(&f.text, f.cursor(), fw);
                    buf.set_string(fr.x, fr.y, &shown, theme::dialog_input());
                    if i == *focus {
                        cursor = Some((fr.x + at as u16, fr.y));
                    }
                }
            }
        }
        if let Dialog::Choice { buttons, focus, .. } = self {
            for (i, (b, br)) in buttons.iter().zip(&g.buttons).enumerate() {
                let style = if i == *focus { theme::dialog_input() } else { theme::dialog_button() };
                buf.set_string(br.x, br.y, truncate(&button_label(b), br.width as usize), style);
            }
            return None;
        }
        let hint = truncate(hint, inner);
        let pad = inner.saturating_sub(width(&hint)) / 2;
        buf.set_string(r.x + 2 + pad as u16, r.y + r.height - 2, hint.trim_end(), theme::dialog_text());
        cursor
    }
}
