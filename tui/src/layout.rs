//! Screen layout and panel drawing: two half-width panels, the key bar row,
//! the "too small" screen and input boxes.

use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use zxsn_core::image::Image;

use crate::panel::{view_top, Item, ItemKind, Panel, PanelMode, PanelSource, SortMode};
use crate::theme;

pub const MIN_W: u16 = 80;
pub const MIN_H: u16 = 25;
pub const TOO_SMALL: &str = "Window too small (need 80x25)";

/// Rows of a panel that are not file rows: two borders and the header.
const CHROME_ROWS: u16 = 3;

pub struct Screen {
    pub left: Rect,
    pub right: Rect,
    pub status: Rect,
}

/// `None` when the area is below 80x25.
pub fn split(area: Rect) -> Option<Screen> {
    if area.width < MIN_W || area.height < MIN_H {
        return None;
    }
    let h = area.height - 1;
    let lw = area.width / 2;
    Some(Screen {
        left: Rect::new(area.x, area.y, lw, h),
        right: Rect::new(area.x + lw, area.y, area.width - lw, h),
        status: Rect::new(area.x, area.y + h, area.width, 1),
    })
}

pub fn draw_too_small(buf: &mut Buffer, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    buf.set_style(area, Style::reset());
    let w = TOO_SMALL.len() as u16;
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height / 2;
    buf.set_stringn(x, y, TOO_SMALL, area.width as usize, Style::reset());
}

/// `s` with control characters replaced by `?` (they would break the screen).
pub fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// Display width in terminal cells.
pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(clean(s).as_str())
}

fn char_w(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

/// `s` cut and padded to exactly `w` cells; a cut name ends in `}` (as FAR does).
pub fn truncate(s: &str, w: usize) -> String {
    let s = clean(s);
    let total = UnicodeWidthStr::width(s.as_str());
    if total <= w {
        return format!("{s}{}", " ".repeat(w - total));
    }
    if w == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        if used + char_w(c) > w - 1 {
            break;
        }
        used += char_w(c);
        out.push(c);
    }
    out.push('}');
    out.push_str(&" ".repeat(w - 1 - used));
    out
}

/// The end of `s` that fits in `w` cells.
pub fn tail(s: &str, w: usize) -> String {
    let mut out: Vec<char> = Vec::new();
    let mut used = 0;
    for c in clean(s).chars().rev() {
        if used + char_w(c) > w {
            break;
        }
        used += char_w(c);
        out.push(c);
    }
    out.into_iter().rev().collect()
}

/// `12345` -> `12,345` (`extnum` + `changechar`).
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Size column as `pcNameLine`: K above 9,999,999, M above 999,999,999.
fn size_text(size: u64) -> String {
    if size > 999_999_999 {
        format!("{}M", thousands(size / 1_000_000))
    } else if size > 9_999_999 {
        format!("{}K", thousands(size / 1000))
    } else {
        thousands(size)
    }
}

/// `dd-mm-yy` and `hh:mm` (leading zero of the hour as a space), UTC.
pub fn date_time(t: SystemTime) -> (String, String) {
    let secs = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let date = format!("{d:02}-{m:02}-{:02}", y.rem_euclid(100));
    let mut time = format!("{:02}:{:02}", sod / 3600, sod % 3600 / 60);
    if time.starts_with('0') {
        time.replace_range(0..1, " ");
    }
    (date, time)
}

/// DOS date and time fields as [`date_time`] shows them.
pub fn dos_date_time(date: u16, time: u16) -> (String, String) {
    let (y, m, d) = (1980 + (date >> 9), (date >> 5) & 15, date & 31);
    let date = format!("{d:02}-{m:02}-{:02}", y % 100);
    let time = format!("{:>2}:{:02}", time >> 11, (time >> 5) & 63);
    (date, time)
}

/// Marks a column separator in a row text: drawn as `│` (see [`put_row`]),
/// so that a row can carry the line in its own style (the cursor bar covers it).
pub const SEP: char = '\u{E000}';

/// Draws `line` at (`x`, `y`) in `style`, each [`SEP`] as a `│` in `sep`.
fn put_row(buf: &mut Buffer, x: u16, y: u16, line: &str, style: Style, sep: Style) {
    let mut at = x;
    for (k, part) in line.split(SEP).enumerate() {
        if k > 0 {
            buf.set_string(at, y, "│", sep);
            at += 1;
        }
        buf.set_string(at, y, part, style);
        at += width(part) as u16;
    }
}

/// Widths (cells) of the columns of a row text split at [`SEP`].
fn col_widths(line: &str) -> Vec<usize> {
    line.split(SEP).map(width).collect()
}

/// `line` (columns at [`SEP`], as wide as `base`, a header of the same
/// format) stretched to `cw` cells: the room left over goes to the columns in
/// proportion to their widths (what is left after rounding to the first),
/// so the column lines spread over the whole panel. The first column (the
/// name) and one-cell columns (the type) keep their text at the left, the
/// rest at the right; in a `header` the first column's title is centred. A
/// line without separators, or wider than `cw`, stays as it is.
fn stretch(line: &str, base: &str, cw: usize, header: bool) -> String {
    // An empty base: a format whose last column is text taking the rest of
    // the row (cartridge, SPG, NEX), not stretched.
    if base.is_empty() {
        return line.to_string();
    }
    // The header comes padded to the panel: its last column ends at its text.
    let ws = col_widths(base.trim_end());
    let used = ws.iter().sum::<usize>() + ws.len().saturating_sub(1);
    if !line.contains(SEP) || ws.len() < 2 || used >= cw {
        return line.to_string();
    }
    let extra = cw - used;
    let sum: usize = ws.iter().sum::<usize>().max(1);
    let mut add: Vec<usize> = ws.iter().map(|w| extra * w / sum).collect();
    add[0] += extra - add.iter().sum::<usize>();
    let cells: Vec<&str> = line.split(SEP).collect();
    let mut out = String::new();
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push(SEP);
        }
        let (w, more) = (ws.get(i).copied().unwrap_or(0), add.get(i).copied().unwrap_or(0));
        let nw = w + more;
        // The last cell carries the padding to the panel's edge: dropped. A
        // text wider than its column (`#0000 ROM`, `24,000`) uses the room
        // it was given, else it runs on as it did unstretched.
        let cell = cell.trim_end();
        let cw_ = width(cell);
        if cw_ >= nw {
            out.push_str(cell);
        } else if header && i == 0 {
            let t = cell.trim();
            let left = (nw.saturating_sub(width(t))) / 2;
            out.push_str(&format!("{}{t}{}", " ".repeat(left), " ".repeat(nw.saturating_sub(width(t) + left))));
        } else if i == 0 || w == 1 || cw_ > w {
            out.push_str(&format!("{cell}{}", " ".repeat(nw - cw_)));
        } else {
            out.push_str(&format!("{}{cell}", " ".repeat(nw - cw_)));
        }
    }
    truncate(&out, cw)
}

/// `line` as it is, or, when it has no separators (`<<`), padded with those of `header`.
fn with_seps(line: String, header: &str) -> String {
    if line.contains(SEP) {
        return line;
    }
    let offs = sep_offsets(header);
    let mut cells: Vec<char> = truncate(&line, width(header)).chars().collect();
    for o in offs {
        if let Some(c) = cells.get_mut(o) {
            *c = SEP;
        }
    }
    cells.into_iter().collect()
}

/// Offsets (cells) of the separators in `line`.
fn sep_offsets(line: &str) -> Vec<usize> {
    let mut at = 0;
    let mut out = Vec::new();
    for c in line.chars() {
        if c == SEP {
            out.push(at);
        }
        at += char_w(c);
    }
    out
}

/// Widths and headers of the PC columns after the name: size, date, time.
const PC_DATA: [(usize, &str); 3] = [(10, "Info"), (8, "Date"), (5, "Time")];

/// Cells the PC data columns take with their separators.
const PC_DATA_W: usize = 26;

/// `name` cut to `nw`, then each of `data` (right-aligned to its width) that
/// still fits whole in `cw`; the line is cut and padded to `cw`.
fn pc_row(name: &str, nw: usize, data: [String; 3], cw: usize, header: bool) -> String {
    let mut line = if header { format!("{name:^nw$}") } else { truncate(name, nw) };
    let mut used = nw;
    for ((w, _), cell) in PC_DATA.iter().zip(data) {
        if used + 1 + w > cw {
            break;
        }
        line.push_str(&if header { format!("{SEP}{cell:^w$}") } else { format!("{SEP}{cell:>w$}") });
        used += 1 + w;
    }
    truncate(&line, cw)
}

/// Name shown in a PC row: find results show the file name (the relative
/// path is in Ctrl+L); an entry found inside an image `image › ENTRY` whole.
fn pc_name(item: &Item) -> String {
    if matches!(item.kind, ItemKind::Found { inner: None, .. }) {
        item.mask_name()
    } else {
        item.name.clone()
    }
}

/// One PC row in a column `cw` wide with the name `nw` wide: name, size,
/// date, time (`pcNameLine`). Zip folder rows look the same, with the
/// entry's DOS date and time.
fn pc_line(item: &Item, cw: usize, nw: usize) -> String {
    let pc = |m: &Option<SystemTime>| m.map(date_time).unwrap_or_default();
    let (size, (date, time)) = match &item.kind {
        ItemKind::Parent | ItemKind::ZipDir => ("SUB-DIR".to_string(), Default::default()),
        ItemKind::Dir { modified } | ItemKind::SdDir { modified } => ("SUB-DIR".to_string(), pc(modified)),
        ItemKind::File { size, modified } | ItemKind::SdFile { size, modified } => (size_text(*size), pc(modified)),
        ItemKind::Found { is_dir: true, modified, .. } => ("SUB-DIR".to_string(), pc(modified)),
        ItemKind::Found { size, modified, .. } => (size_text(*size), pc(modified)),
        ItemKind::ZipFile { size, modified, .. } => {
            (size_text(*size), modified.map(|(d, t)| dos_date_time(d, t)).unwrap_or_default())
        }
        ItemKind::Zx { .. } => (String::new(), Default::default()),
        // A zxart.ee row: its year, format... over the data columns.
        ItemKind::ZxArt(row) => return zxart_row(&item.name, nw, &zxart_data(row), cw, false),
    };
    pc_row(&pc_name(item), nw, [size, date, time], cw, false)
}

/// A zxart.ee row: the name, then one Info column over the PC data columns
/// (year, format... or `SUB-DIR`, right-aligned as a size; the header centred).
/// What a catalogue row shows in its Info column.
fn zxart_data(row: &crate::zxart::Row) -> String {
    match (row.info.is_empty(), row.size()) {
        (false, _) => row.info.clone(),
        (true, _) if row.is_dir() => "SUB-DIR".to_string(),
        (true, Some(s)) => size_text(s),
        (true, None) => String::new(),
    }
}

/// The Info column of a catalogue panel: as wide as the PC panel's Size, wider
/// only when its rows say more (a year and a format), up to the PC data columns.
fn zxart_info_w(items: &[Item]) -> usize {
    let longest = items.iter().filter_map(|i| if let ItemKind::ZxArt(r) = &i.kind { Some(width(&zxart_data(r))) } else { None }).max().unwrap_or(0);
    longest.clamp(PC_DATA[0].0, PC_DATA_W - 1)
}

fn zxart_row(name: &str, nw: usize, data: &str, cw: usize, header: bool) -> String {
    let mut line = if header { format!("{name:^nw$}") } else { truncate(name, nw) };
    if cw > nw + 1 {
        let room = (cw - nw - 1).min(PC_DATA_W - 1);
        let cut = truncate(data, room);
        let cut = cut.trim_end();
        let cell = if header { format!("{cut:^room$}") } else { format!("{}{cut}", " ".repeat(room.saturating_sub(width(cut)))) };
        line.push_str(&format!("{SEP}{cell}"));
    }
    truncate(&line, cw)
}

fn pc_header(cw: usize, nw: usize) -> String {
    pc_row("Name", nw, PC_DATA.map(|(_, h)| h.to_string()), cw, true)
}

/// Name of a row in Brief and Medium: an image entry as `name.type`
/// (DSK `NAME.EXT`), a find result as its file name.
fn short_name(item: &Item) -> String {
    match &item.kind {
        ItemKind::Zx { entry, plus3: true, .. } => entry.name.clone(),
        ItemKind::Zx { entry, .. } => {
            let (n, e) = (entry.name.trim_end(), entry.ext.trim());
            if e.is_empty() {
                n.to_string()
            } else {
                format!("{n}.{e}")
            }
        }
        ItemKind::Found { inner: None, .. } => item.mask_name(),
        _ => item.name.clone(),
    }
}

/// A Brief cell of an image row: the name, then the type in angle brackets at the
/// right of the cell (`boot     <B>`), for rows that have a one-letter type.
fn brief_cell(img: &Image, item: &Item, cw: usize) -> String {
    if let ItemKind::Zx { entry: e, .. } = &item.kind {
        let typed = !matches!(img, Image::Isdos(_) | Image::Qdos(_) | Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_));
        let t = e.ext.trim();
        if typed && !e.is_dir && t.chars().count() == 1 && cw > 4 {
            return format!("{}<{t}>", truncate(e.name.trim_end(), cw - 3));
        }
    }
    truncate(&short_name(item), cw)
}

/// One image row (`trdNameLine`): name, type, start, size, BASIC line, sectors and
/// first track and sector (TR-DOS, SCL has no position); TAP and TZX (and MDOS) use
/// their own columns, DSK `NAME.EXT`, type, start, length, user. [`SEP`] marks the
/// column lines.
fn zx_line(img: &Image, item: &Item, cw: usize) -> String {
    let ItemKind::Zx { entry: e, idx, .. } = &item.kind else {
        return truncate(&item.name, cw);
    };
    // IS-DOS: `Name.Ext`, a code file's load address, length, date; a folder `SUB-DIR` in the length column.
    if let Image::Isdos(_) = img {
        let len = if e.is_dir { "SUB-DIR".to_string() } else { thousands(e.length.into()) };
        let line = format!("{:<12}{SEP}{:<1}{SEP}{:>5}{SEP}{:>7}{SEP}{:>8}", truncate(&e.name, 12), e.ext, e.cols[0], len, e.cols[2]);
        return truncate(&line, cw);
    }
    // An IDEDOS disk: partitions (a +3DOS one is a folder) with type and size, inside one the
    // files as on a +3 disk.
    if let Image::Hdf(h) = img {
        if !h.in_partition() {
            let size = if e.is_dir { "SUB-DIR".to_string() } else { format!("{}K", e.cols[1]) };
            return truncate(&format!("{}{SEP}{:<8}{SEP}{:>9}", truncate(&e.name, 16), e.cols[0], size), cw);
        }
    }
    if let Image::Dsk(_) | Image::Hdf(_) = img {
        let line = format!("{}{SEP}{:<1}{SEP}{:>6}{SEP}{:>8}{SEP}{:>4}", truncate(&e.name, 12), e.ext, e.cols[0], e.cols[1], e.cols[2]);
        return truncate(&line, cw);
    }
    // A cartridge: the row name, its offset in the file, length, address, ROM/RAM.
    if let Image::Cart(_) = img {
        let line = format!("{}{SEP}{:>8}{SEP}{:>7}{SEP}{}", truncate(&e.name, 8), e.cols[0], e.cols[1], e.cols[2]);
        return truncate(&line, cw);
    }
    // SPG: the row name, its page, address, length (unpacked) and packing.
    if let Image::Spg(_) = img {
        let line = format!(
            "{}{SEP}{:>2}{SEP}{:>5}{SEP}{:>9}{SEP}{}",
            truncate(&e.name, 9),
            e.cols[0],
            e.cols[1],
            thousands(e.length.into()),
            e.cols[2]
        );
        return truncate(&line, cw);
    }
    // A snapshot: the row name, its address (when it has one) and length.
    if let Image::Snap(_) = img {
        let line = format!("{}{SEP}{:>7}{SEP}{:>7}", truncate(&e.name, 15), e.cols[0], thousands(e.length.into()));
        return truncate(&line, cw);
    }
    // A ZX81 or ZX80 program: the row name (up to 16), its address and length.
    if let Image::Prog(_) = img {
        let line = format!("{}{SEP}{:>7}{SEP}{:>7}", truncate(&e.name, 16), e.cols[0], thousands(e.length.into()));
        return truncate(&line, cw);
    }
    // NEX: the row name, its offset in the file, its length ("short" when cut).
    if let Image::Nex(_) = img {
        let line = format!("{}{SEP}{:>9}{SEP}{:>7}{SEP}{}", truncate(&e.name, 14), e.cols[0], e.cols[1], e.cols[2]);
        return truncate(&line, cw);
    }
    // QL: the name (up to 36) takes what the type, length and data space leave.
    if let Image::Qdos(_) = img {
        let line = format!("{}{SEP}{:<3}{SEP}{:>8}{SEP}{:>7}", truncate(&e.name, ql_name_width(cw)), e.ext, e.cols[1], e.cols[0]);
        return truncate(&line, cw);
    }
    // A BS-DOS folder (or disk): its long name over the type and start columns.
    if e.is_dir {
        return truncate(&format!("{}{SEP}{:>8}{SEP}{:5}", truncate(&e.name, 20), "SUB-DIR", ""), cw);
    }
    let line = match (e.start, e.sectors) {
        (Some(start), Some(sec)) => {
            let line = img.basic_line(*idx).map(|l| l.to_string()).unwrap_or_default();
            let (ft, fs) = img.first_pos(*idx).map(|(t, s)| (t.to_string(), s.to_string())).unwrap_or_default();
            format!(
                "{}{SEP}{:<1}{SEP}{start:>5}{SEP}{:>5}{SEP}{line:>4}{SEP}{sec:>3}{SEP}{ft:>2}{SEP}{fs:>2}",
                truncate(&e.name, 8),
                e.ext,
                e.catalog_length()
            )
        }
        _ => format!("{}{SEP}{:<1}{SEP}{:>8}{SEP}{:>8}{SEP}{:>5}", truncate(&e.name, 10), e.ext, e.cols[0], e.cols[1], e.cols[2]),
    };
    truncate(&line, cw)
}

/// Width of the name column of a QL row in a column `cw` wide: the rest after
/// the type, length and data space (21), at least 8, at most a whole name (36).
fn ql_name_width(cw: usize) -> usize {
    cw.saturating_sub(21).clamp(8, zxsn_core::qdos::NAME_LEN)
}

fn zx_header(img: &Image, cw: usize) -> String {
    let h = match img {
        Image::Qdos(_) => {
            let nw = ql_name_width(cw);
            format!("{:^nw$}{SEP}{:<3}{SEP}{:>8}{SEP}{:>7}", "Name", "Typ", "Length", "Data")
        }
        Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Mdr(_) | Image::Opus(_) | Image::Kdi(_) => {
            format!("{:^10}{SEP}T{SEP}{:>8}{SEP}{:>8}{SEP}{:>5}", "Name", "Start", "Length", "Line")
        }
        Image::Dsk(_) => format!("{:^12}{SEP}T{SEP}{:>6}{SEP}{:>8}{SEP}{:>4}", "Name.Ext", "Start", "Length", "User"),
        Image::Hdf(h) if h.in_partition() => format!("{:^12}{SEP}T{SEP}{:>6}{SEP}{:>8}{SEP}{:>4}", "Name.Ext", "Start", "Length", "User"),
        Image::Hdf(_) => format!("{:^16}{SEP}{:^8}{SEP}{:>9}", "Partition", "Type", "Size"),
        Image::Isdos(_) => format!("{:^12}{SEP}T{SEP}{:>5}{SEP}{:>7}{SEP}{:>8}", "Name.Ext", "Start", "Length", "Date"),
        Image::Nex(_) => format!("{:^14}{SEP}{:>9}{SEP}{:>7}{SEP}", "Name", "Offset", "Length"),
        Image::Cart(_) => format!("{:^8}{SEP}{:>8}{SEP}{:>7}{SEP}{}", "Name", "Offset", "Length", "Addr"),
        Image::Spg(_) => format!("{:^9}{SEP}{:>2}{SEP}{:>5}{SEP}{:>9}{SEP}{}", "Name", "Pg", "Addr", "Length", "Pack"),
        Image::Snap(_) => format!("{:^15}{SEP}{:>7}{SEP}{:>7}", "Name", "Address", "Length"),
        Image::Prog(_) => format!("{:^16}{SEP}{:>7}{SEP}{:>7}", "Name", "Address", "Length"),
        // TR-DOS: the catalog fields, the BASIC line and where the file starts on the disk.
        _ => format!("{:^8}{SEP}T{SEP}{:>5}{SEP}{:>5}{SEP}{:>4}{SEP}{:>3}{SEP}{:>2}{SEP}{:>2}", "Name", "Start", "Size", "Line", "Sec", "FT", "FS"),
    };
    truncate(&h, cw)
}

/// The title of a panel showing `src`.
pub fn title(src: &PanelSource) -> String {
    match src {
        PanelSource::Pc { dir } => dir.display().to_string(),
        // A BS-DOS folder adds its path inside the image.
        PanelSource::Image { loc, img } => match img.dir_path() {
            p if p.is_empty() => loc.display(),
            p => format!("{}/{p}", loc.display()),
        },
        PanelSource::Found { mask, note, .. } if !note.is_empty() => format!("Find: {mask} ({note})"),
        PanelSource::Found { mask, .. } => format!("Find: {mask}"),
        PanelSource::Zip { zip: file, dir } | PanelSource::Sd { img: file, dir, .. } => {
            format!("{}/{dir}", file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
        }
        // `zxart.ee/Games/Action/A/`.
        PanelSource::ZxArt { path, .. } => {
            // The vtrd.in, ZXDB, TOSEC, zxaaa.net and sinclairql.net paths start with their own root node, named as the site.
            let own = crate::zxart::vtrd::is_vtrd(path)
                || crate::zxart::zxdb::is_zxdb(path)
                || crate::zxart::tosec::is_tosec(path)
                || crate::zxart::zxaaa::is_zxaaa(path)
                || crate::zxart::qldist::is_qldist(path);
            let mut t = if own { String::new() } else { format!("{}/", crate::zxart::SITE) };
            for n in path {
                t.push_str(&n.name);
                t.push('/');
            }
            t
        }
    }
}

/// What the title of a panel says about the image in it when nothing can be written to
/// it: `read-only`, `write-protected` (a Microdrive cartridge).
pub fn read_only_mark(p: &Panel) -> Option<&'static str> {
    let PanelSource::Image { img, loc } = &p.source else { return None };
    let ro = match img {
        Image::Fdi(t) => t.disk.read_only(),
        Image::Trd(t) => t.disk.read_only,
        Image::Sec(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) => true,
        Image::Dsk(fs) => fs.read_only,
        Image::Mdos(m) => m.read_only(),
        Image::Mdr(m) => {
            if m.write_protected() {
                return Some("write-protected");
            }
            m.damaged() || !m.formatted()
        }
        // Damaged, or inside a zip archive: nothing is written.
        Image::Qdos(q) if q.is_win() => q.read_only() || matches!(loc, zxsn_core::loc::ImageLoc::Zip { .. }),
        Image::Qdos(q) => q.read_only(),
        Image::Mgt(m) => m.read_only(),
        Image::Scl(s) => s.read_only(),
        Image::Tap(t) => t.read_only(),
        Image::Tzx(t) => t.read_only(),
        _ => false,
    };
    ro.then_some("read-only")
}

fn hline(buf: &mut Buffer, x: u16, y: u16, w: u16, (l, mid, r): (&str, &str, &str), style: Style) {
    buf.set_string(x, y, l, style);
    for i in 1..w.saturating_sub(1) {
        buf.set_string(x + i, y, mid, style);
    }
    buf.set_string(x + w - 1, y, r, style);
}

fn item_style(p: &Panel, i: usize, active: bool) -> Style {
    let marked = p.marked.contains(&i);
    if active && i == p.cursor {
        return if marked { theme::panel_selected_cursor() } else { theme::panel_cursor() };
    }
    if marked {
        return theme::panel_selected();
    }
    match &p.items[i].kind {
        ItemKind::File { size, .. } | ItemKind::ZipFile { size, .. } | ItemKind::SdFile { size, .. } => {
            let ext = p.items[i].name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            // A file of no group has the panel's own text colour.
            match theme::file_color(&ext, *size) {
                None => theme::panel_text(),
                Some(c) => theme::panel_text().fg(c),
            }
        }
        ItemKind::ZxArt(row) if !row.is_dir() => {
            let ext = p.items[i].name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            match theme::file_color(&ext, row.size().unwrap_or(1)) {
                None => theme::panel_text(),
                Some(c) => theme::panel_text().fg(c),
            }
        }
        _ => theme::panel_text(),
    }
}

/// Where the file rows of a panel go: shared by [`draw_panel`] and [`row_at`].
struct Grid {
    /// Left cell of the file area and its first row.
    x: u16,
    y: u16,
    /// Inner width (between the side borders).
    iw: usize,
    cols: usize,
    /// Width of every column but the last, which takes the rest.
    cw: usize,
    rows: usize,
    /// First item shown.
    top: usize,
}

impl Grid {
    /// `None` when `r` has no room for a file row.
    fn new(p: &Panel, r: Rect) -> Option<Grid> {
        if r.width < 3 || r.height <= CHROME_ROWS {
            return None;
        }
        let iw = usize::from(r.width - 2);
        let cols = p.columns(r.width);
        let cw = (iw - (cols - 1)) / cols;
        let rows = usize::from(r.height - CHROME_ROWS);
        let top = view_top(p.top, p.cursor, p.items.len(), rows * cols);
        Some(Grid { x: r.x + 1, y: r.y + 2, iw, cols, cw, rows, top })
    }

    /// Left cell of column `k`.
    fn col_x(&self, k: usize) -> u16 {
        self.x + (k * (self.cw + 1)) as u16
    }

    fn width_of(&self, k: usize) -> usize {
        if k + 1 == self.cols {
            self.iw - k * (self.cw + 1)
        } else {
            self.cw
        }
    }

    /// Column `k` and row of cell (`col`, `row`), `None` off the file area
    /// and on the column separators.
    fn cell(&self, col: u16, row: u16) -> Option<(usize, usize)> {
        let (col, row) = (usize::from(col), usize::from(row));
        let (x, y) = (usize::from(self.x), usize::from(self.y));
        if row < y || row >= y + self.rows || col < x || col >= x + self.iw {
            return None;
        }
        let dx = col - x;
        let k = (dx / (self.cw + 1)).min(self.cols - 1);
        if k + 1 < self.cols && dx - k * (self.cw + 1) >= self.cw {
            return None;
        }
        Some((k, row - y))
    }
}

/// Index in `p.items` of the file row at (`col`, `row`) of panel `p` drawn in
/// `r` by [`draw_panel`]; `None` on the frame, header, column separators,
/// and empty rows.
pub fn row_at(p: &Panel, r: Rect, col: u16, row: u16) -> Option<usize> {
    let g = Grid::new(p, r)?;
    let (k, y) = g.cell(col, row)?;
    let i = g.top + k * g.rows + y;
    (i < p.items.len()).then_some(i)
}

/// `n` and `word`, with an `s` unless `n` is 1.
fn count(n: u64, word: &str) -> String {
    format!("{} {word}{}", thousands(n), if n == 1 { "" } else { "s" })
}

/// `19.7M`: bytes below 1K as they are, else K, M, G, T with one decimal.
fn short_size(n: u64) -> String {
    if n < 1024 {
        return n.to_string();
    }
    let mut v = n as f64 / 1024.0;
    for unit in ["K", "M", "G"] {
        if v < 1023.95 {
            return format!("{v:.1}{unit}");
        }
        v /= 1024.0;
    }
    format!("{v:.1}T")
}

/// Bytes of a file row; `None` for folders and `..`.
fn file_bytes(item: &Item) -> Option<u64> {
    match &item.kind {
        ItemKind::File { size, .. } | ItemKind::ZipFile { size, .. } | ItemKind::SdFile { size, .. } => Some(*size),
        ItemKind::Found { is_dir: false, size, .. } => Some(*size),
        ItemKind::Zx { entry, .. } if !entry.is_dir => Some(entry.length.into()),
        ItemKind::ZxArt(row) if !row.is_dir() => Some(row.size().unwrap_or(0)),
        _ => None,
    }
}

/// Totals shown in the bottom border: the marked rows if any, else what the
/// panel holds. `..` and `<<` never count.
pub fn totals(p: &Panel) -> String {
    let marked: Vec<&Item> = p.marked.iter().filter_map(|&i| p.items.get(i)).filter(|i| !i.is_parent()).collect();
    let rows = || p.items.iter().filter(|i| !i.is_parent());
    let files = |items: &[&Item]| items.iter().filter_map(|i| file_bytes(i)).fold((0u64, 0u64), |(n, b), s| (n + 1, b + s));
    let folders = |items: &[&Item]| items.iter().filter(|i| i.is_dir()).count() as u64;
    if !marked.is_empty() {
        let (n, bytes) = files(&marked);
        let dirs = folders(&marked);
        let mut s = format!("Marked: {}", count(n, "file"));
        if dirs > 0 {
            s.push_str(&format!(", {}", count(dirs, "folder")));
        }
        s.push_str(&format!(", {}", count(bytes, "byte")));
        if let PanelSource::Image { img, .. } = &p.source {
            if img.info().is_some() {
                let sectors = marked
                    .iter()
                    .map(|i| match &i.kind {
                        ItemKind::Zx { entry, .. } => u64::from(entry.sectors.unwrap_or(0)),
                        _ => 0,
                    })
                    .sum();
                s.push_str(&format!(" ({})", count(sectors, "sector")));
            }
        }
        return s;
    }
    let all: Vec<&Item> = rows().collect();
    match &p.source {
        PanelSource::Pc { .. } => {
            let (n, bytes) = files(&all);
            format!("Bytes: {}, files: {n}, folders: {}", short_size(bytes), folders(&all))
        }
        PanelSource::Zip { .. } => {
            let (n, bytes) = files(&all);
            format!("Files: {n}, folders: {}, bytes: {}", folders(&all), thousands(bytes))
        }
        // The free space first: the line is cut at the panel width.
        PanelSource::Sd { .. } => {
            let (n, bytes) = files(&all);
            let free = p.sd_info().map_or_else(|| "?".to_string(), |i| short_size(i.free));
            format!("Free: {free}, bytes: {}, files: {n}, folders: {}", short_size(bytes), folders(&all))
        }
        PanelSource::Found { .. } => {
            let inner = all.iter().filter(|i| matches!(i.kind, ItemKind::Found { inner: Some(_), .. })).count();
            if inner == 0 {
                format!("Found: {}", all.len())
            } else {
                format!("Found: {}, in images: {inner}", all.len())
            }
        }
        PanelSource::ZxArt { .. } => {
            let (n, bytes) = files(&all);
            match n {
                0 => format!("Folders: {}", folders(&all)),
                _ => format!("Files: {n}, folders: {}, bytes: {}", folders(&all), thousands(bytes)),
            }
        }
        PanelSource::Image { img, .. } => {
            let n = all.iter().filter(|i| !matches!(&i.kind, ItemKind::Zx { entry, .. } if entry.deleted)).count();
            match img {
                Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) => format!("Blocks: {n}"),
                Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) => format!("Rows: {n}"),
                Image::Isdos(d) => {
                    let dirs = folders(&all);
                    match d.free_blocks() {
                        Some(f) => format!("Files: {}, folders: {dirs}, free: {}K", n as u64 - dirs, f / 4),
                        None => format!("Files: {}, folders: {dirs}", n as u64 - dirs),
                    }
                }
                Image::Dsk(fs) => format!("Files: {n}, free: {}K", fs.free_kb()),
                Image::Mdos(m) => format!("Files: {n}, free: {}K", m.free_bytes() / 1024),
                Image::Mdr(m) => format!("Files: {n}, free: {}K", m.free_bytes() / 1024),
                Image::Mgt(m) => format!("Files: {n}, free: {}K", m.free_bytes() / 1024),
                Image::Opus(o) => format!("Files: {n}, free: {}K", o.free_bytes() / 1024),
                Image::Kdi(k) => format!("Files: {n}, free: {}K", k.free_bytes() / 1024),
                Image::Qdos(q) if q.is_win() => {
                    let dirs = folders(&all);
                    format!("Files: {}, folders: {dirs}, free: {}K", n as u64 - dirs, q.free_bytes() / 1024)
                }
                Image::Qdos(q) => format!("Files: {n}, free: {}K", q.free_bytes() / 1024),
                Image::Bsdos(_) => {
                    let dirs = folders(&all);
                    let n = n as u64 - dirs;
                    match img.free_kb() {
                        Some(free) => format!("Files: {n}, folders: {dirs}, free: {free}K"),
                        None => format!("Files: {n}, folders: {dirs}"),
                    }
                }
                _ => match img.free_sectors() {
                    Some(free) => format!("Files: {n}, free: {}", count(free.into(), "sector")),
                    None => format!("Files: {n}"),
                },
            }
        }
    }
}

pub fn draw_panel(buf: &mut Buffer, r: Rect, p: &Panel, active: bool) {
    let Some(g) = Grid::new(p, r) else { return };
    let (x0, y0, w, h) = (r.x, r.y, r.width, r.height);
    let (iw, cols, rows) = (g.iw, g.cols, g.rows);
    p.set_view(rows, cols, w);

    buf.set_style(r, theme::panel_text());
    let frame = theme::panel_frame();
    hline(buf, x0, y0, w, ("╔", "═", "╗"), frame);
    for y in y0 + 1..y0 + h - 1 {
        buf.set_string(x0, y, "║", theme::panel_frame());
        buf.set_string(x0 + w - 1, y, "║", theme::panel_frame());
    }
    hline(buf, x0, y0 + h - 1, w, ("╚", "═", "╝"), frame);
    for k in 1..cols {
        let sx = g.col_x(k) - 1;
        for y in y0 + 1..y0 + h - 1 {
            buf.set_string(sx, y, "│", theme::panel_frame());
        }
        buf.set_string(sx, y0 + h - 1, "╧", theme::panel_frame());
    }

    let t = match read_only_mark(p) {
        Some(m) => format!(" {} [{m}] ", title(&p.source)),
        None => format!(" {} ", title(&p.source)),
    };
    let max = iw.saturating_sub(6);
    let t = if width(&t) > max {
        format!("...{}", tail(&t, max.saturating_sub(3)))
    } else {
        t
    };
    let tx = x0 + (w - width(&t) as u16) / 2;
    buf.set_string(tx, y0, &t, if active { theme::panel_title() } else { theme::panel_title_passive() });
    // The sort, FAR's letter in the corner: a capital when reversed.
    if tx > x0 + 3 && !matches!(p.source, PanelSource::Found { .. }) {
        let c = match p.sort {
            SortMode::Name => 'n',
            SortMode::Ext => 'x',
            SortMode::Size => 's',
            SortMode::Date => 'd',
            SortMode::Unsorted => 'u',
        };
        let c = if p.reverse { c.to_ascii_uppercase() } else { c };
        buf.set_string(x0 + 2, y0, c.to_string(), if active { theme::panel_title() } else { theme::panel_title_passive() });
    }

    // Brief and Medium show names only; Wide widens the name column to the
    // longest name, dropping data columns that no longer fit.
    let names_only = matches!(p.mode, PanelMode::Brief | PanelMode::Medium);
    let data_w = if matches!(p.source, PanelSource::ZxArt { .. }) { zxart_info_w(&p.items) + 1 } else { PC_DATA_W };
    let name_w = |cw: usize| {
        let base = cw.saturating_sub(data_w);
        if p.mode != PanelMode::Wide {
            return base;
        }
        let longest = p.items.iter().map(|i| width(&pc_name(i))).max().unwrap_or(0);
        longest.min(cw.saturating_sub(1)).max(base)
    };
    let nws: Vec<usize> = (0..cols).map(|k| name_w(g.width_of(k))).collect();
    let mut headers = Vec::new();
    // An image's columns as the format lays them out; spread over the panel (`stretch`).
    let mut bases = Vec::new();
    for (k, &nw) in nws.iter().enumerate() {
        let cw = g.width_of(k);
        let header = match &p.source {
            _ if names_only => truncate(&format!("{:^cw$}", "Name"), cw),
            PanelSource::Image { img, .. } => {
                let base = zx_header(img, cw);
                // Their last column (address, packing, "short") is text to the panel's edge.
                if matches!(img, Image::Cart(_) | Image::Spg(_) | Image::Nex(_) | Image::Snap(_) | Image::Prog(_)) {
                    bases.push(String::new());
                    base
                } else {
                    let h = stretch(&base, &base, cw, true);
                    bases.push(base);
                    h
                }
            }
            PanelSource::ZxArt { .. } => zxart_row("Name", nw, "Info", cw, true),
            _ => pc_header(cw, nw),
        };
        // The column lines run from the header down to the bottom border, which they
        // join (`╧`); the rows draw their own over them (the cursor bar covers its part).
        for off in sep_offsets(&header) {
            for y in y0 + 1..y0 + h - 1 {
                buf.set_string(g.col_x(k) + off as u16, y, "│", frame);
            }
            buf.set_string(g.col_x(k) + off as u16, y0 + h - 1, "╧", frame);
        }
        headers.push(header);
    }
    for (k, header) in headers.iter().enumerate() {
        put_row(buf, g.col_x(k), y0 + 1, header, theme::panel_columns(), frame);
    }

    for (n, i) in (g.top..p.items.len()).take(rows * cols).enumerate() {
        let (k, row) = (n / rows, n % rows);
        let cw = g.width_of(k);
        let item = &p.items[i];
        let line = match &p.source {
            PanelSource::Image { img, .. } if names_only => brief_cell(img, item, cw),
            _ if names_only => truncate(&short_name(item), cw),
            PanelSource::Image { img, .. } => with_seps(stretch(&zx_line(img, item, cw), &bases[k], cw, false), &headers[k]),
            PanelSource::ZxArt { .. } if item.is_parent() => zxart_row("..", nws[k], "SUB-DIR", cw, false),
            _ => pc_line(item, cw, nws[k]),
        };
        let style = item_style(p, i, active);
        let sep = if active && i == p.cursor { style } else { frame };
        put_row(buf, g.col_x(k), g.y + row as u16, &line, style, sep);
    }

    let sum = format!(" {} ", totals(p));
    let max = iw.saturating_sub(2);
    let sum = if width(&sum) > max { truncate(&sum, max) } else { sum };
    let sx = x0 + (w - width(&sum) as u16) / 2;
    buf.set_string(sx, y0 + h - 1, &sum, theme::panel_frame());

}

/// Cells inside the frame of a quick view or info panel drawn in `r`.
pub fn view_body(r: Rect) -> Option<Rect> {
    (r.width >= 3 && r.height >= 3).then(|| Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2))
}

/// The frame of a quick view or info panel in `r`, `title` in its top
/// border (an active panel's title when `active`: the focus is in it); returns the cells inside.
pub fn draw_view_frame(buf: &mut Buffer, r: Rect, title: &str, active: bool) -> Option<Rect> {
    let body = view_body(r)?;
    let (x0, y0, w, h) = (r.x, r.y, r.width, r.height);
    let frame = theme::qview_frame();
    buf.set_style(r, theme::qview_text());
    hline(buf, x0, y0, w, ("╔", "═", "╗"), frame);
    for y in y0 + 1..y0 + h - 1 {
        buf.set_string(x0, y, "║", frame);
        buf.set_string(x0 + w - 1, y, "║", frame);
    }
    hline(buf, x0, y0 + h - 1, w, ("╚", "═", "╝"), frame);
    if !title.is_empty() {
        let max = usize::from(body.width).saturating_sub(2);
        let t = format!(" {} ", clean(title));
        let t = if width(&t) > max { truncate(&t, max) } else { t };
        let tx = x0 + (w - width(&t) as u16) / 2;
        buf.set_string(tx, y0, &t, if active { theme::qview_title() } else { theme::qview_title_passive() });
    }
    Some(body)
}

/// A filled double-line box with the caption centred in the top border, in the dialog colours.
pub fn draw_frame(buf: &mut Buffer, r: Rect, caption: &str) {
    draw_frame_in(buf, r, caption, theme::dialog_text());
}

/// [`draw_frame`] in `style`.
pub fn draw_frame_in(buf: &mut Buffer, r: Rect, caption: &str, style: Style) {
    let (x0, y0, w, h) = (r.x, r.y, r.width, r.height);
    for y in y0..y0 + h {
        buf.set_string(x0, y, " ".repeat(w as usize), style);
    }
    buf.set_string(x0, y0, "╔", style);
    buf.set_string(x0 + w - 1, y0, "╗", style);
    buf.set_string(x0, y0 + h - 1, "╚", style);
    buf.set_string(x0 + w - 1, y0 + h - 1, "╝", style);
    for i in 1..w - 1 {
        buf.set_string(x0 + i, y0, "═", style);
        buf.set_string(x0 + i, y0 + h - 1, "═", style);
    }
    for y in y0 + 1..y0 + h - 1 {
        buf.set_string(x0, y, "║", style);
        buf.set_string(x0 + w - 1, y, "║", style);
    }
    if !caption.is_empty() {
        let c = format!(" {caption} ");
        buf.set_string(x0 + (w.saturating_sub(width(&c) as u16)) / 2, y0, c, style);
    }
}

/// A boxed input field with the text cursor at character `pos`; returns the
/// cursor position on screen.
pub fn draw_input(buf: &mut Buffer, r: Rect, caption: &str, label: &str, text: &str, pos: usize) -> (u16, u16) {
    draw_frame(buf, r, caption);
    let (x0, y0, w, h) = (r.x, r.y, r.width, r.height);
    let fy = y0 + h - 2;
    let lx = x0 + 2;
    buf.set_string(lx, fy, label, theme::dialog_text());
    let fx = lx + width(label) as u16 + 1;
    let fw = (x0 + w - 2).saturating_sub(fx) as usize;
    let (shown, at) = crate::dialog::caret_view(text, pos, fw);
    buf.set_string(fx, fy, &shown, theme::dialog_input());
    (fx + at as u16, fy)
}

/// The text of the box in [`draw_input_check`] (without the `[x]`).
pub const CHECK_TEXT: &str = "[ ] Inside images";

/// [`draw_input`] with a box under the line (`check`: its state and whether it has the
/// focus); `r` is one row higher. Returns the cursor position (on the box when it has the focus).
pub fn draw_input_check(
    buf: &mut Buffer,
    r: Rect,
    caption: &str,
    label: &str,
    text: &str,
    pos: usize,
    check: (bool, bool),
) -> (u16, u16) {
    draw_frame(buf, r, caption);
    let (x0, y0, w, h) = (r.x, r.y, r.width, r.height);
    let fy = y0 + h - 3;
    let lx = x0 + 2;
    buf.set_string(lx, fy, label, theme::dialog_text());
    let fx = lx + width(label) as u16 + 1;
    let fw = (x0 + w - 2).saturating_sub(fx) as usize;
    let (shown, at) = crate::dialog::caret_view(text, pos, fw);
    buf.set_string(fx, fy, &shown, theme::dialog_input());
    let cy = y0 + h - 2;
    let mark = if check.0 { 'x' } else { ' ' };
    let line = CHECK_TEXT.replacen("[ ]", &format!("[{mark}]"), 1);
    buf.set_string(lx, cy, &line, theme::dialog_text());
    if check.1 {
        (lx + 1, cy)
    } else {
        (fx + at as u16, fy)
    }
}

/// One piece of a hint row: its text, whether it is a highlighted key name, and the
/// command a click on it runs. Drawing and hit-testing both walk the same list.
#[derive(Debug, Clone, Copy)]
pub struct HintSeg {
    pub text: &'static str,
    pub hi: bool,
    pub action: Option<crate::app::Action>,
}

/// A key name that runs `a` when clicked.
pub const fn hint_key(text: &'static str, a: crate::app::Action) -> HintSeg {
    HintSeg { text, hi: true, action: Some(a) }
}

/// The words after a key name; clicking them runs `a` too.
pub const fn hint_word(text: &'static str, a: crate::app::Action) -> HintSeg {
    HintSeg { text, hi: false, action: Some(a) }
}

/// Plain text between the clickable parts.
pub const fn hint_text(text: &'static str) -> HintSeg {
    HintSeg { text, hi: false, action: None }
}

/// Draws `segs` from (`x`, `y`) in at most `width` cells.
pub fn draw_hint(buf: &mut Buffer, x: u16, y: u16, width: u16, segs: &[HintSeg], normal: Style, hi: Style) {
    let mut used = 0u16;
    for s in segs {
        if used >= width {
            break;
        }
        let (nx, _) = buf.set_stringn(x + used, y, s.text, (width - used) as usize, if s.hi { hi } else { normal });
        used = nx - x;
    }
}

/// The command of the hint piece under cell offset `col` of a row drawn by [`draw_hint`].
pub fn hint_hit(segs: &[HintSeg], width: u16, col: u16) -> Option<crate::app::Action> {
    let mut at = 0usize;
    for s in segs {
        let w = self::width(s.text);
        if (at..at + w).contains(&(col as usize)) && col < width {
            return s.action;
        }
        at += w;
    }
    None
}

/// Prints `s` at (`x`, `y`), `~`` toggling between `normal` and `hi` styles
/// (`StatusLineColor`); stops at `x + width`. Returns the printed length.
pub fn print_marked(buf: &mut Buffer, x: u16, y: u16, width: u16, s: &str, normal: Style, hi: Style) -> u16 {
    let mut used = 0u16;
    for (k, part) in s.split("~`").enumerate() {
        if used >= width {
            break;
        }
        let style = if k % 2 == 1 { hi } else { normal };
        let (nx, _) = buf.set_stringn(x + used, y, part, (width - used) as usize, style);
        used = nx - x;
    }
    used
}

#[cfg(test)]
mod tests {
    use super::{truncate, width};

    #[test]
    fn truncate_uses_cell_width() {
        assert_eq!(truncate("a\u{1}b", 5), "a?b  ");
        assert_eq!(width(&truncate("日本語.txt", 12)), 12);
        assert_eq!(truncate("日本語.txt", 6), "日本} ");
        assert_eq!(truncate("abcdefgh", 4), "abc}");
        assert_eq!(truncate("ab", 0), "");
    }
}
