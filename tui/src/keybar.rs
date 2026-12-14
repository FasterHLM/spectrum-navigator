//! The FAR key bar F1..F12 at the bottom of the screen (in place of SN's `sBar`):
//! `1Help 2 3View 4Edit 5Copy …`. The labels come from the key table, so a
//! remapped key shows its new command; the window shows the Shift/Alt/Ctrl
//! layer while the modifier is held.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::{Action, Mods};
use crate::config::Config;
use crate::panel::{PanelMode as Pm, PanelSource, SortMode};
use crate::theme;

/// Short name of `a` on the bar (at most 6 characters); `pc` is a panel that
/// is not an image (F7 makes a folder there).
fn short(a: Action, pc: bool) -> Option<&'static str> {
    use Action::*;
    Some(match a {
        Help => "Help",
        View => "View",
        ViewAlt => "AsText",
        EditParams => "Edit",
        NewImage => "NewImg",
        Copy => "Copy",
        CopyRaw => "Raw",
        Move => "Move",
        RenameOnly => "Rename",
        Compact if pc => "MkFold",
        // Not "Move": that is F6.
        Compact => "Pack",
        MkDir => "MkFold",
        Delete => "Delete",
        Menu => "Menu",
        Quit | ForceQuit => "Quit",
        Find => "Find",
        LocalFind => "Search",
        FindNext => "Next",
        RunEmulator => "Run",
        Label => "Label",
        Sort(SortMode::Name) => "Name",
        Sort(SortMode::Ext) => "Ext",
        Sort(SortMode::Size) => "Size",
        Sort(SortMode::Date) => "Date",
        Sort(SortMode::Unsorted) => "Unsort",
        TrdClean => "Clean",
        TrdPack => "Pack",
        ToggleHobeta => "Hobeta",
        QuickView => "QView",
        InfoPanel => "Info",
        Drives(crate::app::Side::Left) => "Left",
        Drives(crate::app::Side::Right) => "Right",
        PanelMode(Pm::Brief) => "Brief",
        PanelMode(Pm::Medium) => "Medium",
        PanelMode(Pm::Full) => "Full",
        PanelMode(Pm::Wide) => "Wide",
        Reread => "Reread",
        SaveSetup => "Save",
        Colors => "Colors",
        Tab => "Panel",
        Mark | MarkDown => "Select",
        MarkInvert => "Invert",
        SwapPanels => "Swap",
        History => "Hist",
        ComparePanels => "Cmp",
        MarkAll => "SelAll",
        MarkUp => "SelUp",
        MarkMask => "Select",
        UnmarkMask => "Unsel",
        Enter => "Enter",
        Parent => "Parent",
        Up => "Up",
        Down => "Down",
        Left => "Left",
        Right => "Right",
        PgUp => "PgUp",
        PgDn => "PgDn",
        Home => "Home",
        End => "End",
        Cancel => "Cancel",
        Backspace => "BkSp",
        Resize(..) | Char(_) => return None,
    })
}

/// Labels of F1..F12 in `layer` for a panel showing `src`: the commands of
/// `cfg.keys` (`"shift+f4"` for the Shift layer). A command a zip or
/// find-result panel cannot run (see [`crate::menu::source_allows`]) leaves
/// its slot blank.
pub fn labels(cfg: &Config, src: &PanelSource, layer: Mods) -> [Option<String>; 12] {
    labels_with(cfg, src, layer, false)
}

/// [`labels`] for panel `p`: an image from the zxart.ee cache is read-only too.
pub fn panel_labels(cfg: &Config, p: &crate::panel::Panel, layer: Mods) -> [Option<String>; 12] {
    labels_with(cfg, &p.source, layer, crate::zxart::cache_copy(p))
}

fn labels_with(cfg: &Config, src: &PanelSource, layer: Mods, read_only: bool) -> [Option<String>; 12] {
    let pc = makes_folders(src);
    std::array::from_fn(|i| {
        let n = i + 1;
        let allowed = |a: Action| crate::menu::source_allows(src, a) && !(read_only && crate::menu::changes(a));
        let a = cfg.keys.get(&format!("{}f{n}", layer.prefix())).filter(|a| allowed(effective(**a, pc)))?;
        short(*a, pc).map(str::to_string)
    })
}

/// Whether F7 makes a folder in a panel showing `src`: everywhere but an image
/// without folders (there it moves the files together); BS-DOS images and QL
/// hard disks have folders.
pub(crate) fn makes_folders(src: &PanelSource) -> bool {
    use zxsn_core::image::Image;
    !matches!(src, PanelSource::Image { img, .. } if !matches!(img, Image::Bsdos(_)) && !matches!(img, Image::Qdos(q) if q.is_win()))
}

/// The command `a` runs: F7 (`Compact`) makes a folder where [`makes_folders`].
pub(crate) fn effective(a: Action, pc: bool) -> Action {
    if pc && a == Action::Compact {
        Action::MkDir
    } else {
        a
    }
}

/// Columns of slot `i` (0..12) in `area`: an equal share of the width, and
/// `width % 12` slots one column wider: F2..F9 first (their labels are the
/// long ones: 80 columns fit `2NewImg` .. `9Rename`), then F1, then F10..F12.
fn slot(area: Rect, i: u16) -> (u16, u16) {
    let base = area.width / 12;
    let extra = area.width % 12;
    let wide = |j: u16| {
        let rank = match j {
            0 => 8,
            1..=8 => j - 1,
            _ => j,
        };
        rank < extra
    };
    let x = area.x + i * base + (0..i).filter(|&j| wide(j)).count() as u16;
    (x, base + u16::from(wide(i)))
}

/// Draws the bar in `area` (one row), or `error` in its place when the last
/// command failed: the key number white on black, its label on cyan.
pub fn draw(buf: &mut Buffer, area: Rect, labels: &[Option<String>; 12], error: Option<&str>) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    if let Some(e) = error {
        buf.set_style(area, theme::keybar_message());
        let e: String = e.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
        buf.set_stringn(area.x, area.y, e, area.width as usize, theme::keybar_message());
        return;
    }
    buf.set_style(area, theme::keybar_number());
    for (i, label) in labels.iter().enumerate() {
        let (x, w) = slot(area, i as u16);
        if w == 0 {
            continue;
        }
        let num = (i + 1).to_string();
        let (nx, _) = buf.set_stringn(x, area.y, &num, w as usize, theme::keybar_number());
        let rest = (x + w).saturating_sub(nx);
        if rest > 0 {
            let text = label.as_deref().unwrap_or("");
            let padded = format!("{text:<width$}", width = rest as usize);
            buf.set_stringn(nx, area.y, padded, rest as usize, theme::keybar_label());
        }
    }
}

/// The key of the slot at column `col` of the bar drawn in `area` in `layer`,
/// as a config key name (`"f5"`, `"shift+f4"`).
pub fn hit(area: Rect, col: u16, layer: Mods) -> Option<String> {
    if col < area.x || col >= area.x.saturating_add(area.width) {
        return None;
    }
    (0..12u16).find(|&i| {
        let (x, w) = slot(area, i);
        (x..x + w).contains(&col)
    })
    .map(|i| format!("{}f{}", layer.prefix(), i + 1))
}

/// With the focus in a quick view of file data: F8 is the encoding and F4 the mode, as in the viewer, while the
/// keys are still bound to those commands.
pub fn view_labels(cfg: &Config, layer: Mods, labels: &mut [Option<String>; 12]) {
    if layer != Mods::None {
        return;
    }
    let is = |key: &str, a: Action| cfg.keys.get(key) == Some(&a);
    if is("f8", Action::Delete) {
        labels[7] = Some("Encod".to_string());
    }
    if is("f4", Action::EditParams) {
        labels[3] = Some("Mode".to_string());
    }
}
