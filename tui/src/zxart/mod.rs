//! The zxart.ee panel: the site's catalogue of ZX Spectrum software as a
//! read-only folder tree. The root holds a folder per platform ([`platform`])
//! and `All categories`. A platform holds the top categories with programs
//! for it, a category its letter folders, a letter the programs
//! (`Title (year)(credits)`), a program the files of all its releases under
//! the names of the user's dump of the site. `All categories` is the site's
//! tree: categories hold sub-categories and programs (a large one letter
//! folders first), a program its releases, a release the files of its archive. F5 downloads a release once (kept in a cache on
//! disk), unpacks what was chosen and copies it as PC files; F3 views, Enter
//! opens an image from the cache.
//!
//! Everything comes from the API ([`api`]) through [`net::Fetch`] and is kept
//! in memory for the session; the requests run on the operation's thread
//! (the panel's commands run as long operations), Esc cancels them.

mod ahead;
pub mod api;
pub mod cache;
mod flat;
pub mod net;
pub mod parallel;
pub mod platform;
pub mod qldist;
pub mod tosec;
pub mod vtrd;
pub mod zxaaa;
pub mod zxdb;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::loc::ImageLoc;
use zxsn_core::pcname;
use zxsn_core::zip::ZipArchive;

use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, CopySource, PanelPick};
use crate::panel::{Item, ItemKind, Panel, PanelSource};
use crate::progress::ProgressCtx;
use api::{Category, FileNode, Prod, Release};
use platform::PLATFORMS;
use cache::FileCache;
use net::{Fetch, NetError};

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "zxart.ee";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "zxart.ee is read-only";

/// The refusal for panel source `src` (a catalogue panel): zxart.ee's, vtrd.in's, ZXDB's, TOSEC's, zxaaa.net's or sinclairql.net's.
pub fn read_only(src: &PanelSource) -> &'static str {
    match src {
        PanelSource::ZxArt { path, .. } if tosec::is_tosec(path) => tosec::READ_ONLY,
        PanelSource::ZxArt { path, .. } if zxaaa::is_zxaaa(path) => zxaaa::READ_ONLY,
        PanelSource::ZxArt { path, .. } if qldist::is_qldist(path) => qldist::READ_ONLY,
        PanelSource::ZxArt { path, .. } if vtrd::is_vtrd(path) => vtrd::READ_ONLY,
        PanelSource::ZxArt { path, .. } if zxdb::is_zxdb(path) => zxdb::READ_ONLY,
        _ => READ_ONLY,
    }
}
const PAID: &str = "Paid release: zxart.ee does not offer its file";
const NO_FILE: &str = "This release has no file on zxart.ee";
const NOT_IN_ARCHIVE: &str = ": not in the archive";
const ARCHIVE_FOLDER: &str = ": a folder in the archive";
const NOT_OFFERED: &str = ": the file is not offered on zxart.ee";

/// Programs asked for at a time.
const PAGE: u64 = 200;
/// A category with more programs shows letter folders.
const LETTERS_OVER: u64 = 300;
/// Most rows a folder lists.
const MAX_ROWS: usize = 5000;
/// Pages read at either end of a category for the `#` folder.
const OTHER_PAGES: usize = 10;
/// Releases asked for at a time, and at most.
const RELEASE_PAGE: u64 = 50;
const MAX_RELEASES: usize = 500;
/// Largest JSON answer and release file taken.
const MAX_JSON: u64 = 16 << 20;
const MAX_FILE: u64 = 256 << 20;
/// The site lists larger files with this size (ATICATAC.NEX): not their size.
const SITE_SIZE_CAP: u64 = 0xFF_FFFF;
/// JSON answers kept in memory at most (then they are all dropped).
const MAX_ANSWERS: usize = 400;
/// JSON kept in memory at most, by the size of the answers.
const MAX_JSON_KEPT: usize = 32 << 20;
/// Refusal for changes to an image opened from the cache.
pub const CACHE_COPY: &str = "A read-only copy: F5 it to a PC folder to change it";
/// Titles of the `#` folder between the digits and the letters in the site's
/// order, asked by their first character (the API's own `: ; = ?` cannot be).
const MIDDLE: [char; 3] = ['<', '>', '@'];
/// Width of the wrapped description in the info panel.
const WRAP: usize = 36;
/// Ids asked for names in one request.
const NAME_CHUNK: usize = 200;
/// Program counts kept at most (then they are all dropped).
const MAX_COUNTS: usize = 5000;

/// A letter folder of a large category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letter {
    /// Titles that start with neither a digit nor a Latin letter (symbols, Cyrillic...).
    Other,
    Digits,
    Char(char),
}

impl Letter {
    /// The folders in their order: `#`, `0-9`, `A`..`Z`.
    pub fn all() -> Vec<Letter> {
        let mut v = vec![Letter::Other, Letter::Digits];
        v.extend(('A'..='Z').map(Letter::Char));
        v
    }

    pub fn name(self) -> String {
        match self {
            Letter::Other => "#".into(),
            Letter::Digits => "0-9".into(),
            Letter::Char(c) => c.to_string(),
        }
    }
}

/// True if `title` goes into the `#` folder: its first character is no digit
/// and no Latin letter (accented ones count as their letter, as the site has them).
pub fn is_other(title: &str) -> bool {
    match title.chars().next() {
        Some(c) => !(c.is_ascii_alphanumeric() || (('\u{C0}'..='\u{24F}').contains(&c) && c.is_alphabetic())),
        None => true,
    }
}

/// The letter folder of `title` when the folders are made from the programs
/// themselves: `0-9`, the Latin letter (an accented one as its letter), else `#`.
pub fn letter_of(title: &str) -> Letter {
    let Some(c) = title.trim_start().chars().next() else { return Letter::Other };
    if c.is_ascii_digit() {
        return Letter::Digits;
    }
    if c.is_ascii_alphabetic() {
        return Letter::Char(c.to_ascii_uppercase());
    }
    const FOLD: [(&str, char); 8] = [
        ("\u{c0}\u{c1}\u{c2}\u{c3}\u{c4}\u{c5}\u{e0}\u{e1}\u{e2}\u{e3}\u{e4}\u{e5}", 'A'),
        ("\u{c7}\u{e7}", 'C'),
        ("\u{c8}\u{c9}\u{ca}\u{cb}\u{e8}\u{e9}\u{ea}\u{eb}", 'E'),
        ("\u{cc}\u{cd}\u{ce}\u{cf}\u{ec}\u{ed}\u{ee}\u{ef}", 'I'),
        ("\u{d1}\u{f1}", 'N'),
        ("\u{d2}\u{d3}\u{d4}\u{d5}\u{d6}\u{d8}\u{f2}\u{f3}\u{f4}\u{f5}\u{f6}\u{f8}", 'O'),
        ("\u{d9}\u{da}\u{db}\u{dc}\u{f9}\u{fa}\u{fb}\u{fc}", 'U'),
        ("\u{dd}\u{fd}\u{ff}", 'Y'),
    ];
    FOLD.iter().find(|(s, _)| s.contains(c)).map_or(Letter::Other, |(_, l)| Letter::Char(*l))
}

/// The platform a path is under (its first folder), if any.
pub fn platform_of(path: &[Node]) -> Option<usize> {
    match path.first().map(|n| &n.kind) {
        Some(NodeKind::Platform(i)) => Some(*i),
        _ => None,
    }
}

/// `filter` for platform `plat` only (all programs when `None`).
fn with_hw(filter: String, plat: Option<usize>) -> String {
    match plat.and_then(platform::filter) {
        Some(h) => format!("{filter};{h}"),
        None => filter,
    }
}

/// What a folder of the panel is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// A platform of the root ([`platform::PLATFORMS`], by index): what is below is for it.
    Platform(usize),
    /// A program as the dump has it: the files of all its releases.
    Program(u64),
    Category(u64),
    Letter { cat: u64, letter: Letter },
    /// Programs whose title matches the text (Alt+F7).
    Search(String),
    /// A release kept whole (its files need each other): its files as they are.
    Release(u64),
    /// A folder inside release `release`: the names below its top folder.
    Folder { release: u64, path: Vec<String> },
    /// A folder of the vtrd.in catalogue ([`vtrd`]).
    Vtrd(vtrd::Dir),
    /// A folder of the ZXDB catalogue ([`zxdb`]).
    Zxdb(zxdb::Dir),
    /// A folder of the TOSEC catalogue ([`tosec`]).
    Tosec(tosec::Dir),
    /// A folder of the zxaaa.net catalogue ([`zxaaa`]).
    Zxaaa(zxaaa::Dir),
    /// A folder of the sinclairql.net catalogue ([`qldist`]).
    QlDist(qldist::Dir),
}

/// A folder on the panel's path, with the name its row had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub kind: NodeKind,
    pub name: String,
}

/// What a row of the panel opens or is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowTarget {
    Open(NodeKind),
    /// A file of release `release` at `path` (names below its top folder;
    /// one name, the file itself, when the release is not a zip), `size` as listed.
    File { release: u64, path: Vec<String>, size: Option<u64> },
    /// A file of the vtrd.in catalogue (a zip).
    Vtrd(Box<vtrd::parse::Prog>),
    /// A file of a release of a ZXDB program.
    Zxdb(Box<zxdb::File>),
    /// A file of a TOSEC title.
    Tosec(Box<tosec::File>),
    /// A file of the zxaaa.net catalogue (a zip or an image).
    Zxaaa(Box<zxaaa::parse::File>),
    /// A file of the sinclairql.net catalogue.
    QlDist(Box<qldist::File>),
}

/// A row of the panel: its target and the text of its data columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub target: RowTarget,
    /// Year, format... (empty: `SUB-DIR` for a folder, the size for a file).
    pub info: String,
    /// Its place in the site's order (the panel's Unsorted).
    pub order: usize,
}

impl Row {
    pub fn is_dir(&self) -> bool {
        matches!(self.target, RowTarget::Open(_))
    }

    pub fn size(&self) -> Option<u64> {
        match &self.target {
            RowTarget::File { size, .. } => *size,
            RowTarget::Vtrd(p) => p.size(),
            RowTarget::Zxdb(f) => f.size(),
            RowTarget::Tosec(f) => f.size(),
            RowTarget::Zxaaa(f) => f.size(),
            RowTarget::QlDist(f) => f.size(),
            RowTarget::Open(_) => None,
        }
    }
}

/// Where a panel showing a copy in the cache (an image, zip or SD image from
/// the catalogue, an SD image or zip from an SD image) goes back to (`<<`,
/// `..` at its top). The panel stays read-only while it shows `inner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZxReturn {
    /// The PC folder the panel belongs to.
    pub home: PathBuf,
    /// The catalogue folder to go back to (unless `sd`).
    pub path: Vec<Node>,
    /// The row the cursor goes to there.
    pub select: String,
    /// The copy shown: the panel keeps this return while it shows it (its
    /// folders, an image in it).
    pub inner: PathBuf,
    /// Back into folder `dir` of SD image `img` instead (whose own return, if
    /// it is a copy too, is `outer`).
    pub sd: Option<SdBack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdBack {
    pub img: PathBuf,
    pub dir: String,
    pub outer: Option<Box<ZxReturn>>,
}

impl ZxReturn {
    /// True if `source` shows `inner` or something in it.
    pub fn holds(&self, source: &PanelSource) -> bool {
        let at = |p: &Path| p == self.inner;
        match source {
            PanelSource::Sd { img, .. } => at(img),
            PanelSource::Zip { zip, .. } => at(zip),
            PanelSource::Image { loc, .. } => match loc {
                ImageLoc::File(f) => at(f),
                ImageLoc::Zip { zip, .. } => at(zip),
                ImageLoc::Sd { img, .. } => at(img),
            },
            _ => false,
        }
    }
}

/// The category tree.
#[derive(Debug, Default)]
struct Tree {
    by_id: HashMap<u64, Category>,
    roots: Vec<u64>,
}

/// The catalogue as far as it has been read, and the way to read more.
pub struct ZxArt {
    fetch: Arc<dyn Fetch>,
    /// A copy's requests for the programs that come next, made ahead.
    ahead: ahead::Ahead,
    pub cache: FileCache,
    /// JSON answers by URL, and their bytes in all.
    json: HashMap<String, Arc<Value>>,
    json_bytes: usize,
    tree: Option<Arc<Tree>>,
    prods: HashMap<u64, Prod>,
    releases: HashMap<u64, Release>,
    /// Names of authors, groups and their aliases by id (one id space), and
    /// the ids asked for that have none.
    names: HashMap<u64, String>,
    nameless: std::collections::HashSet<u64>,
    /// How many programs a filter matches (`totalAmount`), as far as asked.
    counts: HashMap<String, u64>,
    /// A list is read page by page: each request is one page of the progress window.
    paging: bool,
    /// A copy of folders runs: the window counts programs (requests do not start stages).
    batch: bool,
    /// Files unpacked from archives that are damaged (their size or CRC wrong, the
    /// data whole): kept, and named at the end of the copy.
    damaged: std::sync::Mutex<Vec<String>>,
    /// Programs a list left out because the site would not give them (one broken
    /// program makes its page answer HTTP 500): what a copy names at the end.
    unlisted: Vec<(String, String)>,
    /// The whole name of the file read last when the site listed it cut short
    /// (it cuts names at about 100 characters): the copy writes it so.
    renamed: std::sync::Mutex<Option<String>>,
    /// Files of the cache open in a panel now: never evicted.
    pub in_use: Vec<PathBuf>,
    /// What the last listing left out (`Showing N of M`), for the status line.
    note: Option<String>,
    /// Stale `.part` files and staging folders of earlier runs were removed.
    cleaned: std::sync::atomic::AtomicBool,
    /// What the vtrd.in panel has read.
    vtrd: vtrd::State,
    /// What the ZXDB panel has read.
    zxdb: zxdb::State,
    /// What the TOSEC panel has read.
    tosec: tosec::State,
    /// What the zxaaa.net panel has read.
    zxaaa: zxaaa::State,
    /// What the sinclairql.net panel has read.
    qldist: qldist::State,
    /// The pause between the pages of zxaaa.net (kept by Ctrl+R).
    zxaaa_pace: zxaaa::Pace,
}

impl Default for ZxArt {
    fn default() -> ZxArt {
        ZxArt::new()
    }
}

impl ZxArt {
    /// The real site, the cache in its usual place.
    pub fn new() -> ZxArt {
        ZxArt::with(Arc::new(net::Http::new()), FileCache::new(FileCache::default_dir(), cache::DEFAULT_LIMIT))
    }

    /// `fetch` for the requests, `cache` for the files (tests).
    pub fn with(fetch: Arc<dyn Fetch>, cache: FileCache) -> ZxArt {
        ZxArt {
            ahead: ahead::Ahead::new(Arc::clone(&fetch), parallel::Pacing::default().spacing, MAX_JSON),
            fetch,
            cache,
            json: HashMap::new(),
            json_bytes: 0,
            tree: None,
            prods: HashMap::new(),
            releases: HashMap::new(),
            names: HashMap::new(),
            nameless: std::collections::HashSet::new(),
            counts: HashMap::new(),
            paging: false,
            batch: false,
            damaged: Default::default(),
            unlisted: Vec::new(),
            renamed: Default::default(),
            in_use: Vec::new(),
            note: None,
            cleaned: std::sync::atomic::AtomicBool::new(false),
            vtrd: vtrd::State::default(),
            zxdb: zxdb::State::default(),
            tosec: tosec::State::default(),
            zxaaa: zxaaa::State::default(),
            qldist: qldist::State::default(),
            zxaaa_pace: zxaaa::Pace::default(),
        }
    }

    /// Keeps `data` as cache file `key`, never evicting a file open in a panel;
    /// the first time, what earlier runs left half done goes.
    fn put(&self, key: &str, data: &[u8]) -> std::io::Result<PathBuf> {
        if !self.cleaned.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.cache.clean_stale();
        }
        self.cache.put_keeping(key, data, &self.in_use)
    }

    /// Notes that a list was cut: `Showing N of M`.
    fn cut(&mut self, shown: usize, total: u64) {
        if (shown as u64) < total {
            self.note = Some(format!("Showing {shown} of {total}"));
        }
    }

    /// Forgets zxart.ee's answers read (the drive menu's row chosen): they are asked again.
    pub fn forget_zxart(&mut self) {
        self.json.clear();
        self.json_bytes = 0;
        self.tree = None;
        self.counts.clear();
        self.nameless.clear();
    }

    /// The answer of `url`, from memory or asked now; `label` names it in the
    /// window, a page of its own (or the next page of a [`ZxArt::pages`] stage).
    /// The damaged files kept since the last call (see `damaged`).
    fn take_renamed(&self) -> Option<String> {
        self.renamed.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn take_unlisted(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.unlisted)
    }

    fn take_damaged(&self) -> Vec<String> {
        std::mem::take(&mut *self.damaged.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn get_json(&mut self, url: &str, label: &str, pg: &ProgressCtx) -> Result<Arc<Value>, String> {
        // A copy of folders counts programs, not pages: the window is left alone.
        let counting = !self.batch;
        if let Some(v) = self.json.get(url) {
            // A page of a paged list counts, read or not.
            if self.paging && counting {
                pg.file(label, 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        if counting {
            if !self.paging {
                pg.start("Loading", SITE, "", 1, 0);
                pg.set_unit("Pages");
            }
            pg.file(label, 0);
        }
        let bytes = match self.ahead.take(url, || pg.is_cancelled()) {
            Some(b) => b,
            None => net::get_retrying(&self.fetch, url, MAX_JSON, pg).map_err(|e| e.to_string())?,
        };
        let v = Arc::new(api::parse(&bytes)?);
        if counting {
            pg.completed();
        }
        if self.json.len() >= MAX_ANSWERS || self.json_bytes + bytes.len() > MAX_JSON_KEPT {
            self.json.clear();
            self.json_bytes = 0;
        }
        self.json_bytes += bytes.len();
        self.json.insert(url.to_string(), Arc::clone(&v));
        Ok(v)
    }

    /// The progress window counts `pages` requests from here (`Pages N of M`),
    /// `done` of them done already; [`ZxArt::end_pages`] ends it.
    fn pages(&mut self, site: &str, pages: usize, done: usize, pg: &ProgressCtx) {
        self.paging = true;
        if self.batch {
            return;
        }
        pg.start("Loading", site, "", pages, 0);
        pg.set_unit("Pages");
        for _ in 0..done {
            pg.file("", 0);
        }
        pg.set_completed(done);
        self.paging = true;
    }

    fn end_pages(&mut self) {
        self.paging = false;
    }

    fn keep_count(&mut self, filter: &str, n: u64) {
        if self.counts.len() >= MAX_COUNTS {
            self.counts.clear();
        }
        self.counts.insert(filter.to_string(), n);
    }

    /// How many programs match `filter`: known, or asked (one program asked for).
    fn count(&mut self, filter: &str, label: &str, pg: &ProgressCtx) -> Result<u64, String> {
        if let Some(n) = self.counts.get(filter) {
            return Ok(*n);
        }
        let v = self.get_json(&api::prods_url(filter, 0, 1, false), label, pg)?;
        let n = api::prods(&v).total;
        self.keep_count(filter, n);
        Ok(n)
    }

    /// The names of `ids` asked for (those not known yet), `groups` first as
    /// groups and group aliases, else as authors and author aliases first; the
    /// kinds tried one after another for the ids still without a name. A
    /// failure (not a cancel) leaves names out.
    fn resolve(&mut self, ids: &[u64], groups: bool, pg: &ProgressCtx) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        let mut missing: Vec<u64> =
            ids.iter().copied().filter(|i| !self.names.contains_key(i) && !self.nameless.contains(i) && seen.insert(*i)).collect();
        let mut failed = false;
        let kinds = if groups { api::NAME_KINDS } else { [api::NAME_KINDS[2], api::NAME_KINDS[3], api::NAME_KINDS[0], api::NAME_KINDS[1]] };
        for kind in kinds {
            if missing.is_empty() {
                break;
            }
            for chunk in missing.chunks(NAME_CHUNK) {
                match self.get_json(&api::names_url(kind, chunk), "names", pg) {
                    Ok(v) => self.names.extend(api::names(&v, kind)),
                    Err(e) if pg.is_cancelled() => return Err(e),
                    Err(_) => failed = true,
                }
            }
            missing.retain(|i| !self.names.contains_key(i));
        }
        // Only an answer that lacks them makes ids nameless: after a failure
        // they are asked again next time (names, and so folders, stay the same).
        if !failed {
            self.nameless.extend(missing);
        }
        Ok(())
    }

    /// The known names of `ids`, in their order.
    fn names_of(&self, ids: &[u64]) -> Vec<String> {
        ids.iter().filter_map(|i| self.names.get(i).cloned()).collect()
    }

    fn tree(&mut self, pg: &ProgressCtx) -> Result<Arc<Tree>, String> {
        if let Some(t) = &self.tree {
            return Ok(Arc::clone(t));
        }
        let v = self.get_json(&api::categories_url(), "categories", pg)?;
        let t = Arc::new(build_tree(api::categories(&v)));
        if t.roots.is_empty() {
            return Err("zxart.ee sent no categories".into());
        }
        self.tree = Some(Arc::clone(&t));
        Ok(t)
    }

    /// One page of programs matching `filter`.
    fn prod_page(&mut self, filter: &str, start: u64, desc: bool, label: &str, pg: &ProgressCtx) -> Result<api::Page<Prod>, String> {
        let page = match self.get_json(&api::prods_url(filter, start, PAGE, desc), label, pg) {
            Ok(v) => api::prods(&v),
            // One broken program makes the whole page answer HTTP 500 (ZX81's `Z`):
            // its programs asked one by one, the broken one left out and named.
            Err(e) if e.contains("HTTP 5") && !pg.cancelled() => self.prod_page_one_by_one(filter, start, desc, label, pg).ok_or(e)?,
            Err(e) => return Err(e),
        };
        for p in &page.items {
            self.prods.insert(p.id, p.clone());
        }
        self.keep_count(filter, page.total);
        Ok(page)
    }

    /// Page `start` of `filter` asked one program at a time; `None` when none came.
    fn prod_page_one_by_one(&mut self, filter: &str, start: u64, desc: bool, label: &str, pg: &ProgressCtx) -> Option<api::Page<Prod>> {
        let mut page = api::Page { total: 0, items: Vec::new() };
        let mut bad = Vec::new();
        let mut any = false;
        // Where each program that came stands: the broken ones are named by them.
        let mut got: Vec<(u64, String)> = Vec::new();
        for at in start..start + PAGE {
            if any && at >= page.total {
                break;
            }
            match self.get_json(&api::prods_url(filter, at, 1, desc), label, pg) {
                Ok(v) => {
                    let one = api::prods(&v);
                    got.extend(one.items.first().map(|p| (at, p.title.clone())));
                    any = true;
                    page.total = one.total;
                    page.items.extend(one.items);
                }
                Err(_) if pg.cancelled() => return None,
                Err(e) => bad.push((at, e)),
            }
            // The first ones all fail too: the site is down, not one program broken.
            if !any && bad.len() >= 3 {
                return None;
            }
        }
        if !any {
            return None;
        }
        let _ = label;
        for (at, e) in bad.into_iter().filter(|(at, _)| *at < page.total) {
            let before = got.iter().rev().find(|(i, _)| *i < at).map(|(_, t)| t.as_str());
            let after = got.iter().find(|(i, _)| *i > at).map(|(_, t)| t.as_str());
            let near = match (before, after) {
                (Some(b), Some(a)) => format!(" (between \"{b}\" and \"{a}\")"),
                (Some(b), None) => format!(" (after \"{b}\")"),
                (None, Some(a)) => format!(" (before \"{a}\")"),
                (None, None) => String::new(),
            };
            let name = format!("program {} of {}{near}", at + 1, page.total);
            if !self.unlisted.iter().any(|(n, _)| *n == name) {
                self.unlisted.push((name, e));
            }
        }
        Some(page)
    }

    /// Every program matching `filter` (at most [`MAX_ROWS`]), `first` the first
    /// page if read. More than one page: the window counts them (`Pages 3 of 8`).
    fn all_prods(&mut self, filter: &str, label: &str, first: Option<api::Page<Prod>>, pg: &ProgressCtx) -> Result<Vec<Prod>, String> {
        let first = match first {
            Some(p) => p,
            None => self.prod_page(filter, 0, false, label, pg)?,
        };
        let pages = first.total.min(MAX_ROWS as u64).div_ceil(PAGE) as usize;
        if pages > 1 {
            self.pages(SITE, pages, 1, pg);
        }
        let r = self.more_prods(filter, label, first, pg);
        self.end_pages();
        r
    }

    fn more_prods(&mut self, filter: &str, label: &str, mut page: api::Page<Prod>, pg: &ProgressCtx) -> Result<Vec<Prod>, String> {
        let mut out: Vec<Prod> = Vec::new();
        let mut seen = BTreeSet::new();
        // The next page starts a page on (not at the programs got: one the site
        // would not give leaves a gap, asked again it would spoil the next page).
        let mut start = 0;
        loop {
            let total = page.total;
            // A site that ignores `start` sends the same page again: then it ends.
            let before = out.len();
            out.extend(page.items.into_iter().filter(|p| seen.insert(p.id)));
            start += PAGE;
            if out.len() == before || out.len() as u64 >= total || start >= total || out.len() >= MAX_ROWS {
                out.truncate(MAX_ROWS);
                self.cut(out.len(), total);
                return Ok(out);
            }
            let text = format!("{label}, {} of {total}", out.len());
            page = self.prod_page(filter, start, false, &text, pg)?;
        }
    }

    /// The programs of letter folder `letter` of those matching `filter`,
    /// asked by their first character.
    fn letter_prods(&mut self, filter: &str, letter: Letter, label: &str, pg: &ProgressCtx) -> Result<Vec<Prod>, String> {
        Ok(match letter {
            Letter::Char(c) => {
                let f = format!("{filter};zxProdFirstLetter={}", c.to_ascii_lowercase());
                self.all_prods(&f, label, None, pg)?
            }
            Letter::Digits => {
                let mut all = Vec::new();
                for d in '0'..='9' {
                    let f = format!("{filter};zxProdFirstLetter={d}");
                    all.extend(self.all_prods(&f, &format!("{label} ({d})"), None, pg)?);
                    if all.len() >= MAX_ROWS {
                        break;
                    }
                }
                all.truncate(MAX_ROWS);
                all
            }
            Letter::Other => self.other_prods(filter, label, pg)?,
        })
    }

    /// The `#` folder of the programs matching `filter`: titles before the
    /// digits, read from the start of the title order, and those after `Z`, from its end.
    fn other_prods(&mut self, filter: &str, label: &str, pg: &ProgressCtx) -> Result<Vec<Prod>, String> {
        let mut ends = Vec::new();
        let mut more = false;
        for desc in [false, true] {
            let mut got = Vec::new();
            'pages: for k in 0..OTHER_PAGES {
                let page = self.prod_page(filter, k as u64 * PAGE, desc, label, pg)?;
                let n = page.items.len();
                for p in page.items {
                    if !is_other(&p.title) {
                        break 'pages;
                    }
                    got.push(p);
                }
                if n < PAGE as usize {
                    break;
                }
                // The last page read was all `#`: there may be more.
                more |= k + 1 == OTHER_PAGES;
            }
            if desc {
                got.reverse();
            }
            ends.push(got);
        }
        // Between the digits and `A`: `<`, `>`, `@` by their first character
        // (kept only if they do start with it: the site may ignore the filter).
        let mut middle = Vec::new();
        for c in MIDDLE {
            let f = format!("{filter};zxProdFirstLetter={}", api::encode(&c.to_string()));
            // A nicety: a failure (not a cancel) leaves them out.
            match self.prod_page(&f, 0, false, label, pg) {
                Ok(page) => middle.extend(page.items.into_iter().filter(|p| p.title.starts_with(c))),
                Err(e) if pg.is_cancelled() => return Err(e),
                Err(_) => {}
            }
        }
        let mut out: Vec<Prod> = [ends.remove(0), middle, ends.remove(0)].concat();
        if more {
            self.note = Some(format!("Showing the first {} titles of #", out.len().min(MAX_ROWS)));
        }
        // Both ends may meet in a small category.
        let mut seen = BTreeSet::new();
        out.retain(|p| seen.insert(p.id));
        out.truncate(MAX_ROWS);
        Ok(out)
    }

    /// The first page of the releases of the programs `ids` (in the order they
    /// come), asked ahead ([`ahead`]): those not read yet, a few at most.
    /// The names their releases credit are asked for together, from the
    /// answers that came already (one request for many programs, not a few
    /// for each in turn).
    fn ask_ahead(&mut self, ids: impl Iterator<Item = u64>, pg: &ProgressCtx) -> Result<(), String> {
        let urls: Vec<String> =
            ids.map(|id| api::releases_url(id, 0, RELEASE_PAGE)).filter(|u| !self.json.contains_key(u)).take(ahead::MAX_KEPT).collect();
        self.ahead.ask(urls);
        let credits: Vec<u64> = self
            .ahead
            .fresh()
            .iter()
            .filter_map(|b| api::parse(b).ok())
            .flat_map(|v| api::releases(&v).items)
            .flat_map(|r| platform::release_credit_ids(&r))
            .collect();
        self.resolve(&credits, true, pg)
    }

    /// The releases of program `id`, and the names of its authors.
    fn releases_of(&mut self, id: u64, pg: &ProgressCtx) -> Result<Vec<Release>, String> {
        let title = self.prods.get(&id).map(|p| p.title.clone()).unwrap_or_else(|| id.to_string());
        let mut out: Vec<Release> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut total;
        loop {
            let v = self.get_json(&api::releases_url(id, out.len() as u64, RELEASE_PAGE), &title, pg)?;
            let page = api::releases(&v);
            total = page.total;
            // A site that ignores `start` sends the same page again: then it ends.
            let before = out.len();
            out.extend(page.items.into_iter().filter(|r| seen.insert(r.id)));
            if out.len() == before || out.len() as u64 >= total || out.len() >= MAX_RELEASES {
                break;
            }
        }
        out.truncate(MAX_RELEASES);
        self.cut(out.len(), total);
        for r in &mut out {
            if r.prod_id == 0 {
                r.prod_id = id;
            }
            self.releases.insert(r.id, r.clone());
        }
        // The names are a nicety: a failure (not a cancel) leaves them out.
        let authors: Vec<u64> = self.prods.get(&id).map(|p| p.author_ids.iter().copied().take(50).collect()).unwrap_or_default();
        self.resolve(&authors, false, pg)?;
        Ok(out)
    }

    fn release(&self, id: u64) -> Result<&Release, String> {
        self.releases.get(&id).ok_or_else(|| "Release not read: go up and open it again".to_string())
    }

    /// True if the release's program is sold (no file offered).
    fn paid(&self, r: &Release) -> bool {
        self.prods.get(&r.prod_id).is_some_and(Prod::paid)
    }

    /// The root: the platforms (their program counts once known).
    fn root_rows(&self) -> Vec<(String, Row)> {
        PLATFORMS
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let n = platform::filter(i).and_then(|f| self.counts.get(&f).copied());
                (p.name.to_string(), open(NodeKind::Platform(i), n.map(thousands).unwrap_or_default()))
            })
            .collect()
    }

    /// Platform `i`: the top categories with programs for it, with their counts
    /// (one small request each, kept for the session).
    fn platform_rows(&mut self, i: usize, name: &str, pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let hw = platform::filter(i).ok_or("No such platform")?;
        let t = self.tree(pg)?;
        let todo = usize::from(!self.counts.contains_key(&hw)) + t.roots.iter().filter(|id| !self.counts.contains_key(&format!("zxProdCategory={id};{hw}"))).count();
        self.pages(SITE, todo, 0, pg);
        let r = (|| {
            self.count(&hw, name, pg)?;
            let mut rows = Vec::new();
            for id in &t.roots {
                let Some(c) = t.by_id.get(id) else { continue };
                let n = self.count(&format!("zxProdCategory={id};{hw}"), &format!("{name}/{}", c.title), pg)?;
                if n > 0 {
                    rows.push((c.title.clone(), open(NodeKind::Category(*id), thousands(n))));
                }
            }
            Ok(rows)
        })();
        self.end_pages();
        r
    }

    /// Top category `cat` of platform `plat`: its letter folders. A small one
    /// is read whole and shows only the letters it has, with their counts.
    fn category_letters(&mut self, cat: u64, plat: usize, label: &str, pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let filter = with_hw(format!("zxProdCategory={cat}"), Some(plat));
        let first = self.prod_page(&filter, 0, false, label, pg)?;
        let letter = |l: Letter, info: String| (l.name(), open(NodeKind::Letter { cat, letter: l }, info));
        if first.total > LETTERS_OVER {
            return Ok(Letter::all().into_iter().map(|l| letter(l, String::new())).collect());
        }
        let prods = self.all_prods(&filter, label, Some(first), pg)?;
        Ok(Letter::all()
            .into_iter()
            .filter_map(|l| {
                let n = prods.iter().filter(|p| letter_of(&p.title) == l).count();
                (n > 0).then(|| letter(l, thousands(n as u64)))
            })
            .collect())
    }

    /// Letter `letter` of top category `cat` of platform `plat`: its programs.
    fn platform_letter(&mut self, cat: u64, letter: Letter, plat: usize, label: &str, pg: &ProgressCtx) -> Result<Vec<Prod>, String> {
        let filter = with_hw(format!("zxProdCategory={cat}"), Some(plat));
        if self.count(&filter, label, pg)? > LETTERS_OVER {
            return self.letter_prods(&filter, letter, label, pg);
        }
        let all = self.all_prods(&filter, label, None, pg)?;
        Ok(all.into_iter().filter(|p| letter_of(&p.title) == letter).collect())
    }

    /// Program folders as the dump names them: `Title (year)(credits)` (the
    /// names asked for those not known yet).
    fn program_rows(&mut self, prods: &[Prod], pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let mut groups = Vec::new();
        let mut authors = Vec::new();
        for p in prods {
            if p.group_ids.is_empty() && p.publisher_ids.is_empty() {
                authors.extend_from_slice(&p.author_ids);
            } else {
                groups.extend_from_slice(platform::credit_ids(p));
            }
        }
        self.resolve(&groups, true, pg)?;
        self.resolve(&authors, false, pg)?;
        Ok(prods
            .iter()
            .map(|p| (platform::program_name(p, &self.names_of(platform::credit_ids(p))), open(NodeKind::Program(p.id), String::new())))
            .collect())
    }

    /// The files of all releases of program `id` (on platform `plat`), as the
    /// dump has them: the zips' contents (their folders flattened, a zip in a
    /// zip a folder of its name), the images named `version(lang)(hardware)(Tape
    /// 1 of 2)[flag year credits].ext`, texts and pictures left out, as in the
    /// dump. A release with other files (loaders, data, Hobeta files, folders)
    /// is a folder of that name holding its files as they are: they need each
    /// other by name. Releases that cannot be downloaded (sold, no file) are left out.
    fn program_files(&mut self, id: u64, plat: Option<usize>, pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let rels = self.releases_of(id, pg)?;
        let p = self.prods.get(&id).cloned().ok_or("Program not read: go up and open it again")?;
        let credits: Vec<u64> = rels.iter().flat_map(platform::release_credit_ids).collect();
        self.resolve(&credits, true, pg)?;
        let codes = plat.and_then(|i| PLATFORMS.get(i)).map_or(&[][..], |p| p.codes);
        let mut parts = Vec::new();
        let mut targets = Vec::new();
        for r in rels.iter().filter(|r| !p.paid() && r.file.is_some()) {
            let (files, _) = root_files(r);
            let mut flat = Vec::new();
            let mut zips = Vec::new();
            flatten(&[], &files, &mut flat, &mut zips);
            flat.retain(|(_, n)| !platform::is_doc(&n.name));
            let credit = self.names_of(&platform::release_credit_ids(r));
            // Loaders, data, files in folders: the files need each other by
            // name, so the release stays a folder of its own names.
            let mixed = flat.iter().any(|(path, n)| path.len() > 1 || !platform::is_image(&n.name));
            if mixed {
                parts.push(platform::file_parts(&p, r, &credit, codes, "", 0, 1));
                targets.push(RowTarget::Open(NodeKind::Release(r.id)));
                continue;
            }
            // A zip in the release: a folder of its own name.
            for (name, path) in zips {
                let stem = match name.rsplit_once('.') {
                    Some((s, _)) if !s.is_empty() && zxsn_core::zip::is_zip_name(&name) => s,
                    _ => &name,
                };
                parts.push(platform::Parts {
                    head: platform::dump_safe(stem),
                    ext: platform::ext_of(&name),
                    title: p.title.trim().to_string(),
                    ..platform::Parts::default()
                });
                targets.push(RowTarget::Open(NodeKind::Folder { release: r.id, path }));
            }
            // The images, numbered within their kind (`Tape 1 of 2`).
            for (path, n) in &flat {
                let kind = platform::kind_of(&n.name);
                let of: Vec<&String> = flat.iter().filter(|(_, m)| platform::kind_of(&m.name) == kind).map(|(_, m)| &m.name).collect();
                let i = of.iter().position(|m| *m == &n.name).unwrap_or(0);
                parts.push(platform::file_parts(&p, r, &credit, codes, &n.name, i, of.len()));
                targets.push(RowTarget::File { release: r.id, path: path.clone(), size: (n.size > 0).then_some(n.size) });
            }
        }
        // Folders first, as elsewhere in the panel.
        let names = platform::unique_names(&parts);
        let mut rows: Vec<(String, Row)> = names.into_iter().zip(targets).map(|(n, target)| (n, Row { target, info: String::new(), order: 0 })).collect();
        rows.sort_by_key(|(_, r)| !r.is_dir());
        Ok(rows)
    }

    /// The rows of the folder at the end of `path` (the root when empty), `..` first.
    pub fn list(&mut self, path: &[Node], pg: &ProgressCtx) -> Result<Vec<Item>, String> {
        let mut items = vec![Item { name: "..".into(), kind: ItemKind::Parent }];
        if vtrd::is_vtrd(path) {
            items.extend(named(self.vtrd_list(path, pg)?));
            return Ok(items);
        }
        if zxdb::is_zxdb(path) {
            items.extend(named(self.zxdb_list(path, pg)?));
            return Ok(items);
        }
        if tosec::is_tosec(path) {
            items.extend(named(self.tosec_list(path, pg)?));
            return Ok(items);
        }
        if zxaaa::is_zxaaa(path) {
            items.extend(named(self.zxaaa_list(path, pg)?));
            return Ok(items);
        }
        if qldist::is_qldist(path) {
            items.extend(named(self.qldist_list(path, pg)?));
            return Ok(items);
        }
        let plat = platform_of(path);
        let Some(node) = path.last() else {
            items.extend(named(self.root_rows()));
            return Ok(items);
        };
        let label = |path: &[Node]| path.iter().skip(1).map(|n| n.name.as_str()).collect::<Vec<_>>().join("/");
        let rows = match (&node.kind, plat) {
            (NodeKind::Platform(i), _) => self.platform_rows(*i, &node.name, pg)?,
            (NodeKind::Category(id), Some(pl)) => self.category_letters(*id, pl, &label(path), pg)?,
            (NodeKind::Letter { cat, letter }, Some(pl)) => {
                let prods = self.platform_letter(*cat, *letter, pl, &label(path), pg)?;
                self.program_rows(&prods, pg)?
            }
            (NodeKind::Category(_) | NodeKind::Letter { .. }, None) => return Err("Open a platform first".into()),
            // Under a platform: its programs; at the root: all of them.
            (NodeKind::Search(text), _) => {
                let filter = with_hw(format!("zxProdSearch={}", api::encode(text)), plat);
                let prods = self.all_prods(&filter, &node.name, None, pg)?;
                self.program_rows(&prods, pg)?
            }
            (NodeKind::Program(id), _) => self.program_files(*id, plat, pg)?,
            (NodeKind::Release(id), _) => {
                let r = self.release(*id)?;
                let (files, _) = root_files(r);
                file_rows(r.id, &[], &files)
            }
            (NodeKind::Folder { release, path: inner }, _) => {
                let r = self.release(*release)?;
                let (files, _) = root_files(r);
                let node = walk(&files, inner).ok_or("No such folder in the release")?;
                file_rows(r.id, inner, &node.children)
            }
            (NodeKind::Vtrd(_) | NodeKind::Zxdb(_) | NodeKind::Tosec(_) | NodeKind::Zxaaa(_) | NodeKind::QlDist(_), _) => Vec::new(),
        };
        items.extend(named(rows));
        Ok(items)
    }

    // ------------------------------------------------------------ files

    /// The cache key of release `r`'s file.
    fn file_key(r: &Release) -> String {
        format!("dl/{}/{}", r.id, pc_safe(if r.file_name.is_empty() { "release" } else { &r.file_name }))
    }

    /// Release `r`'s file on disk: from the cache, or downloaded now when `fetch`.
    fn release_file(&self, r: &Release, fetch: bool, pg: &ProgressCtx) -> Result<Option<PathBuf>, String> {
        if self.paid(r) {
            return Err(PAID.into());
        }
        let url = r.file.as_deref().ok_or(NO_FILE)?;
        let key = ZxArt::file_key(r);
        if let Some(p) = self.cache.get(&key) {
            return Ok(Some(p));
        }
        if !fetch {
            return Ok(None);
        }
        let size = r.structure.first().map_or(0, |n| n.size);
        // F3, Enter: a stage of its own (F5 started one for all its releases).
        // A copy of folders: the window counts programs, the bytes go on adding up.
        if !self.batch {
            if pg.progress().title != "Download" {
                pg.start("Download", SITE, "", 1, size);
            }
            pg.file(&r.file_name, size);
        }
        let data = net::get_retrying(&self.fetch, url, MAX_FILE, pg).map_err(|e| match e {
            NetError::Status(404 | 403 | 410) => format!("{}{NOT_OFFERED}", r.file_name),
            e => e.to_string(),
        })?;
        let p = self.put(&key, &data).map_err(|e| format!("Cannot keep {}: {e}", r.file_name))?;
        Ok(Some(p))
    }

    /// The bytes of the file at `path` of release `r` (the whole download when
    /// it is no zip); `None` when it is not downloaded and `fetch` is off.
    fn file_bytes(&self, r: &Release, path: &[String], fetch: bool, pg: &ProgressCtx) -> Result<Option<Vec<u8>>, String> {
        let Some(file) = self.release_file(r, fetch, pg)? else { return Ok(None) };
        let (files, zip) = root_files(r);
        if !zip {
            let len = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
            if len > MAX_FILE {
                return Err("The file is too large".into());
            }
            return fs::read(&file).map(Some).map_err(|e| format!("Cannot read {}: {e}", file.display()));
        }
        let shown = path.join("/");
        let mut z = open_zip(&file)?;
        let mut prefix = String::new();
        let mut nodes: &[FileNode] = &files;
        for (i, name) in path.iter().enumerate() {
            let node = nodes.iter().find(|n| &n.name == name).ok_or_else(|| format!("{shown}: not in the release"))?;
            let full = format!("{prefix}{name}");
            if i + 1 == path.len() {
                let Some(idx) = zip_index(&z, &full, Some(node.size)).or_else(|| cut_name_index(&z, &full, node.size)) else {
                    // The site lists a folder of the archive as a file (BaSoko's `UserLvls/`),
                    // or a name with a `/` as an empty folder (QL zips' markers:
                    // `** CUQ 34 SEP/OCT'91 **` comes as the folder `** CUQ 34 SEP`).
                    let under = format!("{}/", full.to_lowercase());
                    let folder = z.entries.iter().any(|e| {
                        entry_names(e).any(|n| (e.is_dir && n.trim_end_matches(['/', '\\']).eq_ignore_ascii_case(&full)) || n.replace('\\', "/").to_lowercase().starts_with(&under))
                    });
                    if folder {
                        return Err(format!("{shown}{ARCHIVE_FOLDER}"));
                    }
                    // An empty file the site names but the archive does not hold so:
                    // QL zips' markers named with a `/` (`** CUQ 34 SEP/OCT'91 **`, 0
                    // bytes), which the site cuts there. Written empty.
                    if node.size == 0 {
                        return Ok(Some(Vec::new()));
                    }
                    return Err(format!("{shown}{NOT_IN_ARCHIVE}"));
                };
                let last = |s: &str| s.rsplit('/').next().unwrap_or("").to_string();
                if let Some(e) = z.entries.get(idx) {
                    if !entry_names(e).any(|n| n.eq_ignore_ascii_case(&full) || last(&n).eq_ignore_ascii_case(name)) {
                        *self.renamed.lock().unwrap_or_else(|e| e.into_inner()) = Some(last(&e.name));
                    }
                }
                // A file the archive holds badly (size or CRC wrong, the data whole)
                // is kept, as 7-Zip does; the copy names it.
                let (data, bad) = z.read_entry_lenient(idx, MAX_FILE).map_err(|e| format!("{shown}: {e}"))?;
                if bad {
                    self.damaged.lock().unwrap_or_else(|e| e.into_inner()).push(shown);
                }
                return Ok(Some(data));
            }
            if node.is_zip() {
                // A zip in the zip: unpacked into the cache once (named by its
                // whole path in the release), then read as an archive.
                let key = format!("nest/{}/{}.zip", r.id, hash(&path[..=i].join("/")));
                let inner = match self.cache.get(&key) {
                    Some(p) => p,
                    None => {
                        let idx = zip_index(&z, &full, Some(node.size)).ok_or_else(|| format!("{shown}{NOT_IN_ARCHIVE}"))?;
                        let data = z.read_entry_max(idx, MAX_FILE).map_err(|e| format!("{shown}: {e}"))?;
                        self.put(&key, &data).map_err(|e| format!("Cannot keep {name}: {e}"))?
                    }
                };
                z = open_zip(&inner)?;
                prefix.clear();
            } else {
                prefix = format!("{full}/");
            }
            nodes = &node.children;
        }
        Err(format!("{shown}: not a file"))
    }
}

/// The window's file line while a program's releases are asked of the site.
const ASKING: &str = "(asking zxart.ee for its files)";

/// True if `f` on the PC is a whole download, the same check for every
/// catalogue: a file with data, of `size` when the list gives it (0: not given),
/// else, a zip, one whose end (its list of files) is there: a download cut short
/// is no zip.
pub(super) fn whole_at(f: &Path, size: u64) -> bool {
    let Ok(m) = fs::metadata(f) else { return false };
    if !m.is_file() || m.len() == 0 {
        return false;
    }
    if size > 0 && size < SITE_SIZE_CAP {
        return m.len() == size;
    }
    let zip = f.file_name().is_some_and(|n| zxsn_core::zip::is_zip_name(&n.to_string_lossy()));
    !zip || ZipArchive::open(f).is_ok()
}

/// Writes `data` to `f` whole or not at all: to `f.sn-part` first, then renamed,
/// so a copy stopped (or sn closed) midway leaves no file cut short.
pub(super) fn write_whole(f: &Path, data: &[u8]) -> Result<(), String> {
    let mut part = f.as_os_str().to_owned();
    part.push(".sn-part");
    let part = PathBuf::from(part);
    fs::write(&part, data).and_then(|()| fs::rename(&part, f)).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("Cannot write {}: {e}", f.display())
    })
}

fn open_zip(p: &Path) -> Result<ZipArchive, String> {
    ZipArchive::open(p).map_err(|e| format!("Cannot read the release file: {e}"))
}

/// The names of entry `e`: as sn reads it (CP866) and as zxart.ee lists it (CP437:
/// `êßΓ«α¿n` for `История`), when it does not say it is UTF-8.
fn entry_names(e: &zxsn_core::zip::ZipEntry) -> impl Iterator<Item = String> {
    std::iter::once(e.name.clone()).chain(e.name_cp437()).chain(e.name_cp850())
}

/// The site cuts long names (at about 100 characters: `...Desprotegido por The soft`
/// for `...The software advanced stealers.tzx`): the only entry whose last name
/// starts with `name`'s (a long one) and has its `size`.
fn cut_name_index(z: &ZipArchive, name: &str, size: u64) -> Option<usize> {
    let last = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let want = last(name);
    if want.chars().count() < CUT_NAMES_FROM {
        return None;
    }
    let mut same = z.entries.iter().filter(|e| !e.is_dir && (size == 0 || e.size == size) && entry_names(e).any(|n| last(&n).starts_with(&want)));
    match (same.next(), same.next()) {
        (Some(e), None) => Some(e.index),
        _ => None,
    }
}

/// Names the site lists this long may be cut short (see [`cut_name_index`]).
const CUT_NAMES_FROM: usize = 80;

/// The entry `name` of `z`: by its name, else in any case, else the only one
/// with that last name (and `size`); its name read either way ([`entry_names`]).
fn zip_index(z: &ZipArchive, name: &str, size: Option<u64>) -> Option<usize> {
    let files = || z.entries.iter().filter(|e| !e.is_dir);
    if let Some(e) = files().find(|e| entry_names(e).any(|n| n == name)) {
        return Some(e.index);
    }
    let lower = name.to_lowercase();
    if let Some(e) = files().find(|e| entry_names(e).any(|n| n.to_lowercase() == lower)) {
        return Some(e.index);
    }
    let last = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let want = last(name);
    let mut same = files().filter(|e| entry_names(e).any(|n| last(&n) == want) && size.is_none_or(|s| s == 0 || e.size == s));
    match (same.next(), same.next()) {
        (Some(e), None) => Some(e.index),
        _ => None,
    }
}

/// A short stable hash of `s` (FNV-1a), for cache names.
fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The categories as a tree: the roots are those no other one lists.
fn build_tree(list: Vec<Category>) -> Tree {
    let children: BTreeSet<u64> = list.iter().flat_map(|c| c.children.iter().copied()).collect();
    let roots = list.iter().filter(|c| !children.contains(&c.id)).map(|c| c.id).collect();
    let by_id = list.into_iter().map(|c| (c.id, c)).collect();
    Tree { by_id, roots }
}

fn open(kind: NodeKind, info: String) -> Row {
    Row { target: RowTarget::Open(kind), info, order: 0 }
}

/// Rows with their names: blank names get one, a repeated name a number (`Title [2]`).
fn named(rows: Vec<(String, Row)>) -> Vec<Item> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    rows.into_iter()
        .enumerate()
        .map(|(order, (name, mut row))| {
            row.order = order;
            let base = if name.trim().is_empty() { "(untitled)".to_string() } else { name };
            let n = seen.entry(base.to_lowercase()).or_insert(0);
            *n += 1;
            let name = if *n == 1 { base } else { format!("{base} [{n}]") };
            Item { name, kind: ItemKind::ZxArt(Box::new(row)) }
        })
        .collect()
}

/// A release's row name: its title and version.
fn release_name(r: &Release) -> String {
    match r.version.trim() {
        "" => r.title.clone(),
        v => format!("{} ({v})", r.title),
    }
}

/// Short names of the hardware the site lists.
fn hardware_name(h: &str) -> String {
    match h.to_ascii_lowercase().as_str() {
        "zx16" => "16K".into(),
        "zx48" => "48K".into(),
        "zx128" => "128K".into(),
        "zx+2" => "+2".into(),
        "zx+2b" => "+2B".into(),
        "zx+3" => "+3".into(),
        "pentagon128" => "Pent128".into(),
        "pentagon512" => "Pent512".into(),
        "pentagon1024" => "Pent1024".into(),
        "scorpion" => "Scorpion".into(),
        "tsconf" => "TSConf".into(),
        "zxnext" => "Next".into(),
        "samcoupe" => "SAM".into(),
        _ => h.to_string(),
    }
}

/// The files of release `r` as the panel shows them, and whether they are
/// the contents of its zip: a zip's entries, else the file itself.
fn root_files(r: &Release) -> (Vec<FileNode>, bool) {
    match r.structure.as_slice() {
        [top] if top.is_zip() && !top.children.is_empty() => (top.children.clone(), true),
        list if r.file.is_none() && list.is_empty() => (Vec::new(), false),
        list => {
            let name = if r.file_name.is_empty() { list.first().map(|n| n.name.clone()).unwrap_or_default() } else { r.file_name.clone() };
            let size = list.first().map_or(0, |n| n.size);
            (vec![FileNode { name, size, kind: "file".into(), children: Vec::new() }], false)
        }
    }
}

/// The node at `path` below `nodes`.
fn walk<'a>(nodes: &'a [FileNode], path: &[String]) -> Option<&'a FileNode> {
    let (first, rest) = path.split_first()?;
    let n = nodes.iter().find(|n| &n.name == first)?;
    if rest.is_empty() {
        Some(n)
    } else {
        walk(&n.children, rest)
    }
}

/// The files below `nodes` (at `at` in release `release`) into `flat` with
/// their paths, folders looked into; a zip in it goes to `zips` (its name and path).
fn flatten(at: &[String], nodes: &[FileNode], flat: &mut Vec<(Vec<String>, FileNode)>, zips: &mut Vec<(String, Vec<String>)>) {
    for n in nodes {
        let mut path = at.to_vec();
        path.push(n.name.clone());
        if n.is_folder() && n.is_zip() {
            zips.push((n.name.clone(), path));
        } else if n.is_folder() {
            flatten(&path, &n.children, flat, zips);
        } else {
            flat.push((path, n.clone()));
        }
    }
}

/// Rows of `nodes` (in folder `at` of release `release`): folders first.
fn file_rows(release: u64, at: &[String], nodes: &[FileNode]) -> Vec<(String, Row)> {
    let path = |n: &FileNode| {
        let mut p = at.to_vec();
        p.push(n.name.clone());
        p
    };
    let folders = nodes.iter().filter(|n| n.is_folder()).map(|n| (n.name.clone(), open(NodeKind::Folder { release, path: path(n) }, String::new())));
    let files = nodes.iter().filter(|n| !n.is_folder()).map(|n| {
        let size = (n.size > 0).then_some(n.size);
        (n.name.clone(), Row { target: RowTarget::File { release, path: path(n), size }, info: String::new(), order: 0 })
    });
    folders.chain(files).collect()
}

/// Windows device names: no file may be called so.
const DEVICES: [&str; 35] = [
    "con", "prn", "aux", "nul", "com0", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt0",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "com\u{b9}", "com\u{b2}", "com\u{b3}",
    "lpt\u{b9}", "lpt\u{b2}", "lpt\u{b3}", "conin$", "conout$", "clock$", "config$", "keybd$",
];
/// Longest PC name made, in UTF-8 bytes (file systems count bytes or UTF-16 units).
const MAX_NAME_BYTES: usize = 200;

/// `name` as a PC file name: characters no system takes become `_`, no
/// trailing dots or spaces, no device names, at most [`MAX_NAME_BYTES`] bytes.
pub fn pc_safe(name: &str) -> String {
    let mut s: String =
        name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    // Cut at a character boundary, a short extension kept.
    if s.len() > MAX_NAME_BYTES {
        let ext = s.rfind('.').map(|i| s[i..].to_string()).filter(|e| e.len() <= 16).unwrap_or_default();
        let mut end = MAX_NAME_BYTES - ext.len();
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s = format!("{}{ext}", &s[..end]);
    }
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    let s = s.trim_start().to_string();
    if s.is_empty() || s.chars().all(|c| c == '.') {
        return "_".into();
    }
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_lowercase();
    if DEVICES.contains(&stem.as_str()) {
        let (a, b) = s.split_at(s.find('.').unwrap_or(s.len()));
        return format!("{a}_{b}");
    }
    s
}

// ---------------------------------------------------------------- the panel

/// The PC folder a panel goes back to (and is saved as): the one it showed
/// before the catalogue.
fn home_of(p: &Panel) -> PathBuf {
    match &p.source {
        PanelSource::ZxArt { home, .. } => home.clone(),
        _ => p.pc_dir(),
    }
}

/// True if the active panel's commands may ask zxart.ee (they run as long operations).
pub fn busy(app: &App) -> bool {
    let p = app.active();
    matches!(p.source, PanelSource::ZxArt { .. }) || p.zx_return.is_some()
}

/// Panel `side` shows the folder at the end of `path`, the cursor on `select`.
/// A list cut short says so in the status line (`Showing N of M`).
pub fn show(app: &mut App, side: Side, path: Vec<Node>, select: Option<&str>) -> AppResult {
    sync(app);
    let home = home_of(app.panel(side));
    let pg = app.progress.clone();
    app.zxart.note = None;
    let items = app.zxart.list(&path, &pg)?;
    app.panel_mut(side).open_zxart(home, path, items, select);
    match app.zxart.note.take() {
        Some(n) => Err(n),
        None => Ok(()),
    }
}

/// The cache files the panels show now (copies opened from it, and those
/// they were opened from): never evicted.
pub fn sync(app: &mut App) {
    let mut used = Vec::new();
    for p in [&app.left, &app.right] {
        let mut r = p.zx_return.as_ref();
        while let Some(x) = r {
            used.push(x.inner.clone());
            r = x.sd.as_ref().and_then(|s| s.outer.as_deref());
        }
    }
    app.zxart.in_use = used;
}

/// True if panel `p` shows an image from the cache (read-only: changes go nowhere).
pub fn cache_copy(p: &Panel) -> bool {
    p.zx_return.is_some()
}

/// Extensions of the files Enter tries to open as images (others are not downloaded).
const IMAGE_EXTS: &[&str] = &[
    "trd", "scl", "fdi", "fdd", "tap", "tzx", "dsk", "d80", "d40", "mbd", "mbh", "mgt", "sad", "img", "mdv", "win", "nex",
    "mdr", "spg", "rom", "dck", "p", "z81", "o", "opd", "kdi", "gz", "z80", "sna", "snx", "szx", "udi", "td0", "hdf", "pzx", "csw", "wav", "sp", "slt",
];

fn image_ext(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| IMAGE_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The drive menu's `zxart.ee`: panel `side` shows the catalogue (a panel on it stays).
/// The lists read are forgotten (as by Ctrl+R): the site is asked again; a panel on it
/// stays in its folder, read again.
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    app.zxart.forget_zxart();
    reopen(app, side, Vec::new(), |p| !vtrd::is_vtrd(p) && !zxdb::is_zxdb(p) && !tosec::is_tosec(p) && !zxaaa::is_zxaaa(p) && !qldist::is_qldist(p))
}

/// Panel `side` on the catalogue `on` tells: its folder read again (the cursor kept); else
/// the catalogue's `root`.
fn reopen(app: &mut App, side: Side, root: Vec<Node>, on: impl Fn(&[Node]) -> bool) -> AppResult {
    match &app.panel(side).source {
        PanelSource::ZxArt { path, .. } if on(path) => {
            let path = path.clone();
            let name = app.panel(side).current().map(|i| i.name.clone());
            show(app, side, path, name.as_deref())
        }
        _ => show(app, side, root, None),
    }
}

/// Alt+F7 on the panel: the programs whose title matches `text`.
pub fn search(app: &mut App, text: &str) -> AppResult {
    if active_path(app).is_some_and(|(_, p)| vtrd::is_vtrd(&p)) {
        return vtrd::search(app, text);
    }
    if active_path(app).is_some_and(|(_, p)| zxdb::is_zxdb(&p)) {
        return zxdb::search(app, text);
    }
    if active_path(app).is_some_and(|(_, p)| tosec::is_tosec(&p)) {
        return tosec::search(app, text);
    }
    if active_path(app).is_some_and(|(_, p)| zxaaa::is_zxaaa(&p)) {
        return zxaaa::search(app, text);
    }
    if active_path(app).is_some_and(|(_, p)| qldist::is_qldist(&p)) {
        return qldist::search(app, text);
    }
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let node = Node { kind: NodeKind::Search(text.to_string()), name: format!("Search {text}") };
    // Under a platform: its programs only, the search a folder of the platform.
    let mut path: Vec<Node> = match active_path(app) {
        Some((_, p)) if platform_of(&p).is_some() => p.into_iter().take(1).collect(),
        _ => Vec::new(),
    };
    path.push(node);
    show(app, app.focus, path, None)
}

/// Ctrl+R: the folder asked for again; the lists of the site the panel is on are forgotten,
/// the other sites' kept.
pub fn reread(app: &mut App) -> AppResult {
    let PanelSource::ZxArt { path, .. } = &app.active().source else { return Ok(()) };
    let path = path.clone();
    if zxdb::is_zxdb(&path) {
        return zxdb::reread(app, path);
    }
    if tosec::is_tosec(&path) {
        return tosec::reread(app, path);
    }
    if qldist::is_qldist(&path) {
        return qldist::reread(app, path);
    }
    let name = app.active().current().map(|i| i.name.clone());
    if vtrd::is_vtrd(&path) {
        app.zxart.vtrd = vtrd::State::default();
    } else if zxaaa::is_zxaaa(&path) {
        app.zxart.zxaaa = zxaaa::State::default();
    } else {
        app.zxart.forget_zxart();
    }
    show(app, app.focus, path, name.as_deref())
}

/// The path of the active panel when it shows the catalogue.
fn active_path(app: &App) -> Option<(PathBuf, Vec<Node>)> {
    match &app.active().source {
        PanelSource::ZxArt { home, path } => Some((home.clone(), path.clone())),
        _ => None,
    }
}

/// Enter on `item` of the active panel: a folder opens, `..` goes up (at
/// the top: back to the PC folder), an image file opens from the cache.
pub fn enter(app: &mut App, item: &Item) -> AppResult {
    let Some((home, mut path)) = active_path(app) else { return Ok(()) };
    if vtrd::is_vtrd(&path) {
        return vtrd::enter(app, item, home, path);
    }
    if zxdb::is_zxdb(&path) {
        return zxdb::enter(app, item, home, path);
    }
    if tosec::is_tosec(&path) {
        return tosec::enter(app, item, home, path);
    }
    if zxaaa::is_zxaaa(&path) {
        return zxaaa::enter(app, item, home, path);
    }
    if qldist::is_qldist(&path) {
        return qldist::enter(app, item, home, path);
    }
    let side = app.focus;
    match &item.kind {
        ItemKind::Parent => match path.pop() {
            None => app.active_mut().open_dir(home, None),
            Some(n) => show(app, side, path, Some(&n.name)),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(kind) => {
                path.push(Node { kind: kind.clone(), name: item.name.clone() });
                show(app, side, path, None)
            }
            RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => Ok(()),
            RowTarget::File { release, path: inner, size } => {
                // A zip or an SD image opens read-only (a copy in the cache), of
                // any size the copy takes.
                let container = zxsn_core::zip::is_zip_name(&item.name) || zxsn_core::sd::is_sd_name(&item.name);
                // Not an image (by its name, or too large): Enter does nothing, as
                // on a PC file, and nothing is downloaded.
                if !container && (size.is_some_and(|s| s > MAX_IMAGE_BYTES) || !image_ext(&item.name)) {
                    return Ok(());
                }
                sync(app);
                let ext = item.name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
                let key = format!("open/{}/{}", release, pc_safe(&item.name));
                // Opened before: that copy (never written over).
                let file = match app.zxart.cache.get(&key) {
                    Some(file) => file,
                    None => {
                        let pg = app.progress.clone();
                        let r = app.zxart.release(*release)?.clone();
                        let Some(data) = app.zxart.file_bytes(&r, inner, true, &pg)? else { return Ok(()) };
                        // No image: not kept, Enter does nothing.
                        if !container && (data.len() as u64 > MAX_IMAGE_BYTES || Image::from_bytes(data.clone(), &ext).is_err()) {
                            return Ok(());
                        }
                        app.zxart.put(&key, &data).map_err(|e| format!("Cannot keep {}: {e}", item.name))?
                    }
                };
                let back = ZxReturn { home, path, select: item.name.clone(), inner: file.clone(), sd: None };
                open_copy(app.active_mut(), file, &item.name, back)?;
                sync(app);
                Ok(())
            }
        },
        _ => Ok(()),
    }
}

/// Panel `p` shows the copy `file` (named `name` where it came from) with
/// the way back `back`: a zip (by its bytes) as an archive, an SD image as
/// one, else as an image; read-only all ways.
pub fn open_copy(p: &mut Panel, file: PathBuf, name: &str, back: ZxReturn) -> AppResult {
    if zxsn_core::zip::is_zip_file(&file) {
        p.open_zip(file, String::new(), None)?;
    } else if zxsn_core::sd::is_sd_name(name) && zxsn_core::sd::probe(&file).is_some() {
        p.open_sd(file, String::new(), None)?;
    } else {
        let img = Image::open(&file).map_err(|e| format!("Cannot open {name}: {e}"))?;
        p.open_image(ImageLoc::File(file), img);
    }
    p.zx_return = Some(back);
    Ok(())
}

/// True if `..` (`<<`) on the active panel leaves a copy from the cache: at
/// the top of the copy itself (not of a folder or image inside it).
pub fn at_copy_top(p: &Panel) -> bool {
    let Some(r) = &p.zx_return else { return false };
    match &p.source {
        PanelSource::Image { loc: ImageLoc::File(f), img } => *f == r.inner && img.dir_path().is_empty(),
        PanelSource::Zip { zip, dir } => *zip == r.inner && dir.is_empty(),
        PanelSource::Sd { img, dir, .. } => *img == r.inner && dir.is_empty(),
        _ => false,
    }
}

/// Enter on file `name` in folder `dir` of SD image `img` (panel `p`): an SD
/// image or zip in it opens read-only from a copy in the cache; `Ok(false)`
/// when it is neither.
pub fn enter_sd_file(app: &mut App, img: &Path, dir: &str, name: &str) -> Result<bool, String> {
    let (sd_name, zip_name) = (zxsn_core::sd::is_sd_name(name), zxsn_core::zip::is_zip_name(name));
    if !sd_name && !zip_name {
        return Ok(false);
    }
    let path = format!("{dir}{name}");
    // The copy is named by the image as it is now: a changed image, a new copy.
    let stamp = zxsn_core::sd::stamp(img).map(|s| format!("{s:?}")).unwrap_or_default();
    let key = format!("sd/{}/{}", hash(&format!("{}|{path}|{stamp}", img.display())), pc_safe(name));
    sync(app);
    let file = match app.zxart.cache.get(&key) {
        Some(f) => f,
        None => {
            let data = zxsn_core::sd::read_file(img, &path, MAX_FILE).map_err(|e| format!("Cannot read {name}: {e}"))?;
            app.zxart.put(&key, &data).map_err(|e| format!("Cannot keep {name}: {e}"))?
        }
    };
    // An `.img` that is a Spectrum image (no FAT in it) opens in place as before.
    if !zxsn_core::zip::is_zip_file(&file) && zxsn_core::sd::probe(&file).is_none() {
        return Ok(false);
    }
    let p = app.active_mut();
    let outer = p.zx_return.take().map(Box::new);
    let home = outer.as_ref().map_or_else(|| p.pc_dir(), |o| o.home.clone());
    let sd = Some(SdBack { img: img.to_path_buf(), dir: dir.to_string(), outer: outer.clone() });
    let back = ZxReturn { home, path: Vec::new(), select: name.to_string(), inner: file.clone(), sd };
    let r = open_copy(p, file, name, back);
    if r.is_err() {
        p.zx_return = outer.map(|b| *b);
    }
    sync(app);
    r.map(|()| true)
}

/// `<<` / `..` at the top of a copy from the cache: back where it came from.
pub fn back(app: &mut App) -> AppResult {
    let Some(r) = app.active().zx_return.clone() else { return Ok(()) };
    if let Some(sd) = r.sd {
        let p = app.active_mut();
        let res = p.open_sd_or_leave(sd.img.clone(), sd.dir, Some(&r.select));
        if matches!(p.source, PanelSource::Sd { ref img, .. } if *img == sd.img) {
            p.zx_return = sd.outer.map(|b| *b);
        }
        sync(app);
        return res;
    }
    let pg = app.progress.clone();
    match app.zxart.list(&r.path, &pg) {
        Ok(items) => {
            app.active_mut().open_zxart(r.home, r.path, items, Some(&r.select));
            sync(app);
            Ok(())
        }
        Err(e) => {
            app.active_mut().open_dir(r.home, None)?;
            Err(e)
        }
    }
}

/// The file row `item` of the active panel for the viewer: its name and data,
/// downloaded when `fetch` (else only from the cache, `None` if not there).
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    if matches!(row.target, RowTarget::Vtrd(_)) {
        return vtrd::file_data(app, item, fetch);
    }
    if matches!(row.target, RowTarget::Zxdb(_)) {
        return zxdb::file_data(app, item, fetch);
    }
    if matches!(row.target, RowTarget::Tosec(_)) {
        return tosec::file_data(app, item, fetch);
    }
    if matches!(row.target, RowTarget::Zxaaa(_)) {
        return zxaaa::file_data(app, item, fetch);
    }
    if matches!(row.target, RowTarget::QlDist(_)) {
        return qldist::file_data(app, item, fetch);
    }
    let RowTarget::File { release, path, .. } = &row.target else { return Ok(None) };
    let r = app.zxart.release(*release)?;
    let data = app.zxart.file_bytes(r, path, fetch, &app.progress)?;
    Ok(data.map(|d| (item.name.clone(), d)))
}

// ---------------------------------------------------------------- info panel

fn field(label: &str, value: &str) -> String {
    format!("{label:<8} {value}")
}

/// `text` in lines of at most `w` characters, broken at spaces.
pub fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let mut word = word.to_string();
            while word.chars().count() > w {
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                let head: String = word.chars().take(w).collect();
                word = word.chars().skip(w).collect();
                out.push(head);
            }
            if line.is_empty() {
                line = word;
            } else if line.chars().count() + 1 + word.chars().count() <= w {
                line.push(' ');
                line.push_str(&word);
            } else {
                out.push(std::mem::replace(&mut line, word));
            }
        }
        if !line.is_empty() || para.trim().is_empty() {
            out.push(line);
        }
    }
    out
}

impl ZxArt {
    fn prod_lines(&self, p: &Prod) -> Vec<String> {
        let mut out = vec![field("Program:", &p.title)];
        if let Some(y) = p.year {
            out.push(field("Year:", &y.to_string()));
        }
        let names: Vec<&str> = p.author_ids.iter().filter_map(|a| self.names.get(a).map(String::as_str)).collect();
        if !names.is_empty() {
            out.push(field("Authors:", &names.join(", ")));
        }
        if !p.categories.is_empty() {
            out.push(field("Category:", &p.categories));
        }
        if !p.legal_status.is_empty() {
            let s = if p.paid() { "sold by its publisher (no download)" } else { p.legal_status.as_str() };
            out.push(field("Status:", s));
        }
        if !p.release_ids.is_empty() {
            out.push(field("Releases:", &p.release_ids.len().to_string()));
        }
        if !p.description.is_empty() {
            out.push(String::new());
            out.extend(wrap(&p.description, WRAP));
        }
        out
    }

    fn release_lines(&self, r: &Release) -> Vec<String> {
        let mut out = vec![field("Release:", &release_name(r))];
        if let Some(p) = self.prods.get(&r.prod_id) {
            out.push(field("Program:", &p.title));
        }
        if let Some(y) = r.year {
            out.push(field("Year:", &y.to_string()));
        }
        if !r.release_type.is_empty() {
            out.push(field("Type:", &r.release_type));
        }
        if !r.formats.is_empty() {
            out.push(field("Format:", &r.formats.join(", ")));
        }
        if !r.hardware.is_empty() {
            let hw: Vec<String> = r.hardware.iter().map(|h| hardware_name(h)).collect();
            out.push(field("Hardware:", &hw.join(", ")));
        }
        if self.paid(r) {
            out.push(String::new());
            out.push(PAID.to_string());
        } else if r.file.is_none() {
            out.push(String::new());
            out.push(NO_FILE.to_string());
        } else {
            out.push(field("File:", &r.file_name));
            if let Some(n) = r.structure.first().filter(|n| n.size > 0) {
                out.push(field("Size:", &format!("{} bytes", thousands(n.size))));
            }
            let cached = self.cache.path(&ZxArt::file_key(r)).is_file();
            out.push(field("Cached:", if cached { "yes" } else { "no (F5, F3 download it)" }));
        }
        out
    }

    /// The info panel of folder `kind` named `name`.
    fn node_lines(&self, kind: Option<&NodeKind>, name: &str, plat: Option<usize>) -> Vec<String> {
        let programs = |filter: String| self.counts.get(&with_hw(filter, plat)).map(|n| field("Programs:", &thousands(*n)));
        match kind {
            None => vec![field("Site:", SITE), "ZX Spectrum software catalogue".into(), field("Platforms:", &PLATFORMS.len().to_string())],
            Some(NodeKind::Platform(i)) => {
                let mut out = vec![field("Platform:", name)];
                if let Some(p) = PLATFORMS.get(*i) {
                    out.push(field("Hardware:", &p.codes.join(", ")));
                    out.extend(platform::filter(*i).and_then(|f| self.counts.get(&f)).map(|n| field("Programs:", &thousands(*n))));
                }
                out
            }
            Some(NodeKind::Program(id)) => match self.prods.get(id) {
                Some(p) => self.prod_lines(p),
                None => vec![field("Program:", name)],
            },
            Some(NodeKind::Category(id)) => {
                let mut out = vec![field("Category:", name)];
                if let Some(c) = self.tree.as_ref().and_then(|t| t.by_id.get(id)).filter(|_| plat.is_none()) {
                    out.push(field("Sub-categories:", &c.children.len().to_string()));
                }
                out.extend(programs(format!("zxProdCategory={id}")));
                out
            }
            Some(NodeKind::Letter { .. }) => vec![field("Folder:", name), "Programs by the first letter of the title".into()],
            Some(NodeKind::Search(text)) => vec![field("Search:", text)],
            Some(NodeKind::Release(id)) => match self.releases.get(id) {
                Some(r) => self.release_lines(r),
                None => vec![field("Release:", name)],
            },
            Some(NodeKind::Vtrd(_) | NodeKind::Zxdb(_) | NodeKind::Tosec(_) | NodeKind::Zxaaa(_) | NodeKind::QlDist(_)) => Vec::new(),
            Some(NodeKind::Folder { release, .. }) => {
                let mut out = vec![field("Folder:", name), String::new()];
                if let Some(r) = self.releases.get(release) {
                    out.extend(self.release_lines(r));
                }
                out
            }
        }
    }
}

/// The info panel lines of `item` of the active panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = active_path(app) else { return Vec::new() };
    if vtrd::is_vtrd(&path) {
        return vtrd::info_lines(app, item);
    }
    if zxdb::is_zxdb(&path) {
        return zxdb::info_lines(app, item);
    }
    if tosec::is_tosec(&path) {
        return tosec::info_lines(app, item);
    }
    if zxaaa::is_zxaaa(&path) {
        return zxaaa::info_lines(app, item);
    }
    if qldist::is_qldist(&path) {
        return qldist::info_lines(app, item);
    }
    match &item.kind {
        ItemKind::Parent => {
            let last = path.last();
            z.node_lines(last.map(|n| &n.kind), last.map_or(SITE, |n| n.name.as_str()), platform_of(&path))
        }
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(kind) => z.node_lines(Some(kind), &item.name, platform_of(&path)),
            RowTarget::File { release, size, .. } => {
                let mut out = vec![field("Name:", &item.name)];
                if let Some(s) = size {
                    out.push(field("Size:", &format!("{} bytes", thousands(*s))));
                }
                out.push(String::new());
                if let Some(r) = z.releases.get(release) {
                    out.extend(z.release_lines(r));
                }
                out
            }
            RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- copy (F5)

/// A file to copy: where it goes (PC names below the target) and where it is.
#[derive(Debug, Clone)]
struct Planned {
    dest: Vec<String>,
    release: u64,
    path: Vec<String>,
    /// The size the site lists (0: not given).
    size: u64,
}

/// Every file below `nodes` (at `at` in release `release`), going to `dest`.
fn plan_files(release: u64, at: &[String], nodes: &[FileNode], dest: &[String], out: &mut Vec<Planned>) {
    for n in nodes {
        let mut path = at.to_vec();
        path.push(n.name.clone());
        let mut d = dest.to_vec();
        d.push(pc_safe(&n.name));
        if n.is_folder() {
            plan_files(release, &path, &n.children, &d, out);
        } else {
            out.push(Planned { dest: d, release, path, size: n.size });
        }
    }
}

/// F5 (or a drag) of `picks` of the catalogue panel `from` into panel `to`:
/// each release needed is downloaded once, what was chosen unpacked into a
/// staging folder of the cache and copied from there: into a PC folder as
/// it is (a program or release as a folder of its name), into an SD image
/// with its folders, into another image file by file (as PC files go).
pub fn copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, raw: bool, keep: bool) -> AppResult {
    if picks.iter().any(vtrd::is_pick) {
        return vtrd::copy(app, from, picks, to, raw, keep);
    }
    if picks.iter().any(zxdb::is_pick) {
        return zxdb::copy(app, from, picks, to, raw, keep);
    }
    if picks.iter().any(tosec::is_pick) {
        return tosec::copy(app, from, picks, to, raw, keep);
    }
    if picks.iter().any(zxaaa::is_pick) {
        return zxaaa::copy(app, from, picks, to, raw, keep);
    }
    if picks.iter().any(qldist::is_pick) {
        return qldist::copy(app, from, picks, to, raw, keep);
    }
    match &app.panel(to).source {
        PanelSource::ZxArt { .. } => return Err(READ_ONLY.into()),
        PanelSource::Zip { .. } => return Err(ops::READ_ONLY.into()),
        PanelSource::Found { .. } => return Err("Not available in find results".into()),
        _ if cache_copy(app.panel(to)) => return Err(CACHE_COPY.into()),
        _ => {}
    }
    // Folders of programs: counted, asked, then copied program by program.
    let rows = || picks.iter().filter_map(|p| match p {
        PanelPick::ZxArt { row, .. } => Some(row),
        _ => None,
    });
    if rows().any(|r| holds_programs(r)) {
        if !rows().all(|r| holds_programs(r) || matches!(r.target, RowTarget::Open(NodeKind::Program(_)))) {
            return Err("Copy folders and programs on their own, files of a program apart".into());
        }
        return confirm_copy(app, from, picks, to, keep);
    }
    let pg = app.progress.clone();
    let mut plan = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut tops: Vec<String> = Vec::new();
    // The rows that went into the plan: they lose their marks once copied.
    let mut taken: Vec<String> = Vec::new();
    for pick in picks {
        let PanelPick::ZxArt { name, row } = pick else { continue };
        let top = pc_safe(name);
        let before = plan.len();
        match &row.target {
            RowTarget::File { release, path, .. } => {
                let r = app.zxart.release(*release)?;
                if app.zxart.paid(r) || r.file.is_none() {
                    skipped.push(name.clone());
                    continue;
                }
                plan.push(Planned { dest: vec![top.clone()], release: *release, path: path.clone(), size: 0 });
            }
            RowTarget::Open(NodeKind::Folder { release, path }) => {
                let r = app.zxart.release(*release)?;
                if app.zxart.paid(r) || r.file.is_none() {
                    skipped.push(name.clone());
                    continue;
                }
                let (files, _) = root_files(r);
                if let Some(n) = walk(&files, path) {
                    plan_files(*release, path, &n.children, std::slice::from_ref(&top), &mut plan);
                }
            }
            RowTarget::Open(NodeKind::Release(id)) => {
                let r = app.zxart.release(*id)?;
                if app.zxart.paid(r) || r.file.is_none() {
                    skipped.push(name.clone());
                    continue;
                }
                let (files, _) = root_files(r);
                plan_files(*id, &[], &files, std::slice::from_ref(&top), &mut plan);
            }
            RowTarget::Open(NodeKind::Program(id)) => {
                // The program's folder as the panel shows it (the dump's layout).
                let plat = match &app.panel(from).source {
                    PanelSource::ZxArt { path, .. } => platform_of(path),
                    _ => None,
                };
                let rows = named(app.zxart.program_files(*id, plat, &pg)?);
                for it in &rows {
                    let ItemKind::ZxArt(row) = &it.kind else { continue };
                    match &row.target {
                        RowTarget::File { release, path, .. } => {
                            plan.push(Planned { dest: vec![top.clone(), pc_safe(&it.name)], release: *release, path: path.clone(), size: 0 })
                        }
                        RowTarget::Open(NodeKind::Folder { release, path }) => {
                            let r = app.zxart.release(*release)?;
                            let (files, _) = root_files(r);
                            if let Some(n) = walk(&files, path) {
                                plan_files(*release, path, &n.children, &[top.clone(), pc_safe(&it.name)], &mut plan);
                            }
                        }
                        RowTarget::Open(NodeKind::Release(rid)) => {
                            let (files, _) = root_files(app.zxart.release(*rid)?);
                            plan_files(*rid, &[], &files, &[top.clone(), pc_safe(&it.name)], &mut plan);
                        }
                        RowTarget::Open(_) | RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => {}
                    }
                }
                if plan.len() == before {
                    skipped.push(name.clone());
                }
            }
            RowTarget::Open(_) | RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => return Err("Open the category and choose programs, releases or files".into()),
        }
        if plan.len() > before {
            taken.push(name.clone());
        }
        if plan.len() > before && !tops.contains(&top) {
            tops.push(top);
        }
    }
    if plan.is_empty() {
        return Err(match skipped.len() {
            0 => "Nothing to copy".to_string(),
            1 if picks.len() == 1 => {
                let paid = picks.iter().any(|p| matches!(p, PanelPick::ZxArt { row, .. } if is_paid_row(app, row)));
                if paid { PAID.to_string() } else { NO_FILE.to_string() }
            }
            n => format!("No file to download: {n} paid or empty releases"),
        });
    }
    // The staging folder: what an earlier copy left there goes.
    sync(app);
    let stage = app.zxart.cache.stage();
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| format!("Cannot make {}: {e}", stage.display()))?;
    let releases: Vec<u64> = {
        let mut seen = BTreeSet::new();
        plan.iter().map(|p| p.release).filter(|r| seen.insert(*r)).collect()
    };
    let bytes: u64 = releases.iter().filter_map(|r| app.zxart.releases.get(r)).filter_map(|r| r.structure.first()).map(|n| n.size).sum();
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, releases.len(), bytes);
    app.zxart.take_damaged();
    let staged = match stage_files(app, &plan, &releases, &stage, &pg) {
        Ok(s) => s,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            return Err(e);
        }
    };
    let mut notes = Vec::new();
    if !skipped.is_empty() {
        notes.push(format!("Copied; not offered for download: {}", skipped.join(", ")));
    }
    let damaged = app.zxart.take_damaged();
    if !damaged.is_empty() {
        notes.push(damaged_note(&damaged));
    }
    let note = (!notes.is_empty()).then(|| notes.join("\n\n"));
    let r = deliver(app, &stage, &tops, &staged, to, raw);
    // Done with the staged files, unless a question (block size, overwrite) still needs them.
    if !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        let _ = fs::remove_dir_all(&stage);
    }
    // Copied: unmarked, as FAR does; not copied (an error, a question still open): marked.
    if !keep && r.is_ok() && !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        unmark(app, from, &taken);
    }
    r?;
    match note {
        Some(n) => Err(n),
        None => Ok(()),
    }
}

/// For each pick of a flat copy (its name) the units of the plan that are its.
type Ranges = Vec<(String, std::ops::Range<usize>)>;

/// Unmarks the rows of catalogue panel `side` named `names` (the picks a copy took whole).
pub(crate) fn unmark(app: &mut App, side: Side, names: &[String]) {
    let p = app.panel_mut(side);
    let keep: Vec<usize> = p.marked.iter().copied().filter(|&i| !p.items.get(i).is_some_and(|it| names.contains(&it.name))).collect();
    p.marked = keep.into_iter().collect();
}

// ---------------------------------------------------------------- copy of folders

/// Programs in a folder copy that the confirmation warns about (it takes long).
const MANY_PROGRAMS: u64 = 1000;

/// True for a folder row that holds programs (a platform, category, letter, search).
fn holds_programs(row: &Row) -> bool {
    matches!(row.target, RowTarget::Open(NodeKind::Platform(_) | NodeKind::Category(_) | NodeKind::Letter { .. } | NodeKind::Search(_)))
}

/// The platform the catalogue panel `side` is under.
fn panel_platform(app: &App, side: Side) -> Option<usize> {
    match &app.panel(side).source {
        PanelSource::ZxArt { path, .. } => platform_of(path),
        _ => None,
    }
}

impl ZxArt {
    /// How many programs folder `kind` (under platform `plat`) holds: the
    /// site's counts (asked with one program, kept), a small category's letter
    /// from its programs, `#` of a large one by listing it.
    fn programs_in(&mut self, kind: &NodeKind, plat: Option<usize>, pg: &ProgressCtx) -> Result<u64, String> {
        Ok(match kind {
            NodeKind::Platform(i) => self.count(&platform::filter(*i).ok_or("No such platform")?, "programs", pg)?,
            NodeKind::Category(cat) => self.count(&with_hw(format!("zxProdCategory={cat}"), plat), "programs", pg)?,
            NodeKind::Letter { cat, letter } => {
                let f = with_hw(format!("zxProdCategory={cat}"), plat);
                if self.count(&f, "programs", pg)? <= LETTERS_OVER {
                    let all = self.all_prods(&f, "programs", None, pg)?;
                    all.iter().filter(|p| letter_of(&p.title) == *letter).count() as u64
                } else {
                    match letter {
                        Letter::Char(c) => self.count(&format!("{f};zxProdFirstLetter={}", c.to_ascii_lowercase()), "programs", pg)?,
                        Letter::Digits => {
                            let mut n = 0;
                            for d in '0'..='9' {
                                n += self.count(&format!("{f};zxProdFirstLetter={d}"), "programs", pg)?;
                            }
                            n
                        }
                        Letter::Other => self.other_prods(&f, "programs", pg)?.len() as u64,
                    }
                }
            }
            NodeKind::Search(text) => self.count(&with_hw(format!("zxProdSearch={}", api::encode(text)), plat), "programs", pg)?,
            NodeKind::Program(_) => 1,
            _ => 0,
        })
    }

    /// The files of program `id` (on platform `plat`) as its folder shows them,
    /// going to `top` below the target; empty when nothing can be downloaded.
    fn program_plan(&mut self, id: u64, plat: Option<usize>, top: &[String], pg: &ProgressCtx) -> Result<Vec<Planned>, String> {
        let rows = named(self.program_files(id, plat, pg)?);
        let mut plan = Vec::new();
        for it in &rows {
            let ItemKind::ZxArt(row) = &it.kind else { continue };
            let mut dest = top.to_vec();
            dest.push(pc_safe(&it.name));
            match &row.target {
                RowTarget::File { release, path, size } => plan.push(Planned { dest, release: *release, path: path.clone(), size: size.unwrap_or(0) }),
                RowTarget::Open(NodeKind::Folder { release, path }) => {
                    let (files, _) = root_files(self.release(*release)?);
                    if let Some(n) = walk(&files, path) {
                        plan_files(*release, path, &n.children, &dest, &mut plan);
                    }
                }
                RowTarget::Open(NodeKind::Release(rid)) => {
                    let (files, _) = root_files(self.release(*rid)?);
                    plan_files(*rid, &[], &files, &dest, &mut plan);
                }
                RowTarget::Open(_) | RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => {}
            }
        }
        Ok(plan)
    }
}

/// What [`Target::write`] did with a program.
enum Written {
    /// A file at least was written.
    Copied,
    /// Nothing was missing but what the site does not give.
    There,
    /// The site gives none of its files.
    Nothing,
}

/// Where a copy of folders writes: a PC folder, or a folder of an SD image.
enum Target {
    Pc(PathBuf),
    Sd { img: PathBuf, dir: String },
}

impl Target {
    fn of(app: &App, to: Side) -> Result<Target, String> {
        match &app.panel(to).source {
            PanelSource::Pc { dir } => Ok(Target::Pc(dir.clone())),
            PanelSource::Sd { img, dir, .. } => Ok(Target::Sd { img: img.clone(), dir: dir.clone() }),
            PanelSource::ZxArt { .. } => Err(READ_ONLY.into()),
            _ => Err("Folders of zxart.ee are copied into a PC folder or an SD image".into()),
        }
    }

    /// The folder `dest` (below the target) made, with those above it.
    fn mkdir(&self, dest: &[String]) -> AppResult {
        match self {
            Target::Pc(dir) => {
                let mut f = dir.clone();
                f.extend(dest);
                fs::create_dir_all(&f).map_err(|e| format!("Cannot make {}: {e}", f.display()))
            }
            Target::Sd { img, dir } => {
                let path = format!("{dir}{}", dest.join("/"));
                let mut w = zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot write the SD image: {e}"))?;
                let r = w.mkdir_all(&path).map_err(|e| format!("Cannot write {path}: {e}"));
                let closed = w.close().map_err(|e| format!("Cannot write the SD image: {e}"));
                r.and(closed)
            }
        }
    }

    /// True if every file of `plan` is there already (of its listed size, on
    /// the PC): the program was copied before and is skipped.
    fn has(&self, plan: &[Planned]) -> bool {
        match self {
            Target::Pc(_) => plan.iter().all(|p| self.has_file(p, None)),
            Target::Sd { img, .. } => match zxsn_core::sd::SdWriter::open(img, None) {
                Ok(w) => {
                    let all = plan.iter().all(|p| self.has_file(p, Some(&w)));
                    let _ = w.close();
                    all
                }
                Err(_) => false,
            },
        }
    }

    /// True if file `p` is there already (see [`has`](Self::has)); `sd`: the open image.
    fn has_file(&self, p: &Planned, sd: Option<&zxsn_core::sd::SdWriter>) -> bool {
        match self {
            Target::Pc(dir) => {
                let mut f = dir.clone();
                f.extend(&p.dest);
                // A folder: one the site lists as a file (made as a folder).
                whole_at(&f, p.size) || f.is_dir()
            }
            Target::Sd { dir, .. } => sd.is_some_and(|w| w.exists(&format!("{dir}{}", p.dest.join("/"))).is_some()),
        }
    }

    /// Writes the files of `plan` that are not there whole (one cut short is
    /// written over); Esc stops between files. A release whose file the site does
    /// not give (404: Frogbert v11) is left out: it is never there, so the program
    /// counts as there already when nothing else was missing.
    /// `top`: the folders of `plan`'s paths that the window shows (the program's);
    /// the rest names the file.
    fn write(&self, app: &mut App, plan: &[Planned], top: usize, pg: &ProgressCtx) -> Result<Written, String> {
        let mut sd = match self {
            Target::Sd { img, .. } => Some(zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot write the SD image: {e}"))?),
            Target::Pc(_) => None,
        };
        let mut gone = BTreeSet::new();
        let mut wrote = false;
        let mut there = false;
        let r = (|| {
            for p in plan {
                if pg.cancelled() {
                    return Err(pg.cancel_message());
                }
                if gone.contains(&p.release) {
                    continue;
                }
                pg.set_item(&p.dest[top.min(p.dest.len())..].join("/"));
                if self.has_file(p, sd.as_ref()) {
                    there = true;
                    continue;
                }
                let r = app.zxart.release(p.release)?.clone();
                let data = match app.zxart.file_bytes(&r, &p.path, true, pg) {
                    Ok(d) => d.ok_or(NO_FILE)?,
                    Err(e) if e.ends_with(NOT_OFFERED) => {
                        gone.insert(p.release);
                        continue;
                    }
                    // A folder of the archive the site lists as a file: made as a folder.
                    Err(e) if e.ends_with(ARCHIVE_FOLDER) => {
                        match (self, sd.as_mut()) {
                            (Target::Pc(dir), _) => {
                                let mut f = dir.clone();
                                f.extend(&p.dest);
                                fs::create_dir_all(&f).map_err(|e| format!("Cannot make {}: {e}", f.display()))?;
                            }
                            (Target::Sd { dir, .. }, Some(w)) => {
                                let path = format!("{dir}{}", p.dest.join("/"));
                                w.mkdir_all(&path).map_err(|e| format!("Cannot write {path}: {e}"))?;
                            }
                            (Target::Sd { .. }, None) => {}
                        }
                        wrote = true;
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                // A name the site cut short: written whole, as the archive has it.
                let mut dest = p.dest.clone();
                if let (Some(whole), Some(l)) = (app.zxart.take_renamed(), dest.last_mut()) {
                    *l = pc_safe(&whole);
                }
                match (self, sd.as_mut()) {
                    (Target::Pc(dir), _) => {
                        let mut f = dir.clone();
                        f.extend(&dest);
                        if let Some(d) = f.parent() {
                            fs::create_dir_all(d).map_err(|e| format!("Cannot make {}: {e}", d.display()))?;
                        }
                        // Under a name or of a size the site gives wrong (cut short,
                        // damaged in the archive): the same file, left alone.
                        if fs::metadata(&f).is_ok_and(|m| m.len() == data.len() as u64) && fs::read(&f).is_ok_and(|d| d == data) {
                            there = true;
                            continue;
                        }
                        write_whole(&f, &data)?;
                    }
                    (Target::Sd { dir, .. }, Some(w)) => {
                        let path = format!("{dir}{}", dest.join("/"));
                        let err = |e: zxsn_core::Error| format!("Cannot write {path}: {e}");
                        if let Some((parent, _)) = path.rsplit_once('/') {
                            w.mkdir_all(parent).map_err(err)?;
                        }
                        let now = std::time::SystemTime::now();
                        match w.exists(&path) {
                            Some(false) => w.replace(&path, &data, now).map_err(err)?,
                            _ => w.write_new(&path, &data, now).map_err(err)?,
                        }
                    }
                    (Target::Sd { .. }, None) => {}
                }
                wrote = true;
            }
            Ok(())
        })();
        if let Some(w) = sd {
            let closed = w.close().map_err(|e| format!("Cannot write the SD image: {e}"));
            r?;
            closed?;
        } else {
            r?;
        }
        Ok(if wrote {
            Written::Copied
        } else if there {
            Written::There
        } else {
            Written::Nothing
        })
    }
}

/// F5 on folders of the catalogue: the programs in them are counted and a
/// copy of all of them asked for (the answer runs [`copy_all`]).
fn confirm_copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    Target::of(app, to)?;
    let plat = panel_platform(app, from);
    let pg = app.progress.clone();
    let mut n = 0;
    for pick in picks {
        if let PanelPick::ZxArt { row, .. } = pick {
            if let RowTarget::Open(kind) = &row.target {
                n += app.zxart.programs_in(kind, plat, &pg)?;
            }
        }
    }
    if n == 0 {
        return Err("Nothing to copy".into());
    }
    let mut lines = vec![format!("Copy {} programs from zxart.ee", thousands(n)), "(one download per release)?".to_string()];
    if n > MANY_PROGRAMS {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// The confirmed copy of folders `picks` of panel `from` into panel `to`: the
/// dump's layout (`Platform/Category/Letter/Title (year)(authors)/files`, from
/// the level picked), one program after another, each release downloaded once
/// (kept in the cache), its files written straight to the target. A program
/// whose files are all there already is skipped (a copy cut short goes on with
/// F5 again); sold releases and those without a file are left out and counted, a program
/// that fails is named at the end.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    if picks.iter().any(vtrd::is_pick) {
        return vtrd::copy_all(app, from, picks, to, keep);
    }
    if picks.iter().any(zxdb::is_pick) {
        return zxdb::copy_all(app, from, picks, to, keep);
    }
    if picks.iter().any(tosec::is_pick) {
        return tosec::copy_all(app, from, picks, to, keep);
    }
    if picks.iter().any(zxaaa::is_pick) {
        return zxaaa::copy_all(app, from, picks, to, keep);
    }
    if picks.iter().any(qldist::is_pick) {
        return qldist::copy_all(app, from, picks, to, keep);
    }
    let target = Target::of(app, to)?;
    let plat = panel_platform(app, from);
    let pg = app.progress.clone();
    // The total for the window (the counts are known from the question).
    let mut total = 0u64;
    let mut todo: Vec<(NodeKind, Vec<String>, Option<usize>)> = Vec::new();
    for pick in picks.iter().rev() {
        if let PanelPick::ZxArt { name, row } = pick {
            if let RowTarget::Open(kind) = &row.target {
                total += app.zxart.programs_in(kind, plat, &pg).unwrap_or(0);
                let plat = if let NodeKind::Platform(i) = kind { Some(*i) } else { plat };
                todo.push((kind.clone(), vec![pc_safe(name)], plat));
            }
        }
    }
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, total as usize, 0);
    pg.set_unit("Programs");
    pg.set_tally(&CopyDone::default().tally());
    app.zxart.batch = true;
    app.zxart.take_damaged();
    let mut done = CopyDone::default();
    let r = walk_copy(app, &target, &mut todo, &mut done, &pg);
    app.zxart.batch = false;
    // A picked folder copied whole (every program of it written, there or not offered)
    // loses its mark; one cut short or with a program that failed keeps it.
    if !keep {
        let whole: Vec<String> = picks
            .iter()
            .filter_map(|p| match p {
                PanelPick::ZxArt { name, .. } => Some(name.clone()),
                _ => None,
            })
            .filter(|n| {
                let top = pc_safe(n);
                !done.failed_tops.contains(&top) && !todo.iter().any(|t| t.1.first() == Some(&top))
            })
            .collect();
        unmark(app, from, &whole);
    }
    let _ = app.panel_mut(to).reload();
    // Nothing failed: a note of counts in the status line; else the window
    // with the programs that failed and why.
    match r {
        Err(e) => Err(format!("{e}\n\n{}", done.report())),
        Ok(()) if done.failed.is_empty() && done.damaged.is_empty() => Err(format!("Done: {}", done.counts())),
        Ok(()) => Err(done.report()),
    }
}

/// The files kept from damaged archives, a few named.
fn damaged_note(names: &[String]) -> String {
    const SHOWN: usize = 10;
    let more = if names.len() > SHOWN { format!("\nand {} more", names.len() - SHOWN) } else { String::new() };
    let list: Vec<&str> = names.iter().take(SHOWN).map(String::as_str).collect();
    format!("Damaged in the archive (size or CRC wrong), saved as unpacked: {}\n{}{more}", names.len(), list.join("\n"))
}

/// What a copy of folders did: programs copied, there already, not offered
/// for download (sold or without a file), failed (with the reason).
#[derive(Default)]
struct CopyDone {
    copied: usize,
    there: usize,
    sold: usize,
    failed: Vec<(String, String)>,
    /// The picked folders (their names at the target) a program of which failed.
    failed_tops: Vec<String>,
    /// Flat copies (vtrd.in files, ZXDB programs): units finished, in order, and the
    /// ones among them that failed.
    finished: usize,
    bad: Vec<usize>,
    /// Files kept from damaged archives (see [`damaged_note`]).
    damaged: Vec<String>,
}

impl CopyDone {
    /// Whether every unit in `range` (a picked row's) was finished and none failed.
    fn whole(&self, range: &std::ops::Range<usize>) -> bool {
        !range.is_empty() && range.end <= self.finished && !self.bad.iter().any(|b| range.contains(b))
    }

    /// The window's line while the copy runs, the same for every catalogue:
    /// copied, there already and failed so far always; not offered when some are
    /// (only sites that sell or hide files have those).
    fn tally(&self) -> String {
        let sold = if self.sold > 0 { format!(", not offered {}", self.sold) } else { String::new() };
        format!("Copied {}, there {}{sold}, failed {}", self.copied, self.there, self.failed.len())
    }

    /// One line of counts.
    fn counts(&self) -> String {
        let mut out = format!("copied {} programs", self.copied);
        if self.there > 0 {
            out.push_str(&format!(", {} there already", self.there));
        }
        if self.sold > 0 {
            out.push_str(&format!(", {} not offered for download", self.sold));
        }
        out
    }

    /// The counts, then the programs that failed (a few named, with the reason).
    fn report(&self) -> String {
        const SHOWN: usize = 10;
        let more = |n: usize| if n > SHOWN { format!("\nand {} more", n - SHOWN) } else { String::new() };
        let mut out = self.counts();
        if let Some(c) = out.get(..1) {
            out = c.to_uppercase() + &out[1..];
        }
        if !self.failed.is_empty() {
            let names: Vec<String> = self.failed.iter().take(SHOWN).map(|(n, e)| format!("{n}: {e}")).collect();
            out.push_str(&format!("\n\nFailed: {}\n{}{}", self.failed.len(), names.join("\n"), more(self.failed.len())));
        }
        if !self.damaged.is_empty() {
            out.push_str(&format!("\n\n{}", damaged_note(&self.damaged)));
        }
        out
    }
}

/// Copies what `todo` holds (folders opened in turn, depth first); `done`:
/// what was copied and left out. A program that fails is named at the end and
/// the copy goes on with the next one (a cancel stops it).
fn walk_copy(app: &mut App, target: &Target, todo: &mut Vec<(NodeKind, Vec<String>, Option<usize>)>, done: &mut CopyDone, pg: &ProgressCtx) -> AppResult {
    app.zxart.ahead.clear();
    while let Some((kind, dest, plat)) = todo.pop() {
        if pg.cancelled() {
            todo.push((kind, dest, plat));
            return Err(pg.cancel_message());
        }
        if let NodeKind::Program(id) = kind {
            let name = dest.last().cloned().unwrap_or_default();
            // As TOSEC's copy: the program's folder, its file below it.
            pg.file(&dest.join("/"), 0);
            pg.set_tally(&done.tally());
            if pg.progress().file_no > pg.progress().files {
                pg.set_files(pg.progress().file_no);
            }
            // What came for it: a program with nothing downloaded (there, sold)
            // does not count in the time left.
            // Its releases and their files are asked first (most of the time).
            pg.set_item(ASKING);
            // The programs that come next are asked of the site meanwhile.
            let ids = todo.iter().rev().filter_map(|(k, _, _)| match k {
                NodeKind::Program(id) => Some(*id),
                _ => None,
            });
            let r = app.zxart.ask_ahead(ids, pg).and_then(|()| app.zxart.program_plan(id, plat, &dest, pg).and_then(|plan| {
                // Nothing to download (sold, no file, every file missing on the
                // site): the program's folder is made all the same, empty.
                if plan.is_empty() {
                    target.mkdir(&dest)?;
                    done.sold += 1;
                } else if target.has(&plan) {
                    done.there += 1;
                } else {
                    match target.write(app, &plan, dest.len(), pg)? {
                        Written::Copied => done.copied += 1,
                        Written::There => done.there += 1,
                        Written::Nothing => {
                            target.mkdir(&dest)?;
                            done.sold += 1;
                        }
                    }
                }
                Ok(())
            }));
            done.damaged.extend(app.zxart.take_damaged().into_iter().map(|f| format!("{name}: {f}")));
            if let Err(e) = r {
                if pg.cancelled() {
                    todo.push((NodeKind::Program(id), dest, plat));
                    return Err(e);
                }
                done.failed_tops.extend(dest.first().cloned());
                done.failed.push((name, e));
            }
            // Every program, there already or not, is asked of the site first (most of
            // the time; the sizes are not known before): the time left is the time
            // per program so far, none left out.
            pg.completed();
            continue;
        }
        // A folder: its rows, as the panel lists them, become the next work.
        let mut path = Vec::new();
        if let Some(i) = plat {
            path.push(Node { kind: NodeKind::Platform(i), name: PLATFORMS.get(i).map_or("", |p| p.name).to_string() });
        }
        if !matches!(kind, NodeKind::Platform(_)) {
            path.push(Node { kind: kind.clone(), name: dest.last().cloned().unwrap_or_default() });
        }
        app.zxart.take_unlisted();
        let listed = app.zxart.list(&path, pg);
        // Programs the site would not give (their page broken): named at the end.
        for (n, e) in app.zxart.take_unlisted() {
            done.failed_tops.extend(dest.first().cloned());
            done.failed.push((format!("{}/{n}", dest.join("/")), e));
        }
        let items = match listed {
            Ok(i) => i,
            Err(e) if pg.cancelled() => {
                todo.push((kind, dest, plat));
                return Err(e);
            }
            // The site would not list it (HTTP 500 after the repeats): named at the
            // end as a program that failed is, the copy goes on with the next folder.
            Err(e) => {
                done.failed_tops.extend(dest.first().cloned());
                done.failed.push((format!("{}/", dest.join("/")), e));
                continue;
            }
        };
        for it in items.iter().rev() {
            let ItemKind::ZxArt(row) = &it.kind else { continue };
            let RowTarget::Open(k) = &row.target else { continue };
            if matches!(k, NodeKind::Category(_) | NodeKind::Letter { .. } | NodeKind::Program(_)) {
                let mut d = dest.clone();
                d.push(pc_safe(&it.name));
                todo.push((k.clone(), d, plat));
            }
        }
    }
    Ok(())
}

/// Each release of `releases` downloaded (once), the files of `plan` unpacked
/// into `stage`: the files written.
fn stage_files(app: &mut App, plan: &[Planned], releases: &[u64], stage: &Path, pg: &ProgressCtx) -> Result<Vec<PathBuf>, String> {
    let mut staged = Vec::new();
    for id in releases {
        if pg.cancelled() {
            return Err(pg.cancel_message());
        }
        let r = app.zxart.release(*id)?.clone();
        // Downloaded here (once), then unpacked from the cache.
        app.zxart.release_file(&r, true, pg)?;
        pg.completed();
        for p in plan.iter().filter(|p| p.release == *id) {
            let mut dest = stage.to_path_buf();
            dest.extend(&p.dest);
            let data = match app.zxart.file_bytes(&r, &p.path, true, pg) {
                Ok(d) => d.ok_or(NO_FILE)?,
                // A folder of the archive the site lists as a file: made as a folder.
                Err(e) if e.ends_with(ARCHIVE_FOLDER) => {
                    fs::create_dir_all(&dest).map_err(|e| format!("Cannot make {}: {e}", dest.display()))?;
                    continue;
                }
                Err(e) => return Err(e),
            };
            // A name the site cut short: written whole, as the archive has it.
            if let Some(whole) = app.zxart.take_renamed() {
                dest.set_file_name(pc_safe(&whole));
            }
            if let Some(d) = dest.parent() {
                fs::create_dir_all(d).map_err(|e| format!("Cannot make {}: {e}", d.display()))?;
            }
            // Two names that became one PC name: the later one is kept apart.
            let dest = if dest.exists() { pcname::unique(dest.parent().unwrap_or(stage), &file_name(&dest)) } else { dest };
            write_whole(&dest, &data)?;
            staged.push(dest);
        }
    }
    Ok(staged)
}

fn is_paid_row(app: &App, row: &Row) -> bool {
    let rel = match &row.target {
        RowTarget::File { release, .. } | RowTarget::Open(NodeKind::Folder { release, .. }) => *release,
        RowTarget::Open(NodeKind::Release(id)) => *id,
        RowTarget::Open(NodeKind::Program(id)) => return app.zxart.prods.get(id).is_some_and(Prod::paid),
        RowTarget::Open(_) | RowTarget::Vtrd(_) | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => return false,
    };
    app.zxart.releases.get(&rel).is_some_and(|r| app.zxart.paid(r))
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The staged files into panel `to`.
fn deliver(app: &mut App, stage: &Path, tops: &[String], staged: &[PathBuf], to: Side, raw: bool) -> AppResult {
    let dir = match &app.panel(to).source {
        PanelSource::Pc { dir } => dir.clone(),
        PanelSource::Sd { .. } => {
            let paths = tops.iter().map(|t| stage.join(t)).filter(|p| p.exists()).collect();
            return ops::copy_from(app, CopySource::PcFiles(paths), to, raw);
        }
        _ => return ops::copy_from(app, CopySource::PcFiles(staged.to_vec()), to, raw),
    };
    let pg = app.progress.clone();
    let bytes = staged.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
    pg.start("Copy", SITE, &dir.display().to_string(), staged.len(), bytes);
    let mut first = None;
    for t in tops {
        let src = stage.join(t);
        if !src.exists() {
            continue;
        }
        let dest = pcname::unique(&dir, t);
        first.get_or_insert_with(|| file_name(&dest));
        copy_tree(&src, &dest, &pg)?;
    }
    let p = app.panel_mut(to);
    p.reload()?;
    if let Some(n) = first {
        p.select(&n);
    }
    Ok(())
}

/// `src` (a file or a folder with all it holds) copied to `dest`.
fn copy_tree(src: &Path, dest: &Path, pg: &ProgressCtx) -> AppResult {
    if pg.cancelled() {
        return Err(pg.cancel_message());
    }
    let err = |p: &Path, e: std::io::Error| format!("Cannot write {}: {e}", p.display());
    if src.is_dir() {
        fs::create_dir_all(dest).map_err(|e| err(dest, e))?;
        let mut list: Vec<PathBuf> = fs::read_dir(src).map_err(|e| err(src, e))?.flatten().map(|e| e.path()).collect();
        list.sort();
        for p in list {
            copy_tree(&p, &dest.join(p.file_name().unwrap_or_default()), pg)?;
        }
        return Ok(());
    }
    let len = fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    pg.file(&file_name(src), len);
    fs::copy(src, dest).map_err(|e| err(dest, e))?;
    pg.advance(len);
    pg.completed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_other_titles() {
        let names: Vec<String> = Letter::all().iter().map(|l| l.name()).collect();
        assert_eq!(names.len(), 28);
        assert_eq!((names[0].as_str(), names[1].as_str(), names[2].as_str(), names[27].as_str()), ("#", "0-9", "A", "Z"));
        assert!(is_other("\"n\" Vaders"));
        assert!(is_other("...BOOOM"));
        assert!(is_other("Аврал"));
        assert!(is_other("\u{2116}TET"));
        assert!(is_other(""));
        assert!(!is_other("1 KARAT"));
        assert!(!is_other("arkanoid"));
        assert!(!is_other("Élite"));
    }

    #[test]
    fn safe_pc_names() {
        assert_eq!(pc_safe("a/b:c?.tap"), "a_b_c_.tap");
        assert_eq!(pc_safe(" name. . "), "name");
        assert_eq!(pc_safe(".."), "_");
        assert_eq!(pc_safe(""), "_");
        assert_eq!(pc_safe("CON.txt"), "CON_.txt");
        assert_eq!(pc_safe("nul"), "nul_");
        assert_eq!(pc_safe("x\u{0}y"), "x_y");
        assert_eq!(pc_safe(&"a".repeat(300)).len(), 200);
        let long = pc_safe(&format!("{}.tap", "\u{44f}".repeat(150)));
        assert!(long.len() <= 200 && long.ends_with(".tap"), "{long}");
        assert_eq!(pc_safe("COM0.x"), "COM0_.x");
        assert_eq!(pc_safe("lpt\u{b9}"), "lpt\u{b9}_");
        assert_eq!(pc_safe("CONIN$"), "CONIN$_");
    }

    #[test]
    fn wrapping() {
        assert_eq!(wrap("one two three", 7), vec!["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap("a\n\nb", 10), vec!["a", "", "b"]);
    }

    #[test]
    fn repeated_names_get_numbers() {
        let row = || open(NodeKind::Program(1), String::new());
        let items = named(vec![("1000".into(), row()), ("1000".into(), row()), ("".into(), row())]);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["1000", "1000 [2]", "(untitled)"]);
    }
}
