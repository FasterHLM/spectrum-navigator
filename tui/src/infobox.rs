//! The info panel of an image as framed groups (Ctrl+L): the data come from
//! `zxsn_core::catalog::image_info`, the boxes are drawn here, as wide as
//! the panel they are shown in.

use zxsn_core::catalog::{ImageInfo, InfoGroup};

use crate::layout::{truncate, width};

/// Width of the whole box in a half-screen panel at 80 columns, and the
/// narrowest it is drawn (a narrower panel wraps it).
pub const W: usize = 36;

/// `l`, `title` centred in `fill` (with a space each side), `r`; `w` cells.
fn titled(l: char, fill: char, r: char, title: &str, w: usize) -> String {
    let inner = w - 2;
    let t = if title.is_empty() { String::new() } else { format!(" {} ", truncate(title, inner.saturating_sub(2)).trim_end()) };
    let left = (inner - width(&t)) / 2;
    let right = inner - width(&t) - left;
    format!("{l}{}{t}{}{r}", fill.to_string().repeat(left), fill.to_string().repeat(right))
}

/// A line between the double frame's sides, cut or padded to the inside.
fn side(s: &str, w: usize) -> String {
    format!("║{}║", truncate(s, w - 2))
}

/// Rows `Label:  value` (value left-aligned), the labels padded to the longest.
fn plain_rows(rows: &[(String, String)]) -> Vec<String> {
    let lw = rows.iter().map(|(l, _)| width(l)).max().unwrap_or(0).max(8);
    rows.iter().map(|(l, v)| format!(" {l:<lw$} {v}")).collect()
}

/// A single-line box with the rows' values right-aligned, inside the double frame.
fn boxed(g: &InfoGroup, w: usize) -> Vec<String> {
    let inner = w - 4;
    // Title at the left: `┌─ Files ───┐`.
    let t = format!("─ {} ", g.title);
    let fill = inner.saturating_sub(width(&t));
    let mut out = vec![format!("║┌{t}{}┐║", "─".repeat(fill))];
    for (l, v) in &g.rows {
        let room = inner - 2;
        let v = truncate(v, room.saturating_sub(width(l) + 1)).trim_end().to_string();
        let gap = room.saturating_sub(width(l) + width(&v));
        out.push(format!("║│ {l}{}{v} │║", " ".repeat(gap)));
    }
    out.push(format!("║└{}┘║", "─".repeat(inner)));
    out
}

/// A box of its own (`File`, `Folder`) above the disk info.
fn framed(g: &InfoGroup, w: usize) -> Vec<String> {
    let rows: Vec<(String, String)> = g.rows.iter().map(|(l, v)| (format!("{l}:"), v.clone())).collect();
    let mut out = vec![titled('╔', '═', '╗', &g.title, w)];
    out.extend(plain_rows(&rows).iter().map(|r| side(r, w)));
    out.push(format!("╚{}╝", "═".repeat(w - 2)));
    out
}

/// The info panel of an image [`W`] cells wide; see [`lines_in`].
pub fn lines(name: &str, length: Option<u64>, info: &ImageInfo, file: Option<&InfoGroup>) -> Vec<String> {
    lines_in(name, length, info, file, W)
}

/// The info panel of an image `w` cells wide (at least [`W`]): `file` (the
/// row under the cursor), then the image's `name` and `length` (when known)
/// with `info`.
pub fn lines_in(name: &str, length: Option<u64>, info: &ImageInfo, file: Option<&InfoGroup>, w: usize) -> Vec<String> {
    let w = w.max(W);
    let mut out = Vec::new();
    if let Some(g) = file {
        out.extend(framed(g, w));
    }
    let mut top = vec![("Name:".to_string(), name.to_string())];
    if let Some(n) = length {
        top.push(("Length:".to_string(), format!("{n} bytes")));
    }
    top.push(("Format:".to_string(), info.format.clone()));
    out.push(titled('╔', '═', '╗', "Disk Image Info", w));
    out.extend(plain_rows(&top).iter().map(|r| side(r, w)));
    out.push(titled('╟', '─', '╢', &info.title, w));
    out.extend(plain_rows(&info.head).iter().map(|r| side(r, w)));
    out.extend(info.notes.iter().map(|n| side(&format!(" {n}"), w)));
    for g in &info.groups {
        out.extend(boxed(g, w));
    }
    out.push(format!("╚{}╝", "═".repeat(w - 2)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: &str, v: &str) -> (String, String) {
        (l.to_string(), v.to_string())
    }

    fn trd() -> ImageInfo {
        ImageInfo {
            format: "TRD, 80x2".into(),
            title: "ZX Spectrum Disk Info".into(),
            head: vec![r("Name:", "Games 1")],
            groups: vec![
                InfoGroup { title: "Files".into(), rows: vec![r("Total", "36"), r("Deleted", "0")] },
                InfoGroup { title: "Sectors".into(), rows: vec![r("Used", "1778"), r("Free", "766")] },
                InfoGroup {
                    title: "Other".into(),
                    rows: vec![
                        r("Sect. on disk", "2544"),
                        r("1st Free Sector", "2"),
                        r("1st Free Track", "112"),
                        r("Free KBytes", "191.50"),
                    ],
                },
            ],
            notes: Vec::new(),
        }
    }

    #[test]
    fn trdos_layout() {
        let got = lines("GAMES1.TRD", Some(655_360), &trd(), None);
        let want = [
            "╔════════ Disk Image Info ═════════╗",
            "║ Name:    GAMES1.TRD              ║",
            "║ Length:  655360 bytes            ║",
            "║ Format:  TRD, 80x2               ║",
            "╟───── ZX Spectrum Disk Info ──────╢",
            "║ Name:    Games 1                 ║",
            "║┌─ Files ────────────────────────┐║",
            "║│ Total                       36 │║",
            "║│ Deleted                      0 │║",
            "║└────────────────────────────────┘║",
            "║┌─ Sectors ──────────────────────┐║",
            "║│ Used                      1778 │║",
            "║│ Free                       766 │║",
            "║└────────────────────────────────┘║",
            "║┌─ Other ────────────────────────┐║",
            "║│ Sect. on disk             2544 │║",
            "║│ 1st Free Sector              2 │║",
            "║│ 1st Free Track             112 │║",
            "║│ Free KBytes             191.50 │║",
            "║└────────────────────────────────┘║",
            "╚══════════════════════════════════╝",
        ];
        assert_eq!(got, want);
        assert!(got.iter().all(|l| width(l) == W));
    }

    #[test]
    fn file_frame_goes_first() {
        let file = InfoGroup { title: "File".into(), rows: vec![r("Name", "boot"), r("Line", "2")] };
        let got = lines("A.TRD", None, &trd(), Some(&file));
        assert_eq!(got[0], "╔══════════════ File ══════════════╗");
        assert_eq!(got[1], "║ Name:    boot                    ║");
        assert_eq!(got[3], "╚══════════════════════════════════╝");
        assert!(got[4].contains("Disk Image Info") && !got.iter().any(|l| l.contains("Length")));
    }

    #[test]
    fn boxes_fill_the_width_given() {
        let got = lines_in("A.TRD", None, &trd(), None, 50);
        assert!(got.iter().all(|l| width(l) == 50), "{got:?}");
        assert!(got.iter().any(|l| l.starts_with("║│ Free KBytes") && l.ends_with("191.50 │║")));
        // Narrower than W: drawn W wide.
        assert!(lines_in("A.TRD", None, &trd(), None, 20).iter().all(|l| width(l) == W));
    }
}
