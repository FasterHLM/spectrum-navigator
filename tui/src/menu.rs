//! The F10 menu (FAR): a bar `Left Files Commands Options Right` over the top
//! row while it is open, and the list of the chosen title under it. Each item
//! is a command of the key table and shows the key bound to it now.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use zxsn_core::image::Image;

use crate::app::{Action, App, Side};
use crate::config::Config;
use crate::keymap::KeySpec;
use crate::layout::{truncate, width};
use crate::panel::{ItemKind, PanelMode, PanelSource, PanelView, SortMode};
use crate::theme;

/// The titles of the bar, in order (`MenuState::top` indexes them).
pub const TITLES: [&str; 5] = ["Left", "Files", "Commands", "Options", "Right"];

/// The open menu: the title and the item of its list under the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuState {
    pub top: usize,
    pub item: usize,
}

/// What an item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// The command, as its key does it.
    Run(Action),
    /// A command of the Left/Right lists, done to that panel: a panel mode,
    /// a sort, Re-read; the info panel and quick view show on that panel.
    Side(Action),
    /// Options > Copy settings: the dialog of the copy options.
    CopySettings,
    /// Commands > About: the About window.
    About,
    /// Auto save setup: the setup is saved on exit (`[ui] autosave`).
    AutoSave,
}

/// One row of a list: the text with `&` before the hot letter, and the
/// command (`None`: a separator line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub text: &'static str,
    pub cmd: Option<Cmd>,
}

const fn run(text: &'static str, a: Action) -> Entry {
    Entry { text, cmd: Some(Cmd::Run(a)) }
}

const fn side(text: &'static str, a: Action) -> Entry {
    Entry { text, cmd: Some(Cmd::Side(a)) }
}

/// The text of F7 (`Compact`) in a panel that does not make folders (an image).
const COMPACT_IMAGE: &str = "Move &files together";

const SEP: Entry = Entry { text: "", cmd: None };

/// The Left or Right list: the same items, the drive menu of its own panel.
const fn panel_list(of: Side) -> [Entry; 16] {
    [
        side("&Brief", Action::PanelMode(PanelMode::Brief)),
        side("&Medium", Action::PanelMode(PanelMode::Medium)),
        side("&Full", Action::PanelMode(PanelMode::Full)),
        side("&Wide", Action::PanelMode(PanelMode::Wide)),
        SEP,
        side("&Info panel", Action::InfoPanel),
        side("&Quick view", Action::QuickView),
        SEP,
        side("&Name", Action::Sort(SortMode::Name)),
        side("&Extension", Action::Sort(SortMode::Ext)),
        side("&Size", Action::Sort(SortMode::Size)),
        side("Da&te", Action::Sort(SortMode::Date)),
        side("&Unsorted", Action::Sort(SortMode::Unsorted)),
        SEP,
        side("&Re-read", Action::Reread),
        side("Change &drive", Action::Drives(of)),
    ]
}

const LEFT_PANEL: [Entry; 16] = panel_list(Side::Left);
const RIGHT_PANEL: [Entry; 16] = panel_list(Side::Right);

const FILES: &[Entry] = &[
    run("&View", Action::View),
    run("View as &text", Action::ViewAlt),
    run("&Edit parameters", Action::EditParams),
    run("&Copy", Action::Copy),
    run("Copy &raw", Action::CopyRaw),
    run("M&ove", Action::Move),
    run("Re&name", Action::RenameOnly),
    run("Make &folder", Action::Compact),
    run("&Delete", Action::Delete),
    run("TRD: clean unu&sed sectors", Action::TrdClean),
    run("TRD: &pack and truncate", Action::TrdPack),
    SEP,
    run("Disk &label", Action::Label),
    run("New &image", Action::NewImage),
    run("&Hobeta <-> raw", Action::ToggleHobeta),
    run("Run in emul&ator", Action::RunEmulator),
    SEP,
    run("Mark by &mask", Action::MarkMask),
    run("&Unmark by mask", Action::UnmarkMask),
];

const COMMANDS: &[Entry] = &[
    run("&Find files", Action::Find),
    run("&Quick search", Action::LocalFind),
    run("Fol&der history", Action::History),
    run("&Swap panels", Action::SwapPanels),
    run("&Compare panels", Action::ComparePanels),
    SEP,
    run("&Help", Action::Help),
    Entry { text: "&About", cmd: Some(Cmd::About) },
    run("E&xit", Action::ForceQuit),
];

const OPTIONS: &[Entry] = &[
    Entry { text: "Copy &settings...", cmd: Some(Cmd::CopySettings) },
    SEP,
    run("&Colors...", Action::Colors),
    SEP,
    run("Sa&ve setup", Action::SaveSetup),
    Entry { text: "Auto save se&tup", cmd: Some(Cmd::AutoSave) },
];

/// The list of title `top`.
pub fn entries(top: usize) -> &'static [Entry] {
    match top {
        1 => FILES,
        2 => COMMANDS,
        3 => OPTIONS,
        4 => &RIGHT_PANEL,
        _ => &LEFT_PANEL,
    }
}

/// True for the commands that are hidden (not greyed) where they do not apply.
fn hides(e: &Entry) -> bool {
    matches!(e.cmd, Some(Cmd::Run(Action::TrdClean | Action::TrdPack)))
}

/// The list of title `top` as shown for the active panel: the entries that
/// do not apply are left out, with a separator that would be leading,
/// trailing or doubled. `MenuState::item` and the rows of [`geometry`] index
/// this list.
pub fn visible_entries(app: &App, top: usize) -> Vec<&'static Entry> {
    let mut out: Vec<&'static Entry> = Vec::new();
    for e in entries(top) {
        if hides(e) && !e.cmd.is_some_and(|c| matches!(c, Cmd::Run(a) if available(app, a))) {
            continue;
        }
        if e.cmd.is_none() && out.last().is_none_or(|l| l.cmd.is_none()) {
            continue;
        }
        out.push(e);
    }
    while out.last().is_some_and(|l| l.cmd.is_none()) {
        out.pop();
    }
    out
}

/// The panel of a Left/Right title.
pub fn side_of(top: usize) -> Option<Side> {
    match top {
        0 => Some(Side::Left),
        4 => Some(Side::Right),
        _ => None,
    }
}

/// The entry as it reads for the active panel: Files > Make folder is "Move
/// files together" in an image panel (same hot letter).
fn text_of(app: &App, e: &Entry) -> &'static str {
    if e.cmd == Some(Cmd::Run(Action::Compact)) && !crate::keybar::makes_folders(&app.active().source) {
        COMPACT_IMAGE
    } else {
        e.text
    }
}

/// The text of an entry without the `&`.
pub fn label(e: &Entry) -> String {
    e.text.replacen('&', "", 1)
}

/// The hot letter of an entry (lowercase) and its character position in [`label`].
fn hot(e: &Entry) -> Option<(char, usize)> {
    let at = e.text.find('&')?;
    let c = e.text[at + 1..].chars().next()?;
    Some((c.to_ascii_lowercase(), e.text[..at].chars().count()))
}

/// The key shown for `cmd`: the one bound to its action in `cfg` (an F-key
/// first, then fewer modifiers, Ctrl before Alt), as the help names it;
/// `None` when unbound. Exit shows the key of `Quit` (Ctrl+X); plain Esc,
/// which always cancels, is never shown.
pub fn key_of(cfg: &Config, cmd: Cmd) -> Option<String> {
    let a = match cmd {
        Cmd::Run(Action::ForceQuit) => Action::Quit,
        Cmd::Run(a) | Cmd::Side(a) => a,
        _ => return None,
    };
    cfg.keys
        .iter()
        .filter(|(_, x)| **x == a)
        .filter_map(|(k, _)| KeySpec::parse(k))
        .filter(|s| !(s.mods.is_empty() && s.code == crossterm::event::KeyCode::Esc))
        .min_by_key(|s| {
            let alt = s.mods.contains(crossterm::event::KeyModifiers::ALT);
            (!matches!(s.code, crossterm::event::KeyCode::F(_)), s.mods.bits().count_ones(), alt)
        })
        .map(|s| s.pretty())
}

/// The first item of a list (lists start with an item).
pub fn first(app: &App, top: usize) -> usize {
    visible_entries(app, top).iter().position(|e| e.cmd.is_some()).unwrap_or(0)
}

/// The menu as F10 opens it: the list of the active panel.
pub fn open(app: &App, focus: Side) -> MenuState {
    let top = if focus == Side::Left { 0 } else { 4 };
    MenuState { top, item: first(app, top) }
}

/// The next title to the right (`by` 1) or left (`by` -1), on its first item.
pub fn step_top(app: &App, st: MenuState, by: isize) -> MenuState {
    let top = (st.top as isize + by).rem_euclid(TITLES.len() as isize) as usize;
    MenuState { top, item: first(app, top) }
}

/// The next item down (`by` 1) or up (`by` -1), past separators, round the list.
pub fn step_item(app: &App, st: MenuState, by: isize) -> MenuState {
    let list = visible_entries(app, st.top);
    let n = list.len() as isize;
    if n == 0 {
        return st;
    }
    let mut i = st.item as isize;
    for _ in 0..n {
        i = (i + by).rem_euclid(n);
        if list[i as usize].cmd.is_some() {
            break;
        }
    }
    MenuState { item: i as usize, ..st }
}

/// The first (`last` false) or last item of the list.
pub fn edge(app: &App, st: MenuState, last: bool) -> MenuState {
    let list = visible_entries(app, st.top);
    let found = if last { list.iter().rposition(|e| e.cmd.is_some()) } else { list.iter().position(|e| e.cmd.is_some()) };
    MenuState { item: found.unwrap_or(0), ..st }
}

/// The item of the list with hot letter `c`.
pub fn by_letter(app: &App, top: usize, c: char) -> Option<usize> {
    let c = c.to_lowercase().next()?;
    visible_entries(app, top).iter().position(|e| e.cmd.is_some() && hot(e).is_some_and(|(h, _)| h == c))
}

/// True if `a` changes what the panel shows (refused where it is read-only).
pub fn changes(a: Action) -> bool {
    use Action::*;
    matches!(a, Move | RenameOnly | Compact | Delete | Label | EditParams | NewImage | MkDir | TrdClean | TrdPack | ToggleHobeta)
}

/// Whether `a` can run on a panel showing `src`, judged by the kind of panel
/// alone: a zip archive and find results are read-only (the key bar leaves
/// the other commands blank there).
pub fn source_allows(src: &PanelSource, a: Action) -> bool {
    use Action::*;
    match src {
        PanelSource::Zip { .. } => !matches!(
            a,
            Move | RenameOnly | Compact | Delete | Label | EditParams | NewImage | MkDir | TrdClean | TrdPack | ToggleHobeta
                | Find
        ),
        // The zxart.ee catalogue: read-only; Alt+F7 searches it by title.
        PanelSource::ZxArt { .. } => !matches!(
            a,
            Move | RenameOnly | Compact | Delete | Label | EditParams | NewImage | MkDir | TrdClean | TrdPack | ToggleHobeta
        ),
        PanelSource::Found { .. } => {
            !matches!(
                a,
                Move | RenameOnly | Compact | Delete | Label | EditParams | NewImage | MkDir | TrdClean | TrdPack | ToggleHobeta
            )
        }
        // An SD image is writable: rename, delete, folders and new images stay.
        PanelSource::Sd { .. } => {
            !matches!(a, Compact | Label | EditParams | TrdClean | TrdPack | ToggleHobeta | Find)
        }
        PanelSource::Image { .. } | PanelSource::Pc { .. } => true,
    }
}

/// Whether the command can do anything in the active panel: grey otherwise
/// (as its key, it would only report why not).
fn available(app: &App, a: Action) -> bool {
    use Action::*;
    let p = app.active();
    let pc = crate::keybar::makes_folders(&p.source);
    let a2 = crate::keybar::effective(a, pc);
    if !source_allows(&p.source, a2) || (crate::zxart::cache_copy(p) && changes(a2)) {
        return false;
    }
    match &p.source {
        PanelSource::Zip { .. } | PanelSource::Found { .. } | PanelSource::Sd { .. } | PanelSource::ZxArt { .. } => true,
        PanelSource::Image { img, loc } => match a {
            // A QL hard disk not written: damaged, or inside a zip archive.
            MkDir | Label | EditParams
                if matches!(img, Image::Qdos(q) if q.is_win() && (q.read_only() || matches!(loc, zxsn_core::loc::ImageLoc::Zip { .. }))) =>
            {
                false
            }
            MkDir => matches!(img, Image::Bsdos(_)) || matches!(img, Image::Qdos(q) if q.is_win()),
            NewImage | ToggleHobeta => false,
            Label => img.info().is_some() || matches!(img, Image::Opus(_) | Image::Kdi(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Qdos(_) | Image::Mdr(_)),
            Compact => img.info().is_some() || matches!(img, Image::Opus(_) | Image::Kdi(_)),
            EditParams => {
                img.info().is_some()
                    || matches!(img, Image::Dsk(_) | Image::Opus(_) | Image::Kdi(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Qdos(_) | Image::Mdr(_))
            }
            TrdClean | TrdPack => matches!(img, Image::Trd(_)),
            _ => true,
        },
        PanelSource::Pc { .. } => {
            let file = p.current().filter(|i| matches!(i.kind, ItemKind::File { .. }));
            match a {
                Label | EditParams => false,
                // By the name: the menu does not read the file to draw itself.
                TrdClean | TrdPack => file.is_some_and(|i| i.name.to_ascii_lowercase().ends_with(".trd")),
                ToggleHobeta => file.is_some(),
                _ => true,
            }
        }
    }
}

/// Whether item `item` of list `top` can be run now.
pub fn enabled(app: &App, top: usize, item: usize) -> bool {
    match visible_entries(app, top).get(item).and_then(|e| e.cmd) {
        Some(Cmd::Run(a)) => available(app, a),
        Some(_) => true,
        None => false,
    }
}

/// Whether item `item` of list `top` has a check mark: the panel's mode,
/// sort and view, and the options that are on.
pub fn checked(app: &App, top: usize, item: usize) -> bool {
    let Some(cmd) = visible_entries(app, top).get(item).and_then(|e| e.cmd) else { return false };
    let on_side = |f: &dyn Fn(Side) -> bool| side_of(top).is_some_and(f);
    match cmd {
        Cmd::Side(Action::PanelMode(m)) => {
            on_side(&|s| app.view_of(s) == PanelView::Files && app.panel(s).mode == m)
        }
        Cmd::Side(Action::Sort(m)) => on_side(&|s| app.panel(s).sort == m),
        Cmd::Side(Action::InfoPanel) => on_side(&|s| app.view_of(s) == PanelView::Info),
        Cmd::Side(Action::QuickView) => on_side(&|s| app.view_of(s) == PanelView::QuickView),
        Cmd::AutoSave => app.cfg.autosave,
        _ => false,
    }
}

/// Screen places of the open menu (see [`geometry`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuGeom {
    /// The bar: the top row.
    pub bar: Rect,
    /// Each title on the bar.
    pub tops: [Rect; 5],
    /// The list's frame, under its title, moved left to stay on the screen.
    pub frame: Rect,
    /// One row per entry of the list (separators included), inside the frame.
    pub rows: Vec<Rect>,
}

/// Columns of the label and the key in the list of `top`.
fn columns(app: &App, top: usize) -> (usize, usize) {
    let list = visible_entries(app, top);
    let lw = list.iter().map(|e| width(&label(e)).max(width(&text_of(app, e).replacen('&', "", 1)))).max().unwrap_or(0);
    let kw = list.iter().filter_map(|e| e.cmd.and_then(|c| key_of(&app.cfg, c))).map(|k| width(&k)).max().unwrap_or(0);
    (lw, kw)
}

/// Where [`draw`] puts the menu `st` in `area`.
pub fn geometry(app: &App, st: MenuState, area: Rect) -> MenuGeom {
    let bar = Rect::new(area.x, area.y, area.width, area.height.min(1));
    let mut x = area.x.saturating_add(2);
    let tops = TITLES.map(|t| {
        let w = t.len() as u16 + 2;
        let r = Rect::new(x, area.y, w, 1).intersection(bar);
        x = x.saturating_add(w + 2);
        r
    });
    let list = visible_entries(app, st.top);
    let (lw, kw) = columns(app, st.top);
    // ` √ Label   Key ` inside the borders.
    let gap = if kw > 0 { 2 } else { 0 };
    let w = ((3 + lw + gap + kw + 1 + 2) as u16).min(area.width);
    let h = (list.len() as u16 + 2).min(area.height.saturating_sub(1));
    let tx = tops[st.top.min(4)].x;
    let fx = if tx.saturating_add(w) > area.right() { area.right().saturating_sub(w).max(area.x) } else { tx };
    let frame = Rect::new(fx, area.y.saturating_add(1), w, h);
    let rows = (0..list.len() as u16)
        .map(|i| Rect::new(fx + 1, frame.y + 1 + i, w.saturating_sub(2), 1).intersection(frame))
        .collect();
    MenuGeom { bar, tops, frame, rows }
}

/// Puts `text` at (`x`, `y`) in `style`, its character `hot` in `hot_style`.
fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, max: usize, style: Style, hot: Option<(usize, Style)>) {
    let text = truncate(text, max);
    buf.set_string(x, y, &text, style);
    if let Some((i, hs)) = hot {
        if let Some(c) = text.chars().nth(i) {
            buf.set_string(x + i as u16, y, c.to_string(), hs);
        }
    }
}

/// Draws the bar over the top row and the open list.
pub fn draw(buf: &mut Buffer, area: Rect, app: &App, st: MenuState) {
    if area.width == 0 || area.height < 3 {
        return;
    }
    let g = geometry(app, st, area);
    buf.set_style(g.bar, theme::menu_text());
    buf.set_string(g.bar.x, g.bar.y, " ".repeat(g.bar.width as usize), theme::menu_text());
    for (i, (t, r)) in TITLES.iter().zip(g.tops).enumerate() {
        if r.width == 0 {
            continue;
        }
        let (s, hs) = if i == st.top { (theme::menu_selected(), theme::menu_selected_hotkey()) } else { (theme::menu_text(), theme::menu_hotkey()) };
        put(buf, r.x, r.y, &format!(" {t} "), r.width as usize, s, Some((1, hs)));
    }
    let f = g.frame;
    if f.width < 4 || f.height < 3 {
        return;
    }
    // The frame.
    let inner = (f.width - 2) as usize;
    buf.set_string(f.x, f.y, format!("╔{}╗", "═".repeat(inner)), theme::menu_frame());
    buf.set_string(f.x, f.bottom() - 1, format!("╚{}╝", "═".repeat(inner)), theme::menu_frame());
    let (lw, kw) = columns(app, st.top);
    for (i, (e, r)) in visible_entries(app, st.top).iter().zip(&g.rows).enumerate() {
        if r.height == 0 || r.y >= f.bottom() - 1 {
            break;
        }
        let Some(cmd) = e.cmd else {
            buf.set_string(f.x, r.y, format!("╟{}╢", "─".repeat(inner)), theme::menu_frame());
            continue;
        };
        buf.set_string(f.x, r.y, "║", theme::menu_frame());
        buf.set_string(f.right() - 1, r.y, "║", theme::menu_frame());
        let on = enabled(app, st.top, i);
        let sel = i == st.item;
        let (style, hs) = match (sel, on) {
            (true, true) => (theme::menu_selected(), theme::menu_selected_hotkey()),
            (true, false) => (theme::menu_selected_disabled(), theme::menu_selected_disabled()),
            (false, true) => (theme::menu_text(), theme::menu_hotkey()),
            (false, false) => (theme::menu_disabled(), theme::menu_disabled()),
        };
        let mark = if checked(app, st.top, i) { '\u{221a}' } else { ' ' };
        let key = key_of(&app.cfg, cmd).unwrap_or_default();
        let gap = if kw > 0 { 2 } else { 0 };
        let text = format!(" {mark} {:<lw$}{:gap$}{key:>kw$} ", text_of(app, e).replacen('&', "", 1), "");
        let hot = hot(e).filter(|_| on).map(|(_, at)| (3 + at, hs));
        put(buf, r.x, r.y, &format!("{text:<inner$}"), inner, style, hot);
    }
}
