//! The drive menu (FAR's Alt+F1 / Alt+F2): the drives of the system (Windows:
//! the letters with their type, size and free space; Linux and macOS: `/`, the
//! home folder and the mount points), then the favourite folders of
//! `config.cfg` (`[favorites]`), numbered 1..9, 0. Enter, a click, the drive
//! letter or the digit switch that panel there; Esc closes.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::{Action, Side};
use crate::layout::{tail, truncate, width};
use crate::theme;

/// One drive or mount point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    /// `C:` on Windows; `/`, `~` or the mount path elsewhere.
    pub name: String,
    /// The folder the panel opens (`C:\`).
    pub path: PathBuf,
    /// `fixed`, `removable`, `network`, `CD`, `RAM`; `root`, `home`, `disk`, `volume`...
    pub kind: String,
    pub total: Option<u64>,
    pub free: Option<u64>,
}

impl Drive {
    /// The drive letter of a Windows drive (`C` of `C:`).
    pub fn letter(&self) -> Option<char> {
        let mut cs = self.name.chars();
        match (cs.next(), cs.next(), cs.next()) {
            (Some(l), Some(':'), None) if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase()),
            _ => None,
        }
    }
}

/// The drive letter `path` is on (`C:\zxdev` -> `C`), Windows paths only.
pub fn letter_of(path: &Path) -> Option<char> {
    let s = path.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let mut cs = s.chars();
    match (cs.next(), cs.next()) {
        (Some(l), Some(':')) if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase()),
        _ => None,
    }
}

/// A row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Drive(Drive),
    Sep,
    /// A favourite folder; `key` its digit (the first ten).
    Fav { key: Option<char>, name: String, path: PathBuf },
    /// The zxart.ee catalogue (the last row).
    ZxArt,
    /// The vtrd.in catalogue (after zxart.ee's row).
    Vtrd,
    /// The zxaaa.net catalogue (after vtrd.in's).
    Zxaaa,
    /// The ZXDB catalogue (after zxaaa.net's).
    Zxdb,
    /// The TOSEC catalogue (after ZXDB's).
    Tosec,
    /// The sinclairql.net catalogue (the last row).
    QlDist,
}

/// The text of the zxart.ee row.
const ZXART_TEXT: &str = " zxart.ee  Spectrum software catalogue ";
/// The text of the vtrd.in row.
const VTRD_TEXT: &str = " vtrd.in   TR-DOS software archive ";
/// The text of the ZXDB row.
const ZXDB_TEXT: &str = " ZXDB      Spectrum software database ";
/// The text of the TOSEC row.
const TOSEC_TEXT: &str = " TOSEC     Sinclair software set ";
/// The text of the sinclairql.net row.
const QLDIST_TEXT: &str = " sinclairql.net  Sinclair QL software ";
/// The text of the zxaaa.net row.
const ZXAAA_TEXT: &str = " zxaaa.net ZX demo archive ";

/// The open drive menu of panel `side`.
#[derive(Clone, PartialEq, Eq)]
pub struct DriveMenu {
    pub side: Side,
    pub rows: Vec<Row>,
    pub cursor: usize,
    /// The row of the drive the panel is on now.
    pub current: Option<usize>,
}

/// Sizes and free space change all the time: the debug text names the rows only.
impl fmt::Debug for DriveMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self
            .rows
            .iter()
            .map(|r| match r {
                Row::Drive(d) => d.name.as_str(),
                Row::Sep => "-",
                Row::Fav { name, .. } => name.as_str(),
                Row::ZxArt => crate::zxart::SITE,
                Row::Vtrd => crate::zxart::vtrd::SITE,
                Row::Zxdb => crate::zxart::zxdb::SITE,
                Row::Tosec => crate::zxart::tosec::SITE,
                Row::QlDist => crate::zxart::qldist::SITE,
                Row::Zxaaa => crate::zxart::zxaaa::SITE,
            })
            .collect();
        f.debug_struct("DriveMenu")
            .field("side", &self.side)
            .field("rows", &names)
            .field("cursor", &self.cursor)
            .field("current", &self.current)
            .finish()
    }
}

/// What a key did in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveOutcome {
    Stay,
    Close,
    /// Alt+F1 / Alt+F2 in the menu: the menu of that panel.
    Reopen(Side),
    /// Row `i` was chosen.
    Pick(usize),
}

/// Digits of the favourites in order: 1..9, then 0.
const FAV_KEYS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

impl DriveMenu {
    /// The menu of panel `side` on folder `current`: `drives`, a separator and
    /// `favorites` (name, folder). The cursor is on the drive of `current`.
    pub fn build(side: Side, drives: &[Drive], favorites: &[(String, PathBuf)], current: &Path) -> DriveMenu {
        let mut rows: Vec<Row> = drives.iter().cloned().map(Row::Drive).collect();
        if !favorites.is_empty() {
            if !rows.is_empty() {
                rows.push(Row::Sep);
            }
            for (i, (name, path)) in favorites.iter().enumerate() {
                rows.push(Row::Fav { key: FAV_KEYS.get(i).copied(), name: name.clone(), path: path.clone() });
            }
        }
        let current = current_row(&rows, current);
        let cursor = current.or_else(|| rows.iter().position(|r| !matches!(r, Row::Sep))).unwrap_or(0);
        DriveMenu { side, rows, cursor, current }
    }

    /// The menu with the zxart.ee row last (after a separator); `on`: the
    /// panel shows the catalogue (the row is its current one).
    pub fn with_zxart(mut self, on: bool) -> DriveMenu {
        if !self.rows.is_empty() {
            self.rows.push(Row::Sep);
        }
        self.rows.push(Row::ZxArt);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu with the vtrd.in row after the zxart.ee one (call it after [`DriveMenu::with_zxart`]);
    /// `on`: the panel shows that catalogue.
    pub fn with_vtrd(mut self, on: bool) -> DriveMenu {
        self.rows.push(Row::Vtrd);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu with the ZXDB row after the zxaaa.net one (call it after [`DriveMenu::with_zxaaa`]);
    /// `on`: the panel shows that catalogue.
    pub fn with_zxdb(mut self, on: bool) -> DriveMenu {
        self.rows.push(Row::Zxdb);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu with the TOSEC row after the ZXDB one (call it after [`DriveMenu::with_zxdb`]);
    /// `on`: the panel shows that catalogue.
    pub fn with_tosec(mut self, on: bool) -> DriveMenu {
        self.rows.push(Row::Tosec);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu with the sinclairql.net row after the TOSEC one (call it after [`DriveMenu::with_tosec`]);
    /// `on`: the panel shows that catalogue.
    pub fn with_qldist(mut self, on: bool) -> DriveMenu {
        self.rows.push(Row::QlDist);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu with the zxaaa.net row after the vtrd.in one (call it after [`DriveMenu::with_vtrd`]);
    /// `on`: the panel shows that catalogue.
    pub fn with_zxaaa(mut self, on: bool) -> DriveMenu {
        self.rows.push(Row::Zxaaa);
        if on {
            self.current = Some(self.rows.len() - 1);
            self.cursor = self.rows.len() - 1;
        }
        self
    }

    /// The menu again with new `drives` (sizes came in), the cursor on the same row.
    pub fn with_drives(&self, drives: &[Drive], favorites: &[(String, PathBuf)], current: &Path) -> DriveMenu {
        let mut m = DriveMenu::build(self.side, drives, favorites, current);
        if self.rows.contains(&Row::ZxArt) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::ZxArt));
            m = m.with_zxart(on);
        }
        if self.rows.contains(&Row::Vtrd) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::Vtrd));
            m = m.with_vtrd(on);
        }
        if self.rows.contains(&Row::Zxaaa) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::Zxaaa));
            m = m.with_zxaaa(on);
        }
        if self.rows.contains(&Row::Zxdb) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::Zxdb));
            m = m.with_zxdb(on);
        }
        if self.rows.contains(&Row::Tosec) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::Tosec));
            m = m.with_tosec(on);
        }
        if self.rows.contains(&Row::QlDist) {
            let on = self.current.is_some_and(|i| self.rows.get(i) == Some(&Row::QlDist));
            m = m.with_qldist(on);
        }
        if let Some(i) = self.rows.get(self.cursor).and_then(|r| m.rows.iter().position(|x| same_row(x, r))) {
            m.cursor = i;
        }
        m
    }

    pub fn key(&mut self, a: Action) -> DriveOutcome {
        let n = self.rows.len();
        if n == 0 {
            return match a {
                Action::Drives(s) if s != self.side => DriveOutcome::Reopen(s),
                Action::Enter | Action::Char(_) => DriveOutcome::Stay,
                _ => DriveOutcome::Close,
            };
        }
        let selectable = |i: usize| !matches!(self.rows[i], Row::Sep);
        match a {
            Action::Up | Action::Down => {
                let by: isize = if a == Action::Up { -1 } else { 1 };
                let mut i = self.cursor as isize;
                for _ in 0..n {
                    i = (i + by).rem_euclid(n as isize);
                    if selectable(i as usize) {
                        break;
                    }
                }
                self.cursor = i as usize;
            }
            Action::Home | Action::PgUp => self.cursor = (0..n).find(|&i| selectable(i)).unwrap_or(0),
            Action::End | Action::PgDn => self.cursor = (0..n).rev().find(|&i| selectable(i)).unwrap_or(0),
            Action::Enter => return DriveOutcome::Pick(self.cursor),
            Action::Char(c) => {
                if let Some(i) = self.by_key(c) {
                    self.cursor = i;
                    return DriveOutcome::Pick(i);
                }
            }
            Action::Drives(s) if s != self.side => return DriveOutcome::Reopen(s),
            Action::Cancel | Action::Quit | Action::Menu | Action::Drives(_) => return DriveOutcome::Close,
            _ => {}
        }
        DriveOutcome::Stay
    }

    /// The row of hot key `c`: a drive letter or a favourite's digit.
    pub fn by_key(&self, c: char) -> Option<usize> {
        let c = c.to_ascii_uppercase();
        self.rows.iter().position(|r| match r {
            Row::Drive(d) => d.letter() == Some(c),
            Row::Fav { key, .. } => *key == Some(c),
            Row::Sep | Row::ZxArt | Row::Vtrd | Row::Zxdb | Row::Tosec | Row::Zxaaa | Row::QlDist => false,
        })
    }

    /// Text of row `i` cut to `w` cells, and the cell of its hot key.
    pub fn row_text(&self, i: usize, w: usize) -> (String, Option<usize>) {
        let c = self.columns();
        match &self.rows[i] {
            Row::Sep => (String::new(), None),
            Row::ZxArt => (truncate(ZXART_TEXT, w), None),
            Row::Vtrd => (truncate(VTRD_TEXT, w), None),
            Row::Zxdb => (truncate(ZXDB_TEXT, w), None),
            Row::Tosec => (truncate(TOSEC_TEXT, w), None),
            Row::Zxaaa => (truncate(ZXAAA_TEXT, w), None),
            Row::QlDist => (truncate(QLDIST_TEXT, w), None),
            Row::Drive(d) => {
                let name = if width(&d.name) > c.name { tail(&d.name, c.name) } else { d.name.clone() };
                let mut s = format!(" {name:<nw$}  {kind:<kw$}", nw = c.name, kind = d.kind, kw = c.kind);
                if c.sizes {
                    let sz = |v: Option<u64>| v.map(short_size).unwrap_or_default();
                    s += &format!(" {:>6} {:>6}", sz(d.total), sz(d.free));
                }
                s.push(' ');
                (truncate(&s, w), d.letter().map(|_| 1))
            }
            Row::Fav { key, name, path } => {
                let name = if width(name) > c.fav { truncate(name, c.fav) } else { name.clone() };
                let head = format!(" {}  {name:<fw$}  ", key.unwrap_or(' '), fw = c.fav);
                let room = w.saturating_sub(width(&head) + 1);
                let p = path.display().to_string();
                let p = if width(&p) > room { format!("…{}", tail(&p, room.saturating_sub(1))) } else { p };
                (truncate(&format!("{head}{p} "), w), key.map(|_| 1))
            }
        }
    }

    /// The widest row in cells.
    fn natural_width(&self) -> usize {
        let c = self.columns();
        let drive = 1 + c.name + 2 + c.kind + if c.sizes { 14 } else { 0 } + 1;
        let fav = self
            .rows
            .iter()
            .filter_map(|r| match r {
                Row::Fav { path, .. } => Some(1 + 1 + 2 + c.fav + 2 + width(&path.display().to_string()) + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let zxart = if self.rows.contains(&Row::ZxArt) { width(ZXART_TEXT) } else { 0 };
        let vtrd = if self.rows.contains(&Row::Vtrd) { width(VTRD_TEXT) } else { 0 };
        let zxdb = if self.rows.contains(&Row::Zxdb) { width(ZXDB_TEXT) } else { 0 };
        let tosec = if self.rows.contains(&Row::Tosec) { width(TOSEC_TEXT) } else { 0 };
        let zxaaa = if self.rows.contains(&Row::Zxaaa) { width(ZXAAA_TEXT) } else { 0 };
        let qldist = if self.rows.contains(&Row::QlDist) { width(QLDIST_TEXT) } else { 0 };
        drive.max(fav).max(zxart).max(vtrd).max(zxdb).max(tosec).max(zxaaa).max(qldist).max(12)
    }

    fn columns(&self) -> Columns {
        let drives = || self.rows.iter().filter_map(|r| if let Row::Drive(d) = r { Some(d) } else { None });
        Columns {
            name: drives().map(|d| width(&d.name)).max().unwrap_or(0).min(24),
            kind: drives().map(|d| width(&d.kind)).max().unwrap_or(0),
            sizes: drives().any(|d| d.total.is_some()),
            fav: self
                .rows
                .iter()
                .filter_map(|r| if let Row::Fav { name, .. } = r { Some(width(name)) } else { None })
                .max()
                .unwrap_or(0)
                .min(20),
        }
    }

    /// Where [`draw`] puts the menu over panel `panel`: the frame, one rect per
    /// visible row and the index of the first visible row.
    pub fn geometry(&self, panel: Rect) -> (Rect, Vec<Rect>, usize) {
        let w = ((self.natural_width() + 2) as u16).min(panel.width);
        let h = ((self.rows.len().max(1) + 2) as u16).min(panel.height);
        let frame = Rect::new(panel.x + (panel.width - w) / 2, panel.y + (panel.height - h) / 2, w, h);
        let visible = h.saturating_sub(2) as usize;
        let first = if visible == 0 || self.cursor < visible { 0 } else { self.cursor + 1 - visible };
        let rows = (0..visible.min(self.rows.len().saturating_sub(first)))
            .map(|k| Rect::new(frame.x + 1, frame.y + 1 + k as u16, w.saturating_sub(2), 1))
            .collect();
        (frame, rows, first)
    }
}

struct Columns {
    name: usize,
    kind: usize,
    sizes: bool,
    fav: usize,
}

fn same_row(a: &Row, b: &Row) -> bool {
    match (a, b) {
        (Row::Drive(x), Row::Drive(y)) => x.path == y.path,
        (Row::Fav { path: x, .. }, Row::Fav { path: y, .. }) => x == y,
        (Row::ZxArt, Row::ZxArt) | (Row::Vtrd, Row::Vtrd) | (Row::Zxdb, Row::Zxdb) | (Row::Tosec, Row::Tosec) | (Row::Zxaaa, Row::Zxaaa) | (Row::QlDist, Row::QlDist) => true,
        _ => false,
    }
}

/// The drive row `current` is on: by the letter on Windows, else the
/// longest drive path that holds it.
fn current_row(rows: &[Row], current: &Path) -> Option<usize> {
    let drives = || rows.iter().enumerate().filter_map(|(i, r)| if let Row::Drive(d) = r { Some((i, d)) } else { None });
    if let Some(l) = letter_of(current) {
        if let Some((i, _)) = drives().find(|(_, d)| d.letter() == Some(l)) {
            return Some(i);
        }
    }
    drives()
        .filter(|(_, d)| current.starts_with(&d.path))
        .max_by_key(|(_, d)| d.path.components().count())
        .map(|(i, _)| i)
}

/// FAR's short size: `910 G`, `1.5 T`, `512 M` (1024-based).
pub fn short_size(n: u64) -> String {
    const UNITS: [&str; 6] = ["B", "K", "M", "G", "T", "P"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1000.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u > 0 && v < 10.0 {
        format!("{:.1} {}", (v * 10.0).floor() / 10.0, UNITS[u])
    } else {
        format!("{} {}", v.floor() as u64, UNITS[u])
    }
}

/// Draws the menu centred over panel `panel`.
pub fn draw(buf: &mut Buffer, panel: Rect, m: &DriveMenu) {
    let (f, rows, first) = m.geometry(panel);
    if f.width < 4 || f.height < 3 {
        return;
    }
    let inner = (f.width - 2) as usize;
    for y in f.y + 1..f.bottom() - 1 {
        buf.set_string(f.x, y, format!("║{}║", " ".repeat(inner)), theme::menu_frame());
    }
    buf.set_string(f.x, f.y, format!("╔{}╗", "═".repeat(inner)), theme::menu_frame());
    buf.set_string(f.x, f.bottom() - 1, format!("╚{}╝", "═".repeat(inner)), theme::menu_frame());
    let title = " Drive ";
    buf.set_string(f.x + (f.width.saturating_sub(width(title) as u16)) / 2, f.y, title, theme::menu_frame());
    for (k, r) in rows.iter().enumerate() {
        let i = first + k;
        if matches!(m.rows[i], Row::Sep) {
            buf.set_string(f.x, r.y, format!("╟{}╢", "─".repeat(inner)), theme::menu_frame());
            continue;
        }
        let sel = i == m.cursor;
        let (style, hot) = if sel { (theme::menu_selected(), theme::menu_selected_hotkey()) } else { (theme::menu_text(), theme::menu_hotkey()) };
        let (text, at) = m.row_text(i, inner);
        buf.set_string(r.x, r.y, &text, style);
        if let Some(c) = at.and_then(|at| text.chars().nth(at).map(|c| (at, c))) {
            buf.set_string(r.x + c.0 as u16, r.y, c.1.to_string(), hot);
        }
        // The panel's own drive is marked, as FAR marks it.
        if Some(i) == m.current && !sel {
            buf.set_string(r.x, r.y, "\u{221a}", theme::menu_hotkey());
        }
    }
}

// ------------------------------------------------------------ the system's drives

/// What the menu shows of the system's drives, read in the background. Only
/// the very first menu waits for the list, and only a moment: a probe that
/// hangs (a dead network drive or NFS mount) leaves the quick list in its
/// place, and no later menu waits again; they show the last list and read it
/// again in the background.
#[derive(Default)]
pub struct DriveCache {
    list: Option<Vec<Drive>>,
    pending: Option<Receiver<Vec<Drive>>>,
    /// The first menu has waited (for the list or in vain).
    waited: bool,
    /// What reads the drives ([`system_list`] unless a test gives another).
    probe: Option<fn() -> Vec<Drive>>,
    /// Set by [`DriveCache::set`]: no system query (tests).
    fixed: bool,
    /// The last folder of each drive letter a panel left through the menu.
    pub dirs: BTreeMap<char, PathBuf>,
}

/// How long the first menu waits for the drive list.
const FIRST_WAIT: Duration = Duration::from_millis(1500);

impl DriveCache {
    /// Uses `list` as the system's drives from now on (no query).
    pub fn set(&mut self, list: Vec<Drive>) {
        self.list = Some(list);
        self.pending = None;
        self.fixed = true;
    }

    /// A cache that reads the drives with `probe` (tests: a slow or hung one).
    pub fn with_probe(probe: fn() -> Vec<Drive>) -> DriveCache {
        DriveCache { probe: Some(probe), ..DriveCache::default() }
    }

    /// Starts reading the drives in the background unless a reading is under way.
    pub fn start(&mut self) {
        if self.fixed || self.pending.is_some() {
            return;
        }
        let probe = self.probe.unwrap_or(system_list);
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("drives".into()).spawn(move || {
            let _ = tx.send(probe());
        });
        if spawned.is_ok() {
            self.pending = Some(rx);
        }
    }

    /// The drives to show now; starts reading them again.
    pub fn get(&mut self) -> Vec<Drive> {
        if self.fixed {
            return self.list.clone().unwrap_or_default();
        }
        // A list that came meanwhile.
        let _ = self.poll();
        self.start();
        if self.list.is_none() && !self.waited {
            self.waited = true;
            if let Some(rx) = &self.pending {
                if let Ok(l) = rx.recv_timeout(FIRST_WAIT) {
                    self.list = Some(l);
                    self.pending = None;
                }
            }
        }
        if self.list.is_none() {
            self.list = Some(quick_list());
        }
        self.list.clone().unwrap_or_default()
    }

    /// A list read in the background has come: it is the new one (returned).
    pub fn poll(&mut self) -> Option<Vec<Drive>> {
        let rx = self.pending.as_ref()?;
        match rx.try_recv() {
            Ok(l) => {
                self.pending = None;
                self.list = Some(l.clone());
                Some(l)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                None
            }
        }
    }
}

/// The drives known without waiting: on Linux and macOS the mount points
/// without sizes; on Windows the system drive (the letters need the slower query).
pub fn quick_list() -> Vec<Drive> {
    #[cfg(windows)]
    {
        let sys = std::env::var("SystemDrive").ok().and_then(|s| s.chars().next()).filter(char::is_ascii_alphabetic);
        let l = sys.unwrap_or('C').to_ascii_uppercase();
        vec![Drive { name: format!("{l}:"), path: PathBuf::from(format!("{l}:\\")), kind: String::new(), total: None, free: None }]
    }
    #[cfg(not(windows))]
    {
        unix_mounts()
    }
}

/// All drives with their sizes where they can be had.
pub fn system_list() -> Vec<Drive> {
    #[cfg(windows)]
    {
        windows_drives()
    }
    #[cfg(not(windows))]
    {
        let mut list = unix_mounts();
        // Only the listed paths: a dead mount elsewhere cannot hold df up.
        let mut args = vec!["-P".to_string(), "-k".to_string(), "--".to_string()];
        args.extend(list.iter().map(|d| d.path.display().to_string()));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // df fails when one path cannot be read, yet prints the others.
        if let Some(df) = run("df", &args) {
            add_df_sizes(&mut list, &df);
        }
        list
    }
}

/// Standard output of `prog args`, whatever its exit status (a probe that
/// fails for one drive still prints the others); `None` when it cannot run.
fn run(prog: &str, args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up from the window program.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Windows: the drive letters with type and sizes. The standard library has no
/// call for them, so they come from PowerShell's `System.IO.DriveInfo`; without
/// it, the letters whose root can be read (no type, no sizes).
#[cfg(windows)]
fn windows_drives() -> Vec<Drive> {
    let ps = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "powershell.exe".into());
    // A drive that fails to answer gives its letter and type alone.
    let script = "$ErrorActionPreference='SilentlyContinue'; try { foreach ($d in [System.IO.DriveInfo]::GetDrives()) { \
        try { $r=$d.IsReady; '{0}|{1}|{2}|{3}' -f $d.Name,$d.DriveType,$(if($r){$d.TotalSize}else{''}),\
        $(if($r){$d.AvailableFreeSpace}else{''}) } catch { '{0}|{1}||' -f $d.Name,$d.DriveType } } } catch {}";
    if let Some(out) = run(&ps, &["-NoProfile", "-NonInteractive", "-Command", script]) {
        let list = parse_drive_info(&out);
        if !list.is_empty() {
            return list;
        }
    }
    ('A'..='Z')
        .filter(|l| std::fs::metadata(format!("{l}:\\")).is_ok())
        .map(|l| Drive { name: format!("{l}:"), path: PathBuf::from(format!("{l}:\\")), kind: String::new(), total: None, free: None })
        .collect()
}

/// Lines `C:\|Fixed|977417531392|191303835648` (PowerShell's `DriveInfo`; the
/// sizes empty for a drive that is not ready) as drives.
pub fn parse_drive_info(text: &str) -> Vec<Drive> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.trim().split('|');
            let root = f.next()?;
            let letter = root.chars().next().filter(|c| c.is_ascii_alphabetic())?.to_ascii_uppercase();
            let kind = match f.next()?.trim() {
                "Fixed" => "fixed",
                "Removable" => "removable",
                "Network" => "network",
                "CDRom" => "CD",
                "Ram" => "RAM",
                _ => "",
            };
            let num = |s: Option<&str>| s.and_then(|s| s.trim().parse::<u64>().ok());
            let total = num(f.next());
            let free = num(f.next());
            Some(Drive { name: format!("{letter}:"), path: PathBuf::from(format!("{letter}:\\")), kind: kind.into(), total, free })
        })
        .collect()
}

/// Linux and macOS: `/`, the home folder and the mount points.
#[cfg(not(windows))]
fn unix_mounts() -> Vec<Drive> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        let mut vols: Vec<PathBuf> = std::fs::read_dir("/Volumes")
            .map(|rd| {
                rd.flatten()
                    // Hidden entries are not volumes; the start-up disk is a
                    // link to `/` there (lstat only: nothing behind it is touched).
                    .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                    .filter(|e| e.file_type().map(|t| !t.is_symlink()).unwrap_or(true))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default();
        vols.sort();
        return mac_drives(home.as_deref(), &vols);
    }
    let text = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    parse_mounts(&text, home.as_deref())
}

/// `/` and the home folder first.
fn base_drives(home: Option<&Path>) -> Vec<Drive> {
    let mut out = vec![Drive { name: "/".into(), path: PathBuf::from("/"), kind: "root".into(), total: None, free: None }];
    if let Some(h) = home.filter(|h| *h != Path::new("/")) {
        out.push(Drive { name: "~".into(), path: h.to_path_buf(), kind: "home".into(), total: None, free: None });
    }
    out
}

/// macOS: `/`, home and the volumes in `/Volumes`.
pub fn mac_drives(home: Option<&Path>, volumes: &[PathBuf]) -> Vec<Drive> {
    let mut out = base_drives(home);
    for v in volumes {
        out.push(Drive { name: v.display().to_string(), path: v.clone(), kind: "volume".into(), total: None, free: None });
    }
    out
}

/// File systems on the network kept by [`parse_mounts`].
const NET_FS: &[&str] = &["nfs", "nfs4", "cifs", "smb3", "smbfs", "fuse.sshfs", "9p", "drvfs", "vboxsf", "fuse.rclone"];

/// Mount points under these are the system's own, not places to go: boot
/// partitions, snap packages, WSL's libraries, and `/var` (container layers,
/// `/var/lib/docker`, `/var/snap`, log and cache volumes).
const SYSTEM_MOUNTS: &[&str] = &["/boot", "/snap", "/usr/lib/wsl", "/var"];

/// Linux: `/`, home and the mount points of `/proc/mounts` text: disks
/// (`/dev/...`, not loop devices or squashfs snaps) and network shares; not
/// [`SYSTEM_MOUNTS`] nor hidden folders (btrfs `/.snapshots` and the like).
pub fn parse_mounts(text: &str, home: Option<&Path>) -> Vec<Drive> {
    let mut out = base_drives(home);
    for l in text.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        let [dev, at, fs, ..] = f[..] else { continue };
        let at = unescape_mount(at);
        let p = Path::new(&at);
        let net = NET_FS.contains(&fs);
        let disk = dev.starts_with("/dev/") && !dev.starts_with("/dev/loop") && fs != "squashfs";
        let system = SYSTEM_MOUNTS.iter().any(|s| p.starts_with(s));
        let hidden = p.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        if !(net || disk) || at == "/" || system || hidden {
            continue;
        }
        if out.iter().any(|d| d.path == p) {
            continue;
        }
        let removable = ["/media", "/run/media", "/mnt"].iter().any(|m| p.starts_with(m));
        let kind = if net { "network" } else if removable { "removable" } else { "disk" };
        out.push(Drive { name: at.clone(), path: PathBuf::from(at), kind: kind.into(), total: None, free: None });
    }
    out
}

/// `\040` and the other octal escapes of a mount path (an escape over 255 stays as it is).
fn unescape_mount(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            let v = b[i + 1..i + 4].iter().fold(0u32, |v, c| v * 8 + u32::from(c - b'0'));
            if let Ok(byte) = u8::try_from(v) {
                out.push(byte);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sizes from `df -P -k` output: each drive gets those of the file system
/// mounted at the longest path holding it.
pub fn add_df_sizes(list: &mut [Drive], df: &str) {
    let mut fs: Vec<(PathBuf, u64, u64)> = Vec::new();
    for l in df.lines().skip(1) {
        // Capacity ends in `%`; the three numbers before it; the mount path is
        // the rest of the line after one space (its own spaces kept).
        let mut words = Vec::new();
        let mut at = 0;
        for w in l.split(' ') {
            if !w.is_empty() {
                words.push((w, at));
            }
            at += w.len() + 1;
        }
        let Some(c) = words.iter().position(|(w, _)| w.ends_with('%')) else { continue };
        if c < 3 {
            continue;
        }
        let end = words[c].1 + words[c].0.len() + 1;
        let Some(mount) = l.get(end..).filter(|m| !m.is_empty()) else { continue };
        let (Ok(total), Ok(avail)) = (words[c - 3].0.parse::<u64>(), words[c - 1].0.parse::<u64>()) else { continue };
        fs.push((PathBuf::from(mount), total * 1024, avail * 1024));
    }
    for d in list.iter_mut() {
        if let Some((_, t, a)) = fs.iter().filter(|(m, ..)| d.path.starts_with(m)).max_by_key(|(m, ..)| m.components().count()) {
            d.total = Some(*t);
            d.free = Some(*a);
        }
    }
}

/// `~/x` -> the home folder's `x` (favourites in the config file), joined
/// with the platform's separator.
pub fn expand_home(p: &str) -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let rest = if p == "~" { Some("") } else { p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) };
    match (rest, home) {
        (Some(rest), Some(h)) => {
            let mut out = PathBuf::from(h);
            out.extend(rest.split(['/', '\\']).filter(|s| !s.is_empty()));
            out
        }
        _ => PathBuf::from(p),
    }
}
