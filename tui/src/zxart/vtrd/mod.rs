//! The vtrd.in panel (Virtual TR-DOS, the TR-DOS software archive): a
//! read-only folder tree beside zxart.ee's, on the same machinery (the
//! panel source, the HTTPS client, the download cache, the way back from an
//! opened copy). The root holds `Games` (sections of the site: Russian
//! games, demo versions, translations, remixes, `0-9`, `A`..`Z`), `Press`
//! (e-zines by the first letter of their name, a folder per magazine, a zip
//! per issue), `System`, `Demoz` and `GS`. A program is one zip: Enter downloads it into the cache and
//! opens it read-only, F5 copies the zip (or all the zips of folders).
//!
//! Each list is one page of the site, read when its folder is opened and
//! kept for the session (Ctrl+R reads again). The lists are plain HTML ([`parse`]).

pub mod lists;
pub mod parse;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use super::net::{self, NetError};
use super::{open, pc_safe, Node, NodeKind, Row, RowTarget, ZxArt, ZxReturn};
use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, PanelPick};
use crate::panel::{Item, ItemKind, PanelSource};
use crate::progress::ProgressCtx;
use lists::Group;
use parse::{Mag, Prog};

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "vtrd.in";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "vtrd.in is read-only";
const BASE: &str = "https://vtrd.in";
/// Largest list page and file taken.
const MAX_PAGE: u64 = 16 << 20;
const MAX_FILE: u64 = 256 << 20;
/// Most rows a search lists.
const MAX_ROWS: usize = 5000;
/// Files in a copy of folders that the question warns about (it takes long).
const MANY_FILES: usize = 1000;

/// The sections of the games list that are not letters: the page's `t=`
/// and the folder's name.
pub const SECTIONS: [(&str, &str); 5] =
    [("full_ver", "Russian games"), ("demo_ver", "Demo versions"), ("translat", "Translations"), ("remix", "Remixes"), ("123", "0-9")];

/// `(code, folder name)` of every section of the games list in the site's order.
pub fn sections() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = SECTIONS.iter().map(|(c, n)| (c.to_string(), n.to_string())).collect();
    v.extend(('a'..='z').map(|c| (c.to_string(), c.to_ascii_uppercase().to_string())));
    v
}

/// The name of section `code`.
fn section_name(code: &str) -> String {
    sections().into_iter().find(|(c, _)| c == code).map_or_else(|| code.to_string(), |(_, n)| n)
}

/// A folder of the vtrd.in panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    /// The top: `System`, `Demoz`, `Games`, `Press`, `GS`.
    Root,
    Games,
    /// A page of the games list by its `t=` code (`a`, `translat`).
    Section(String),
    Press,
    /// Magazines whose name starts with this (`A`, `0-9`, `#`).
    Letter(String),
    Magazine(String),
    /// `System`: the categories of the system page.
    System,
    /// One category of `System` by its name.
    SystemGroup(String),
    /// General Sound: one list.
    Gs,
    /// `Demoz`: Russian, Other and a folder per year.
    Demoz,
    /// A demo list page: `russian` or `other`.
    DemoList(String),
    /// The parties of a year.
    Year(u16),
    /// A party by its id (its folder holds the zip of all the works).
    Party(u32),
    /// Titles that contain the text (Alt+F7): under a section in it, under
    /// `Press` among the magazines, else among all the games.
    Search(String),
}

/// What the panel has read of the site.
#[derive(Default)]
pub struct State {
    games: HashMap<String, Arc<Vec<Prog>>>,
    press: HashMap<u8, Arc<Vec<Mag>>>,
    system: Option<Arc<Vec<Group>>>,
    gs: Option<Arc<Vec<Prog>>>,
    demo_years: Option<Arc<Vec<u16>>>,
    demo_lists: HashMap<String, Arc<Vec<Prog>>>,
    parties: HashMap<u16, Arc<Vec<(u32, String)>>>,
    party_files: HashMap<u32, Arc<Vec<Prog>>>,
    /// The lines of release pages read after a download, by release id.
    info: HashMap<String, Vec<String>>,
}

/// True if `path` is in the vtrd.in catalogue (zxart.ee's paths never are).
pub fn is_vtrd(path: &[Node]) -> bool {
    matches!(path.first().map(|n| &n.kind), Some(NodeKind::Vtrd(_)))
}

fn root_path() -> Vec<Node> {
    vec![Node { kind: NodeKind::Vtrd(Dir::Root), name: SITE.to_string() }]
}

/// The folders of the top in the site's menu order.
fn root_dirs() -> [(&'static str, Dir); 5] {
    [("System", Dir::System), ("Demoz", Dir::Demoz), ("Games", Dir::Games), ("Press", Dir::Press), ("GS", Dir::Gs)]
}

fn dir_row(d: Dir, info: String) -> Row {
    open(NodeKind::Vtrd(d), info)
}

fn file_row(p: &Prog) -> Row {
    Row { target: RowTarget::Vtrd(Box::new(p.clone())), info: String::new(), order: 0 }
}

/// An error of the network for the status line, naming this site.
fn net_error(e: NetError) -> String {
    e.to_string().replace("zxart.ee", SITE)
}

/// The address of `p`'s file.
pub fn url_of(p: &Prog) -> String {
    if p.path.starts_with('/') {
        format!("{BASE}{}", p.path)
    } else {
        p.path.clone()
    }
}

/// The cache key of `p`'s file: `vtrd/` and the site's path (each name safe for a PC).
fn cache_key(p: &Prog) -> String {
    let path = p.path.strip_prefix(BASE).unwrap_or(&p.path);
    let path = path.split(['?', '#']).next().unwrap_or("");
    let names: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(|s| pc_safe(&super::api::decode(s))).collect();
    format!("vtrd/{}", if names.is_empty() { "file.zip".to_string() } else { names.join("/") })
}

/// The folder of a magazine name: `A`..`Z`, `0-9`, `#` for the rest.
pub(in crate::zxart) fn letter_of(name: &str) -> String {
    match name.chars().next() {
        Some(c) if c.is_ascii_digit() => "0-9".into(),
        Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase().to_string(),
        _ => "#".into(),
    }
}

/// The press page that lists magazines of `letter` (`l=1`: `#`, digits, `A`..`N`).
fn press_page_of(letter: &str) -> u8 {
    match letter.chars().next() {
        Some(c) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() > 'N' => 2,
        _ => 1,
    }
}

/// The rows of games: the title, where two have one the version too.
fn game_rows(list: &[Prog]) -> Vec<(String, Row)> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for p in list {
        *count.entry(p.title.as_str()).or_insert(0) += 1;
    }
    list.iter()
        .map(|p| {
            let dup = count.get(p.title.as_str()).is_some_and(|n| *n > 1);
            let name = match (dup, p.version.as_str(), p.publisher.as_str()) {
                (true, v, _) if !v.is_empty() => format!("{} ({v})", p.title),
                (true, _, a) if !a.is_empty() => format!("{} ({a})", p.title),
                _ => p.title.clone(),
            };
            (name, file_row(p))
        })
        .collect()
}

fn contains_ci(hay: &str, needle_lower: &str) -> bool {
    hay.to_lowercase().contains(needle_lower)
}

impl ZxArt {
    /// One page of the site, `label` in the window (a page of a stage started by
    /// [`ZxArt::pages`], else a stage of its own).
    fn vtrd_get(&mut self, url: &str, label: &str, pg: &ProgressCtx) -> Result<Vec<u8>, String> {
        let counting = !self.batch;
        if counting {
            if !self.paging {
                pg.start("Loading", SITE, "", 1, 0);
                pg.set_unit("Pages");
            }
            pg.file(label, 0);
        }
        let bytes = net::get_retrying(&self.fetch, url, MAX_PAGE, pg).map_err(net_error)?;
        if counting {
            pg.completed();
        }
        Ok(bytes)
    }

    /// The programs of the games page `code`, read once.
    fn games_page(&mut self, code: &str, pg: &ProgressCtx) -> Result<Arc<Vec<Prog>>, String> {
        if let Some(v) = self.vtrd.games.get(code) {
            // A page of a counted stage counts, read or not.
            if self.paging && !self.batch {
                pg.file(&section_name(code), 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        let bytes = self.vtrd_get(&format!("{BASE}/games.php?t={code}"), &section_name(code), pg)?;
        let list = parse::parse_games(&parse::decode_page(&bytes));
        if list.is_empty() {
            return Err("vtrd.in sent no programs".into());
        }
        let list = Arc::new(list);
        self.vtrd.games.insert(code.to_string(), Arc::clone(&list));
        Ok(list)
    }

    /// The magazines of press page `n` (1: `#`, digits, `A`..`N`; 2: `O`..`Z`).
    fn press_page(&mut self, n: u8, pg: &ProgressCtx) -> Result<Arc<Vec<Mag>>, String> {
        if let Some(v) = self.vtrd.press.get(&n) {
            if self.paging && !self.batch {
                pg.file("Press", 0);
                pg.completed();
            }
            return Ok(Arc::clone(v));
        }
        let bytes = self.vtrd_get(&format!("{BASE}/press.php?l={n}"), "Press", pg)?;
        let list = parse::parse_press(&parse::decode_page(&bytes));
        if list.is_empty() {
            return Err("vtrd.in sent no magazines".into());
        }
        let list = Arc::new(list);
        self.vtrd.press.insert(n, Arc::clone(&list));
        Ok(list)
    }

    /// All magazines of the site (both pages).
    fn all_mags(&mut self, pg: &ProgressCtx) -> Result<Vec<Mag>, String> {
        self.pages(SITE, 2, 0, pg);
        let r = (|| Ok([self.press_page(1, pg)?, self.press_page(2, pg)?].iter().flat_map(|p| p.iter().cloned()).collect()))();
        self.end_pages();
        r
    }

    fn vtrd_text(&mut self, url: &str, label: &str, pg: &ProgressCtx) -> Result<String, String> {
        Ok(parse::decode_page(&self.vtrd_get(url, label, pg)?))
    }

    fn system(&mut self, pg: &ProgressCtx) -> Result<Arc<Vec<Group>>, String> {
        if let Some(v) = &self.vtrd.system {
            return Ok(Arc::clone(v));
        }
        let list = lists::parse_groups(&self.vtrd_text(&format!("{BASE}/system.php"), "System", pg)?);
        if list.is_empty() {
            return Err("vtrd.in sent no programs".into());
        }
        let list = Arc::new(list);
        self.vtrd.system = Some(Arc::clone(&list));
        Ok(list)
    }

    fn gs(&mut self, pg: &ProgressCtx) -> Result<Arc<Vec<Prog>>, String> {
        if let Some(v) = &self.vtrd.gs {
            return Ok(Arc::clone(v));
        }
        let page = self.vtrd_text(&format!("{BASE}/gs.php"), "GS", pg)?;
        let list: Vec<Prog> = lists::parse_groups(&page).into_iter().flat_map(|g| g.items).collect();
        if list.is_empty() {
            return Err("vtrd.in sent no programs".into());
        }
        let list = Arc::new(list);
        self.vtrd.gs = Some(Arc::clone(&list));
        Ok(list)
    }

    fn demo_years(&mut self, pg: &ProgressCtx) -> Result<Arc<Vec<u16>>, String> {
        if let Some(v) = &self.vtrd.demo_years {
            return Ok(Arc::clone(v));
        }
        let list = lists::parse_demo_years(&self.vtrd_text(&format!("{BASE}/skin/demos_top.php"), "Demoz", pg)?);
        if list.is_empty() {
            return Err("vtrd.in sent no years".into());
        }
        let list = Arc::new(list);
        self.vtrd.demo_years = Some(Arc::clone(&list));
        Ok(list)
    }

    fn demo_list(&mut self, code: &str, pg: &ProgressCtx) -> Result<Arc<Vec<Prog>>, String> {
        if let Some(v) = self.vtrd.demo_lists.get(code) {
            return Ok(Arc::clone(v));
        }
        let list = lists::parse_demos(&self.vtrd_text(&format!("{BASE}/{code}.php"), "Demoz", pg)?);
        if list.is_empty() {
            return Err("vtrd.in sent no demos".into());
        }
        let list = Arc::new(list);
        self.vtrd.demo_lists.insert(code.to_string(), Arc::clone(&list));
        Ok(list)
    }

    fn parties(&mut self, year: u16, pg: &ProgressCtx) -> Result<Arc<Vec<(u32, String)>>, String> {
        if let Some(v) = self.vtrd.parties.get(&year) {
            return Ok(Arc::clone(v));
        }
        let list = lists::parse_parties(&self.vtrd_text(&format!("{BASE}/skin/party.php?year={year}"), &year.to_string(), pg)?);
        if list.is_empty() {
            return Err("vtrd.in sent no parties".into());
        }
        let list = Arc::new(list);
        self.vtrd.parties.insert(year, Arc::clone(&list));
        Ok(list)
    }

    fn party_files(&mut self, id: u32, pg: &ProgressCtx) -> Result<Arc<Vec<Prog>>, String> {
        if let Some(v) = self.vtrd.party_files.get(&id) {
            return Ok(Arc::clone(v));
        }
        let list = lists::parse_party(&self.vtrd_text(&format!("{BASE}/demo.php?party={id}"), "Party", pg)?);
        if list.is_empty() {
            return Err("vtrd.in sent no files".into());
        }
        let list = Arc::new(list);
        self.vtrd.party_files.insert(id, Arc::clone(&list));
        Ok(list)
    }

    /// Every program of all the games pages (31 requests the first time).
    fn all_games(&mut self, pg: &ProgressCtx) -> Result<Vec<Arc<Vec<Prog>>>, String> {
        let secs = sections();
        self.pages(SITE, secs.len(), 0, pg);
        let r = secs.iter().map(|(c, _)| self.games_page(c, pg)).collect();
        self.end_pages();
        r
    }

    /// The programs a search folder at the end of `path` holds, or the
    /// magazines when it is under `Press`.
    fn search_rows(&mut self, path: &[Node], text: &str, pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let t = text.to_lowercase();
        let before = &path[..path.len().saturating_sub(1)];
        let under = |f: &dyn Fn(&Dir) -> bool| before.iter().any(|n| matches!(&n.kind, NodeKind::Vtrd(d) if f(d)));
        let mut rows: Vec<(String, Row)> = Vec::new();
        if under(&|d| matches!(d, Dir::Press | Dir::Letter(_) | Dir::Magazine(_))) {
            for m in self.all_mags(pg)? {
                if contains_ci(&m.name, &t) {
                    rows.push((m.name.clone(), dir_row(Dir::Magazine(m.name.clone()), thousands(m.issues.len() as u64))));
                }
            }
            return Ok(rows);
        }
        let section = before.iter().rev().find_map(|n| match &n.kind {
            NodeKind::Vtrd(Dir::Section(c)) => Some(c.clone()),
            _ => None,
        });
        let pages = match section {
            Some(c) => vec![self.games_page(&c, pg)?],
            None => self.all_games(pg)?,
        };
        // The pages overlap (a translation is in its letter too): a file once.
        let mut seen = HashSet::new();
        let found: Vec<Prog> = pages
            .iter()
            .flat_map(|p| p.iter())
            .filter(|p| contains_ci(&p.title, &t) && seen.insert(p.path.to_lowercase()))
            .take(MAX_ROWS)
            .cloned()
            .collect();
        rows.extend(game_rows(&found));
        Ok(rows)
    }

    /// The rows of the vtrd.in folder at the end of `path`.
    pub(in crate::zxart) fn vtrd_list(&mut self, path: &[Node], pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let Some(NodeKind::Vtrd(dir)) = path.last().map(|n| &n.kind) else { return Err("No such folder".into()) };
        Ok(match dir {
            Dir::Root => root_dirs().into_iter().map(|(n, d)| (n.to_string(), dir_row(d, String::new()))).collect(),
            Dir::Games => sections()
                .into_iter()
                .map(|(code, name)| {
                    let n = self.vtrd.games.get(&code).map(|v| thousands(v.len() as u64)).unwrap_or_default();
                    (name, dir_row(Dir::Section(code), n))
                })
                .collect(),
            Dir::Section(code) => game_rows(&self.games_page(code, pg)?),
            Dir::Press => {
                let mags = self.all_mags(pg)?;
                let mut by: HashMap<String, usize> = HashMap::new();
                for m in &mags {
                    *by.entry(letter_of(&m.name)).or_insert(0) += 1;
                }
                let mut letters: Vec<String> = by.keys().cloned().collect();
                // `#`, `0-9`, `A`..`Z`.
                letters.sort_by_key(|l| (l != "#", l != "0-9", l.clone()));
                letters.into_iter().map(|l| (l.clone(), dir_row(Dir::Letter(l.clone()), thousands(by[&l] as u64)))).collect()
            }
            Dir::Letter(l) => {
                let page = self.press_page(press_page_of(l), pg)?;
                page.iter()
                    .filter(|m| letter_of(&m.name) == *l)
                    .map(|m| (m.name.clone(), dir_row(Dir::Magazine(m.name.clone()), thousands(m.issues.len() as u64))))
                    .collect()
            }
            Dir::Magazine(name) => {
                let letter = letter_of(name);
                let page = self.press_page(press_page_of(&letter), pg)?;
                let mag = page.iter().find(|m| m.name == *name).ok_or("No such magazine: go up and open it again")?;
                mag.issues
                    .iter()
                    .map(|i| {
                        let mut p = i.clone();
                        p.title = format!("{name} {}", i.title);
                        (p.title.clone(), file_row(&p))
                    })
                    .collect()
            }
            Dir::System => {
                let groups = self.system(pg)?;
                groups.iter().map(|g| (g.name.clone(), dir_row(Dir::SystemGroup(g.name.clone()), String::new()))).collect()
            }
            Dir::SystemGroup(name) => {
                let groups = self.system(pg)?;
                let g = groups.iter().find(|g| g.name == *name).ok_or("No such category: go up and open it again")?;
                game_rows(&g.items)
            }
            Dir::Gs => game_rows(&self.gs(pg)?),
            Dir::Demoz => {
                let mut rows = vec![
                    ("Russian".to_string(), dir_row(Dir::DemoList("russian".into()), String::new())),
                    ("Other".to_string(), dir_row(Dir::DemoList("other".into()), String::new())),
                ];
                for y in self.demo_years(pg)?.iter() {
                    rows.push((y.to_string(), dir_row(Dir::Year(*y), String::new())));
                }
                rows
            }
            Dir::DemoList(code) => game_rows(&self.demo_list(code, pg)?),
            Dir::Year(y) => self.parties(*y, pg)?.iter().map(|(id, n)| (n.clone(), dir_row(Dir::Party(*id), String::new()))).collect(),
            Dir::Party(id) => game_rows(&self.party_files(*id, pg)?),
            Dir::Search(text) => self.search_rows(path, text, pg)?,
        })
    }

    // ------------------------------------------------------------ files

    /// `p`'s file on disk: from the cache, or downloaded now when `fetch`.
    pub(in crate::zxart) fn prog_file(&self, p: &Prog, fetch: bool, pg: &ProgressCtx) -> Result<Option<PathBuf>, String> {
        let key = cache_key(p);
        if let Some(f) = self.cache.get(&key) {
            return Ok(Some(f));
        }
        if !fetch {
            return Ok(None);
        }
        let size = p.size().unwrap_or(0);
        // Enter, F3: a stage of its own; a copy has started one for all its files.
        if !self.batch {
            if pg.progress().title != "Download" {
                pg.start("Download", SITE, "", 1, size);
            }
            pg.file(&p.file_name(), size);
        }
        let data = net::get_retrying(&self.fetch, &url_of(p), MAX_FILE, pg).map_err(|e| match e {
            NetError::Status(404 | 403 | 410) => format!("{}: not on vtrd.in any more", p.file_name()),
            e => net_error(e),
        })?;
        let f = self.put(&key, &data).map_err(|e| format!("Cannot keep {}: {e}", p.file_name()))?;
        Ok(Some(f))
    }

    /// The release page of `p`, read once (best effort: nothing on a failure).
    fn read_release(&mut self, p: &Prog) {
        let Some(id) = &p.release else { return };
        if self.vtrd.info.contains_key(id) {
            return;
        }
        let url = format!("{BASE}/release.php?r={id}");
        if let Ok(bytes) = self.fetch.get(&url, 1 << 20, &mut |_| true) {
            let lines = parse::parse_release(&parse::decode_page(&bytes));
            self.vtrd.info.insert(id.clone(), lines);
        }
    }
}

// ---------------------------------------------------------------- the panel

/// The drive menu's `vtrd.in`: panel `side` shows the catalogue (a panel on it stays).
/// The lists read are forgotten (as by Ctrl+R): the site is asked again.
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    app.zxart.vtrd = State::default();
    super::reopen(app, side, root_path(), is_vtrd)
}

/// Alt+F7 on the vtrd.in panel: titles that contain `text`, in the section
/// the panel is in (in the magazines under `Press`), else in all of them.
pub fn search(app: &mut App, text: &str) -> AppResult {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let Some((_, here)) = super::active_path(app) else { return Ok(()) };
    // Under a section or `Press` the search stays in it, else it covers all the games.
    let mut path = root_path();
    if let Some(i) = here.iter().position(|n| matches!(&n.kind, NodeKind::Vtrd(Dir::Section(_) | Dir::Press))) {
        path = here[..=i].to_vec();
    }
    path.push(Node { kind: NodeKind::Vtrd(Dir::Search(text.to_string())), name: format!("Search {text}") });
    super::show(app, app.focus, path, None)
}

/// Enter on `item` of the vtrd.in panel: a folder opens, `..` goes up (at the
/// top: back to the PC folder), a program is downloaded into the cache and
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
            RowTarget::Vtrd(p) => {
                super::sync(app);
                let pg = app.progress.clone();
                let Some(file) = app.zxart.prog_file(p, true, &pg)? else { return Ok(()) };
                app.zxart.read_release(p);
                let back = ZxReturn { home, path, select: item.name.clone(), inner: file.clone(), sd: None };
                super::open_copy(app.active_mut(), file, &p.file_name(), back)?;
                super::sync(app);
                Ok(())
            }
            RowTarget::File { .. } | RowTarget::Zxdb(_) | RowTarget::Tosec(_) | RowTarget::Zxaaa(_) | RowTarget::QlDist(_) => Ok(()),
        },
        _ => Ok(()),
    }
}

/// The file row `item` for the viewer: its name and data, downloaded when `fetch`.
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    let RowTarget::Vtrd(p) = &row.target else { return Ok(None) };
    let Some(file) = app.zxart.prog_file(p, fetch, &app.progress)? else { return Ok(None) };
    let len = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if len > MAX_FILE {
        return Err("The file is too large".into());
    }
    let data = fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    Ok(Some((p.file_name(), data)))
}

// ---------------------------------------------------------------- info panel

fn field(label: &str, value: &str) -> String {
    format!("{label:<9} {value}")
}

impl ZxArt {
    fn prog_lines(&self, p: &Prog) -> Vec<String> {
        let mut out = vec![field("Title:", &p.title)];
        if !p.publisher.is_empty() {
            out.push(field("Made by:", &p.publisher));
        }
        if !p.version.is_empty() {
            out.push(field("Release:", &p.version));
        }
        if !p.kind.is_empty() {
            out.push(field("Kind:", &p.kind));
        }
        if !p.desc.is_empty() {
            out.push(field("About:", &p.desc));
        }
        if let Some(s) = p.sectors {
            out.push(field("Sectors:", &format!("{} ({} bytes)", thousands(s), thousands(s * 256))));
        }
        if let Some(b) = p.bytes {
            out.push(field("Size:", &format!("{} bytes", thousands(b))));
        }
        out.push(field("File:", &p.file_name()));
        match self.cache.path(&cache_key(p)) {
            f if f.is_file() => {
                let len = fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                out.push(field("Cached:", &format!("yes, {} bytes", thousands(len))));
            }
            _ => out.push(field("Cached:", "no (Enter, F3, F5 download it)")),
        }
        if let Some(id) = &p.release {
            out.push(field("Page:", &format!("{SITE}/release.php?r={}", &id[..id.len().min(8)])));
            if let Some(lines) = self.vtrd.info.get(id) {
                out.push(String::new());
                for l in lines {
                    out.extend(super::wrap(l, super::WRAP + 8));
                }
            }
        }
        out
    }

    fn vtrd_node_lines(&self, dir: &Dir, name: &str) -> Vec<String> {
        match dir {
            Dir::Root => vec![field("Site:", SITE), "Virtual TR-DOS: the archive of".into(), "TR-DOS software".into()],
            Dir::Games => vec![field("Folder:", name), field("Sections:", &sections().len().to_string())],
            Dir::Section(code) => {
                let mut out = vec![field("Section:", name)];
                out.extend(self.vtrd.games.get(code).map(|v| field("Programs:", &thousands(v.len() as u64))));
                out
            }
            Dir::Press => vec![field("Folder:", name), "E-zines by the first letter of their name".into()],
            Dir::Letter(_) => vec![field("Letter:", name)],
            Dir::Magazine(n) => {
                let mag = self.vtrd.press.values().flat_map(|p| p.iter()).find(|m| m.name == *n);
                let mut out = vec![field("Magazine:", n)];
                out.extend(mag.map(|m| field("Issues:", &m.issues.len().to_string())));
                out
            }
            Dir::System => vec![field("Folder:", name), "System software by category".into()],
            Dir::SystemGroup(_) => vec![field("Category:", name)],
            Dir::Gs => vec![field("Folder:", name), "General Sound software".into()],
            Dir::Demoz => vec![field("Folder:", name), "Demos: Russian, other, by party".into()],
            Dir::DemoList(_) => vec![field("List:", name)],
            Dir::Year(y) => vec![field("Year:", &y.to_string())],
            Dir::Party(_) => vec![field("Party:", name)],
            Dir::Search(t) => vec![field("Search:", t)],
        }
    }
}

/// The info panel lines of `item` of the active vtrd.in panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = super::active_path(app) else { return Vec::new() };
    match &item.kind {
        ItemKind::Parent => match path.last() {
            Some(Node { kind: NodeKind::Vtrd(d), name }) => z.vtrd_node_lines(d, name),
            _ => Vec::new(),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(NodeKind::Vtrd(d)) => z.vtrd_node_lines(d, &item.name),
            RowTarget::Vtrd(p) => z.prog_lines(p),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- copy (F5)

/// One file of a copy: its place below the target (PC names) and the program.
struct Planned {
    dest: Vec<String>,
    prog: Prog,
}

/// A name that is not in `seen` yet (`seen` takes it): `a.zip`, `a_2.zip`...
pub(in crate::zxart) fn unique_dest(seen: &mut HashSet<String>, mut dest: Vec<String>) -> Vec<String> {
    let name = dest.pop().unwrap_or_default();
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.clone(), String::new()),
    };
    let key = |d: &[String], n: &str| format!("{}/{}", d.join("/"), n.to_lowercase());
    let mut n = name;
    let mut k = 1;
    while !seen.insert(key(&dest, &n)) {
        k += 1;
        n = format!("{stem}_{k}{ext}");
    }
    dest.push(n);
    dest
}

impl ZxArt {
    /// The files below the folder at the end of `path` (named `dest` on the
    /// target), added to `out`: a program one zip, a magazine its issues...
    fn expand(&mut self, path: &[Node], dest: Vec<String>, out: &mut Vec<Planned>, seen: &mut HashSet<String>, pg: &ProgressCtx) -> Result<(), String> {
        let Some(NodeKind::Vtrd(dir)) = path.last().map(|n| &n.kind) else { return Ok(()) };
        let sub = |d: Dir, name: &str| {
            let mut p = path.to_vec();
            p.push(Node { kind: NodeKind::Vtrd(d), name: name.to_string() });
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
                    self.expand(&sub(d, n), with(n), out, seen, pg)?;
                }
            }
            Dir::Games => {
                for (code, name) in sections() {
                    self.expand(&sub(Dir::Section(code), &name), with(&name), out, seen, pg)?;
                }
            }
            Dir::Press => {
                let letters: Vec<_> = {
                    let mags = self.all_mags(pg)?;
                    let mut l: Vec<String> = mags.iter().map(|m| letter_of(&m.name)).collect();
                    l.sort();
                    l.dedup();
                    l
                };
                for l in letters {
                    self.expand(&sub(Dir::Letter(l.clone()), &l), with(&l), out, seen, pg)?;
                }
            }
            Dir::Letter(l) => {
                let names: Vec<String> = self.press_page(press_page_of(l), pg)?.iter().filter(|m| letter_of(&m.name) == *l).map(|m| m.name.clone()).collect();
                for n in names {
                    self.expand(&sub(Dir::Magazine(n.clone()), &n), with(&n), out, seen, pg)?;
                }
            }
            _ => {
                let rows = self.vtrd_list(path, pg)?;
                for (name, row) in rows {
                    match &row.target {
                        RowTarget::Vtrd(p) => {
                            let d = unique_dest(seen, with(&p.file_name()));
                            out.push(Planned { dest: d, prog: (**p).clone() });
                        }
                        RowTarget::Open(NodeKind::Vtrd(d)) => self.expand(&sub(d.clone(), &name), with(&name), out, seen, pg)?,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}

/// True if a pick is a vtrd.in row.
pub fn is_pick(p: &PanelPick) -> bool {
    match p {
        PanelPick::ZxArt { row, .. } => matches!(row.target, RowTarget::Vtrd(_) | RowTarget::Open(NodeKind::Vtrd(_))),
        _ => false,
    }
}

/// F5 (or a drag) of `picks` of the vtrd.in panel `from` into panel `to`:
/// programs are downloaded into a staging folder and copied from there (a
/// PC folder as they are, an SD image with them, another image as PC files);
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
    let progs: Vec<(String, Prog)> = rows()
        .filter_map(|(_, r)| match &r.target {
            RowTarget::Vtrd(p) => Some((pc_safe(&p.file_name()), (**p).clone())),
            _ => None,
        })
        .collect();
    if progs.is_empty() {
        return Err("Nothing to copy".into());
    }
    super::sync(app);
    let stage = app.zxart.cache.stage();
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| format!("Cannot make {}: {e}", stage.display()))?;
    let bytes: u64 = progs.iter().filter_map(|(_, p)| p.size()).sum();
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, progs.len(), bytes);
    let mut staged = Vec::new();
    let mut tops = Vec::new();
    let r = (|| -> Result<(), String> {
        let mut seen = HashSet::new();
        for (name, p) in &progs {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            let file = app.zxart.prog_file(p, true, &pg)?.ok_or("No file")?;
            pg.completed();
            let dest = unique_dest(&mut seen, vec![name.clone()]);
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
    let plan = plan_of(app, from, picks)?;
    if plan.is_empty() {
        return Err("Nothing to copy".into());
    }
    let n = plan.len();
    let mut lines = vec![format!("Copy {} files from vtrd.in", thousands(n as u64)), "(one download per file)?".to_string()];
    if n > MANY_FILES {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// Every file of `picks` of panel `from`, with where each goes.
fn plan_of(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<Vec<Planned>, String> {
    plan_ranges(app, from, picks).map(|p| p.0)
}

/// [plan_of], and for each pick the files of the plan that are its (a range).
fn plan_ranges(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<(Vec<Planned>, super::Ranges), String> {
    let here = match &app.panel(from).source {
        PanelSource::ZxArt { path, .. } => path.clone(),
        _ => Vec::new(),
    };
    let pg = app.progress.clone();
    let mut out = Vec::new();
    let mut ranges = Vec::new();
    let mut seen = HashSet::new();
    for pick in picks {
        let PanelPick::ZxArt { name, row } = pick else { continue };
        let before = out.len();
        match &row.target {
            RowTarget::Vtrd(p) => {
                let d = unique_dest(&mut seen, vec![pc_safe(&p.file_name())]);
                out.push(Planned { dest: d, prog: (**p).clone() });
            }
            RowTarget::Open(NodeKind::Vtrd(d)) => {
                let mut path = here.clone();
                path.push(Node { kind: NodeKind::Vtrd(d.clone()), name: name.clone() });
                app.zxart.expand(&path, vec![pc_safe(name)], &mut out, &mut seen, &pg)?;
            }
            _ => {}
        }
        ranges.push((name.clone(), before..out.len()));
    }
    Ok((out, ranges))
}

/// The confirmed copy of `picks` into panel `to`: file after file downloaded
/// (kept in the cache) and written straight to the target, in the folders
/// of the site (`Games/A/...`). A file that is there already is skipped (a copy cut short
/// goes on with F5 again); one that fails is named at the end.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    let target = super::Target::of(app, to)?;
    let (plan, ranges) = plan_ranges(app, from, picks)?;
    let pg = app.progress.clone();
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", SITE, &to_text, plan.len(), 0);
    pg.set_tally(&super::CopyDone::default().tally());
    // The sizes the site lists are not the downloads' (many none, others the
    // disk's sectors, the zip smaller): the time left goes by the mean size of the
    // files downloaded so far.
    super::sync(app);
    app.zxart.batch = true;
    let mut done = super::CopyDone::default();
    let r = write_all(app, &target, &plan, &mut done, &pg);
    app.zxart.batch = false;
    // The picks all of whose files were written (or there) lose their marks.
    if !keep {
        let whole: Vec<String> = ranges.iter().filter(|(_, r)| done.whole(r)).map(|(n, _)| n.clone()).collect();
        super::unmark(app, from, &whole);
    }
    let _ = app.panel_mut(to).reload();
    match r {
        Err(e) => Err(format!("{e}\n\n{}", done.report().replace("programs", "files"))),
        Ok(()) if done.failed.is_empty() => Err(format!("Done: {}", done.counts().replace("programs", "files"))),
        Ok(()) => Err(done.report().replace("programs", "files")),
    }
}

fn write_all(app: &mut App, target: &super::Target, plan: &[Planned], done: &mut super::CopyDone, pg: &ProgressCtx) -> AppResult {
    let mut sd = match target {
        super::Target::Sd { img, .. } => Some(zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot write the SD image: {e}"))?),
        super::Target::Pc(_) => None,
    };
    let r = (|| -> AppResult {
        for (at, p) in plan.iter().enumerate() {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            let name = p.dest.join("/");
            // As TOSEC's copy: the folder, the file below it.
            let (file, folder) = p.dest.split_last().map_or((String::new(), Vec::new()), |(f, d)| (f.clone(), d.to_vec()));
            pg.file(&folder.join("/"), p.prog.size().unwrap_or(0));
            pg.set_item(&file);
            pg.set_tally(&done.tally());
            let one = (|| -> Result<bool, String> {
                // There already: not downloaded again.
                match (target, sd.as_ref()) {
                    (super::Target::Pc(dir), _) => {
                        let mut f = dir.clone();
                        f.extend(&p.dest);
                        // Whole: its size when the site gives it (the sectors are the
                        // disk's, not the file's), a zip that opens.
                        if super::whole_at(&f, p.prog.bytes.unwrap_or(0)) {
                            return Ok(false);
                        }
                    }
                    (super::Target::Sd { dir, .. }, Some(w)) if w.exists(&format!("{dir}{name}")) == Some(false) => return Ok(false),
                    _ => {}
                }
                let file = app.zxart.prog_file(&p.prog, true, pg)?.ok_or("No file")?;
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
            })();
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
            done.finished = at + 1;
        }
        Ok(())
    })();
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
    fn letters_pages_and_keys() {
        assert_eq!(letter_of("#Z80"), "#");
        assert_eq!(letter_of("20"), "0-9");
        assert_eq!(letter_of("acid"), "A");
        assert_eq!(letter_of("Журнал"), "#");
        assert_eq!(press_page_of("A"), 1);
        assert_eq!(press_page_of("N"), 1);
        assert_eq!(press_page_of("O"), 2);
        assert_eq!(press_page_of("0-9"), 1);
        assert_eq!(press_page_of("#"), 1);
        let p = Prog {
            title: "T".into(),
            path: "/gamez/a/A B.zip".into(),
            publisher: String::new(),
            version: String::new(),
            kind: String::new(),
            sectors: None,
            bytes: None,
            release: None,
            ..Default::default()
        };
        assert_eq!(cache_key(&p), "vtrd/gamez/a/A B.zip");
        assert_eq!(url_of(&p), "https://vtrd.in/gamez/a/A B.zip");
        let mut q = p.clone();
        q.path = "https://vtrd.in/demo_ver/X%20Y.zip".into();
        assert_eq!(cache_key(&q), "vtrd/demo_ver/X Y.zip");
    }

    #[test]
    fn repeated_destination_names_get_numbers() {
        let mut seen = HashSet::new();
        let a = unique_dest(&mut seen, vec!["A".into(), "x.zip".into()]);
        let b = unique_dest(&mut seen, vec!["A".into(), "X.ZIP".into()]);
        let c = unique_dest(&mut seen, vec!["B".into(), "x.zip".into()]);
        assert_eq!(a, ["A", "x.zip"]);
        assert_eq!(b, ["A", "X_2.ZIP"]);
        assert_eq!(c, ["B", "x.zip"]);
    }
}
