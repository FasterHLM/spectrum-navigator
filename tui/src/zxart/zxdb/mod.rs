//! The ZXDB panel (Spectrum Computing's database, from its open dump): a
//! read-only folder tree beside zxart.ee's and vtrd.in's, on the same machinery
//! (the panel source, the HTTPS client, the download cache, the way back from an
//! opened copy). The root holds a folder per machine ([`index::GROUPS`]), a
//! machine the letters (`#`, `0-9`, `A`..`Z`), a letter the programs
//! (`Title (year)(publisher)`), a program the files of its releases (tape and
//! disk images, snapshots, archives, as ZXDB lists them).
//!
//! The lists come from the local index ([`index`], built by [`update`] from the
//! dump on GitHub): no network, no paging. Only the files are downloaded, from
//! the file hosts ([`file_urls`]).

pub mod build;
pub mod dump;
pub mod index;
pub mod update;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use super::flat::{self, unique_dest, Planned};
use super::parallel::{Job, MAX_FILE};
use super::{open, pc_safe, platform, Node, NodeKind, Row, RowTarget, ZxArt, ZxReturn};
use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, PanelPick};
use crate::panel::{Item, ItemKind, PanelSource};
use crate::progress::ProgressCtx;
use index::{Entry, Index, GROUPS};

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "ZXDB";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "ZXDB is read-only";
/// Most programs a search lists.
const MAX_SEARCH: usize = 5000;

/// A folder of the ZXDB panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    /// The top: a folder per machine.
    Root,
    /// A machine of [`GROUPS`], by index.
    Machine(usize),
    /// Programs of a machine whose title starts with `letter` (`#`, `0-9`, `A`..`Z`).
    Letter { machine: usize, letter: String },
    /// Titles that contain the text (Alt+F7): under a machine in it, else in all.
    Search(String),
    /// A program by its ZXDB id: its files.
    Program(u32),
}

/// A file of a release of a program.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct File {
    /// The program's ZXDB id.
    pub entry: u32,
    /// `/pub/sinclair/games/h/HeadOverHeels.tzx.zip` (or `/zxdb/...`).
    pub path: String,
    /// Bytes (0: not given).
    pub size: u64,
    /// `Tape image`.
    pub kind: String,
    /// The release the file belongs to, in a few words (`Ocean Software Ltd, 1987`).
    pub release: String,
    /// The machine the file is for.
    pub machine: String,
}

impl File {
    /// The file's name: the last part of its path.
    pub fn name(&self) -> String {
        let last = self.path.rsplit('/').next().unwrap_or("");
        super::api::decode(last)
    }

    pub fn size(&self) -> Option<u64> {
        (self.size > 0).then_some(self.size)
    }
}

/// What the panel has read of ZXDB: the database, once.
#[derive(Default)]
pub struct State {
    /// The local database (read from disk when first needed).
    pub(in crate::zxart) index: Option<Arc<Index>>,
}

impl State {
    /// Forgets what is derived (the database stays until it is updated).
    pub(in crate::zxart) fn forget_lists(&mut self) {}
}

/// True if `path` is in the ZXDB catalogue.
pub fn is_zxdb(path: &[Node]) -> bool {
    matches!(path.first().map(|n| &n.kind), Some(NodeKind::Zxdb(_)))
}

fn root_path() -> Vec<Node> {
    vec![Node { kind: NodeKind::Zxdb(Dir::Root), name: SITE.to_string() }]
}

fn dir_row(d: Dir) -> Row {
    open(NodeKind::Zxdb(d), String::new())
}

/// The machine folder among `path`'s folders, if any.
fn machine_in(path: &[Node]) -> Option<usize> {
    path.iter().find_map(|n| match &n.kind {
        NodeKind::Zxdb(Dir::Machine(i)) => Some(*i),
        _ => None,
    })
}

/// A program's folder: `Title (year)(publisher)`, `19xx` for no year, `-` for
/// no publisher (the names the dump of zxart.ee has).
fn program_name(ix: &Index, e: &Entry) -> String {
    let year = if e.year == 0 { "19xx".to_string() } else { e.year.to_string() };
    let who = if e.publishers.is_empty() { "-".to_string() } else { ix.names(&e.publishers).into_iter().take(2).collect::<Vec<_>>().join(", ") };
    let title = if e.title.trim().is_empty() { "(untitled)" } else { e.title.trim() };
    platform::dump_safe(&format!("{title} ({year})({who})"))
}

/// Why a program has no files to offer, if ZXDB says it has none to give:
/// the publisher denied distribution, or the program was never released.
pub fn not_offered(availability: &str) -> Option<&'static str> {
    let a = availability.to_ascii_lowercase();
    if a.starts_with("distribution denied") {
        Some("Distribution denied by the rights holder: no files")
    } else if a == "never released" {
        Some("Never released: no files")
    } else {
        None
    }
}

/// True if `data` is a page of HTML where a file was asked for: a site that
/// wants a browser check (Anubis: "Making sure you're not a bot") answers so.
pub fn looks_like_challenge(data: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&data[..data.len().min(2048)]).to_ascii_lowercase();
    let head = head.trim_start_matches('\u{feff}').trim_start();
    // A file never starts with `<` (a zip, tape and disk images do not): the
    // words alone prove nothing (a program may be called Anubis).
    head.starts_with("<!doctype html") || head.starts_with("<html") || (head.starts_with('<') && (head.contains("not a bot") || head.contains("anubis")))
}

/// The files of `e` as the panel offers them (none if not offered), in order.
fn files_of(ix: &Index, e: &Entry) -> Vec<File> {
    if not_offered(ix.str(e.avail)).is_some() {
        return Vec::new();
    }
    e.files
        .iter()
        .map(|f| File {
            entry: e.id,
            path: f.path.clone(),
            size: u64::from(f.size),
            kind: ix.str(f.kind).to_string(),
            release: ix.str(f.release).to_string(),
            machine: ix.str(f.machine).to_string(),
        })
        .collect()
}

impl ZxArt {
    fn zxdb_program_rows(ix: &Index, entries: &[&Entry]) -> Vec<(String, Row)> {
        let names: Vec<String> = entries.iter().map(|e| program_name(ix, e)).collect();
        // Two programs of one name (a title on two machines): the id tells them apart.
        let ids: Vec<u32> = entries.iter().map(|e| e.id).collect();
        let names = {
            let mut seen = HashSet::new();
            names
                .into_iter()
                .zip(&ids)
                .map(|(n, id)| if seen.insert(n.to_lowercase()) { n } else { format!("{n} #{id}") })
                .collect::<Vec<_>>()
        };
        names.into_iter().zip(entries).map(|(n, e)| (n, dir_row(Dir::Program(e.id)))).collect()
    }

    /// The rows of the ZXDB folder at the end of `path`.
    pub(in crate::zxart) fn zxdb_list(&mut self, path: &[Node], _pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let Some(NodeKind::Zxdb(dir)) = path.last().map(|n| &n.kind) else { return Err("No such folder".into()) };
        let ix = self.zxdb_index()?;
        Ok(match dir {
            Dir::Root => GROUPS.iter().enumerate().filter(|(i, _)| ix.group_len(*i) > 0).map(|(i, g)| (g.name.to_string(), dir_row(Dir::Machine(i)))).collect(),
            Dir::Machine(i) => {
                GROUPS.get(*i).ok_or("No such machine")?;
                ix.letters(*i).into_iter().map(|(l, _)| (l.clone(), dir_row(Dir::Letter { machine: *i, letter: l }))).collect()
            }
            Dir::Letter { machine, letter } => {
                GROUPS.get(*machine).ok_or("No such machine")?;
                Self::zxdb_program_rows(&ix, &ix.programs(*machine, Some(letter)))
            }
            Dir::Search(text) => {
                let (found, total) = ix.search(text, machine_in(path), MAX_SEARCH);
                self.cut(found.len(), total as u64);
                Self::zxdb_program_rows(&ix, &found)
            }
            Dir::Program(id) => {
                let e = ix.entry(*id).ok_or("No such program: update the database")?;
                let why = not_offered(ix.str(e.avail));
                // A program with no files is just an empty folder; a denied or
                // never released one says why in the status line.
                if let Some(why) = why {
                    self.note = Some(why.to_string());
                }
                let files = files_of(&ix, e);
                let names: Vec<String> = files.iter().map(File::name).collect();
                // A name met again: `a_2.zip`.
                let mut seen = HashSet::new();
                files
                    .into_iter()
                    .zip(names)
                    .map(|(f, n)| {
                        let mut name = n.clone();
                        let mut k = 1;
                        while !seen.insert(name.to_lowercase()) {
                            k += 1;
                            name = unique_name(&n, k);
                        }
                        (name, Row { target: RowTarget::Zxdb(Box::new(f)), info: String::new(), order: 0 })
                    })
                    .collect()
            }
        })
    }
}

/// `a.zip` as the `k`th of its name: `a_2.zip`.
pub(in crate::zxart) fn unique_name(name: &str, k: usize) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{}_{k}{}", &name[..i], &name[i..]),
        _ => format!("{name}_{k}"),
    }
}

// ---------------------------------------------------------------- the panel

/// The drive menu's `ZXDB`: panel `side` shows the catalogue (a panel on it
/// stays). Without the database the question to download it comes first.
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    if matches!(&app.panel(side).source, PanelSource::ZxArt { path, .. } if is_zxdb(path)) {
        return Ok(());
    }
    if !app.zxart.zxdb_has_index() {
        return ask_update(app, side, true);
    }
    super::show(app, side, root_path(), None)
}

/// The download of the database, without a question (the first opening and
/// Ctrl+R at the root): the progress window shows it, Esc stops it.
fn ask_update(app: &mut App, side: Side, _first: bool) -> AppResult {
    update(app, side)
}

/// The confirmed download: the database is read again, then panel `side` shows
/// the catalogue (at its root if it showed another folder).
pub fn update(app: &mut App, side: Side) -> AppResult {
    super::sync(app);
    let pg = app.progress.clone();
    app.zxart.zxdb_update(&pg)?;
    let here = match &app.panel(side).source {
        PanelSource::ZxArt { path, .. } if is_zxdb(path) => Some(path.clone()),
        _ => None,
    };
    match here {
        Some(path) => {
            let name = app.panel(side).current().map(|i| i.name.clone());
            super::show(app, side, path, name.as_deref())
        }
        None => app.open_zxdb(side),
    }
}

/// Ctrl+R on the ZXDB panel: at the root the database is updated (after a
/// question), elsewhere the folder is listed again.
pub fn reread(app: &mut App, path: Vec<Node>) -> AppResult {
    if path.len() == 1 {
        let side = app.focus;
        return ask_update(app, side, false);
    }
    let name = app.active().current().map(|i| i.name.clone());
    super::show(app, app.focus, path, name.as_deref())
}

/// Alt+F7 on the ZXDB panel: titles that contain `text`, in the machine the
/// panel is in, else in all of them.
pub fn search(app: &mut App, text: &str) -> AppResult {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let Some((_, here)) = super::active_path(app) else { return Ok(()) };
    let mut path = root_path();
    if let Some(n) = here.iter().find(|n| matches!(&n.kind, NodeKind::Zxdb(Dir::Machine(_)))) {
        path.push(n.clone());
    }
    path.push(Node { kind: NodeKind::Zxdb(Dir::Search(text.to_string())), name: format!("Search {text}") });
    super::show(app, app.focus, path, None)
}

/// Enter on `item` of the ZXDB panel: a folder opens, `..` goes up (at the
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
            RowTarget::Zxdb(f) => {
                super::sync(app);
                let pg = app.progress.clone();
                let Some(file) = app.zxart.job_file(&f.job(), true, &pg)? else { return Ok(()) };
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

// ---------------------------------------------------------------- info panel

fn field(label: &str, value: &str) -> String {
    format!("{label:<9} {value}")
}

impl ZxArt {
    fn zxdb_program_lines(&self, id: u32, name: &str) -> Vec<String> {
        let Some(ix) = &self.zxdb.index else { return vec![field("Program:", name)] };
        let Some(e) = ix.entry(id) else { return vec![field("Program:", name)] };
        let mut out = vec![field("Title:", &e.title)];
        if e.year > 0 {
            out.push(field("Year:", &e.year.to_string()));
        }
        if !e.publishers.is_empty() {
            out.push(field("Made by:", &ix.names(&e.publishers).join(", ")));
        }
        if !e.authors.is_empty() {
            out.push(field("Authors:", &ix.names(&e.authors).join(", ")));
        }
        for (label, v) in [("Genre:", e.genre), ("Machine:", e.machine), ("Status:", e.avail)] {
            if !ix.str(v).is_empty() {
                out.push(field(label, ix.str(v)));
            }
        }
        out.push(field("ZXDB id:", &format!("{:07}", e.id)));
        out.push(field("Files:", &files_of(ix, e).len().to_string()));
        if let Some(why) = not_offered(ix.str(e.avail)) {
            out.push(String::new());
            out.extend(super::wrap(why, super::WRAP + 8));
        }
        out
    }

    fn zxdb_file_lines(&self, f: &File) -> Vec<String> {
        let mut out = vec![field("File:", &f.name())];
        if let Some(s) = f.size() {
            out.push(field("Size:", &format!("{} bytes", thousands(s))));
        }
        if !f.kind.is_empty() {
            out.push(field("Type:", &f.kind));
        }
        if !f.machine.is_empty() {
            out.push(field("Machine:", &f.machine));
        }
        if !f.release.is_empty() {
            out.push(field("Release:", &f.release));
        }
        if let Some(e) = self.zxdb.index.as_ref().and_then(|ix| ix.entry(f.entry)) {
            out.push(field("Program:", &e.title));
        }
        out.push(field("ZXDB id:", &format!("{:07}", f.entry)));
        match self.cache.path(&cache_key(f)) {
            p if p.is_file() => out.push(field("Cached:", "yes")),
            _ => out.push(field("Cached:", "no (Enter, F3, F5 download it)")),
        }
        out
    }

    fn zxdb_node_lines(&self, dir: &Dir, name: &str) -> Vec<String> {
        match dir {
            Dir::Root => {
                let mut out = vec![field("Site:", SITE), "Spectrum Computing's database".into()];
                if let Some(ix) = &self.zxdb.index {
                    out.push(field("Database:", &ix.stamp));
                    out.push(field("Programs:", &thousands(ix.entries.len() as u64)));
                    out.push(field("Files:", &thousands(ix.file_count() as u64)));
                    out.push("Ctrl+R updates it".into());
                }
                out
            }
            Dir::Machine(i) => {
                let mut out = vec![field("Machine:", name)];
                if let Some(g) = GROUPS.get(*i) {
                    out.extend(g.types.iter().map(|t| field("Type:", t)));
                    if let Some(ix) = &self.zxdb.index {
                        out.push(field("Programs:", &thousands(ix.group_len(*i) as u64)));
                    }
                }
                out
            }
            Dir::Letter { letter, .. } => vec![field("Letter:", letter), "Programs by the first letter of the title".into()],
            Dir::Search(t) => vec![field("Search:", t)],
            Dir::Program(id) => self.zxdb_program_lines(*id, name),
        }
    }
}

/// The info panel lines of `item` of the active ZXDB panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = super::active_path(app) else { return Vec::new() };
    match &item.kind {
        ItemKind::Parent => match path.last() {
            Some(Node { kind: NodeKind::Zxdb(d), name }) => z.zxdb_node_lines(d, name),
            _ => Vec::new(),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(NodeKind::Zxdb(d)) => z.zxdb_node_lines(d, &item.name),
            RowTarget::Zxdb(f) => z.zxdb_file_lines(f),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The cache key of `f`'s file: `zxdb/` and its path in ZXDB (each name safe for a PC).
fn cache_key(f: &File) -> String {
    let path = f.path.split(['?', '#']).next().unwrap_or("");
    let names: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(|s| pc_safe(&super::api::decode(s))).collect();
    format!("zxdb/{}", if names.is_empty() { "file.zip".to_string() } else { names.join("/") })
}

// ---------------------------------------------------------------- files

/// Programs in a copy of folders that the question warns about (it takes long).
const MANY_PROGRAMS: usize = 200;

/// The addresses a ZXDB file path can be had from, in the order tried: the
/// API's own media mirror, Spectrum Computing, the World of Spectrum mirror.
pub fn file_urls(path: &str) -> Vec<String> {
    let p = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    let mut v = vec![format!("https://zxinfo.dk/media{p}"), format!("https://spectrumcomputing.co.uk{p}")];
    if p.starts_with("/pub/") {
        v.push(format!("https://worldofspectrum.org{p}"));
    }
    v
}

impl File {
    /// What gets the file: its cache key, the hosts it can be had from.
    pub fn job(&self) -> Job {
        Job {
            key: cache_key(self),
            urls: file_urls(&self.path),
            name: self.name(),
            size: self.size,
            site: SITE,
            gone: ": not on the ZXDB file servers",
            challenge: true,
            member: None,
        }
    }
}

/// The file row `item` for the viewer: its name and data, downloaded when `fetch`.
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    let RowTarget::Zxdb(f) = &row.target else { return Ok(None) };
    let Some(file) = app.zxart.job_file(&f.job(), fetch, &app.progress)? else { return Ok(None) };
    let len = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    if len > MAX_FILE {
        return Err("The file is too large".into());
    }
    let data = std::fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    Ok(Some((f.name(), data)))
}

// ---------------------------------------------------------------- copy (F5)

/// True if a pick is a ZXDB row.
pub fn is_pick(p: &PanelPick) -> bool {
    match p {
        PanelPick::ZxArt { row, .. } => matches!(row.target, RowTarget::Zxdb(_) | RowTarget::Open(NodeKind::Zxdb(_))),
        _ => false,
    }
}

impl ZxArt {
    /// The files of program `id` going to `top` below the target: nothing for a
    /// program with no files to give.
    fn zxdb_program_plan(&mut self, id: u32, top: &[String]) -> Result<Vec<Planned>, String> {
        let ix = self.zxdb_index()?;
        let e = ix.entry(id).ok_or("No such program: update the database")?;
        let files = files_of(&ix, e);
        let mut seen = HashSet::new();
        Ok(files
            .iter()
            .map(|f| {
                let mut dest = top.to_vec();
                dest.push(pc_safe(&f.name()));
                Planned { dest: unique_dest(&mut seen, dest), job: f.job() }
            })
            .collect())
    }

    /// The programs (id, folder name) in the folder at the end of `path`, as
    /// zxart.ee does: a program itself; a letter's or a search's programs; a
    /// machine's letters and the root's machines with all theirs, the folders
    /// named as in the panel (`Machine/Letter/Title (year)(publisher)`). The
    /// lists come from the local index, so even the root is quick to walk.
    fn zxdb_programs_in(&mut self, path: &[Node], name: &str, pg: &ProgressCtx) -> Result<Vec<(u32, String)>, String> {
        let Some(NodeKind::Zxdb(d)) = path.last().map(|n| &n.kind) else { return Ok(Vec::new()) };
        let top = pc_safe(name);
        match d {
            Dir::Program(id) => Ok(vec![(*id, top)]),
            Dir::Letter { .. } | Dir::Search(_) | Dir::Machine(_) | Dir::Root => {
                let rows = self.zxdb_list(path, pg)?;
                let mut out = Vec::new();
                for (n, r) in rows {
                    match r.target {
                        RowTarget::Open(NodeKind::Zxdb(Dir::Program(id))) => out.push((id, format!("{top}/{}", pc_safe(&n)))),
                        RowTarget::Open(NodeKind::Zxdb(sub @ (Dir::Machine(_) | Dir::Letter { .. }))) => {
                            if pg.cancelled() {
                                return Err(pg.cancel_message());
                            }
                            let mut p = path.to_vec();
                            p.push(Node { kind: NodeKind::Zxdb(sub), name: n.clone() });
                            for (id, folder) in self.zxdb_programs_in(&p, &n, pg)? {
                                out.push((id, format!("{top}/{folder}")));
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

/// F5 (or a drag) of `picks` of the ZXDB panel `from` into panel `to`: files
/// are downloaded into a staging folder and copied from there (a PC folder as
/// they are, an SD image with them, another image as PC files); folders
/// (programs, letters) ask first, then [`copy_all`].
pub fn copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, raw: bool, keep: bool) -> AppResult {
    let job_of = |t: &RowTarget| match t {
        RowTarget::Zxdb(f) => Some(f.job()),
        _ => None,
    };
    flat::copy_files(app, from, picks, to, raw, keep, SITE, job_of, confirm_copy)
}

/// The programs below the folders `picks` of panel `from` name, with their folder names.
fn programs_of(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<Vec<(u32, String)>, String> {
    programs_ranges(app, from, picks).map(|p| p.0)
}

/// [`programs_of`], and for each pick the programs that are its (a range).
fn programs_ranges(app: &mut App, from: Side, picks: &[PanelPick]) -> Result<(Vec<(u32, String)>, super::Ranges), String> {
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
        if let RowTarget::Open(NodeKind::Zxdb(d)) = &row.target {
            let mut path = here.clone();
            path.push(Node { kind: NodeKind::Zxdb(d.clone()), name: name.clone() });
            out.extend(app.zxart.zxdb_programs_in(&path, name, &pg)?);
        }
        ranges.push((name.clone(), before..out.len()));
    }
    Ok((out, ranges))
}

/// The question before a copy of folders: how many programs.
fn confirm_copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    super::Target::of(app, to)?;
    let n = programs_of(app, from, picks)?.len();
    if n == 0 {
        return Err("Nothing to copy".into());
    }
    let mut lines = vec![format!("Copy {} programs from ZXDB", thousands(n as u64)), "(one download per file)?".to_string()];
    if n > MANY_PROGRAMS {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// The confirmed copy of folders `picks` into panel `to`: program after
/// program (`Letter/Title (year)(publisher)/file`, from the level picked), each
/// file downloaded (kept in the cache) and written straight to the target. A
/// file that is there already is skipped (a copy cut short goes on with F5
/// again); one that fails is named at the end.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    let target = super::Target::of(app, to)?;
    // The database first, if GitHub has a newer one: new files are copied too.
    let pg = app.progress.clone();
    app.zxart.zxdb_update_if_newer(&pg)?;
    let (programs, ranges) = programs_ranges(app, from, picks)?;
    let folders: Vec<String> = programs.iter().map(|p| p.1.clone()).collect();
    // The files of each program, from the local index: the window counts them, as
    // the line of what was copied does (a program may have many).
    let ix = app.zxart.zxdb_index()?;
    let known: Vec<flat::Known> = programs.iter().map(|(id, _)| flat::Known { files: ix.entry(*id).map_or(0, |e| files_of(&ix, e).len()), ..Default::default() }).collect();
    let mut plan = |z: &mut ZxArt, i: usize, top: &[String]| z.zxdb_program_plan(programs[i].0, top);
    flat::copy_units(app, from, to, keep, SITE, "Programs", &target, &folders, &known, &ranges, &mut plan)
}
