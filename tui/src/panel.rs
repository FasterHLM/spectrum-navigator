//! Panel model: what a panel shows (PC folder, image, find results), its
//! rows, cursor, marks and sort order (`SORTING.PAS`).

use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zxsn_core::image::{Entry, Image};
use zxsn_core::loc::ImageLoc;
use zxsn_core::sd::{self, SdInfo, SdStamp};
use zxsn_core::zip::ZipArchive;

use crate::find::{wild_match, Hit, Inner};
use crate::theme::{in_group, GARC, GEXE, GIMG};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Name,
    Ext,
    Size,
    /// By modification time, the newest first (an image has no dates: its catalog order).
    Date,
    Unsorted,
}

/// Narrowest file column of a panel, in cells.
pub const MIN_COLUMN: usize = 12;

/// How a panel lays out its rows (FAR's Ctrl+1..Ctrl+4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelMode {
    /// Names only, three columns.
    Brief,
    /// Names only, two columns.
    Medium,
    /// Names and data columns, as SN draws them.
    #[default]
    Full,
    /// One column: full names and the data columns.
    Wide,
}

/// What a panel shows: its files, or (the inactive panel only) a view of
/// what is under the cursor of the active one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelView {
    #[default]
    Files,
    /// The file as F3 would show it (Ctrl+Q).
    QuickView,
    /// Facts about the file, folder or image (Ctrl+L).
    Info,
}

// Only two panels exist, so the size of the image variant does not matter, and
// boxing it would rule out matching on the image kind.
#[allow(clippy::large_enum_variant)]
pub enum PanelSource {
    Pc { dir: PathBuf },
    /// An image file, or an image inside a zip archive.
    Image { loc: ImageLoc, img: Image },
    /// Global find results below `root` matching `mask`.
    /// `note`: why the list may be short (`cancelled`, `showing first 1000`), or empty.
    Found { root: PathBuf, mask: String, note: String },
    /// Folder `dir` (`""` or `"a/b/"`) inside the zip archive `zip`, read-only.
    Zip { zip: PathBuf, dir: String },
    /// Folder `dir` (`""` or `"a/b/"`) of the SD card image `img`, which had
    /// `stamp` when listed.
    Sd { img: PathBuf, dir: String, stamp: SdStamp },
    /// The zxart.ee catalogue, read-only: the folder at the end of `path`
    /// (the root when empty); `home` is the PC folder shown before it.
    ZxArt { home: PathBuf, path: Vec<crate::zxart::Node> },
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    /// `..` in a folder or find results, `<<` in an image.
    Parent,
    Dir { modified: Option<SystemTime> },
    File { size: u64, modified: Option<SystemTime> },
    /// Catalog entry `idx` of the image. `plus3`: a DSK row, whose
    /// `entry.name` is already `NAME.EXT` and `entry.ext` the type letter, or a
    /// QL row (the name is whole too; `entry.ext` is its type, `DAT`...), then
    /// also `ql` (sorted by extension on that type).
    Zx { idx: usize, entry: Entry, plus3: bool, ql: bool },
    /// A find result; `name` is the path relative to the search root.
    /// With `inner` it is an entry of the image `path` (`name` reads `image › ENTRY`).
    Found { path: PathBuf, is_dir: bool, size: u64, modified: Option<SystemTime>, inner: Option<Box<Inner>> },
    /// A file in a zip folder: archive entry `entry`; `modified` is the DOS
    /// `(date, time)` pair (`None` when the date is 0).
    ZipFile { entry: usize, size: u64, modified: Option<(u16, u16)> },
    /// A folder in a zip folder (one name, without the `/`).
    ZipDir,
    /// A file in a folder of an SD image.
    SdFile { size: u64, modified: Option<SystemTime> },
    /// A folder in a folder of an SD image.
    SdDir { modified: Option<SystemTime> },
    /// A folder or file of the zxart.ee catalogue.
    ZxArt(Box<crate::zxart::Row>),
}

/// The name of an image entry tested against masks: `name.ext` (`plus3`: DSK and
/// QL rows, whose name is whole already; a folder row: its name).
pub fn zx_mask_name(entry: &Entry, plus3: bool) -> String {
    if plus3 || entry.is_dir {
        entry.name.clone()
    } else {
        format!("{}.{}", entry.name.trim_end(), entry.ext)
    }
}

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub kind: ItemKind,
}

impl Item {
    pub fn is_parent(&self) -> bool {
        matches!(self.kind, ItemKind::Parent)
    }

    /// Name tested against masks: `name.ext` for image entries (DSK: `NAME.EXT`).
    pub fn mask_name(&self) -> String {
        match &self.kind {
            ItemKind::Zx { entry, plus3, .. } => zx_mask_name(entry, *plus3),
            ItemKind::Found { inner: Some(i), .. } => i.name.clone(),
            ItemKind::Found { path, .. } => {
                path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            }
            _ => self.name.clone(),
        }
    }

    /// Bytes of a file row as the panel shows its size (`None`: a folder, `..`
    /// or a size not known).
    pub fn file_len(&self) -> Option<u64> {
        match &self.kind {
            ItemKind::File { size, .. } | ItemKind::ZipFile { size, .. } | ItemKind::SdFile { size, .. } => Some(*size),
            ItemKind::Found { is_dir: false, size, .. } => Some(*size),
            ItemKind::Zx { entry, .. } if !entry.is_dir => Some(u64::from(entry.length)),
            ItemKind::ZxArt(row) if !row.is_dir() => row.size(),
            _ => None,
        }
    }

    /// Whether the row is a file (not `..`, not a folder).
    pub fn is_file(&self) -> bool {
        !self.is_parent() && !self.is_dir()
    }

    /// A folder row (`..` is not one); in a BS-DOS image also a folder or a disk.
    pub fn is_dir(&self) -> bool {
        match &self.kind {
            ItemKind::Zx { entry, .. } => entry.is_dir,
            ItemKind::ZxArt(row) => row.is_dir(),
            k => matches!(
                k,
                ItemKind::Dir { .. } | ItemKind::Found { is_dir: true, .. } | ItemKind::ZipDir | ItemKind::SdDir { .. }
            ),
        }
    }
}

/// The rows of files of `a` and of `b` (indexes) whose name, as the panels show
/// it (any case), is missing in the other panel or whose size differs there.
/// A size that is not known (zxart.ee) matches any.
pub fn compare(a: &Panel, b: &Panel) -> (BTreeSet<usize>, BTreeSet<usize>) {
    use std::collections::HashMap;
    let sizes = |p: &Panel| -> HashMap<String, Vec<Option<u64>>> {
        let mut m: HashMap<String, Vec<Option<u64>>> = HashMap::new();
        for it in p.items.iter().filter(|i| i.is_file()) {
            m.entry(it.mask_name().trim_end().to_lowercase()).or_default().push(it.file_len());
        }
        m
    };
    let (sa, sb) = (sizes(a), sizes(b));
    let differ = |p: &Panel, other: &HashMap<String, Vec<Option<u64>>>| -> BTreeSet<usize> {
        p.items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.is_file())
            .filter(|(_, it)| match other.get(&it.mask_name().trim_end().to_lowercase()) {
                None => true,
                // The same name twice (an image): a size found there is enough.
                Some(v) => !v.iter().any(|s| s.is_none() || it.file_len().is_none() || *s == it.file_len()),
            })
            .map(|(i, _)| i)
            .collect()
    };
    (differ(a, &sb), differ(b, &sa))
}

pub struct Panel {
    pub source: PanelSource,
    pub items: Vec<Item>,
    pub cursor: usize,
    pub top: usize,
    pub marked: BTreeSet<usize>,
    pub sort: SortMode,
    /// The sort order reversed (the same sort key pressed again).
    pub reverse: bool,
    /// How the rows are laid out (Ctrl+1..Ctrl+4); it stays when the panel changes folder.
    pub mode: PanelMode,
    /// Sort mode of the PC folder while an image is open.
    pc_sort: SortMode,
    pc_reverse: bool,
    /// Rows and columns of the file area and the panel width at the last draw.
    view: Cell<(usize, usize, u16)>,
    /// Volume of the SD image shown, read when its folder was listed (for the totals).
    sd_info: Option<SdInfo>,
    /// An image opened from the zxart.ee panel (a file of its cache): where `<<` goes back to.
    pub zx_return: Option<crate::zxart::ZxReturn>,
}

/// `name` split at the last dot (a leading dot is part of the name), lowercase.
fn split_name(name: &str) -> (String, String) {
    let lower = name.to_lowercase();
    match lower.rfind('.') {
        Some(i) if i > 0 => (lower[..i].to_string(), lower[i + 1..].to_string()),
        _ => (lower, String::new()),
    }
}

/// SN priority group of a PC file (`pcAdd`): images, executables, archives, the rest.
fn priority(ext: &str) -> u8 {
    let e = if ext.is_empty() { "." } else { ext };
    if in_group(GIMG, e) {
        1
    } else if in_group(GEXE, e) {
        2
    } else if in_group(GARC, e) {
        3
    } else {
        10
    }
}

/// A catalogue row's place in the site's order.
fn site_order(i: &Item) -> usize {
    match &i.kind {
        ItemKind::ZxArt(row) => row.order,
        _ => 0,
    }
}

/// The modification time of a row as a number to compare (0: none). A zip row
/// holds a DOS date and time, which compare in the same order.
fn stamp(i: &Item) -> u64 {
    let secs = |t: &Option<SystemTime>| t.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    match &i.kind {
        ItemKind::Dir { modified } | ItemKind::File { modified, .. } | ItemKind::SdFile { modified, .. } | ItemKind::SdDir { modified } => secs(modified),
        ItemKind::ZipFile { modified: Some((d, t)), .. } => (u64::from(*d) << 16) | u64::from(*t),
        _ => 0,
    }
}

fn cmp_pc(a: &Item, b: &Item, mode: SortMode) -> Ordering {
    let (an, ae) = split_name(&a.name);
    let (bn, be) = split_name(&b.name);
    let size = |i: &Item| match i.kind {
        ItemKind::File { size, .. } | ItemKind::ZipFile { size, .. } | ItemKind::SdFile { size, .. } => size,
        ItemKind::ZxArt(ref row) => row.size().unwrap_or(0),
        _ => 0,
    };
    match (a.is_dir(), b.is_dir()) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (true, true) => {
            return match mode {
                SortMode::Name => (an, ae).cmp(&(bn, be)),
                SortMode::Ext | SortMode::Size => (ae, an).cmp(&(be, bn)),
                SortMode::Date => stamp(b).cmp(&stamp(a)).then_with(|| (an, ae).cmp(&(bn, be))),
                SortMode::Unsorted => Ordering::Equal,
            }
        }
        _ => {}
    }
    let (ap, bp) = (priority(&ae), priority(&be));
    match mode {
        SortMode::Name => (ap, an, ae).cmp(&(bp, bn, be)),
        SortMode::Ext => (ap, ae, an).cmp(&(bp, be, bn)),
        SortMode::Size => (size(a), an, ae).cmp(&(size(b), bn, be)),
        SortMode::Date => stamp(b).cmp(&stamp(a)).then_with(|| (an, ae).cmp(&(bn, be))),
        SortMode::Unsorted => ap.cmp(&bp),
    }
}

/// (extension, name) of an image row: DSK splits `NAME.EXT`, the others (QL too,
/// whose names may hold dots) use the type.
fn ext_key(e: &Entry, plus3: bool, ql: bool) -> (&str, &str) {
    if plus3 && !ql {
        let (name, ext) = e.name.rsplit_once('.').unwrap_or((&e.name, ""));
        (ext, name)
    } else {
        (&e.ext, &e.name)
    }
}

fn cmp_zx(a: &Item, b: &Item, mode: SortMode) -> Ordering {
    let (
        ItemKind::Zx { idx: ai, entry: ea, plus3: pa, ql: qa },
        ItemKind::Zx { idx: bi, entry: eb, plus3: pb, ql: qb },
    ) =
        (&a.kind, &b.kind)
    else {
        return Ordering::Equal;
    };
    // Folders stay first, in catalog order among them unless sorted by name.
    match (ea.is_dir, eb.is_dir) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (true, true) if mode != SortMode::Name => return ai.cmp(bi),
        _ => {}
    }
    match mode {
        SortMode::Name => (&ea.name, &ea.ext, ai).cmp(&(&eb.name, &eb.ext, bi)),
        SortMode::Ext => (ext_key(ea, *pa, *qa), ai).cmp(&(ext_key(eb, *pb, *qb), bi)),
        SortMode::Size => (ea.length, ai).cmp(&(eb.length, bi)),
        // No dates in an image: catalog order.
        SortMode::Unsorted | SortMode::Date => ai.cmp(bi),
    }
}

fn read_pc(dir: &Path) -> Result<Vec<Item>, String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("Cannot read folder {}: {e}", dir.display()))?;
    let mut items = Vec::new();
    if dir.parent().is_some() {
        items.push(Item { name: "..".into(), kind: ItemKind::Parent });
    }
    for de in rd.flatten() {
        let name = de.file_name().to_string_lossy().into_owned();
        // Follow symlinks; a dangling link shows as an empty file.
        let meta = fs::metadata(de.path()).or_else(|_| de.metadata());
        let (is_dir, size, modified) = match &meta {
            Ok(m) => (m.is_dir(), m.len(), m.modified().ok()),
            Err(_) => (false, 0, None),
        };
        let kind = if is_dir { ItemKind::Dir { modified } } else { ItemKind::File { size, modified } };
        items.push(Item { name, kind });
    }
    Ok(items)
}

pub(crate) fn image_items(img: &Image) -> Vec<Item> {
    let mut items = vec![Item { name: "<<".into(), kind: ItemKind::Parent }];
    let ql = matches!(img, Image::Qdos(_));
    let plus3 = ql || matches!(img, Image::Dsk(_));
    items.extend(
        img.entries()
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| Item { name: entry.name.clone(), kind: ItemKind::Zx { idx, entry, plus3, ql } }),
    );
    items
}

/// Rows of folder `dir` in archive `z`: `..`, then folders and files in archive order.
fn zip_items(z: &ZipArchive, dir: &str) -> Vec<Item> {
    let mut items = vec![Item { name: "..".into(), kind: ItemKind::Parent }];
    for it in z.list(dir) {
        let kind = if it.is_dir {
            ItemKind::ZipDir
        } else {
            let Some(entry) = it.entry else { continue };
            let modified = (it.dos_date != 0).then_some((it.dos_date, it.dos_time));
            ItemKind::ZipFile { entry, size: it.size, modified }
        };
        items.push(Item { name: it.name, kind });
    }
    items
}

/// Rows of folder `dir` of SD image `img`: `..`, then its entries.
fn sd_items(img: &Path, dir: &str) -> Result<Vec<Item>, String> {
    let list = sd::list(img, dir).map_err(|e| format!("Cannot read {}: {e}", img.display()))?;
    let mut items = vec![Item { name: "..".into(), kind: ItemKind::Parent }];
    items.extend(list.into_iter().map(|e| {
        let kind = if e.is_dir {
            ItemKind::SdDir { modified: e.modified }
        } else {
            ItemKind::SdFile { size: e.size, modified: e.modified }
        };
        Item { name: e.name, kind }
    }));
    Ok(items)
}

/// `"a/b/"` split into its parent folder (`"a/"`) and last name (`"b"`); `""` for the root.
pub(crate) fn split_dir(dir: &str) -> (String, String) {
    let inner = dir.strip_suffix('/').unwrap_or(dir);
    match inner.rsplit_once('/') {
        Some((up, last)) => (format!("{up}/"), last.to_string()),
        None => (String::new(), inner.to_string()),
    }
}

/// First row shown so that `cursor` is visible and the page is filled.
pub fn view_top(top: usize, cursor: usize, len: usize, visible: usize) -> usize {
    let visible = visible.max(1);
    let mut top = top.min(len.saturating_sub(visible));
    if cursor < top {
        top = cursor;
    }
    if cursor >= top + visible {
        top = cursor + 1 - visible;
    }
    top
}

impl Panel {
    /// An empty panel that reads nothing (for `App::placeholder`).
    pub(crate) fn placeholder() -> Panel {
        Panel {
            source: PanelSource::Pc { dir: PathBuf::new() },
            items: Vec::new(),
            cursor: 0,
            top: 0,
            marked: BTreeSet::new(),
            sort: SortMode::Ext,
            reverse: false,
            mode: PanelMode::Full,
            pc_sort: SortMode::Ext,
            pc_reverse: false,
            view: Cell::new((1, 1, 0)),
            sd_info: None,
            zx_return: None,
        }
    }

    pub fn pc(dir: PathBuf) -> Result<Panel, String> {
        let mut p = Panel {
            source: PanelSource::Pc { dir: PathBuf::new() },
            items: Vec::new(),
            cursor: 0,
            top: 0,
            marked: BTreeSet::new(),
            sort: SortMode::Ext,
            reverse: false,
            mode: PanelMode::Full,
            pc_sort: SortMode::Ext,
            pc_reverse: false,
            view: Cell::new((1, 1, 0)),
            sd_info: None,
            zx_return: None,
        };
        p.open_dir(dir, None)?;
        Ok(p)
    }

    /// File columns for a panel `width` characters wide: Brief 3, Medium 2,
    /// Wide 1, Full by the width; never more than fit at [`MIN_COLUMN`] cells.
    pub fn columns(&self, width: u16) -> usize {
        let want = match self.mode {
            PanelMode::Brief => 3,
            PanelMode::Medium => 2,
            PanelMode::Wide => 1,
            PanelMode::Full => match self.source {
                PanelSource::Image { .. } => 1,
                _ if width >= 160 => 3,
                _ if width >= 100 => 2,
                _ => 1,
            },
        };
        // Columns of the inner width with one separator cell between them.
        let fit = (usize::from(width.saturating_sub(2)) + 1) / (MIN_COLUMN + 1);
        want.min(fit.max(1))
    }

    /// Switches the layout; paging follows it before the next draw.
    pub fn set_mode(&mut self, mode: PanelMode) {
        self.mode = mode;
        let (rows, _, width) = self.view.get();
        if width > 0 {
            self.view.set((rows, self.columns(width), width));
        }
        self.fix_top();
    }

    pub(crate) fn set_view(&self, rows: usize, cols: usize, width: u16) {
        self.view.set((rows.max(1), cols.max(1), width));
    }

    /// Rows and columns of the file area at the last draw (or mode change).
    pub fn page(&self) -> (usize, usize) {
        let (rows, cols, _) = self.view.get();
        (rows, cols)
    }

    /// Volume of the SD image the panel shows, as read when the folder was listed.
    pub fn sd_info(&self) -> Option<&SdInfo> {
        self.sd_info.as_ref().filter(|_| matches!(self.source, PanelSource::Sd { .. }))
    }

    fn reset(&mut self, source: PanelSource, items: Vec<Item>) {
        self.source = source;
        self.items = items;
        self.cursor = 0;
        self.top = 0;
        self.marked.clear();
        // Within a copy from the cache (its folders, an image in it) the way back stays.
        self.zx_return = self.zx_return.take().filter(|r| r.holds(&self.source));
    }

    /// Shows the zxart.ee folder at the end of `path` with its rows `items`
    /// (read by [`crate::zxart`]), cursor on `select` if given; `home` is the
    /// PC folder to go back to.
    pub fn open_zxart(&mut self, home: PathBuf, path: Vec<crate::zxart::Node>, items: Vec<Item>, select: Option<&str>) {
        if matches!(self.source, PanelSource::Image { .. }) {
            self.restore_pc_sort();
        }
        self.reset(PanelSource::ZxArt { home, path }, items);
        self.sort_items();
        if let Some(name) = select {
            self.select(name);
        }
    }

    /// Shows folder `dir`, cursor on `select` if given.
    pub fn open_dir(&mut self, dir: PathBuf, select: Option<&str>) -> Result<(), String> {
        let items = read_pc(&dir)?;
        if matches!(self.source, PanelSource::Image { .. }) {
            self.restore_pc_sort();
        }
        self.reset(PanelSource::Pc { dir }, items);
        self.sort_items();
        if let Some(name) = select {
            self.select(name);
        }
        Ok(())
    }

    /// Shows the image at `loc`; an image opens in catalog order.
    pub fn open_image(&mut self, loc: ImageLoc, img: Image) {
        if !matches!(self.source, PanelSource::Image { .. }) {
            self.pc_sort = self.sort;
            self.pc_reverse = self.reverse;
        }
        self.sort = SortMode::Unsorted;
        self.reverse = false;
        let items = image_items(&img);
        self.reset(PanelSource::Image { loc, img }, items);
    }

    /// Re-lists the image after its folder changed (BS-DOS), cursor on the row
    /// named `select` if given, else at the top; marks are cleared, the sort kept.
    pub fn relist_image(&mut self, select: Option<&str>) {
        let PanelSource::Image { img, .. } = &self.source else { return };
        self.items = image_items(img);
        self.cursor = 0;
        self.top = 0;
        self.marked.clear();
        self.sort_items();
        if let Some(name) = select {
            self.select(name);
        }
    }

    /// Shows where the image at `loc` lives (its PC folder, or its folder in
    /// the archive or the SD image), cursor on it.
    pub fn leave_image(&mut self, loc: &ImageLoc) -> Result<(), String> {
        match loc {
            ImageLoc::File(path) => {
                let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let shown = path.file_name().map(|n| n.to_string_lossy().into_owned());
                self.open_dir(dir, shown.as_deref())
            }
            ImageLoc::Sd { img, path, .. } => {
                let (dir, last) = split_dir(path);
                self.open_sd_or_leave(img.clone(), dir, Some(&last))
            }
            ImageLoc::Zip { zip, name, .. } => {
                let (dir, last) = match name.rsplit_once('/') {
                    Some((dir, last)) => (format!("{dir}/"), last),
                    None => (String::new(), name.as_str()),
                };
                self.open_zip_or_leave(zip.clone(), dir, Some(last))
            }
        }
    }

    /// Shows folder `dir` (`""` or `"a/b/"`) of archive `zip`, cursor on `select` if given.
    pub fn open_zip(&mut self, zip: PathBuf, dir: String, select: Option<&str>) -> Result<(), String> {
        let z = ZipArchive::open(&zip).map_err(|e| format!("Cannot read {}: {e}", zip.display()))?;
        let items = zip_items(&z, &dir);
        if matches!(self.source, PanelSource::Image { .. }) {
            self.restore_pc_sort();
        }
        self.reset(PanelSource::Zip { zip, dir }, items);
        self.sort_items();
        if let Some(name) = select {
            self.select(name);
        }
        Ok(())
    }

    /// [`Panel::open_zip`]; when the archive is gone or broken, its PC folder
    /// is shown instead (cursor on the archive) and the error returned.
    pub fn open_zip_or_leave(&mut self, zip: PathBuf, dir: String, select: Option<&str>) -> Result<(), String> {
        let Err(e) = self.open_zip(zip.clone(), dir, select) else { return Ok(()) };
        let folder = zip.parent().map(Path::to_path_buf).unwrap_or_default();
        let shown = zip.file_name().map(|n| n.to_string_lossy().into_owned());
        self.open_dir(folder, shown.as_deref())?;
        Err(e)
    }

    /// Shows folder `dir` (`""` or `"a/b/"`) of SD image `img`, cursor on `select` if given.
    pub fn open_sd(&mut self, img: PathBuf, dir: String, select: Option<&str>) -> Result<(), String> {
        // The stamp first: a change after it shows up as `Changed` on the next write.
        let stamp = sd::stamp(&img).map_err(|e| format!("Cannot read {}: {e}", img.display()))?;
        let items = sd_items(&img, &dir)?;
        let info = sd::info(&img).ok();
        if matches!(self.source, PanelSource::Image { .. }) {
            self.restore_pc_sort();
        }
        self.reset(PanelSource::Sd { img, dir, stamp }, items);
        self.sd_info = info;
        self.sort_items();
        if let Some(name) = select {
            self.select(name);
        }
        Ok(())
    }

    /// [`Panel::open_sd`]; when the image is gone, broken or lacks the folder,
    /// its PC folder is shown instead (cursor on the image) and the error returned.
    pub fn open_sd_or_leave(&mut self, img: PathBuf, dir: String, select: Option<&str>) -> Result<(), String> {
        let Err(e) = self.open_sd(img.clone(), dir, select) else { return Ok(()) };
        let folder = img.parent().map(Path::to_path_buf).unwrap_or_default();
        let shown = img.file_name().map(|n| n.to_string_lossy().into_owned());
        self.open_dir(folder, shown.as_deref())?;
        Err(e)
    }

    pub fn open_found(&mut self, root: PathBuf, mask: String, note: String, paths: Vec<PathBuf>) {
        self.open_found_hits(root, mask, note, paths.into_iter().map(Hit::pc).collect());
    }

    /// The results of a search: files and folders, and entries inside images.
    pub fn open_found_hits(&mut self, root: PathBuf, mask: String, note: String, hits: Vec<Hit>) {
        if matches!(self.source, PanelSource::Image { .. }) {
            self.restore_pc_sort();
        }
        let mut items = vec![Item { name: "..".into(), kind: ItemKind::Parent }];
        for hit in hits {
            let Hit { path, inner, size } = hit;
            let rel = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
            if let Some(inner) = inner {
                items.push(Item {
                    name: format!("{rel} › {}", inner.shown()),
                    kind: ItemKind::Found { path, is_dir: false, size, modified: None, inner: Some(Box::new(inner)) },
                });
                continue;
            }
            let meta = fs::metadata(&path).ok();
            items.push(Item {
                name: rel,
                kind: ItemKind::Found {
                    is_dir: meta.as_ref().is_some_and(|m| m.is_dir()),
                    size: meta.as_ref().map_or(0, |m| m.len()),
                    modified: meta.and_then(|m| m.modified().ok()),
                    path,
                    inner: None,
                },
            });
        }
        self.reset(PanelSource::Found { root, mask, note }, items);
    }

    /// Enter on a result inside the image `path`: the image opens in the panel, in
    /// the folder of the entry, with the cursor on it.
    pub fn open_inner(&mut self, path: &Path, inner: &Inner) -> Result<(), String> {
        let img = crate::find::load_inner(path, inner)?;
        self.open_image(ImageLoc::File(path.to_path_buf()), img);
        if let Some(i) = crate::find::inner_item(&self.items, inner) {
            self.move_to(i);
        }
        Ok(())
    }

    /// The folder this panel belongs to (an image's folder, the find root).
    pub fn pc_dir(&self) -> PathBuf {
        // An image from the zxart.ee cache belongs to the folder before the catalogue.
        if let Some(r) = &self.zx_return {
            return r.home.clone();
        }
        match &self.source {
            PanelSource::ZxArt { home, .. } => home.clone(),
            PanelSource::Pc { dir } => dir.clone(),
            PanelSource::Image { loc, .. } => loc.folder(),
            PanelSource::Found { root, .. } => root.clone(),
            PanelSource::Zip { zip: p, .. } | PanelSource::Sd { img: p, .. } => {
                p.parent().map(Path::to_path_buf).unwrap_or_default()
            }
        }
    }

    /// Re-reads what the panel shows from disk (marks are cleared). The cursor
    /// stays on the same name in a folder and on the same row in an image.
    pub fn reload(&mut self) -> Result<(), String> {
        let (row, name) = (self.cursor, self.current().map(|i| i.name.clone()));
        match &self.source {
            PanelSource::Pc { dir } => {
                let dir = dir.clone();
                self.open_dir(dir, name.as_deref())
            }
            PanelSource::Image { loc, img } => {
                let loc = loc.clone();
                let folder = img.folder();
                let sort = self.sort;
                // A zip entry is taken as it is now, so the next save passes the freshness check.
                match loc.refreshed().and_then(|now| Image::open_loc(&now).map(|img| (now, img))) {
                    Ok((now, mut img)) => {
                        // The same folder inside the image (BS-DOS); the top if it is gone.
                        if img.set_folder(folder).is_err() {
                            let _ = img.set_folder(None);
                        }
                        let back = self.zx_return.take();
                        self.open_image(now, img);
                        self.zx_return = back;
                        self.set_sort(sort);
                        self.move_to(row);
                        Ok(())
                    }
                    Err(e) => {
                        // The image is gone or no longer an image: show where it was.
                        let err = format!("Cannot read {}: {e}", loc.display());
                        self.leave_image(&loc)?;
                        Err(err)
                    }
                }
            }
            PanelSource::Zip { zip, dir } => {
                let (zip, dir) = (zip.clone(), dir.clone());
                self.open_zip_or_leave(zip, dir, name.as_deref())
            }
            PanelSource::Sd { img, dir, .. } => {
                let (img, dir) = (img.clone(), dir.clone());
                self.open_sd_or_leave(img, dir, name.as_deref())
            }
            // The catalogue is read again by Ctrl+R only (`zxart::reread`): it needs the network.
            PanelSource::Found { .. } | PanelSource::ZxArt { .. } => Ok(()),
        }
    }

    /// Re-sorts the rows, keeping the cursor and marks on the same items.
    pub fn sort_items(&mut self) {
        // Find results keep their own order; the catalogue unsorted its site's.
        if matches!(self.source, PanelSource::Found { .. }) || self.items.is_empty() {
            return;
        }
        let site = matches!(self.source, PanelSource::ZxArt { .. });
        let cur = self.cursor;
        let mut tagged: Vec<(usize, Item)> = std::mem::take(&mut self.items).into_iter().enumerate().collect();
        let start = usize::from(tagged[0].1.is_parent());
        let mode = self.sort;
        let image = matches!(self.source, PanelSource::Image { .. });
        let reverse = self.reverse;
        tagged[start..].sort_by(|(_, a), (_, b)| {
            let o = match (site, mode) {
                (true, SortMode::Unsorted) => site_order(a).cmp(&site_order(b)),
                // Catalogue folders (`Q.B.O. (1985)(MicroHobby)`, `#`, `0-9`, `A`) by their whole names.
                (true, _) if a.is_dir() && b.is_dir() => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                _ if image => cmp_zx(a, b, mode),
                _ => cmp_pc(a, b, mode),
            };
            // Reversed within folders and within files; folders stay first.
            if reverse && a.is_dir() == b.is_dir() {
                o.reverse()
            } else {
                o
            }
        });
        let old_marked = std::mem::take(&mut self.marked);
        for (new, (old, item)) in tagged.into_iter().enumerate() {
            if old == cur {
                self.cursor = new;
            }
            if old_marked.contains(&old) {
                self.marked.insert(new);
            }
            self.items.push(item);
        }
        self.fix_top();
    }

    /// The sort of the PC folders (inside an image the panel is unsorted for a
    /// while; this is the sort it goes back to).
    pub fn folder_sort(&self) -> SortMode {
        if matches!(self.source, PanelSource::Image { .. }) {
            self.pc_sort
        } else {
            self.sort
        }
    }

    /// The reverse flag of the PC folders' sort (see [`Panel::folder_sort`]).
    pub fn folder_reverse(&self) -> bool {
        if matches!(self.source, PanelSource::Image { .. }) {
            self.pc_reverse
        } else {
            self.reverse
        }
    }

    /// Back from an image: the sort of the PC folders again.
    fn restore_pc_sort(&mut self) {
        if matches!(self.source, PanelSource::Image { .. }) {
            self.sort = self.pc_sort;
            self.reverse = self.pc_reverse;
        }
    }

    /// The sort set as saved: `mode`, in the given order.
    pub fn set_sort(&mut self, mode: SortMode) {
        self.sort = mode;
        self.reverse = false;
        self.sort_items();
    }

    /// A sort key pressed (Ctrl+F3..): another sort key sorts that way; the
    /// same key again reverses the order (FAR). Unsorted never reverses.
    pub fn sort_by(&mut self, mode: SortMode) {
        if mode == self.sort && mode != SortMode::Unsorted {
            self.reverse = !self.reverse;
        } else {
            self.sort = mode;
            self.reverse = false;
        }
        self.sort_items();
    }

    /// Puts the cursor on the item called `name`, if any.
    pub fn select(&mut self, name: &str) {
        if let Some(i) = self.items.iter().position(|i| i.name == name) {
            self.cursor = i;
            self.fix_top();
        }
    }

    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.cursor)
    }

    pub fn fix_top(&mut self) {
        let (rows, cols) = self.page();
        self.top = view_top(self.top, self.cursor, self.items.len(), rows * cols);
    }

    pub fn move_by(&mut self, delta: isize) {
        let last = self.items.len().saturating_sub(1) as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, last.max(0)) as usize;
        self.fix_top();
    }

    pub fn move_to(&mut self, idx: usize) {
        self.cursor = idx.min(self.items.len().saturating_sub(1));
        self.fix_top();
    }

    /// Ins: toggles the mark on the cursor row and moves down.
    pub fn toggle_mark(&mut self) {
        self.toggle_mark_at(self.cursor);
        self.move_by(1);
    }

    /// Shift+Up: toggles the mark on the cursor row and moves up.
    pub fn toggle_mark_up(&mut self) {
        self.toggle_mark_at(self.cursor);
        self.move_by(-1);
    }

    /// `*`: marks the unmarked files and unmarks the marked ones (not `..`, not folders).
    pub fn invert_marks(&mut self) {
        for (i, item) in self.items.iter().enumerate() {
            if item.is_parent() || item.is_dir() || self.marked.remove(&i) {
                continue;
            }
            self.marked.insert(i);
        }
        // A marked folder (Ins) stays marked.
    }

    /// Ctrl+A: marks every file (not `..`, not folders).
    pub fn mark_all(&mut self) {
        for (i, item) in self.items.iter().enumerate() {
            if !item.is_parent() && !item.is_dir() {
                self.marked.insert(i);
            }
        }
    }

    /// Toggles the mark on row `i` (`..` is never marked); the cursor stays.
    pub fn toggle_mark_at(&mut self, i: usize) {
        if let Some(item) = self.items.get(i) {
            if !item.is_parent() && !self.marked.remove(&i) {
                self.marked.insert(i);
            }
        }
    }

    /// `+`/`-`: marks or unmarks files matching `mask` (folders are left alone, as in SN).
    pub fn mark_mask(&mut self, mask: &str, mark: bool) {
        for (i, item) in self.items.iter().enumerate() {
            if item.is_parent() || item.is_dir() || !wild_match(&item.mask_name(), mask) {
                continue;
            }
            if mark {
                self.marked.insert(i);
            } else {
                self.marked.remove(&i);
            }
        }
    }

    /// Next row from `from` (wrapping) whose name starts with `prefix` (mask chars allowed).
    pub fn find_prefix(&self, prefix: &str, from: usize) -> Option<usize> {
        let n = self.items.len();
        let mask = format!("{prefix}*");
        (0..n).map(|k| (from + k) % n).find(|&i| {
            let it = &self.items[i];
            !it.is_parent() && wild_match(&it.mask_name(), &mask)
        })
    }
}
