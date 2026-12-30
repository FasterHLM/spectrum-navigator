//! The TOSEC panel (the Sinclair sets of the Tosec project on archive.org: the
//! ZX Spectrum one of September 2023, the QL and ZX81 ones of 2012): a
//! read-only folder tree beside ZXDB's, on the same machinery. As in the
//! TOSEC tree the root holds `Sinclair`, that the machines, a machine a folder
//! per category (the ZX Spectrum's are the zips of its item: `Games`,
//! `Music`...; another machine's come from its one zip), a category the letters (`#`, `0-9`, `A`..`Z`), a letter
//! the titles (a folder each, as TOSEC names them), a title its files (tape and
//! disk images, snapshots, scans, named by the TOSEC convention).
//!
//! The lists come from the contents page of each category's zip ([`listing`]),
//! read the first time the category is opened and kept in the cache folder
//! ([`update`]); Ctrl+R reads them again. A file is downloaded from inside the
//! zip, one request each ([`File::job`]).

pub mod listing;
pub mod update;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::flat::{self, unique_dest, Planned};
use super::parallel::{Job, MAX_FILE};
use super::{open, pc_safe, Node, NodeKind, Row, RowTarget, ZxArt, ZxReturn};
use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, PanelPick};
use crate::panel::{Item, ItemKind, PanelSource};
use crate::progress::ProgressCtx;
use listing::{Listing, Title};
use update::{cat_key, split_key, Categories, MACHINES, SPECTRUM};

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "TOSEC";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "TOSEC is read-only";
/// What Alt+F7 says outside a category.
pub const OPEN_CATEGORY: &str = "Open a category to search it";
/// Most titles a search lists.
const MAX_SEARCH: usize = 5000;
/// Titles in a copy of folders that the question warns about (it takes long).
const MANY_TITLES: usize = 200;

/// A folder of the TOSEC panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    /// The top: `Sinclair`.
    Root,
    /// `Sinclair`: the machines.
    Vendor,
    /// A machine (`ZX Spectrum`, `QL`, `ZX81`): its categories.
    Machine(String),
    /// A category by its key (`Games`, `ZX81/Games`: [`update::cat_key`]): its letters.
    Category(String),
    /// Titles of a category whose name starts with `letter` (`#`, `0-9`, `A`..`Z`).
    Letter { cat: String, letter: String },
    /// Titles of a category that contain the text (Alt+F7).
    Search { cat: String, text: String },
    /// A title: its files.
    Title { cat: String, name: String },
}

/// A file of a title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct File {
    pub cat: String,
    pub title: String,
    /// The name the panel shows.
    pub name: String,
    /// The path in the category's zip.
    pub inner: String,
    /// Bytes (0: not given).
    pub size: u64,
}

impl File {
    pub fn size(&self) -> Option<u64> {
        (self.size > 0).then_some(self.size)
    }

    /// The cache key: `tosec/` and the category, title and name (each safe for a PC).
    fn cache_key(&self) -> String {
        format!("tosec/{}/{}/{}", pc_safe(&self.cat), pc_safe(&self.title), pc_safe(&self.name))
    }

    /// What gets the file: one request for it inside the zip.
    pub fn job(&self) -> Job {
        Job {
            key: self.cache_key(),
            urls: vec![update::file_url(&self.cat, &self.inner)],
            name: self.name.clone(),
            size: self.size,
            site: SITE,
            gone: ": not in the TOSEC set",
            challenge: false,
            member: None,
        }
    }
}

/// What the panel has read of TOSEC.
#[derive(Default)]
pub struct State {
    /// The categories (read when first needed).
    pub(in crate::zxart) cats: Option<Arc<Categories>>,
    /// The listings of the categories opened, by name.
    pub(in crate::zxart) listings: HashMap<String, Arc<Listing>>,
    /// The categories of the machines of one zip (QL, ZX81), by machine.
    pub(in crate::zxart) mcats: HashMap<String, Arc<Categories>>,
}

/// True if `path` is in the TOSEC catalogue.
pub fn is_tosec(path: &[Node]) -> bool {
    matches!(path.first().map(|n| &n.kind), Some(NodeKind::Tosec(_)))
}

fn root_path() -> Vec<Node> {
    vec![Node { kind: NodeKind::Tosec(Dir::Root), name: SITE.to_string() }]
}

/// The folder below the root, as in the TOSEC tree.
pub const VENDOR: &str = "Sinclair";

/// The path to the folder holding `machine`'s categories.
fn categories_path(machine: &str) -> Vec<Node> {
    let mut path = root_path();
    path.push(Node { kind: NodeKind::Tosec(Dir::Vendor), name: VENDOR.to_string() });
    path.push(Node { kind: NodeKind::Tosec(Dir::Machine(machine.to_string())), name: machine.to_string() });
    path
}

fn dir_row(d: Dir, info: String) -> Row {
    open(NodeKind::Tosec(d), info)
}

/// The category folder among `path`'s folders, if any.
fn category_in(path: &[Node]) -> Option<&str> {
    path.iter().find_map(|n| match &n.kind {
        NodeKind::Tosec(Dir::Category(c)) => Some(c.as_str()),
        _ => None,
    })
}

/// `3 files`.
fn files_text(n: usize) -> String {
    if n == 1 {
        "1 file".to_string()
    } else {
        format!("{n} files")
    }
}

/// The files of `t` as the panel offers them, in order, a name met again numbered.
fn files_of(l: &Listing, cat: &str, t: &Title) -> Vec<File> {
    let mut seen = std::collections::HashSet::new();
    t.files
        .iter()
        .map(|f| {
            let name = f.rel.replace('/', " - ");
            let mut shown = name.clone();
            let mut k = 1;
            while !seen.insert(shown.to_lowercase()) {
                k += 1;
                shown = super::zxdb::unique_name(&name, k);
            }
            File { cat: cat.to_string(), title: t.name.clone(), name: shown, inner: l.inner(t, f), size: f.size }
        })
        .collect()
}

impl ZxArt {
    fn tosec_title_rows(cat: &str, titles: Vec<&Title>) -> Vec<(String, Row)> {
        titles
            .into_iter()
            .map(|t| (t.name.clone(), dir_row(Dir::Title { cat: cat.to_string(), name: t.name.clone() }, files_text(t.files.len()))))
            .collect()
    }

    /// The rows of the TOSEC folder at the end of `path`. A category is read (from
    /// archive.org, once) when it is opened.
    pub(in crate::zxart) fn tosec_list(&mut self, path: &[Node], pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let Some(NodeKind::Tosec(dir)) = path.last().map(|n| &n.kind) else { return Err("No such folder".into()) };
        Ok(match dir {
            Dir::Root => vec![(VENDOR.to_string(), dir_row(Dir::Vendor, String::new()))],
            Dir::Vendor => MACHINES.iter().map(|(m, _)| (m.to_string(), dir_row(Dir::Machine(m.to_string()), String::new()))).collect(),
            Dir::Machine(m) => {
                let cats = self.tosec_machine_categories(m, pg)?;
                cats.list.iter().map(|c| (c.name.clone(), dir_row(Dir::Category(cat_key(m, &c.name)), String::new()))).collect()
            }
            Dir::Category(cat) => {
                let l = self.tosec_listing(cat, pg)?;
                l.letters().into_iter().map(|(letter, _)| (letter.clone(), dir_row(Dir::Letter { cat: cat.clone(), letter }, String::new()))).collect()
            }
            Dir::Letter { cat, letter } => {
                let l = self.tosec_listing(cat, pg)?;
                Self::tosec_title_rows(cat, l.in_letter(letter))
            }
            Dir::Search { cat, text } => {
                let l = self.tosec_listing(cat, pg)?;
                let (found, total) = l.search(text, MAX_SEARCH);
                self.cut(found.len(), total as u64);
                Self::tosec_title_rows(cat, found)
            }
            Dir::Title { cat, name } => {
                let l = self.tosec_listing(cat, pg)?;
                let t = l.title(name).ok_or("No such title: Ctrl+R reads the category again")?;
                files_of(&l, cat, t)
                    .into_iter()
                    .map(|f| (f.name.clone(), Row { target: RowTarget::Tosec(Box::new(f)), info: String::new(), order: 0 }))
                    .collect()
            }
        })
    }
}

// ---------------------------------------------------------------- the panel

/// The drive menu's `TOSEC`: panel `side` shows the catalogue (a panel on it
/// stays). The categories are read from archive.org the first time, without a
/// question: the progress window shows it, Esc stops it.
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    if matches!(&app.panel(side).source, PanelSource::ZxArt { path, .. } if is_tosec(path)) {
        return Ok(());
    }
    super::show(app, side, root_path(), None)
}

/// Ctrl+R on the TOSEC panel: at the root the list of categories is read again
/// and the listings dropped, inside a category its listing is read again.
pub fn reread(app: &mut App, path: Vec<Node>) -> AppResult {
    super::sync(app);
    let pg = app.progress.clone();
    let cat = category_in(&path).map(str::to_string);
    app.zxart.tosec_refresh(cat.as_deref(), &pg)?;
    let name = app.active().current().map(|i| i.name.clone());
    super::show(app, app.focus, path, name.as_deref())
}

/// Alt+F7 on the TOSEC panel: the titles of the category the panel is in that contain `text`.
pub fn search(app: &mut App, text: &str) -> AppResult {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let Some((_, here)) = super::active_path(app) else { return Ok(()) };
    let Some(cat) = category_in(&here) else { return Err(OPEN_CATEGORY.into()) };
    let mut path = categories_path(split_key(cat).map_or(SPECTRUM, |(m, _)| m));
    path.push(Node { kind: NodeKind::Tosec(Dir::Category(cat.to_string())), name: update::cat_name(cat).to_string() });
    path.push(Node { kind: NodeKind::Tosec(Dir::Search { cat: cat.to_string(), text: text.to_string() }), name: format!("Search {text}") });
    super::show(app, app.focus, path, None)
}

/// Enter on `item` of the TOSEC panel: a folder opens, `..` goes up (at the
/// top: back to the PC folder), an image (or zip) file is downloaded into the
/// cache and opened read-only; any other file is left alone.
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
            RowTarget::Tosec(f) => {
                // Not an image (by its name, or too large): Enter does nothing, as on a PC file.
                let container = zxsn_core::zip::is_zip_name(&f.name) || zxsn_core::sd::is_sd_name(&f.name);
                if !container && (f.size > super::MAX_IMAGE_BYTES || !super::image_ext(&f.name)) {
                    return Ok(());
                }
                super::sync(app);
                let pg = app.progress.clone();
                let Some(file) = app.zxart.job_file(&f.job(), true, &pg)? else { return Ok(()) };
                let back = ZxReturn { home, path, select: item.name.clone(), inner: file.clone(), sd: None };
                super::open_copy(app.active_mut(), file, &f.name, back)?;
                super::sync(app);
                Ok(())
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- info panel

fn field(label: &str, value: &str) -> String {
    format!("{label:<9} {value}")
}

impl ZxArt {
    fn tosec_listing_lines(&self, cat: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(l) = self.tosec.listings.get(cat) {
            out.push(field("Titles:", &thousands(l.titles.len() as u64)));
            out.push(field("Files:", &thousands(l.file_count() as u64)));
            out.push(field("Listing:", &l.stamp));
            out.push("Ctrl+R reads it again".into());
        }
        out
    }

    fn tosec_node_lines(&self, dir: &Dir, name: &str) -> Vec<String> {
        match dir {
            Dir::Machine(m) if m != SPECTRUM => {
                let mut out = vec![field("Machine:", name), "The Tosec set of 2012".into(), "(on archive.org, one zip)".into()];
                if let Some(c) = self.tosec.mcats.get(m) {
                    out.push(field("Categories:", &c.list.len().to_string()));
                    out.push(field("Read:", &c.stamp));
                    out.push("Ctrl+R reads the lists again".into());
                }
                out
            }
            Dir::Root | Dir::Vendor | Dir::Machine(_) => {
                let mut out = vec![field("Site:", SITE), "The Tosec set of ZX Spectrum".into(), "software, September 2023".into(), "(a mirror on archive.org)".into()];
                if let Some(c) = &self.tosec.cats {
                    out.push(field("Categories:", &c.list.len().to_string()));
                    if !c.builtin {
                        out.push(field("Read:", &c.stamp));
                    }
                    out.push("Ctrl+R reads the lists again".into());
                }
                out
            }
            Dir::Category(cat) => {
                let mut out = vec![field("Category:", name)];
                if let Some(c) = self.tosec.cats.as_ref().and_then(|c| c.get(cat)) {
                    if c.size > 0 {
                        out.push(field("Zip:", &format!("{} bytes", thousands(c.size))));
                    }
                }
                out.extend(self.tosec_listing_lines(cat));
                out
            }
            Dir::Letter { cat, letter } => {
                let mut out = vec![field("Letter:", letter), "Titles by the first letter of the name".into()];
                if let Some(l) = self.tosec.listings.get(cat) {
                    out.push(field("Titles:", &thousands(l.in_letter(letter).len() as u64)));
                }
                out
            }
            Dir::Search { text, .. } => vec![field("Search:", text)],
            Dir::Title { cat, name } => {
                let mut out = vec![field("Title:", name), field("Category:", cat)];
                if let Some(t) = self.tosec.listings.get(cat).and_then(|l| l.title(name)) {
                    out.push(field("Files:", &t.files.len().to_string()));
                    out.push(field("Size:", &format!("{} bytes", thousands(t.bytes()))));
                }
                out
            }
        }
    }

    fn tosec_file_lines(&self, f: &File) -> Vec<String> {
        let mut out = vec![field("File:", &f.name)];
        if let Some(s) = f.size() {
            out.push(field("Size:", &format!("{} bytes", thousands(s))));
        }
        out.push(field("Title:", &f.title));
        out.push(field("Category:", &f.cat));
        match self.cache.path(&f.cache_key()) {
            p if p.is_file() => out.push(field("Cached:", "yes")),
            _ => out.push(field("Cached:", "no (Enter, F3, F5 download it)")),
        }
        out
    }
}

/// The info panel lines of `item` of the active TOSEC panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = super::active_path(app) else { return Vec::new() };
    match &item.kind {
        ItemKind::Parent => match path.last() {
            Some(Node { kind: NodeKind::Tosec(d), name }) => z.tosec_node_lines(d, name),
            _ => Vec::new(),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(NodeKind::Tosec(d)) => z.tosec_node_lines(d, &item.name),
            RowTarget::Tosec(f) => z.tosec_file_lines(f),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The file row `item` for the viewer: its name and data, downloaded when `fetch`.
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    let RowTarget::Tosec(f) = &row.target else { return Ok(None) };
    let Some(file) = app.zxart.job_file(&f.job(), fetch, &app.progress)? else { return Ok(None) };
    let len = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if len > MAX_FILE {
        return Err("The file is too large".into());
    }
    let data = std::fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    Ok(Some((f.name.clone(), data)))
}

// ---------------------------------------------------------------- copy (F5)

/// True if a pick is a TOSEC row.
pub fn is_pick(p: &PanelPick) -> bool {
    match p {
        PanelPick::ZxArt { row, .. } => matches!(row.target, RowTarget::Tosec(_) | RowTarget::Open(NodeKind::Tosec(_))),
        _ => false,
    }
}

/// A title of a copy: where it is, and its folder below the target.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unit {
    cat: String,
    title: String,
    folder: String,
}

impl ZxArt {
    /// The files of `u`'s title going to `top` below the target: nothing for a
    /// title with no files (its folder is made empty). The listing is read already.
    fn tosec_title_plan(&self, u: &Unit, top: &[String]) -> Result<Vec<Planned>, String> {
        let l = self.tosec.listings.get(&u.cat).ok_or("The list of the category is not read: open it first")?;
        let t = l.title(&u.title).ok_or("No such title: Ctrl+R reads the category again")?;
        let mut seen = std::collections::HashSet::new();
        Ok(files_of(l, &u.cat, t)
            .iter()
            .map(|f| {
                let mut dest = top.to_vec();
                dest.push(pc_safe(&f.name));
                Planned { dest: unique_dest(&mut seen, dest), job: f.job() }
            })
            .collect())
    }

    /// The titles in the folder at the end of `path`, as zxart.ee's copy does: a
    /// title itself; a letter's or a search's titles; a category's letters and
    /// the root's categories with all theirs, the folders named as in the panel
    /// (`Category/Letter/Title`). Each category is read first if it is not.
    fn tosec_units_in(&mut self, path: &[Node], name: &str, pg: &ProgressCtx) -> Result<Vec<Unit>, String> {
        let Some(NodeKind::Tosec(d)) = path.last().map(|n| &n.kind) else { return Ok(Vec::new()) };
        let top = pc_safe(name);
        match d {
            Dir::Title { cat, name } => Ok(vec![Unit { cat: cat.clone(), title: name.clone(), folder: top }]),
            Dir::Letter { .. } | Dir::Search { .. } | Dir::Category(_) | Dir::Machine(_) | Dir::Vendor | Dir::Root => {
                let rows = self.tosec_list(path, pg)?;
                let mut out = Vec::new();
                for (n, r) in rows {
                    match r.target {
                        RowTarget::Open(NodeKind::Tosec(Dir::Title { cat, name })) => {
                            out.push(Unit { cat, title: name, folder: format!("{top}/{}", pc_safe(&n)) })
                        }
                        RowTarget::Open(NodeKind::Tosec(sub @ (Dir::Category(_) | Dir::Machine(_) | Dir::Vendor | Dir::Letter { .. }))) => {
                            if pg.cancelled() {
                                return Err(pg.cancel_message());
                            }
                            let mut p = path.to_vec();
                            p.push(Node { kind: NodeKind::Tosec(sub), name: n.clone() });
                            for mut u in self.tosec_units_in(&p, &n, pg)? {
                                u.folder = format!("{top}/{}", u.folder);
                                out.push(u);
                            }
                        }
                        _ => {}
                    }
                }
                Ok(out)
            }
        }
    }
}

/// F5 (or a drag) of `picks` of the TOSEC panel `from` into panel `to`: files
/// are downloaded into a staging folder and copied from there (a PC folder as
/// they are, an SD image with them, another image as PC files); folders
/// (titles, letters, categories) ask first, then [`copy_all`].
pub fn copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, raw: bool, keep: bool) -> AppResult {
    let job_of = |t: &RowTarget| match t {
        RowTarget::Tosec(f) => Some(f.job()),
        _ => None,
    };
    flat::copy_files(app, from, picks, to, raw, keep, SITE, job_of, confirm_copy)
}

/// The titles below the folders `picks` of panel `from` name, and for each pick
/// the titles that are its (a range).
fn units_ranges(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<(Vec<Unit>, super::Ranges), String> {
    let here = match &app.panel(from).source {
        PanelSource::ZxArt { path, .. } => path.clone(),
        _ => Vec::new(),
    };
    let pg = app.progress.clone();
    let mut out = Vec::new();
    let mut ranges = Vec::new();
    for pick in picks {
        let PanelPick::ZxArt { name, row } = pick else { continue };
        let before = out.len();
        if let RowTarget::Open(NodeKind::Tosec(d)) = &row.target {
            let mut path = here.clone();
            path.push(Node { kind: NodeKind::Tosec(d.clone()), name: name.clone() });
            out.extend(app.zxart.tosec_units_in(&path, name, &pg)?);
        }
        ranges.push((name.clone(), before..out.len()));
    }
    Ok((out, ranges))
}

/// The question before a copy of folders: how many titles, files and bytes.
fn confirm_copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    super::Target::of(app, to)?;
    let (units, _) = units_ranges(app, from, picks)?;
    if units.is_empty() {
        return Err("Nothing to copy".into());
    }
    let (mut files, mut bytes) = (0usize, 0u64);
    for t in units.iter().filter_map(|u| app.zxart.tosec.listings.get(&u.cat).and_then(|l| l.title(&u.title))) {
        files += t.files.len();
        bytes += t.bytes();
    }
    let mut lines = vec![format!("Copy {} titles from TOSEC", thousands(units.len() as u64)), format!("({} files, {} bytes)?", thousands(files as u64), thousands(bytes))];
    if units.len() > MANY_TITLES {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// The confirmed copy of folders `picks` into panel `to`: title after title
/// (`Category/Letter/Title/file`, from the level picked), each file downloaded
/// (kept in the cache) and written straight to the target. A file that is there
/// already is skipped (a copy cut short goes on with F5 again); one that fails
/// is named at the end; a title with no files gets its folder, empty.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    let target = super::Target::of(app, to)?;
    let (units, ranges) = units_ranges(app, from, picks)?;
    let folders: Vec<String> = units.iter().map(|u| u.folder.clone()).collect();
    // The bytes and files of each title, from the lists: the window counts the
    // files and tells the time left by the bytes.
    let known: Vec<flat::Known> = units
        .iter()
        .map(|u| app.zxart.tosec.listings.get(&u.cat).and_then(|l| l.title(&u.title)).map_or_else(Default::default, |t| flat::Known { files: t.files.len(), ..Default::default() }))
        .collect();
    let mut plan = |z: &mut ZxArt, i: usize, top: &[String]| z.tosec_title_plan(&units[i], top);
    flat::copy_units(app, from, to, keep, SITE, "Titles", &target, &folders, &known, &ranges, &mut plan)
}
