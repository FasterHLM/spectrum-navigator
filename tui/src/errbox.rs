//! The error window: a failed command's message in a box of its own on red (FAR's
//! error dialogs), the text wrapped, an `[ OK ]` button. Enter, Esc, Space or a click
//! close it; other keys do nothing (as in FAR). Notes that are no failure (`Cancelled: copied N of M`,
//! `Showing N of M`, `Repaired N folders`) stay in the status line instead.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::layout::{clean, draw_frame_in, truncate, width};
use crate::theme;

pub const TITLE: &str = "Error";
pub const BUTTON: &str = "[ OK ]";
/// Widest text line of the window (wider messages wrap).
const MAX_TEXT: usize = 60;

/// Whether `msg` is a note for the status line rather than an error: the operation was
/// cancelled by the user, a list was cut short.
pub fn is_note(msg: &str) -> bool {
    msg == "Cancelled"
        || msg == "Panels are identical"
        || msg.strip_suffix(" different").is_some_and(|n| n.parse::<usize>().is_ok())
        || ["Cancelled: ", "Showing ", "Repaired ", "Done: "].iter().any(|p| msg.starts_with(p))
        // A ZXDB program whose files are not given (denied, never released).
        || msg.ends_with(": no files")
        // Alt+F7 outside a TOSEC category.
        || msg == crate::zxart::tosec::OPEN_CATEGORY
}

/// `msg` cut into lines of at most `w` columns, at spaces where it can (a longer word
/// is cut); its own line breaks are kept.
pub fn wrap(msg: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let mut out = Vec::new();
    for para in msg.split('\n') {
        let mut line = String::new();
        for word in clean(para).split(' ') {
            let mut word = word.to_string();
            loop {
                let room = if line.is_empty() { w } else { w.saturating_sub(width(&line) + 1) };
                if width(&word) <= room {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    line.push_str(&word);
                    break;
                }
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                    continue;
                }
                // A word longer than the line: as much as fits, the rest on the next.
                let head = cut(&word, w);
                let n = head.chars().count().max(1);
                out.push(head);
                word = word.chars().skip(n).collect();
                if word.is_empty() {
                    break;
                }
            }
        }
        out.push(line);
    }
    while out.len() > 1 && out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// The start of `s` that fits in `w` columns (no cut mark).
fn cut(s: &str, w: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if width(&format!("{out}{c}")) > w {
            break;
        }
        out.push(c);
    }
    out
}

/// Where the window for `msg` goes, centred in `area`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrGeom {
    pub frame: Rect,
    pub button: Rect,
    pub lines: Vec<String>,
}

pub fn geometry(msg: &str, area: Rect) -> ErrGeom {
    let max_text = (area.width as usize).saturating_sub(10).clamp(1, MAX_TEXT);
    let mut lines = wrap(msg, max_text);
    // Frame, a blank line, the button: 4 rows besides the text.
    let room = (area.height as usize).saturating_sub(4).max(1);
    if lines.len() > room {
        lines.truncate(room);
        if let Some(l) = lines.last_mut() {
            *l = format!("{}...", truncate(l, max_text.saturating_sub(3)));
        }
    }
    let text_w = lines.iter().map(|l| width(l)).max().unwrap_or(0).max(width(BUTTON)).max(width(TITLE) + 2);
    let w = ((text_w + 6) as u16).min(area.width);
    let h = ((lines.len() + 4) as u16).min(area.height);
    let frame = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    let bw = (width(BUTTON) as u16).min(w.saturating_sub(2));
    let button = Rect::new(frame.x + (w - bw) / 2, frame.y + h.saturating_sub(2), bw, 1);
    ErrGeom { frame, button, lines }
}

/// Draws the window for `msg` over `area`.
pub fn draw(buf: &mut Buffer, area: Rect, msg: &str) {
    if area.width < 8 || area.height < 4 {
        return;
    }
    let g = geometry(msg, area);
    let r = g.frame;
    draw_frame_in(buf, r, "", theme::error_text());
    let t = format!(" {TITLE} ");
    buf.set_string(r.x + (r.width.saturating_sub(width(&t) as u16)) / 2, r.y, t, theme::error_title());
    let inner = (r.width as usize).saturating_sub(4);
    for (i, l) in g.lines.iter().enumerate() {
        let l = truncate(l, inner);
        let pad = inner.saturating_sub(width(&l)) / 2;
        buf.set_string(r.x + 2 + pad as u16, r.y + 1 + i as u16, l.trim_end(), theme::error_text());
    }
    buf.set_string(g.button.x, g.button.y, truncate(BUTTON, g.button.width as usize), theme::error_button());
}
