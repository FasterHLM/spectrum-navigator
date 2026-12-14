//! The zxaaa.net panel (the ZX Spectrum demo archive): a read-only folder
//! tree beside the other catalogues, on the same machinery (the panel source,
//! the HTTPS client, the download cache, the way back from an opened copy).
//! The root holds the site's menu: `Demos`, `Gifts`, `Cracktros` (its database
//! gallery, in letter folders), then `Groups` and `Intros` (a folder per group,
//! from the site's lists of groups) and `Discs` (a folder per collection); a
//! group's page lists its files, each a zip (or rar, 7z, trd, scl, tap, tzx). Enter
//! downloads a file into the cache and opens it read-only, F5 copies files
//! (or all the files of folders, in the site's layout).
//!
//! The pages are not paced ([`PAGE_GAP`] is none, one clock for the session): each is
//! read when its folder opens and kept for the session (Ctrl+R reads again).
//! Files are taken with no pause, [`THREADS`] at once (a copy).

pub mod parse;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::net::{self, NetError};
use super::vtrd::parse::decode_page;
use super::vtrd::{letter_of, unique_dest};
use super::{open, pc_safe, Node, NodeKind, Row, RowTarget, ZxArt, ZxReturn};
use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, PanelPick};
use crate::panel::{Item, ItemKind, PanelSource};
use crate::progress::ProgressCtx;
use parse::{File, Link, BASE};

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "zxaaa.net";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "zxaaa.net is read-only";
/// The least time between two page requests: none (the user's choice; the
/// site's robots.txt asks for a `Crawl-delay` of 10 s).
pub const PAGE_GAP: Duration = Duration::ZERO;
/// Largest page and file taken.
const MAX_PAGE: u64 = 16 << 20;
const MAX_FILE: u64 = 256 << 20;
/// Most rows a search lists.
const MAX_ROWS: usize = 5000;
/// Files in a copy of folders that the question warns about (it takes long).
const MANY_FILES: usize = 1000;

/// The three lists of the site, in the order of the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sec {
    Groups,
    Intros,
    Discs,
}

impl Sec {

    /// The folder's name.
    pub fn name(self) -> &'static str {
        match self {
            Sec::Groups => "Groups",
            Sec::Intros => "Intros",
            Sec::Discs => "Discs",
        }
    }

    /// The page that lists its groups.
    pub fn page(self) -> &'static str {
        match self {
            Sec::Groups => "DEMA.html",
            Sec::Intros => "INTRA.html",
            Sec::Discs => "DISKI.html",
        }
    }
}

/// The site's database gallery (`view_demos.php?t=`): the first three folders of the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gal {
    Demos,
    Gifts,
    Cracktros,
}

impl Gal {
    pub const ALL: [Gal; 3] = [Gal::Demos, Gal::Gifts, Gal::Cracktros];

    /// The folder's name.
    pub fn name(self) -> &'static str {
        match self {
            Gal::Demos => "Demos",
            Gal::Gifts => "Gifts",
            Gal::Cracktros => "Cracktros",
        }
    }

    /// The `t` of its pages.
    pub fn t(self) -> u8 {
        self as u8
    }

    /// The address of its page `np` (from 1), 500 rows to a page (without `vers` the site
    /// answers a script that redirects).
    pub fn url(self, np: usize) -> String {
        if np <= 1 {
            format!("{BASE}/view_demos.php?t={}&vers=500", self.t())
        } else {
            format!("{BASE}/view_demos.php?np={np}&t={}&vers=500", self.t())
        }
    }

    fn by_t(t: u8) -> Gal {
        Gal::ALL.get(t as usize).copied().unwrap_or(Gal::Demos)
    }
}

/// The folders of the root, in the order of the site's menu.
fn root_dirs() -> [(&'static str, Dir); 6] {
    [
        ("Demos", Dir::Gallery(Gal::Demos)),
        ("Gifts", Dir::Gallery(Gal::Gifts)),
        ("Cracktros", Dir::Gallery(Gal::Cracktros)),
        ("Groups", Dir::Section(Sec::Groups)),
        ("Intros", Dir::Section(Sec::Intros)),
        ("Discs", Dir::Section(Sec::Discs)),
    ]
}

/// A folder of the zxaaa.net panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    /// The top: Demos, Gifts, Cracktros, Groups, Intros, Discs.
    Root,
    /// A gallery: letter folders (the whole list is read to make them).
    Gallery(Gal),
    /// The titles of a gallery that start with this letter (`#`, `0-9`, `A`..`Z`).
    Letter(Gal, String),
    /// The groups (collections) of a list.
    Section(Sec),
    /// One group's files: its page (`AAA.html`).
    Group(Sec, String),
    /// Titles that contain the text (Alt+F7), among the pages read so far.
    Search(String),
}

/// What the panel has read of the site.
#[derive(Default)]
pub struct State {
    indexes: HashMap<Sec, Arc<Vec<Link>>>,
    /// The files of the pages read, by page name.
    pages: HashMap<String, Arc<Vec<File>>>,
    /// Pages a copy could not read (the reason): not asked again by the same copy.
    failed: HashMap<String, String>,
    /// The rows of the gallery pages read, by gallery and page number; the pages a gallery has.
    gal_pages: HashMap<(Gal, usize), Arc<Vec<File>>>,
    gal_count: HashMap<Gal, usize>,
    /// A gallery's rows, once all its pages are read.
    galleries: HashMap<Gal, Arc<Vec<File>>>,
    /// Fresh download links of a list page read again (an old one expired): id to address.
    fresh: Mutex<HashMap<(u8, usize), HashMap<u32, String>>>,
    /// Held while a list page is read again: the copy's other threads wait for its links.
    refreshing: Mutex<()>,
    /// The pages a group's page splits into (its years, parts), by page name.
    subs: HashMap<String, Arc<Vec<parse::Link>>>,
}

/// Where a search looks: the pages and galleries read, a group's page, or a gallery.
enum Scope {
    All,
    Page(String),
    Gal(Gal),
}

/// A clock for the pause between pages (the real one sleeps; tests keep time themselves).
pub trait Clock: Send + Sync {
    /// The time since some start.
    fn now(&self) -> Duration;
    /// Lets `d` pass; false if the user cancelled meanwhile.
    fn wait(&self, d: Duration, pg: &ProgressCtx) -> bool;
}

struct RealClock(Instant);

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn wait(&self, d: Duration, pg: &ProgressCtx) -> bool {
        let until = Instant::now() + d;
        while Instant::now() < until {
            if pg.cancelled() {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50).min(until.saturating_duration_since(Instant::now())));
        }
        !pg.cancelled()
    }
}

/// When the last page request ended, on the session's clock (Ctrl+R keeps it).
pub struct Pace {
    clock: Arc<dyn Clock>,
    last: Mutex<Option<Duration>>,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace::with(Arc::new(RealClock(Instant::now())))
    }
}

impl Pace {
    pub fn with(clock: Arc<dyn Clock>) -> Pace {
        Pace { clock, last: Mutex::new(None) }
    }
}

/// True if `path` is in the zxaaa.net catalogue.
pub fn is_zxaaa(path: &[Node]) -> bool {
    matches!(path.first().map(|n| &n.kind), Some(NodeKind::Zxaaa(_)))
}

fn root_path() -> Vec<Node> {
    vec![Node { kind: NodeKind::Zxaaa(Dir::Root), name: SITE.to_string() }]
}

fn dir_row(d: Dir, info: String) -> Row {
    open(NodeKind::Zxaaa(d), info)
}

fn file_row(f: &File) -> Row {
    Row { target: RowTarget::Zxaaa(Box::new(f.clone())), info: f.year.clone(), order: 0 }
}

fn file_rows(files: &[File]) -> Vec<(String, Row)> {
    files.iter().map(|f| (f.name(), file_row(f))).collect()
}

/// An error of the network for the status line, naming this site.
fn net_error(e: NetError) -> String {
    e.to_string().replace("zxart.ee", SITE)
}

/// The cache key of `f`'s file: `zxaaa/` and the site's path (each name safe for a PC).
fn cache_key(f: &File) -> String {
    let names: Vec<String> = f.path().split('/').filter(|s| !s.is_empty()).map(|s| pc_safe(&super::api::decode(s))).collect();
    format!("zxaaa/{}", if names.is_empty() { "file.zip".to_string() } else { names.join("/") })
}

fn contains_ci(hay: &str, needle_lower: &str) -> bool {
    hay.to_lowercase().contains(needle_lower)
}

impl ZxArt {
    /// Takes the clock for the pauses between pages from now on (tests).
    pub fn set_zxaaa_clock(&mut self, clock: Arc<dyn Clock>) {
        self.zxaaa_pace = Pace::with(clock);
    }

    /// `url`, a page: at least [`PAGE_GAP`] after the end of the last page request,
    /// made again after the shared waits ([`net::RETRY_WAITS`]) when it is worth it
    /// (the gap holds for each try).
    fn zxaaa_paced_get(&self, url: &str, pg: &ProgressCtx) -> Result<Vec<u8>, String> {
        let clock = Arc::clone(&self.zxaaa_pace.clock);
        let mut attempt = 0;
        loop {
            let last = *self.zxaaa_pace.last.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(last) = last {
                let since = clock.now().saturating_sub(last);
                if since < PAGE_GAP && !clock.wait(PAGE_GAP - since, pg) {
                    return Err(net_error(NetError::Stopped));
                }
            }
            let r = net::get_cancellable(&self.fetch, url, MAX_PAGE, pg);
            *self.zxaaa_pace.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(clock.now());
            match r {
                Err(e) if attempt < net::RETRY_WAITS.len() && net::worth_retrying(&e) => {
                    let wait = net::retry_wait(&e, attempt);
                    attempt += 1;
                    if !clock.wait(wait, pg) {
                        return Err(net_error(NetError::Stopped));
                    }
                }
                r => return r.map_err(net_error),
            }
        }
    }

    /// One page of the site, `label` in the window (a page of a stage started by
    /// [`ZxArt::pages`], else a stage of its own).
    fn zxaaa_text(&mut self, url: &str, label: &str, pg: &ProgressCtx) -> Result<String, String> {
        let counting = !self.batch;
        if counting {
            if !self.paging {
                pg.start("Loading", SITE, "", 1, 0);
                pg.set_unit("Pages");
            }
            pg.file(label, 0);
        }
        let bytes = self.zxaaa_paced_get(url, pg)?;
        if counting {
            pg.completed();
        }
        Ok(decode_page(&bytes))
    }

    /// The groups of list `sec`, read once.
    fn zxaaa_index(&mut self, sec: Sec, pg: &ProgressCtx) -> Result<Arc<Vec<Link>>, String> {
        if let Some(v) = self.zxaaa.indexes.get(&sec) {
            if self.paging && !self.batch {
                pg.file(sec.name(), 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        let html = self.zxaaa_text(&format!("{BASE}/{}", sec.page()), sec.name(), pg)?;
        let list = parse::parse_links(&html, sec == Sec::Discs);
        if list.is_empty() {
            return Err("zxaaa.net sent no groups".into());
        }
        let list = Arc::new(list);
        self.zxaaa.indexes.insert(sec, Arc::clone(&list));
        Ok(list)
    }

    /// The files of group page `page`, read once.
    fn zxaaa_files(&mut self, page: &str, label: &str, pg: &ProgressCtx) -> Result<Arc<Vec<File>>, String> {
        if let Some(v) = self.zxaaa.pages.get(page) {
            if self.paging && !self.batch {
                pg.file(label, 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        let html = self.zxaaa_text(&format!("{BASE}/{page}"), label, pg)?;
        let list = parse::parse_files(&html);
        // A page of pages (a group's years): folders of them; its own files, if any, too.
        let subs = parse::parse_subpages(&html);
        if list.is_empty() && subs.is_empty() {
            return Err("zxaaa.net lists no files on this page".into());
        }
        if !subs.is_empty() {
            self.zxaaa.subs.insert(page.to_string(), Arc::new(subs));
        }
        let list = Arc::new(list);
        self.zxaaa.pages.insert(page.to_string(), Arc::clone(&list));
        Ok(list)
    }

    /// Page `np` of gallery `gal`'s list, read once (the first also tells how many pages there are).
    fn zxaaa_gal_page(&mut self, gal: Gal, np: usize, pg: &ProgressCtx) -> Result<Arc<Vec<File>>, String> {
        if let Some(v) = self.zxaaa.gal_pages.get(&(gal, np)) {
            if self.paging && !self.batch {
                pg.file(gal.name(), 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        let html = self.zxaaa_text(&gal.url(np), gal.name(), pg)?;
        let list = parse::parse_gallery(&html, (gal.t(), np));
        if list.is_empty() {
            return Err("zxaaa.net lists no files on this page".into());
        }
        if np <= 1 {
            self.zxaaa.gal_count.insert(gal, parse::parse_pages(&html).unwrap_or(1));
        }
        let list = Arc::new(list);
        self.zxaaa.gal_pages.insert((gal, np), Arc::clone(&list));
        Ok(list)
    }

    /// All the rows of gallery `gal`: its pages one after another (a page read stays, so a
    /// list cut short by an error goes on from there), kept for the session.
    fn zxaaa_gallery(&mut self, gal: Gal, pg: &ProgressCtx) -> Result<Arc<Vec<File>>, String> {
        if let Some(v) = self.zxaaa.galleries.get(&gal) {
            return Ok(Arc::clone(v));
        }
        self.zxaaa_gal_page(gal, 1, pg)?;
        let n = self.zxaaa.gal_count.get(&gal).copied().unwrap_or(1);
        if n > 1 {
            self.pages(SITE, n, 1, pg);
            let r = (2..=n).try_for_each(|np| self.zxaaa_gal_page(gal, np, pg).map(|_| ()));
            self.end_pages();
            r?;
        }
        let mut seen = HashSet::new();
        let all: Vec<File> = (1..=n).filter_map(|np| self.zxaaa.gal_pages.get(&(gal, np))).flat_map(|p| p.iter()).filter(|f| seen.insert(f.id)).cloned().collect();
        let all = Arc::new(all);
        self.zxaaa.galleries.insert(gal, Arc::clone(&all));
        Ok(all)
    }

    /// The titles of the pages and galleries read so far that contain `text` (lower case), at
    /// most [`MAX_ROWS`], within `scope`.
    fn zxaaa_search_rows(&self, scope: &Scope, text: &str) -> Vec<(String, Row)> {
        let mut lists: Vec<Arc<Vec<File>>> = Vec::new();
        let mut names: Vec<&String> = self.zxaaa.pages.keys().collect();
        names.sort();
        match scope {
            Scope::All => {
                lists.extend(Gal::ALL.iter().filter_map(|g| self.zxaaa.galleries.get(g).cloned()));
                lists.extend(names.into_iter().map(|n| self.zxaaa.pages[n].clone()));
            }
            Scope::Page(p) => lists.extend(self.zxaaa.pages.get(p).cloned()),
            Scope::Gal(g) => lists.extend(self.zxaaa.galleries.get(g).cloned()),
        }
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        for f in lists.iter().flat_map(|l| l.iter()) {
            if contains_ci(&f.title, text) && seen.insert(f.url.to_lowercase()) && rows.len() < MAX_ROWS {
                rows.push((f.name(), file_row(f)));
            }
        }
        rows
    }

    /// The rows of the zxaaa.net folder at the end of `path`.
    pub(in crate::zxart) fn zxaaa_list(&mut self, path: &[Node], pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let Some(NodeKind::Zxaaa(dir)) = path.last().map(|n| &n.kind) else { return Err("No such folder".into()) };
        let label = path.last().map(|n| n.name.clone()).unwrap_or_default();
        Ok(match dir {
            Dir::Root => root_dirs().into_iter().map(|(n, d)| (n.to_string(), dir_row(d, String::new()))).collect(),
            Dir::Gallery(gal) => {
                let all = self.zxaaa_gallery(*gal, pg)?;
                let mut by: HashMap<String, usize> = HashMap::new();
                for f in all.iter() {
                    *by.entry(letter_of(&f.title)).or_insert(0) += 1;
                }
                let mut letters: Vec<String> = by.keys().cloned().collect();
                // `#`, `0-9`, `A`..`Z`, as in the other catalogues.
                letters.sort_by_key(|l| (l != "#", l != "0-9", l.clone()));
                letters.into_iter().map(|l| (l.clone(), dir_row(Dir::Letter(*gal, l.clone()), thousands(by[&l] as u64)))).collect()
            }
            Dir::Letter(gal, l) => {
                let all = self.zxaaa_gallery(*gal, pg)?;
                file_rows(&all.iter().filter(|f| letter_of(&f.title) == *l).cloned().collect::<Vec<_>>())
            }
            Dir::Section(sec) => {
                let links = self.zxaaa_index(*sec, pg)?;
                links
                    .iter()
                    .map(|l| {
                        let n = self.zxaaa.pages.get(&l.page).map(|v| thousands(v.len() as u64)).unwrap_or_default();
                        (l.name.clone(), dir_row(Dir::Group(*sec, l.page.clone()), n))
                    })
                    .collect()
            }
            Dir::Group(sec, page) => {
                let files = self.zxaaa_files(page, &label, pg)?;
                let subs = self.zxaaa.subs.get(page).cloned().unwrap_or_default();
                let mut rows: Vec<(String, Row)> = subs
                    .iter()
                    .map(|l| {
                        let n = self.zxaaa.pages.get(&l.page).map(|v| thousands(v.len() as u64)).unwrap_or_default();
                        (l.name.clone(), dir_row(Dir::Group(*sec, l.page.clone()), n))
                    })
                    .collect();
                rows.extend(file_rows(&files));
                rows
            }
            Dir::Search(text) => {
                let t = text.to_lowercase();
                let before = &path[..path.len() - 1];
                let scope = before.iter().rev().find_map(|n| match &n.kind {
                    NodeKind::Zxaaa(Dir::Group(_, p)) => Some(Scope::Page(p.clone())),
                    NodeKind::Zxaaa(Dir::Gallery(g) | Dir::Letter(g, _)) => Some(Scope::Gal(*g)),
                    _ => None,
                });
                if self.zxaaa.pages.is_empty() && self.zxaaa.galleries.is_empty() {
                    return Err("Open a folder first: only the pages read are searched".into());
                }
                self.zxaaa_search_rows(&scope.unwrap_or(Scope::All), &t)
            }
        })
    }

    // ------------------------------------------------------------ files

    /// `f`'s file on disk: from the cache, or downloaded now when `fetch`.
    pub(in crate::zxart) fn zxaaa_file(&self, f: &File, fetch: bool, pg: &ProgressCtx) -> Result<Option<PathBuf>, String> {
        let key = cache_key(f);
        if let Some(p) = self.cache.get(&key) {
            return Ok(Some(p));
        }
        if !fetch {
            return Ok(None);
        }
        // Enter, F3: a stage of its own; a copy has started one for all its files.
        if !self.batch {
            if pg.progress().title != "Download" {
                pg.start("Download", SITE, "", 1, 0);
            }
            pg.file(&f.name(), 0);
        }
        // Files are not paced: they come as they are asked. A gallery row's link
        // (`get.php`, signed and dated) may have expired: the answer is a refusal or a
        // page instead of the file; its list page is read again (paced) for a fresh
        // link, and the file asked for once more. A long copy outlives the fresh links
        // too: one that expires has its page read again as well.
        let url = self.zxaaa_link(f);
        let gone = |e: NetError| match e {
            NetError::Status(404 | 403 | 410) => format!("{}: not on zxaaa.net any more", f.name()),
            e => net_error(e),
        };
        let mut r = self.zxaaa_download(&url, f, pg);
        if f.src.is_some() && matches!(&r, Err(NetError::Status(400..=499)) | Ok(None)) {
            // One thread reads the page again; another that waited takes the links it got
            // (a link other than the one that failed).
            let _one = self.zxaaa.refreshing.lock().unwrap_or_else(|e| e.into_inner());
            let newer = Some(self.zxaaa_link(f)).filter(|u| *u != url);
            if let Some(u) = newer.or_else(|| self.zxaaa_refresh(f, pg)) {
                r = self.zxaaa_download(&u, f, pg);
            }
        }
        let data = match r {
            Ok(Some(d)) => d,
            Ok(None) => return Err(format!("{}: zxaaa.net sent a page, not the file", f.name())),
            Err(e) => return Err(gone(e)),
        };
        let p = self.put(&key, &data).map_err(|e| format!("Cannot keep {}: {e}", f.name()))?;
        Ok(Some(p))
    }

    /// The address to ask for `f`'s file: a gallery row's link as the list gave it, or the
    /// newest one (its list page read again after a link expired).
    fn zxaaa_link(&self, f: &File) -> String {
        let fresh = self.zxaaa.fresh.lock().unwrap_or_else(|e| e.into_inner());
        f.src.and_then(|s| fresh.get(&s)).and_then(|m| m.get(&f.id)).cloned().unwrap_or_else(|| f.url.clone())
    }

    /// `url`'s answer: the file, `None` for a page of HTML where a file was asked for (a link that
    /// expired, for a gallery row).
    fn zxaaa_download(&self, url: &str, f: &File, pg: &ProgressCtx) -> Result<Option<Vec<u8>>, NetError> {
        let data = net::get_retrying(&self.fetch, url, MAX_FILE, pg)?;
        let page = f.src.is_some() && !matches!(f.path().rsplit('.').next(), Some("htm" | "html")) && looks_like_html(&data);
        Ok((!page).then_some(data))
    }

    /// Reads the list page `f` came from again (paced) and keeps the fresh links of its rows:
    /// `f`'s new address, or `None` when the page cannot be read or no longer has the row.
    fn zxaaa_refresh(&self, f: &File, pg: &ProgressCtx) -> Option<String> {
        let (t, np) = f.src?;
        pg.set_item("(reading the list again for a fresh link)");
        let bytes = self.zxaaa_paced_get(&Gal::by_t(t).url(np), pg).ok()?;
        let rows = parse::parse_gallery(&decode_page(&bytes), (t, np));
        let map: HashMap<u32, String> = rows.into_iter().map(|r| (r.id, r.url)).collect();
        let url = map.get(&f.id).cloned();
        self.zxaaa.fresh.lock().unwrap_or_else(|e| e.into_inner()).insert((t, np), map);
        url
    }
}

/// True if `data` starts like a page of HTML.
fn looks_like_html(data: &[u8]) -> bool {
    let head: String = data.iter().take(256).map(|b| b.to_ascii_lowercase() as char).collect();
    let head = head.trim_start();
    head.starts_with("<!doctype html") || head.starts_with("<html") || head.starts_with("<head") || head.starts_with("<body")
}

// ---------------------------------------------------------------- the panel

/// The drive menu's `zxaaa.net`: panel `side` shows the catalogue (a panel on it stays).
/// The lists read are forgotten (as by Ctrl+R): the site is asked again.
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    app.zxart.zxaaa = State::default();
    super::reopen(app, side, root_path(), is_zxaaa)
}

/// Alt+F7 on the zxaaa.net panel: titles that contain `text` among the pages
/// read so far (in the group or gallery the panel is in, else in all of them).
pub fn search(app: &mut App, text: &str) -> AppResult {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let Some((_, here)) = super::active_path(app) else { return Ok(()) };
    let mut path = root_path();
    if let Some(i) = here.iter().position(|n| matches!(&n.kind, NodeKind::Zxaaa(Dir::Group(..) | Dir::Gallery(_)))) {
        path = here[..=i].to_vec();
    }
    path.push(Node { kind: NodeKind::Zxaaa(Dir::Search(text.to_string())), name: format!("Search {text}") });
    super::show(app, app.focus, path, None)
}

/// Enter on `item` of the zxaaa.net panel: a folder opens, `..` goes up (at the
/// top: back to the PC folder), a file is downloaded into the cache and
/// opened read-only.
pub fn enter(app: &mut App, item: &Item, home: PathBuf, mut path: Vec<Node>) -> AppResult {
    let side = app.focus;
    match &item.kind {
        ItemKind::Parent => match path.pop() {
            Some(n) if !path.is_empty() => super::show(app, side, path, Some(&n.name)),
            _ => app.active_mut().open_dir(home, None),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(kind) => {
                path.push(Node { kind: kind.clone(), name: item.name.clone() });
                super::show(app, side, path, None)
            }
            RowTarget::Zxaaa(f) => {
                super::sync(app);
                let pg = app.progress.clone();
                let Some(file) = app.zxart.zxaaa_file(f, true, &pg)? else { return Ok(()) };
                let back = ZxReturn { home, path, select: item.name.clone(), inner: file.clone(), sd: None };
                super::open_copy(app.active_mut(), file, &f.name(), back)?;
                super::sync(app);
                Ok(())
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

/// The file row `item` for the viewer: its name and data, downloaded when `fetch`.
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    let RowTarget::Zxaaa(f) = &row.target else { return Ok(None) };
    let Some(file) = app.zxart.zxaaa_file(f, fetch, &app.progress)? else { return Ok(None) };
    let len = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if len > MAX_FILE {
        return Err("The file is too large".into());
    }
    let data = fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    Ok(Some((f.name(), data)))
}

// ---------------------------------------------------------------- info panel

fn field(label: &str, value: &str) -> String {
    format!("{label:<9} {value}")
}

impl ZxArt {
    fn zxaaa_file_lines(&self, f: &File) -> Vec<String> {
        let mut out = Vec::new();
        if !f.title.is_empty() {
            out.push(field("Title:", &f.title));
        }
        for (label, v) in [("Year:", &f.year), ("Author:", &f.author), ("Party:", &f.party), ("City:", &f.city)] {
            if !v.is_empty() {
                out.push(field(label, v));
            }
        }
        out.push(field("File:", &f.server_name()));
        // A gallery row's link is signed and dated: the address shown is the file's own.
        let address = if f.path.is_empty() { f.url.strip_prefix("https://").unwrap_or(&f.url).to_string() } else { format!("{SITE}/{}", f.path) };
        out.push(field("Address:", &address));
        match self.cache.path(&cache_key(f)) {
            p if p.is_file() => {
                let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                out.push(field("Cached:", &format!("yes, {} bytes", thousands(len))));
            }
            _ => out.push(field("Cached:", "no (Enter, F3, F5 download it)")),
        }
        out
    }

    fn zxaaa_node_lines(&self, dir: &Dir, name: &str) -> Vec<String> {
        match dir {
            Dir::Root => vec![field("Site:", SITE), "ZX Spectrum demo archive: demos,".into(), "gifts, cracktros, groups, intros, discs".into()],
            Dir::Gallery(gal) => {
                let mut out = vec![field("Folder:", name), "The site's database gallery, by letter".into()];
                out.extend(self.zxaaa.galleries.get(gal).map(|v| field("Titles:", &thousands(v.len() as u64))));
                out
            }
            Dir::Letter(..) => vec![field("Letter:", name)],
            Dir::Section(sec) => {
                let mut out = vec![field("Folder:", name)];
                out.extend(self.zxaaa.indexes.get(sec).map(|v| field("Groups:", &v.len().to_string())));
                out
            }
            Dir::Group(_, page) => {
                let mut out = vec![field("Group:", name)];
                out.extend(self.zxaaa.pages.get(page).map(|v| field("Files:", &v.len().to_string())));
                out
            }
            Dir::Search(t) => vec![field("Search:", t)],
        }
    }
}

/// The info panel lines of `item` of the active zxaaa.net panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = super::active_path(app) else { return Vec::new() };
    match &item.kind {
        ItemKind::Parent => match path.last() {
            Some(Node { kind: NodeKind::Zxaaa(d), name }) => z.zxaaa_node_lines(d, name),
            _ => Vec::new(),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(NodeKind::Zxaaa(d)) => z.zxaaa_node_lines(d, &item.name),
            RowTarget::Zxaaa(f) => z.zxaaa_file_lines(f),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- copy (F5)

/// One file of a copy: its place below the target (PC names) and the file.
struct Planned {
    dest: Vec<String>,
    file: File,
}

/// What a copy is to do: the files, and the pages that could not be read
/// (named at the end).
#[derive(Default)]
struct Plan {
    files: Vec<Planned>,
    bad_pages: Vec<(String, String)>,
}

impl ZxArt {
    /// `r` of the page `name` of a copy: its value, or `None` for a page that
    /// could not be read (kept in `plan`, and not asked again by this copy); a
    /// cancel is an error.
    fn page_or_note<T>(&mut self, r: Result<T, String>, key: &str, name: &str, plan: &mut Plan, pg: &ProgressCtx) -> Result<Option<T>, String> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(e) if pg.cancelled() => Err(e),
            Err(e) => {
                self.zxaaa.failed.insert(key.to_string(), e.clone());
                plan.bad_pages.push((name.to_string(), e));
                Ok(None)
            }
        }
    }

    /// The files below the folder at the end of `path` (named `dest` on the
    /// target), added to `plan`: a group's page its files, a list the pages of
    /// all its groups (one request each).
    fn zxaaa_expand(&mut self, path: &[Node], dest: Vec<String>, plan: &mut Plan, seen: &mut HashSet<String>, pg: &ProgressCtx) -> Result<(), String> {
        let Some(NodeKind::Zxaaa(dir)) = path.last().map(|n| &n.kind) else { return Ok(()) };
        let sub = |d: Dir, name: &str| {
            let mut p = path.to_vec();
            p.push(Node { kind: NodeKind::Zxaaa(d), name: name.to_string() });
            p
        };
        let with = |name: &str| {
            let mut d = dest.clone();
            d.push(pc_safe(name));
            d
        };
        match dir {
            Dir::Root => {
                for (n, d) in root_dirs() {
                    self.zxaaa_expand(&sub(d, n), with(n), plan, seen, pg)?;
                }
            }
            Dir::Gallery(gal) => {
                // All its pages first (the letters are made of them); one that fails is named.
                let key = format!("gallery {}", gal.t());
                let r = match self.zxaaa.failed.get(&key) {
                    Some(e) => Err(e.clone()),
                    None => self.zxaaa_gallery(*gal, pg),
                };
                let Some(all) = self.page_or_note(r, &key, gal.name(), plan, pg)? else { return Ok(()) };
                let mut letters: Vec<String> = all.iter().map(|f| letter_of(&f.title)).collect();
                letters.sort();
                letters.dedup();
                for l in letters {
                    let files: Vec<File> = all.iter().filter(|f| letter_of(&f.title) == l).cloned().collect();
                    Self::plan_files(&files, with(&l), plan, seen);
                }
            }
            Dir::Letter(gal, l) => {
                let key = format!("gallery {}", gal.t());
                let r = match self.zxaaa.failed.get(&key) {
                    Some(e) => Err(e.clone()),
                    None => self.zxaaa_gallery(*gal, pg),
                };
                let Some(all) = self.page_or_note(r, &key, gal.name(), plan, pg)? else { return Ok(()) };
                let files: Vec<File> = all.iter().filter(|f| letter_of(&f.title) == *l).cloned().collect();
                Self::plan_files(&files, dest, plan, seen);
            }
            Dir::Section(sec) => {
                let key = sec.page().to_string();
                let r = match self.zxaaa.failed.get(&key) {
                    Some(e) => Err(e.clone()),
                    None => self.zxaaa_index(*sec, pg),
                };
                let Some(links) = self.page_or_note(r, &key, sec.name(), plan, pg)? else { return Ok(()) };
                self.pages(SITE, links.len(), 0, pg);
                let r = (|| -> Result<(), String> {
                    for l in links.iter() {
                        let name = format!("{}/{}", sec.name(), l.name);
                        self.plan_group(&l.page, &name, with(&l.name), plan, seen, pg)?;
                    }
                    Ok(())
                })();
                self.end_pages();
                r?;
            }
            Dir::Group(_, page) => {
                let name = dest.last().cloned().unwrap_or_default();
                self.plan_group(page, &name, dest, plan, seen, pg)?;
            }
            Dir::Search(_) => {
                for (_, row) in self.zxaaa_list(path, pg)? {
                    if let RowTarget::Zxaaa(f) = &row.target {
                        let d = unique_dest(seen, with(&f.name()));
                        plan.files.push(Planned { dest: d, file: (**f).clone() });
                    }
                }
            }
        }
        Ok(())
    }

    /// `files` of one group, below `dest`.
    /// Group page `page` (`name` in messages) planned into `dest`: its files, and its
    /// pages of pages (years, parts) each into a folder of its name.
    fn plan_group(&mut self, page: &str, name: &str, dest: Vec<String>, plan: &mut Plan, seen: &mut HashSet<String>, pg: &ProgressCtx) -> Result<(), String> {
        let r = match self.zxaaa.failed.get(page) {
            Some(e) => Err(e.clone()),
            None => self.zxaaa_files(page, name.rsplit('/').next().unwrap_or(name), pg),
        };
        let Some(files) = self.page_or_note(r, page, name, plan, pg)? else { return Ok(()) };
        Self::plan_files(&files, dest.clone(), plan, seen);
        let subs = self.zxaaa.subs.get(page).cloned().unwrap_or_default();
        for l in subs.iter() {
            let mut d = dest.clone();
            d.push(pc_safe(&l.name));
            self.plan_group(&l.page, &format!("{name}/{}", l.name), d, plan, seen, pg)?;
        }
        Ok(())
    }

    fn plan_files(files: &[File], dest: Vec<String>, plan: &mut Plan, seen: &mut HashSet<String>) {
        for f in files {
            let mut d = dest.clone();
            d.push(f.name());
            plan.files.push(Planned { dest: unique_dest(seen, d), file: f.clone() });
        }
    }
}

/// True if a pick is a zxaaa.net row.
pub fn is_pick(p: &PanelPick) -> bool {
    match p {
        PanelPick::ZxArt { row, .. } => matches!(row.target, RowTarget::Zxaaa(_) | RowTarget::Open(NodeKind::Zxaaa(_))),
        _ => false,
    }
}

/// F5 (or a drag) of `picks` of the zxaaa.net panel `from` into panel `to`:
/// files are downloaded into a staging folder and copied from there (a PC
/// folder as they are, an SD image with them, another image as PC files);
/// folders ask first (the files in them are counted), then [`copy_all`].
pub fn copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, raw: bool, keep: bool) -> AppResult {
    match &app.panel(to).source {
        PanelSource::ZxArt { .. } => return Err(super::read_only(&app.panel(to).source).into()),
        PanelSource::Zip { .. } => return Err(ops::READ_ONLY.into()),
        PanelSource::Found { .. } => return Err("Not available in find results".into()),
        _ if super::cache_copy(app.panel(to)) => return Err(super::CACHE_COPY.into()),
        _ => {}
    }
    let rows = || {
        picks.iter().filter_map(|p| match p {
            PanelPick::ZxArt { name, row } => Some((name, row)),
            _ => None,
        })
    };
    if rows().any(|(_, r)| r.is_dir()) {
        return confirm_copy(app, from, picks, to, keep);
    }
    let pg = app.progress.clone();
    let files: Vec<File> = rows()
        .filter_map(|(_, r)| match &r.target {
            RowTarget::Zxaaa(f) => Some((**f).clone()),
            _ => None,
        })
        .collect();
    if files.is_empty() {
        return Err("Nothing to copy".into());
    }
    super::sync(app);
    let stage = app.zxart.cache.stage();
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| format!("Cannot make {}: {e}", stage.display()))?;
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, files.len(), 0);
    let mut staged = Vec::new();
    let mut tops = Vec::new();
    let r = (|| -> Result<(), String> {
        let mut seen = HashSet::new();
        for f in &files {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            let file = app.zxart.zxaaa_file(f, true, &pg)?.ok_or("No file")?;
            pg.completed();
            let dest = unique_dest(&mut seen, vec![f.name()]);
            let dest_path = stage.join(&dest[0]);
            fs::copy(&file, &dest_path).map_err(|e| format!("Cannot write {}: {e}", dest_path.display()))?;
            tops.push(dest[0].clone());
            staged.push(dest_path);
        }
        Ok(())
    })();
    if let Err(e) = r {
        let _ = fs::remove_dir_all(&stage);
        return Err(e);
    }
    let r = super::deliver(app, &stage, &tops, &staged, to, raw);
    if !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        let _ = fs::remove_dir_all(&stage);
    }
    // Copied: unmarked, as FAR does; not copied (an error, a question still open): marked.
    if !keep && r.is_ok() && !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        let names: Vec<String> = rows().map(|(n, _)| n.clone()).collect();
        super::unmark(app, from, &names);
    }
    r
}

/// The question before a copy of folders (and files with them): how many files.
fn confirm_copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    super::Target::of(app, to)?;
    // A page that failed in an earlier copy is asked again.
    app.zxart.zxaaa.failed.clear();
    let (plan, _) = plan_ranges(app, from, picks)?;
    if plan.files.is_empty() && plan.bad_pages.is_empty() {
        return Err("Nothing to copy".into());
    }
    let n = plan.files.len();
    let mut lines = vec![format!("Copy {} files from zxaaa.net", thousands(n as u64)), "(one download per file)?".to_string()];
    if !plan.bad_pages.is_empty() {
        lines.push(format!("{} pages could not be read.", plan.bad_pages.len()));
    }
    if n > MANY_FILES {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// The plan of `picks` of panel `from`, and for each pick the files of the plan
/// that are its (a range); the picks that lost a page are named in the second list.
fn plan_ranges(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<(Plan, (super::Ranges, Vec<String>)), String> {
    let here = match &app.panel(from).source {
        PanelSource::ZxArt { path, .. } => path.clone(),
        _ => Vec::new(),
    };
    let pg = app.progress.clone();
    let mut plan = Plan::default();
    let mut ranges = Vec::new();
    let mut partial = Vec::new();
    let mut seen = HashSet::new();
    for pick in picks {
        let PanelPick::ZxArt { name, row } = pick else { continue };
        let (before, bad) = (plan.files.len(), plan.bad_pages.len());
        match &row.target {
            RowTarget::Zxaaa(f) => {
                let d = unique_dest(&mut seen, vec![f.name()]);
                plan.files.push(Planned { dest: d, file: (**f).clone() });
            }
            RowTarget::Open(NodeKind::Zxaaa(d)) => {
                let mut path = here.clone();
                path.push(Node { kind: NodeKind::Zxaaa(d.clone()), name: name.clone() });
                app.zxart.zxaaa_expand(&path, vec![pc_safe(name)], &mut plan, &mut seen, &pg)?;
            }
            _ => {}
        }
        if plan.bad_pages.len() > bad {
            partial.push(name.clone());
        }
        ranges.push((name.clone(), before..plan.files.len()));
    }
    Ok((plan, (ranges, partial)))
}

/// The confirmed copy of `picks` into panel `to`: file after file downloaded
/// (kept in the cache) and written straight to the target, in the folders
/// of the site (`Demos/AAA/...`). A file that is there already is skipped (a
/// copy cut short goes on with F5 again); a file or a page that fails is named
/// at the end. Files come one at a time, with no pause between them.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    let target = super::Target::of(app, to)?;
    let (plan, (ranges, partial)) = plan_ranges(app, from, picks)?;
    let pg = app.progress.clone();
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, plan.files.len(), 0);
    let mut done = super::CopyDone::default();
    done.failed.extend(plan.bad_pages.iter().cloned());
    pg.set_tally(&done.tally());
    // The sizes are not listed: the time left goes by the mean size of the
    // files downloaded so far.
    super::sync(app);
    app.zxart.batch = true;
    let r = write_all(app, &target, &plan.files, &mut done, &pg);
    app.zxart.batch = false;
    app.zxart.zxaaa.failed.clear();
    // The picks all of whose files were written (or there) lose their marks.
    if !keep {
        let whole: Vec<String> = ranges.iter().filter(|(n, r)| done.whole(r) && !partial.contains(n)).map(|(n, _)| n.clone()).collect();
        super::unmark(app, from, &whole);
    }
    let _ = app.panel_mut(to).reload();
    match r {
        Err(e) => Err(format!("{e}\n\n{}", done.report().replace("programs", "files"))),
        Ok(()) if done.failed.is_empty() => Err(format!("Done: {}", done.counts().replace("programs", "files"))),
        Ok(()) => Err(done.report().replace("programs", "files")),
    }
}

/// Threads that download a copy's files at once (each file one request and its redirect:
/// the time goes in waiting for the answers).
pub const THREADS: usize = 4;

/// Writes the planned files in order while [`THREADS`] threads download the next ones
/// (into the cache); a file there already is not asked for.
fn write_all(app: &mut App, target: &super::Target, plan: &[Planned], done: &mut super::CopyDone, pg: &ProgressCtx) -> AppResult {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut sd = match target {
        super::Target::Sd { img, .. } => Some(zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot write the SD image: {e}"))?),
        super::Target::Pc(_) => None,
    };
    // There already: not downloaded again (whole: the size is not known, so a zip that
    // opens, else any data). On an SD image it is looked up here (in memory); on the PC
    // the threads look as they go, so the window moves at once (thousands of zips).
    let there: Vec<bool> = match (target, sd.as_ref()) {
        (super::Target::Sd { dir, .. }, Some(w)) => plan.iter().map(|p| w.exists(&format!("{dir}{}", p.dest.join("/"))) == Some(false)).collect(),
        _ => vec![false; plan.len()],
    };
    let z: &ZxArt = &app.zxart;
    let next = AtomicUsize::new(0);
    let r = std::thread::scope(|scope| -> AppResult {
        // `Ok(None)`: there already.
        let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<Option<PathBuf>, String>)>();
        for _ in 0..THREADS {
            let (tx, next, there) = (tx.clone(), &next, &there);
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= plan.len() || pg.cancelled() {
                    break;
                }
                if there[i] {
                    continue;
                }
                let at_pc = match target {
                    super::Target::Pc(dir) => {
                        let mut f = dir.clone();
                        f.extend(&plan[i].dest);
                        super::whole_at(&f, 0)
                    }
                    super::Target::Sd { .. } => false,
                };
                let r = if at_pc { Ok(None) } else { z.zxaaa_file(&plan[i].file, true, pg).and_then(|f| f.ok_or_else(|| "No file".to_string())).map(Some) };
                if tx.send((i, r)).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let mut got: HashMap<usize, Result<Option<PathBuf>, String>> = HashMap::new();
        for (at, p) in plan.iter().enumerate() {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            let name = p.dest.join("/");
            // As TOSEC's copy: the folder, the file below it.
            let (file, folder) = p.dest.split_last().map_or((String::new(), Vec::new()), |(f, d)| (f.clone(), d.to_vec()));
            pg.file(&folder.join("/"), 0);
            pg.set_item(&file);
            pg.set_tally(&done.tally());
            let one = if there[at] {
                Ok(false)
            } else {
                // The file this one waits for (the others come meanwhile).
                while !got.contains_key(&at) {
                    match rx.recv() {
                        Ok((i, r)) => {
                            got.insert(i, r);
                        }
                        Err(_) => break,
                    }
                }
                got.remove(&at).unwrap_or_else(|| Err(pg.cancel_message())).and_then(|file| {
                    let Some(file) = file else { return Ok(false) };
                    let data = fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
                    match (target, sd.as_mut()) {
                        (super::Target::Pc(dir), _) => {
                            let mut f = dir.clone();
                            f.extend(&p.dest);
                            if let Some(d) = f.parent() {
                                fs::create_dir_all(d).map_err(|e| format!("Cannot make {}: {e}", d.display()))?;
                            }
                            super::write_whole(&f, &data)?;
                        }
                        (super::Target::Sd { dir, .. }, Some(w)) => {
                            let path = format!("{dir}{name}");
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
                        _ => {}
                    }
                    Ok(true)
                })
            };
            // One there already (or failed) came at once: neither its bytes nor its
            // time count in the speed and the time left.
            if !matches!(one, Ok(true)) {
                pg.skip_file();
                pg.instant(1);
            }
            match one {
                Ok(true) => done.copied += 1,
                Ok(false) => done.there += 1,
                Err(e) => {
                    if pg.cancelled() {
                        return Err(e);
                    }
                    done.bad.push(at);
                    done.failed.push((name, e));
                }
            }
            pg.completed();
            pg.set_tally(&done.tally());
            done.finished = at + 1;
        }
        Ok(())
    });
    if let Some(w) = sd {
        let closed = w.close().map_err(|e| format!("Cannot write the SD image: {e}"));
        // Nothing reached the SD image when it could not be saved.
        if closed.is_err() {
            done.finished = 0;
        }
        r?;
        closed?;
    } else {
        r?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_keys_follow_the_site_path() {
        let f = File { title: "T".into(), url: "https://zxaaa.net/DEMO/X%20Y.zip".into(), ..Default::default() };
        assert_eq!(cache_key(&f), "zxaaa/DEMO/X Y.zip");
        let g = File { title: String::new(), url: "https://zxaaa.net/ARHIVE/a.zip?x=1".into(), ..Default::default() };
        assert_eq!(cache_key(&g), "zxaaa/ARHIVE/a.zip");
    }
}
