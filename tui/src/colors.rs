//! Options > Colors, as FAR's: a list of groups (Panel, Dialog, Menu...), the
//! colours of the chosen group, and a window that picks one of the 16 text
//! and 16 background colours with a sample line, OK and Cancel. The last item,
//! Schemes, sets all colours at once (SN, FAR, Black). Esc goes back a level.
//! The dialog itself is drawn in SN's colours whatever is chosen.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

use crate::app::Action;
use crate::config::Colors;
use crate::layout::{draw_frame, draw_frame_in, truncate, width};
use crate::theme::{self, El, Pair, Scheme, ELEMENTS, GROUPS, SCHEMES};

/// The last item of the group list.
const SCHEMES_ITEM: &str = "Schemes";
const TITLE: &str = "Colors";
/// The sample of a colour in the list of a group.
const SAMPLE: &str = " Text ";
const OK: &str = "[ OK ]";
const CANCEL: &str = "[ Cancel ]";
/// The colour window: size, the left column of the two grids.
const PICK_W: u16 = 36;
const PICK_H: u16 = 11;
const FG_X: u16 = 3;
const BG_X: u16 = 20;
/// Cells of one colour in a grid.
const SWATCH: u16 = 3;

/// What has the cursor in the colour window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Fg,
    Bg,
    Ok,
    Cancel,
}

/// The colour window: the colour being changed and the pair picked so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picker {
    pub el: El,
    pub pair: Pair,
    pub focus: Focus,
}

/// The list open over the group list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    /// The colours of group `group` (an index of [`GROUPS`]).
    Elements { group: usize, focus: usize },
    Schemes { focus: usize },
}

/// The dialog: the group list (`top`: its cursor; the last row is Schemes),
/// the list over it and the colour window over that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColorsDlg {
    pub top: usize,
    pub sub: Option<Sub>,
    pub pick: Option<Picker>,
}

/// What a key or click asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Stay,
    /// The dialog is closed.
    Close,
    /// OK in the colour window: the colour gets the pair.
    Apply(El, Pair),
    /// A scheme picked: all colours are the scheme's.
    Scheme(Scheme),
}

/// The colours of group `group`, in the order of [`ELEMENTS`].
pub fn elements_of(group: usize) -> Vec<El> {
    let g = GROUPS.get(group).map(|g| g.0);
    ELEMENTS.iter().filter(|e| Some(e.group) == g).map(|e| e.el).collect()
}

fn top_labels() -> Vec<String> {
    GROUPS.iter().map(|g| g.1.to_string()).chain([SCHEMES_ITEM.to_string()]).collect()
}

fn element_labels(group: usize) -> Vec<String> {
    elements_of(group).iter().map(|e| e.info().label.to_string()).collect()
}

fn scheme_labels() -> Vec<String> {
    SCHEMES.iter().map(|s| s.2.to_string()).collect()
}

/// A movement key in a list of `labels`: arrows go round, a letter goes to the
/// next row starting with it.
fn list_nav(focus: &mut usize, labels: &[String], a: Action) {
    let n = labels.len();
    if n == 0 {
        return;
    }
    match a {
        Action::Down => *focus = (*focus + 1) % n,
        Action::Up => *focus = (*focus + n - 1) % n,
        Action::Home | Action::PgUp => *focus = 0,
        Action::End | Action::PgDn => *focus = n - 1,
        Action::Char(c) => {
            let c = c.to_lowercase().next();
            let first = |i: usize| labels[i].chars().next().and_then(|f| f.to_lowercase().next());
            if let Some(i) = (1..=n).map(|k| (*focus + k) % n).find(|&i| first(i) == c) {
                *focus = i;
            }
        }
        _ => {}
    }
}

impl Picker {
    fn new(el: El, colors: &Colors) -> Picker {
        Picker { el, pair: colors.get(el), focus: Focus::Fg }
    }

    /// A movement key: in a grid (4 rows of 4) it moves the colour, on the buttons it
    /// goes from one to the other; Tab goes text grid, background grid, OK, Cancel.
    fn nav(&mut self, a: Action) {
        if a == Action::Tab {
            self.focus = match self.focus {
                Focus::Fg => Focus::Bg,
                Focus::Bg => Focus::Ok,
                Focus::Ok => Focus::Cancel,
                Focus::Cancel => Focus::Fg,
            };
            return;
        }
        let c = match self.focus {
            Focus::Fg => &mut self.pair.fg,
            Focus::Bg => &mut self.pair.bg,
            Focus::Ok | Focus::Cancel => {
                if matches!(a, Action::Left | Action::Right) {
                    self.focus = if self.focus == Focus::Ok { Focus::Cancel } else { Focus::Ok };
                }
                return;
            }
        };
        *c = match a {
            Action::Left if *c % 4 > 0 => *c - 1,
            Action::Right if *c % 4 < 3 => *c + 1,
            Action::Up if *c >= 4 => *c - 4,
            Action::Down if *c < 12 => *c + 4,
            Action::Home => 0,
            Action::End => 15,
            _ => *c,
        };
    }
}

impl ColorsDlg {
    pub fn new() -> ColorsDlg {
        ColorsDlg::default()
    }

    /// Enter on the current row of the topmost list.
    fn enter(&mut self, colors: &Colors) -> Effect {
        match self.sub {
            Some(Sub::Elements { group, focus }) => {
                if let Some(&el) = elements_of(group).get(focus) {
                    self.pick = Some(Picker::new(el, colors));
                }
                Effect::Stay
            }
            Some(Sub::Schemes { focus }) => SCHEMES.get(focus).map_or(Effect::Stay, |s| Effect::Scheme(s.0)),
            None if self.top == GROUPS.len() => {
                let focus = SCHEMES.iter().position(|s| s.0 == colors.scheme).unwrap_or(0);
                self.sub = Some(Sub::Schemes { focus });
                Effect::Stay
            }
            None => {
                self.sub = Some(Sub::Elements { group: self.top, focus: 0 });
                Effect::Stay
            }
        }
    }

    /// OK (`ok`) or Cancel in the colour window: it closes.
    fn finish(&mut self, ok: bool) -> Effect {
        match self.pick.take() {
            Some(p) if ok => Effect::Apply(p.el, p.pair),
            _ => Effect::Stay,
        }
    }

    pub fn key(&mut self, a: Action, colors: &Colors) -> Effect {
        if a == Action::Quit {
            return Effect::Close;
        }
        if let Some(p) = &mut self.pick {
            match a {
                Action::Cancel => return self.finish(false),
                Action::Enter => {
                    let ok = p.focus != Focus::Cancel;
                    return self.finish(ok);
                }
                a => p.nav(a),
            }
            return Effect::Stay;
        }
        match a {
            Action::Enter => return self.enter(colors),
            Action::Cancel if self.sub.is_some() => self.sub = None,
            Action::Cancel => return Effect::Close,
            a => match &mut self.sub {
                Some(Sub::Elements { group, focus }) => list_nav(focus, &element_labels(*group), a),
                Some(Sub::Schemes { focus }) => list_nav(focus, &scheme_labels(), a),
                None => list_nav(&mut self.top, &top_labels(), a),
            },
        }
        Effect::Stay
    }

    /// A click (`double`: a double click) at `at` on a screen `area`: a row runs
    /// as Enter; a click outside the topmost window goes back a level (Esc).
    pub fn click(&mut self, at: Position, double: bool, area: Rect, colors: &Colors) -> Effect {
        let g = self.geometry(area);
        if let (Some(pg), Some(p)) = (&g.pick, &mut self.pick) {
            if let Some(i) = pg.fg.iter().position(|r| r.contains(at)) {
                (p.pair.fg, p.focus) = (i as u8, Focus::Fg);
            } else if let Some(i) = pg.bg.iter().position(|r| r.contains(at)) {
                (p.pair.bg, p.focus) = (i as u8, Focus::Bg);
            } else if pg.ok.contains(at) {
                return self.finish(true);
            } else if pg.cancel.contains(at) || !pg.frame.contains(at) {
                return self.finish(false);
            } else {
                return Effect::Stay;
            }
            return if double { self.finish(true) } else { Effect::Stay };
        }
        if let (Some(sg), Some(sub)) = (&g.sub, &mut self.sub) {
            if let Some(i) = sg.rows.iter().position(|r| r.contains(at)) {
                match sub {
                    Sub::Elements { focus, .. } | Sub::Schemes { focus } => *focus = i,
                }
                return self.enter(colors);
            }
            if sg.frame.contains(at) {
                return Effect::Stay;
            }
            self.sub = None;
            // A click on another group opens it at once.
            if let Some(i) = g.top.rows.iter().position(|r| r.contains(at)) {
                self.top = i;
                return self.enter(colors);
            }
            return Effect::Stay;
        }
        if let Some(i) = g.top.rows.iter().position(|r| r.contains(at)) {
            self.top = i;
            return self.enter(colors);
        }
        if g.top.frame.contains(at) {
            Effect::Stay
        } else {
            Effect::Close
        }
    }

    /// Where [`ColorsDlg::draw`] puts the windows on a screen `area`.
    pub fn geometry(&self, area: Rect) -> ColorsGeom {
        let labels = top_labels();
        let tw = labels.iter().map(|l| width(l)).max().unwrap_or(0).max(width(TITLE) + 2) as u16;
        let th = labels.len() as u16;
        let x = (area.x + area.width / 2).saturating_sub(tw + 12).max(area.x);
        let y = (area.y + area.height / 2).saturating_sub(th / 2 + 6).max(area.y);
        let top = list_geom(area, x, y, tw, th);
        let sub = self.sub.map(|s| {
            let (w, n) = match s {
                Sub::Elements { group, .. } => {
                    let l = element_labels(group);
                    (l.iter().map(|l| width(l)).max().unwrap_or(0) + 2 + width(SAMPLE), l.len())
                }
                Sub::Schemes { .. } => (scheme_labels().iter().map(|l| width(l)).max().unwrap_or(0) + 2, SCHEMES.len()),
            };
            let at = top.rows.get(self.top).map_or(top.frame.y, |r| r.y);
            list_geom(area, top.frame.x + 6, at + 1, w as u16, n as u16)
        });
        let pick = self.pick.map(|_| pick_geom(area));
        ColorsGeom { top, sub, pick }
    }

    /// Draws the dialog. Its own windows are always in SN's colours, so that no
    /// choice (black on black menus) can make it unreadable; the samples show the
    /// colours as they are.
    pub fn draw(&self, buf: &mut Buffer, area: Rect, colors: &Colors) {
        let now = theme::palette();
        theme::set_palette(&theme::SN);
        self.draw_windows(buf, area, colors);
        theme::set_palette(&now);
    }

    fn draw_windows(&self, buf: &mut Buffer, area: Rect, colors: &Colors) {
        let g = self.geometry(area);
        draw_list(buf, &g.top, TITLE, &top_labels(), self.top, |_| None);
        if let (Some(sg), Some(sub)) = (&g.sub, self.sub) {
            match sub {
                Sub::Elements { group, focus } => {
                    let els = elements_of(group);
                    let sample = |i: usize| els.get(i).map(|&el| colors.get(el).style());
                    draw_list(buf, sg, GROUPS[group].1, &element_labels(group), focus, sample);
                }
                Sub::Schemes { focus } => {
                    let marked: Vec<String> =
                        SCHEMES.iter().map(|s| format!("{} {}", if s.0 == colors.scheme { '\u{221a}' } else { ' ' }, s.2)).collect();
                    draw_list(buf, sg, SCHEMES_ITEM, &marked, focus, |_| None);
                }
            }
        }
        if let (Some(pg), Some(p)) = (&g.pick, self.pick) {
            draw_picker(buf, pg, &p);
        }
    }
}

/// Screen places of a list window: the frame and one row per item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListGeom {
    pub frame: Rect,
    pub rows: Vec<Rect>,
}

/// Screen places of the colour window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickGeom {
    pub frame: Rect,
    pub fg: [Rect; 16],
    pub bg: [Rect; 16],
    pub sample: Rect,
    pub ok: Rect,
    pub cancel: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorsGeom {
    pub top: ListGeom,
    pub sub: Option<ListGeom>,
    pub pick: Option<PickGeom>,
}

/// A list of `n` rows `w` cells wide (one blank column each side) at (`x`, `y`),
/// moved to stay in `area`.
fn list_geom(area: Rect, x: u16, y: u16, w: u16, n: u16) -> ListGeom {
    let (fw, fh) = ((w + 4).min(area.width), (n + 2).min(area.height));
    let x = x.min(area.right().saturating_sub(fw)).max(area.x);
    let y = y.min(area.bottom().saturating_sub(fh)).max(area.y);
    let frame = Rect::new(x, y, fw, fh);
    let rows = (0..n).map(|i| Rect::new(x + 1, y + 1 + i, fw.saturating_sub(2), 1).intersection(frame)).collect();
    ListGeom { frame, rows }
}

fn pick_geom(area: Rect) -> PickGeom {
    let (w, h) = (PICK_W.min(area.width), PICK_H.min(area.height));
    let frame = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    let cell = |x0: u16, i: usize| {
        let i = i as u16;
        Rect::new(frame.x + x0 + (i % 4) * SWATCH, frame.y + 2 + i / 4, SWATCH, 1).intersection(frame)
    };
    let (ow, cw) = (width(OK) as u16, width(CANCEL) as u16);
    let bx = frame.x + w.saturating_sub(ow + 3 + cw) / 2;
    let by = frame.y + h.saturating_sub(2);
    PickGeom {
        frame,
        fg: std::array::from_fn(|i| cell(FG_X, i)),
        bg: std::array::from_fn(|i| cell(BG_X, i)),
        sample: Rect::new(frame.x + FG_X, frame.y + 7, w.saturating_sub(2 * FG_X), 1).intersection(frame),
        ok: Rect::new(bx, by, ow, 1).intersection(frame),
        cancel: Rect::new(bx + ow + 3, by, cw, 1).intersection(frame),
    }
}

/// A list in the menu colours, row `current` highlighted; `sample(i)` adds a
/// sample of row `i` in its colours at the right.
fn draw_list(
    buf: &mut Buffer,
    g: &ListGeom,
    title: &str,
    labels: &[String],
    current: usize,
    sample: impl Fn(usize) -> Option<Style>,
) {
    if g.frame.width < 4 || g.frame.height < 3 {
        return;
    }
    draw_frame_in(buf, g.frame, title, theme::menu_frame());
    let lw = labels.iter().map(|l| width(l)).max().unwrap_or(0);
    for (i, (r, l)) in g.rows.iter().zip(labels).enumerate() {
        if r.height == 0 || r.bottom() >= g.frame.bottom() {
            break;
        }
        let style = if i == current { theme::menu_selected() } else { theme::menu_text() };
        buf.set_string(r.x, r.y, truncate(&format!(" {l:<lw$} "), r.width as usize), style);
        let used = (lw + 2) as u16;
        buf.set_string(r.x + used.min(r.width), r.y, " ".repeat(r.width.saturating_sub(used) as usize), style);
        if let Some(s) = sample(i) {
            let x = r.right().saturating_sub(width(SAMPLE) as u16 + 1);
            if x >= r.x + used {
                buf.set_string(x, r.y, SAMPLE, s);
            }
        }
    }
}

/// The text on a swatch of colour `c`: black on the light ones, white on the dark.
fn contrast(c: u8) -> u8 {
    if matches!(c, 3 | 7 | 10..=15) {
        0
    } else {
        15
    }
}

fn draw_picker(buf: &mut Buffer, g: &PickGeom, p: &Picker) {
    let f = g.frame;
    if f.width < PICK_W || f.height < PICK_H {
        return;
    }
    let info = p.el.info();
    let group = GROUPS.iter().find(|x| x.0 == info.group).map_or("", |x| x.1);
    let title = format!("{group}: {}", info.label);
    let max = (f.width - 6) as usize;
    draw_frame(buf, f, if width(&title) > max { truncate(&title, max) } else { title }.trim_end());
    buf.set_string(f.x + FG_X, f.y + 1, "Foreground", theme::dialog_text());
    buf.set_string(f.x + BG_X, f.y + 1, "Background", theme::dialog_text());
    for (cells, chosen, focused) in [(&g.fg, p.pair.fg, p.focus == Focus::Fg), (&g.bg, p.pair.bg, p.focus == Focus::Bg)] {
        for (i, r) in cells.iter().enumerate() {
            let c = i as u8;
            let text = match (c == chosen, focused) {
                (true, true) => "[\u{25a0}]",
                (true, false) => " \u{25a0} ",
                _ => "   ",
            };
            buf.set_string(r.x, r.y, text, Pair::new(contrast(c), c).style());
        }
    }
    let s = g.sample;
    let words: String = "Text ".repeat(s.width as usize / 5 + 1).chars().take(s.width as usize).collect();
    buf.set_string(s.x, s.y, words, p.pair.style());
    let button = |on: bool| if on { theme::dialog_input() } else { theme::dialog_button() };
    buf.set_string(g.ok.x, g.ok.y, OK, button(p.focus != Focus::Cancel));
    buf.set_string(g.cancel.x, g.cancel.y, CANCEL, button(p.focus == Focus::Cancel));
}
