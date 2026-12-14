//! Internal viewer (`IntView`): text, hex, BASIC listings and image catalogs.
//! ZX screens (SCR, XPC, NEX loading screens) are shown as text and hex
//! like any other data.

pub mod hex;
pub mod text;

use std::cell::{Cell, RefCell};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use zxsn_core::encoding::decode_cell;
use zxsn_core::Encoding;

use crate::app::Action;
use crate::dialog::{Dialog, Field, Outcome};
use crate::layout;
use crate::layout::{hint_key, hint_text, hint_word, HintSeg};
use crate::theme;

/// At most this much of a PC file is shown in the text and hex views.
pub const MAX_VIEW_BYTES: usize = 4 * 1024 * 1024;

/// The Basic page of a program with no lines (program length 0).
pub const NO_LINES: &str = "-- no program lines --";

/// Which BASIC a program is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// ZX Spectrum BASIC (`zxsn_core::basic`).
    Zx,
    /// A ZX81 `.p` (or `.z81`): the data is the whole file, listed by
    /// `zxsn_core::zx81` under a header.
    Zx81,
    /// A ZX80 `.o`: the data is the whole file, listed by `zxsn_core::zx80` under a header.
    Zx80,
    /// The program lines of a ZX81 image row (`program`), listed without a header.
    Zx81Lines,
    /// The program lines of a ZX80 image row (`program`), listed without a header.
    Zx80Lines,
    /// SAM Coupé BASIC: the data is the file without its 9-byte header,
    /// listed by `zxsn_core::sambasic` up to the program's 0xFF end.
    Sam,
}

/// A BASIC program: what the listing mode needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicInfo {
    /// Bytes of the program before the variables (ZX Spectrum BASIC only).
    pub prog_len: usize,
    /// The autostart line (`LINE n`), when below 32768 (any for SAM).
    pub autostart: Option<u16>,
    pub dialect: Dialect,
}

impl BasicInfo {
    /// A ZX Spectrum program; `line` 32768 and above means no autostart.
    pub fn new(prog_len: usize, line: u16) -> BasicInfo {
        BasicInfo { prog_len, autostart: (line < 0x8000).then_some(line), dialect: Dialect::Zx }
    }

    /// A ZX81 program, running on load at `autostart`.
    pub fn zx81(autostart: Option<u16>) -> BasicInfo {
        BasicInfo { prog_len: 0, autostart, dialect: Dialect::Zx81 }
    }

    /// A ZX80 program (no autostart).
    pub fn zx80() -> BasicInfo {
        BasicInfo { prog_len: 0, autostart: None, dialect: Dialect::Zx80 }
    }

    /// Raw program lines of a ZX81 (`zx81`) or ZX80 image row.
    pub fn lines(zx81: bool, autostart: Option<u16>) -> BasicInfo {
        let dialect = if zx81 { Dialect::Zx81Lines } else { Dialect::Zx80Lines };
        BasicInfo { prog_len: 0, autostart, dialect }
    }

    /// A SAM Coupé program, running on load at `autostart`.
    pub fn sam(autostart: Option<u16>) -> BasicInfo {
        BasicInfo { prog_len: 0, autostart, dialect: Dialect::Sam }
    }
}

/// What to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewSource {
    /// Shown in the title.
    pub name: String,
    pub data: Vec<u8>,
    /// The file is longer than `data` (only the first `MAX_VIEW_BYTES` were read).
    pub truncated: bool,
    /// The data is a ZX BASIC program (it opens as a listing).
    pub basic: Option<BasicInfo>,
    /// The data is an image file: its catalog (it opens in the catalog mode).
    pub catalog: Option<Vec<String>>,
    /// How many leading catalog lines stay fixed while the rest scrolls.
    pub catalog_header: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Text,
    Hex,
    /// ZX BASIC listing.
    Basic,
    /// The catalog of an image file.
    Catalog,
}

impl ViewMode {
    fn label(self) -> &'static str {
        match self {
            ViewMode::Text => "Text",
            ViewMode::Hex => "Hex",
            ViewMode::Basic => "Basic",
            ViewMode::Catalog => "Catalog",
        }
    }
}

/// The match F7 found, highlighted and kept in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// `len` characters from character `col` of line `line` of the lines the mode shows.
    Text { line: usize, col: usize, len: usize },
    /// `len` bytes from byte `off` of the data (the hex view).
    Bytes { off: usize, len: usize },
}

/// What F7 searches for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Query {
    text: String,
    hex: bool,
    nocase: bool,
}

/// Bytes of a hex string: `F3 00 C9`, `F300C9`, `0xF3,0x00`, `#F3 $00` (a lone digit is a byte).
pub fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for tok in s.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()) {
        let t = ["0x", "0X", "#", "$"].iter().find_map(|p| tok.strip_prefix(p)).unwrap_or(tok);
        if t.is_empty() || !t.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        match t.len() {
            1 => out.push(u8::from_str_radix(t, 16).ok()?),
            n if n % 2 == 0 => {
                for i in (0..n).step_by(2) {
                    out.push(u8::from_str_radix(&t[i..i + 2], 16).ok()?);
                }
            }
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The bytes `text` is in encoding `enc` (UTF-8: its own bytes); `None` if a character has none.
fn encode_text(enc: Encoding, text: &str) -> Option<Vec<u8>> {
    if enc == Encoding::Utf8 {
        return Some(text.as_bytes().to_vec());
    }
    text.chars()
        .map(|c| (0x20u8..=0xFF).find(|&b| decode_cell(enc, b) == c))
        .collect()
}

fn fold(c: char, nocase: bool) -> char {
    if nocase {
        c.to_lowercase().next().unwrap_or(c)
    } else {
        c
    }
}

/// First match of `needle` in `lines` at or after (`line`, `col`).
fn scan_lines(lines: &[String], needle: &[char], nocase: bool, from: (usize, usize)) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    for (l, text) in lines.iter().enumerate().skip(from.0) {
        let chars: Vec<char> = text.chars().map(|c| fold(c, nocase)).collect();
        let begin = if l == from.0 { from.1 } else { 0 };
        if chars.len() < needle.len() {
            continue;
        }
        if let Some(i) = (begin..=chars.len() - needle.len()).find(|&i| chars[i..i + needle.len()] == *needle) {
            return Some((l, i));
        }
    }
    None
}

/// First match of `needle` in `data` at or after `from` (ASCII case folded with `nocase`).
fn scan_bytes(data: &[u8], needle: &[u8], nocase: bool, from: usize) -> Option<usize> {
    if needle.is_empty() || data.len() < needle.len() {
        return None;
    }
    let eq = |a: u8, b: u8| if nocase { a.eq_ignore_ascii_case(&b) } else { a == b };
    (from..=data.len() - needle.len()).find(|&i| data[i..i + needle.len()].iter().zip(needle).all(|(&a, &b)| eq(a, b)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewer {
    pub name: String,
    pub truncated: bool,
    pub mode: ViewMode,
    /// First visible row of the text or hex view.
    pub scroll: usize,
    data: Vec<u8>,
    /// Encoding of the text and hex views (F8).
    enc: Encoding,
    lines: Vec<String>,
    basic: Option<BasicInfo>,
    /// The listing of a BASIC program (empty for other data).
    basic_lines: Vec<String>,
    /// How many leading listing lines stay fixed (the ZX81 header).
    basic_header: usize,
    /// The catalog of an image file.
    catalog: Option<Vec<String>>,
    catalog_header: usize,
    /// Terminal size at the last draw (`cols`, `rows`).
    view: Cell<(u16, u16)>,
    wrapped: RefCell<Option<Wrapped>>,
    /// The F7 window, while it is open.
    search: Option<Box<Dialog>>,
    /// The last search (Shift+F7 repeats it).
    query: Option<Query>,
    /// The match found last.
    hit: Option<Hit>,
    /// "Not found", "Search wrapped": shown on the title row until the next key.
    note: Option<&'static str>,
    /// Text cursor of the F7 window at the last draw.
    cursor: Cell<Option<(u16, u16)>>,
}

/// Wrapped rows for a (width, mode) key: the text, the BASIC listing or the catalog.
type Wrapped = ((usize, ViewMode), Vec<String>, usize);

/// Opens a viewer in CP866; see [`open_in`].
pub fn open(src: ViewSource) -> Viewer {
    open_in(src, Encoding::Cp866, false)
}

/// Opens a viewer in the text mode whatever the data is (Alt+F3), in CP866.
pub fn open_text(src: ViewSource) -> Viewer {
    open_in(src, Encoding::Cp866, true)
}

/// Opens a viewer with the text and hex views in `enc`. An image file starts
/// as its catalog, a BASIC program as its listing, the rest (ZX screens of
/// 6912 and 18432 bytes too) as text; `force_text` (Alt+F3) starts as text
/// whatever the data is.
pub fn open_in(src: ViewSource, enc: Encoding, force_text: bool) -> Viewer {
    let (basic_lines, basic_header) = match src.basic {
        Some(b) if b.dialect == Dialect::Zx81 => match zxsn_core::zx81::Program::parse(&src.data) {
            Some(p) => p.view_lines(),
            None => (vec![NO_LINES.to_string()], 0),
        },
        Some(b) if b.dialect == Dialect::Zx80 => match zxsn_core::zx80::Program::parse(&src.data) {
            Some(p) => p.view_lines(),
            None => (vec![NO_LINES.to_string()], 0),
        },
        Some(b) if matches!(b.dialect, Dialect::Zx81Lines | Dialect::Zx80Lines) => {
            let l = match b.dialect {
                Dialect::Zx81Lines => zxsn_core::zx81::listing(&src.data),
                _ => zxsn_core::zx80::listing(&src.data),
            };
            match l.is_empty() {
                true => (vec![NO_LINES.to_string()], 0),
                false => (l, 0),
            }
        }
        Some(b) => {
            let l = match b.dialect {
                Dialect::Sam => zxsn_core::sambasic::listing(&src.data),
                _ => zxsn_core::basic::listing_in(&src.data, b.prog_len),
            };
            match l.is_empty() {
                true => (vec![NO_LINES.to_string()], 0),
                false => (l, 0),
            }
        }
        None => (Vec::new(), 0),
    };
    let mut v = Viewer {
        lines: text::decode_lines_in(&src.data, enc),
        enc,
        basic: src.basic,
        basic_lines,
        basic_header,
        catalog: src.catalog,
        catalog_header: src.catalog_header,
        name: src.name,
        truncated: src.truncated,
        mode: ViewMode::Text,
        scroll: 0,
        data: src.data,
        view: Cell::new((80, 25)),
        wrapped: RefCell::new(None),
        search: None,
        query: None,
        hit: None,
        note: None,
        cursor: Cell::new(None),
    };
    if !force_text {
        if v.catalog.is_some() {
            v.mode = ViewMode::Catalog;
        } else if v.basic.is_some() {
            v.mode = ViewMode::Basic;
        }
    }
    v
}

impl Viewer {
    /// The encoding of the text and hex views.
    pub fn encoding(&self) -> Encoding {
        self.enc
    }

    /// F8: the next encoding, in the text and hex modes only.
    fn next_encoding(&mut self) {
        if !matches!(self.mode, ViewMode::Text | ViewMode::Hex) {
            return;
        }
        self.enc = self.enc.next();
        self.hit = None;
        self.lines = text::decode_lines_in(&self.data, self.enc);
        *self.wrapped.borrow_mut() = None;
        self.scroll_to(self.scroll);
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Modes F4 cycles through.
    fn modes(&self) -> &'static [ViewMode] {
        if self.catalog.is_some() {
            &[ViewMode::Catalog, ViewMode::Text, ViewMode::Hex]
        } else if self.basic.is_some() {
            &[ViewMode::Basic, ViewMode::Text, ViewMode::Hex]
        } else {
            &[ViewMode::Text, ViewMode::Hex]
        }
    }

    pub fn next_mode(&mut self) {
        let modes = self.modes();
        let i = modes.iter().position(|&m| m == self.mode).unwrap_or(0);
        self.mode = modes[(i + 1) % modes.len()];
        self.scroll = 0;
        self.hit = None;
    }

    /// The match found last, if it is still shown.
    pub fn hit(&self) -> Option<Hit> {
        self.hit
    }

    /// The message of the last search ("Not found", "Search wrapped").
    pub fn note(&self) -> Option<&'static str> {
        self.note
    }

    /// Whether the F7 window is open.
    pub fn searching(&self) -> bool {
        self.search.is_some()
    }

    /// Text cursor of the F7 window at the last draw.
    pub fn cursor(&self) -> Option<(u16, u16)> {
        self.cursor.get()
    }

    /// The lines the text-like modes show (all of them, the fixed header first).
    fn mode_lines(&self) -> &[String] {
        match self.mode {
            ViewMode::Text | ViewMode::Hex => &self.lines,
            ViewMode::Basic => &self.basic_lines,
            ViewMode::Catalog => self.catalog.as_deref().unwrap_or(&[]),
        }
    }

    fn width_cols(&self) -> usize {
        (self.view.get().0 as usize).max(1)
    }

    /// Wrapped rows the line `l` takes (as [`text::wrap`] breaks it).
    fn rows_of(&self, l: &str) -> usize {
        l.chars().count().div_ceil(self.width_cols()).max(1)
    }

    /// Row (counted from the top of the whole text, the header included) of
    /// character `col` of line `line`.
    fn abs_row(&self, line: usize, col: usize) -> usize {
        self.mode_lines().iter().take(line).map(|l| self.rows_of(l)).sum::<usize>() + col / self.width_cols()
    }

    /// The line and the first character of the wrapped row `abs`.
    fn line_at_row(&self, abs: usize) -> (usize, usize) {
        let mut row = 0;
        for (i, l) in self.mode_lines().iter().enumerate() {
            let n = self.rows_of(l);
            if abs < row + n {
                return (i, (abs - row) * self.width_cols());
            }
            row += n;
        }
        (self.mode_lines().len(), 0)
    }

    /// The screen row (in the body) of wrapped row `abs`, if it is shown.
    fn screen_row(&self, abs: usize, body_h: usize) -> Option<usize> {
        let header = self.header_rows();
        let fixed = self.fixed_rows();
        if abs < header {
            return (abs < fixed).then_some(abs);
        }
        let rel = abs - header;
        (rel >= self.scroll && rel < self.scroll + body_h.saturating_sub(fixed)).then(|| fixed + rel - self.scroll)
    }

    /// Scrolls so that wrapped row `abs` is shown (it stays put when it is).
    fn show_row(&mut self, abs: usize) {
        let header = self.header_rows();
        if abs < header {
            return;
        }
        let rel = abs - header;
        let page = self.page_rows().max(1);
        if rel < self.scroll || rel >= self.scroll + page {
            self.scroll_to(rel.saturating_sub(page / 3));
        }
    }

    /// F7: the search window, with the last text.
    fn open_search(&mut self) {
        let (text, nocase, hex) = match &self.query {
            Some(q) => (q.text.clone(), q.nocase, q.hex || self.mode == ViewMode::Hex),
            None => (String::new(), true, self.mode == ViewMode::Hex),
        };
        self.search = Some(Box::new(crate::dialog::input(
            "Search",
            vec![Field::new("Search for", &text, 255), Field::check("Ignore case", nocase), Field::check("Hex bytes (F3 00 C9)", hex)],
            // Never run: the viewer reads the answers itself.
            crate::ops::Op::About,
        )));
    }

    /// A key in the F7 window.
    fn search_key(&mut self, a: Action) {
        let Some(d) = &mut self.search else { return };
        match d.key(a) {
            Outcome::Stay => {}
            Outcome::Close => self.search = None,
            Outcome::Accept => {
                let v = d.values();
                if v[0].trim().is_empty() {
                    self.search = None;
                    return;
                }
                let q = Query { text: v[0].clone(), nocase: v[1] == "1", hex: v[2] == "1" };
                if q.hex && parse_hex(&q.text).is_none() {
                    // The window stays so that the text can be mended.
                    self.note = Some("Bad hex bytes");
                    return;
                }
                self.search = None;
                self.query = Some(q);
                self.find(false);
            }
        }
    }

    /// Searches forward from the current match (or the top of the page) for
    /// the last query, wrapping round the end; shows the match and a note.
    /// `again`: Shift+F7 (with no query it opens the window).
    fn find(&mut self, again: bool) {
        let Some(q) = self.query.clone() else {
            if again {
                self.open_search();
            }
            return;
        };
        let bytes = q.hex || self.mode == ViewMode::Hex;
        let found = if bytes { self.find_bytes(&q) } else { self.find_text(&q) };
        self.note = match found {
            None => Some("Not found"),
            Some(true) => Some("Search wrapped"),
            Some(false) => None,
        };
    }

    /// `Some(wrapped)` when found.
    fn find_text(&mut self, q: &Query) -> Option<bool> {
        let needle: Vec<char> = q.text.chars().map(|c| fold(c, q.nocase)).collect();
        let start = match self.hit {
            Some(Hit::Text { line, col, .. }) => (line, col + 1),
            _ => {
                let header = self.header_rows();
                self.line_at_row(header + self.scroll)
            }
        };
        let lines = self.mode_lines();
        let (hit, wrapped) = match scan_lines(lines, &needle, q.nocase, start) {
            Some(h) => (h, false),
            None => (scan_lines(lines, &needle, q.nocase, (0, 0))?, true),
        };
        let len = needle.len();
        self.hit = Some(Hit::Text { line: hit.0, col: hit.1, len });
        let row = self.abs_row(hit.0, hit.1);
        self.show_row(row);
        Some(wrapped)
    }

    fn find_bytes(&mut self, q: &Query) -> Option<bool> {
        let needle = if q.hex { parse_hex(&q.text)? } else { encode_text(self.enc, &q.text)? };
        let nocase = q.nocase && !q.hex;
        let n = hex::bytes_per_row(self.view.get().0);
        let start = match (self.hit, self.mode) {
            (Some(Hit::Bytes { off, .. }), ViewMode::Hex) => off + 1,
            (_, ViewMode::Hex) => self.scroll * n,
            _ => 0,
        };
        let (off, wrapped) = match scan_bytes(&self.data, &needle, nocase, start) {
            Some(o) => (o, false),
            None => (scan_bytes(&self.data, &needle, nocase, 0)?, true),
        };
        // The offset of a byte is shown by the hex view.
        if self.mode != ViewMode::Hex {
            self.mode = ViewMode::Hex;
            self.scroll = 0;
        }
        self.hit = Some(Hit::Bytes { off, len: needle.len() });
        let n = hex::bytes_per_row(self.view.get().0);
        let row = off / n;
        let page = self.page_rows().max(1);
        if row < self.scroll || row >= self.scroll + page {
            self.scroll_to(row.saturating_sub(page / 3));
        }
        Some(wrapped)
    }

    /// Sets the terminal size used for paging and wrapping (the draw does it too).
    pub fn set_viewport(&self, cols: u16, rows: u16) {
        self.view.set((cols, rows));
    }

    fn body_rows(&self) -> usize {
        self.view.get().1.saturating_sub(2) as usize
    }

    fn with_wrapped<R>(&self, f: impl FnOnce(&[String]) -> R) -> R {
        let key = (self.view.get().0 as usize, self.mode);
        let mut cache = self.wrapped.borrow_mut();
        if cache.as_ref().map(|c| c.0) != Some(key) {
            let (rows, header) = match (key.1, &self.catalog) {
                (ViewMode::Basic, _) | (ViewMode::Catalog, Some(_)) => {
                    let (lines, fixed) = match &self.catalog {
                        Some(l) if key.1 == ViewMode::Catalog => (&l[..], self.catalog_header),
                        _ => (&self.basic_lines[..], self.basic_header),
                    };
                    let (head, body) = lines.split_at(fixed.min(lines.len()));
                    let mut rows = text::wrap(head, key.0);
                    let header = rows.len();
                    rows.extend(text::wrap(body, key.0));
                    (rows, header)
                }
                _ => (text::wrap(&self.lines, key.0), 0),
            };
            *cache = Some((key, rows, header));
        }
        f(cache.as_ref().map(|c| c.1.as_slice()).unwrap_or(&[]))
    }

    /// Wrapped rows of the catalog or ZX81 listing header (0 in the other modes).
    fn header_rows(&self) -> usize {
        if !matches!(self.mode, ViewMode::Catalog | ViewMode::Basic) {
            return 0;
        }
        self.with_wrapped(|_| ());
        self.wrapped.borrow().as_ref().map_or(0, |c| c.2)
    }

    /// Header rows kept on screen: all of them, but one body row is always left.
    fn fixed_rows(&self) -> usize {
        self.header_rows().min(self.body_rows().saturating_sub(1))
    }

    /// Rows of the scrolling part that fit on screen.
    fn page_rows(&self) -> usize {
        self.body_rows() - self.fixed_rows()
    }

    fn total_rows(&self) -> usize {
        match self.mode {
            ViewMode::Text => self.with_wrapped(|r| r.len()),
            ViewMode::Basic | ViewMode::Catalog =>self.with_wrapped(|r| r.len()).saturating_sub(self.header_rows()),
            ViewMode::Hex => hex::rows(self.data.len(), hex::bytes_per_row(self.view.get().0)),
        }
    }

    fn max_scroll(&self) -> usize {
        self.total_rows().saturating_sub(self.page_rows())
    }

    fn scroll_to(&mut self, row: usize) {
        self.scroll = row.min(self.max_scroll());
    }

    /// Handles a command; `true` closes the viewer.
    pub fn key(&mut self, a: Action) -> bool {
        if self.search.is_some() {
            self.search_key(a);
            return false;
        }
        self.note = None;
        let page = self.page_rows().max(1);
        match a {
            // The key table maps F7 to `Compact`.
            Action::Compact => self.open_search(),
            Action::FindNext => self.find(true),
            Action::Cancel | Action::Quit | Action::View => return true,
            // The key table maps F4 to `EditParams`.
            Action::EditParams => self.next_mode(),
            // The viewer key map sends F8 as `Delete`.
            Action::Delete => self.next_encoding(),
            Action::Up => self.scroll_to(self.scroll.saturating_sub(1)),
            Action::Down => self.scroll_to(self.scroll + 1),
            Action::PgUp => self.scroll_to(self.scroll.saturating_sub(page)),
            Action::PgDn => self.scroll_to(self.scroll + page),
            Action::Home => self.scroll_to(0),
            Action::End => self.scroll_to(usize::MAX),
            _ => {}
        }
        false
    }

    /// The title row text: name, a note when cut, the mode.
    pub fn title(&self) -> String {
        // The catalog is built from the whole file.
        let note = if self.truncated && self.mode != ViewMode::Catalog { " (first 4 MiB)" } else { "" };
        let zx81 = match self.basic.map(|b| b.dialect) {
            Some(Dialect::Zx81 | Dialect::Zx81Lines) => "ZX81 ",
            Some(Dialect::Zx80 | Dialect::Zx80Lines) => "ZX80 ",
            Some(Dialect::Sam) => "SAM ",
            _ => "",
        };
        let mode = match (self.mode, self.basic.and_then(|b| b.autostart)) {
            (ViewMode::Text | ViewMode::Hex, _) => format!("{} {}", self.mode.label(), self.enc.label()),
            (ViewMode::Basic, Some(line)) => format!("{zx81}Basic  LINE {line}"),
            (ViewMode::Basic, None) => format!("{zx81}Basic"),
            (m, _) => m.label().to_string(),
        };
        format!("{}{} [{}]", layout::clean(&self.name), note, mode)
    }

    /// The contents only, in all of `body`: no title or hint row (the quick
    /// view draws it so inside a panel frame).
    pub fn draw_body(&self, buf: &mut Buffer, body: Rect) {
        self.draw_body_in(buf, body, theme::viewer_text());
    }

    /// [`Viewer::draw_body`] with the text in `text` (the quick view's own colours).
    pub fn draw_body_in(&self, buf: &mut Buffer, body: Rect, text: Style) {
        // Paging counts a title and a hint row around the body.
        self.set_viewport(body.width, body.height.saturating_add(2));
        if body.width == 0 || body.height == 0 {
            return;
        }
        let w = body.width as usize;
        let mark = Style::default().add_modifier(Modifier::REVERSED);
        match self.mode {
            ViewMode::Text | ViewMode::Basic | ViewMode::Catalog => {
                buf.set_style(body, text);
                let fixed = self.fixed_rows();
                let header = self.header_rows();
                self.with_wrapped(|rows| {
                    // The catalog header stays; the rest scrolls below it.
                    for (i, r) in rows.iter().take(fixed).enumerate() {
                        buf.set_stringn(body.x, body.y + i as u16, r, w, text);
                    }
                    let page = (body.height as usize).saturating_sub(fixed);
                    for (i, r) in rows.iter().skip(header + self.scroll).take(page).enumerate() {
                        buf.set_stringn(body.x, body.y + (fixed + i) as u16, r, w, text);
                    }
                });
                if let Some(Hit::Text { line, col, len }) = self.hit {
                    let (mut abs, mut c, mut left) = (self.abs_row(line, col), col % w, len);
                    while left > 0 {
                        let n = left.min(w - c);
                        if let Some(y) = self.screen_row(abs, body.height as usize) {
                            buf.set_style(Rect::new(body.x + c as u16, body.y + y as u16, n as u16, 1), mark);
                        }
                        left -= n;
                        abs += 1;
                        c = 0;
                    }
                }
            }
            ViewMode::Hex => {
                buf.set_style(body, text);
                let n = hex::bytes_per_row(body.width);
                for i in 0..body.height as usize {
                    let row = self.scroll + i;
                    if row >= hex::rows(self.data.len(), n) {
                        break;
                    }
                    let s = hex::line_in(&self.data, row, n, self.enc);
                    buf.set_stringn(body.x, body.y + i as u16, s, w, text);
                    if let Some(Hit::Bytes { off, len }) = self.hit {
                        for b in off.max(row * n)..(off + len).min((row + 1) * n) {
                            let k = b - row * n;
                            for (x, cells) in [(hex::hex_col(k), 2), (hex::char_col(n, k), 1)] {
                                if x < w {
                                    let cells = cells.min(w - x);
                                    buf.set_style(Rect::new(body.x + x as u16, body.y + i as u16, cells as u16, 1), mark);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect) {
        self.set_viewport(area.width, area.height);
        buf.set_style(area, Style::reset());
        if area.width == 0 || area.height < 3 {
            return;
        }
        let body = Rect::new(area.x, area.y + 1, area.width, area.height - 2);
        let w = area.width as usize;
        self.draw_body(buf, body);
        // Title row.
        let title_style = theme::viewer_title();
        buf.set_style(Rect::new(area.x, area.y, area.width, 1), title_style);
        buf.set_stringn(area.x, area.y, format!(" {}", self.title()), w, title_style);
        let total = self.total_rows();
        let seen = (self.scroll + self.page_rows()).min(total);
        let pct = (seen * 100).checked_div(total).unwrap_or(100);
        let s = format!("{pct}% ");
        if s.len() < w {
            buf.set_stringn(area.x + (w - s.len()) as u16, area.y, &s, w, title_style);
        }
        if let Some(note) = self.note {
            let n = note.len() + 2;
            let title_w = self.title().chars().count() + 2;
            if title_w + n + s.len() < w {
                buf.set_stringn(area.x + (w - s.len() - n) as u16, area.y, format!(" {note} "), n, title_style);
            }
        }
        // Hint row.
        let hint = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
        buf.set_style(hint, theme::viewer_status());
        layout::draw_hint(buf, hint.x, hint.y, hint.width, &self.hint_segs(), theme::viewer_status(), theme::viewer_status_highlight());
        self.cursor.set(self.search.as_ref().and_then(|d| d.draw(buf, area)));
    }

    /// The hint row as drawn, and as clicked ([`Viewer::hint_click`]).
    fn hint_segs(&self) -> Vec<HintSeg> {
        let mut v = vec![hint_key("F4", Action::EditParams), hint_word(" Mode", Action::EditParams), hint_text(" ")];
        v.extend([hint_key("F7", Action::Compact), hint_word(" Search", Action::Compact), hint_text(" ")]);
        v.extend([hint_key("Shift+F7", Action::FindNext), hint_word(" Next", Action::FindNext), hint_text(" ")]);
        if matches!(self.mode, ViewMode::Text | ViewMode::Hex) {
            v.extend([hint_key("F8", Action::Delete), hint_word(" Encoding", Action::Delete), hint_text(" ")]);
        }
        v.extend([hint_key("Esc", Action::Cancel), hint_word(" Close", Action::Cancel), hint_text(" ")]);
        v.extend([
            hint_key("PgUp", Action::PgUp),
            hint_text("/"),
            hint_key("PgDn", Action::PgDn),
            hint_text("/"),
            hint_key("Home", Action::Home),
            hint_text("/"),
            hint_key("End", Action::End),
            hint_text(" Scroll"),
        ]);
        v
    }

    /// The command of the hint label at (`col`, `row`) when drawn in `area`.
    /// A click in the open F7 window, as in the other input windows: on a field it moves the
    /// cursor there (a check box toggles), on the OK / Cancel buttons it gives Enter / Esc.
    /// Elsewhere nothing happens (the window stays).
    pub fn search_click(&mut self, area: Rect, col: u16, row: u16) -> Option<Action> {
        let d = self.search.as_mut()?;
        let at = ratatui::layout::Position::new(col, row);
        let g = d.geometry(area);
        if g.accept.contains(at) {
            return Some(Action::Enter);
        }
        if g.cancel.contains(at) {
            return Some(Action::Cancel);
        }
        if let Some(i) = g.fields.iter().position(|r| r.contains(at)) {
            d.focus_field_click(i);
        }
        None
    }

    pub fn hint_click(&self, area: Rect, col: u16, row: u16) -> Option<Action> {
        if area.width == 0 || area.height < 3 || row != area.y + area.height - 1 || col < area.x {
            return None;
        }
        layout::hint_hit(&self.hint_segs(), area.width, col - area.x)
    }
}
