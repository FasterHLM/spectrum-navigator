//! The sinclairql.net panel: the Sinclair QL programs of THE DISTRIBUTION (the Sinclair QL
//! Preservation Project), a read-only folder tree beside the other catalogues, on the same
//! machinery. The site has them in one zip of 3 GB: its list of files is read from the end of
//! it (once, kept in the cache; Ctrl+R reads it again), and each file by a request for the
//! part of the zip where it lies ([`zxsn_core::zip::remote`]). The root holds `Games` (a zip a
//! game) and `Programs` (zips in the folders of the set: `CLUBQL`, `GRAPHICS`...).

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use zxsn_core::zip::remote::{self, RemoteEntry};

use super::flat::{self, unique_dest, Planned};
use super::net::{self, NetError};
use super::parallel::{Job, MAX_FILE};
use super::{open, pc_safe, Node, NodeKind, Row, RowTarget, ZxArt, ZxReturn};
use crate::app::{App, AppResult, Side};
use crate::layout::thousands;
use crate::ops::{self, PanelPick};
use crate::panel::{Item, ItemKind, PanelSource};
use crate::progress::ProgressCtx;

/// The panel's name (its title, the drive menu row).
pub const SITE: &str = "sinclairql.net";
/// Refusal for anything that would change the catalogue.
pub const READ_ONLY: &str = "sinclairql.net is read-only";
/// The zip.
pub const URL: &str = "https://sinclairql.net/downloads/THE_DISTRIBUTION.ZIP";
/// The folders of the root and what they are in the zip.
const PARTS: [(&str, &str); 2] = [("Games", "THE_DISTRIBUTION/gms/zips/"), ("Programs", "THE_DISTRIBUTION/emu/zips/")];
/// Bytes asked for first from the end of the zip: its list (1.5 MB) and some more.
pub const TAIL: u64 = 2 << 20;
/// The longest list taken.
const MAX_TAIL: u64 = 32 << 20;
/// Where the list is kept in the cache.
const LIST_KEY: &str = "sinclairql/list.bin";
/// Most files a search lists.
const MAX_SEARCH: usize = 5000;
/// Files in a copy of folders that the question warns about (it takes long).
const MANY_FILES: usize = 300;

/// A folder of the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dir {
    /// `""`: the top; else its path (`Programs/GRAPHICS`).
    Folder(String),
    /// The files below the folder whose name contains the text (Alt+F7).
    Search { dir: String, text: String },
}

/// A file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Its folder in the panel.
    pub dir: String,
    pub name: String,
    pub entry: RemoteEntry,
}

impl File {
    pub fn size(&self) -> Option<u64> {
        Some(self.entry.size.into())
    }

    /// `sinclairql/` and its path, each name safe for a PC.
    fn cache_key(&self) -> String {
        let dir: Vec<String> = self.dir.split('/').map(pc_safe).collect();
        format!("sinclairql/{}/{}", dir.join("/"), pc_safe(&self.name))
    }

    /// What gets it: one request for a part of the zip.
    pub fn job(&self) -> Job {
        let e = &self.entry;
        Job {
            key: self.cache_key(),
            urls: vec![net::part_url(URL, e.offset, e.span)],
            name: self.name.clone(),
            size: e.size.into(),
            site: SITE,
            gone: ": not on sinclairql.net any more",
            challenge: false,
            member: Some(e.clone()),
        }
    }
}

/// What the panel has read: the files of the set.
#[derive(Default)]
pub struct State {
    files: Option<Arc<Vec<File>>>,
}

/// True if `path` is in this catalogue.
pub fn is_qldist(path: &[Node]) -> bool {
    matches!(path.first().map(|n| &n.kind), Some(NodeKind::QlDist(_)))
}

fn root_path() -> Vec<Node> {
    vec![Node { kind: NodeKind::QlDist(Dir::Folder(String::new())), name: SITE.to_string() }]
}

fn dir_row(d: Dir, info: String) -> Row {
    open(NodeKind::QlDist(d), info)
}

fn file_row(f: &File) -> Row {
    Row { target: RowTarget::QlDist(Box::new(f.clone())), info: String::new(), order: 0 }
}

fn net_error(e: NetError) -> String {
    e.to_string().replace("zxart.ee", SITE)
}

/// The files the panel shows of those of the zip.
fn shown(list: Vec<RemoteEntry>) -> Vec<File> {
    let mut out: Vec<File> = list
        .into_iter()
        .filter_map(|entry| {
            let (part, rel) = PARTS.iter().find_map(|(name, p)| entry.path.strip_prefix(p).map(|r| (*name, r.to_string())))?;
            if rel.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
                return None;
            }
            let (dir, name) = match rel.rsplit_once('/') {
                Some((d, n)) => (format!("{part}/{d}"), n.to_string()),
                None => (part.to_string(), rel),
            };
            Some(File { dir, name, entry })
        })
        .collect();
    out.sort_by_key(|f| (f.dir.to_lowercase(), f.name.to_lowercase()));
    out
}

/// `dir` itself or a folder in it.
fn below(dir: &str, of: &str) -> bool {
    of.is_empty() || dir == of || dir.strip_prefix(of).is_some_and(|r| r.starts_with('/'))
}

impl ZxArt {
    /// The files of the set: read before, from the cache, or from the site.
    fn qldist_files(&mut self, pg: &ProgressCtx) -> Result<Arc<Vec<File>>, String> {
        if let Some(f) = &self.qldist.files {
            return Ok(Arc::clone(f));
        }
        let kept = self.cache.get(LIST_KEY).and_then(|p| std::fs::read(p).ok()).and_then(|b| remote::list_tail(&b).ok()?.ok());
        let list = match kept {
            Some(l) => l,
            None => {
                pg.start("Loading", SITE, "", 1, 0);
                pg.file("list of files", 0);
                let mut n = TAIL;
                let (tail, list) = loop {
                    let tail = net::get_retrying(&self.fetch, &net::tail_url(URL, n), MAX_TAIL, pg).map_err(net_error)?;
                    match remote::list_tail(&tail).map_err(|e| format!("{SITE}: {e}"))? {
                        Ok(l) => break (tail, l),
                        Err(more) if more > n && more <= MAX_TAIL => n = more,
                        Err(_) => return Err(format!("{SITE}: the list of files is too long")),
                    }
                };
                pg.completed();
                // Not kept: it is only read again the next time.
                let _ = self.put(LIST_KEY, &tail);
                list
            }
        };
        let files = shown(list);
        if files.is_empty() {
            return Err(format!("{SITE}: the set has no programs where they were"));
        }
        let files = Arc::new(files);
        self.qldist.files = Some(Arc::clone(&files));
        Ok(files)
    }

    /// The rows of the folder at the end of `path`.
    pub(in crate::zxart) fn qldist_list(&mut self, path: &[Node], pg: &ProgressCtx) -> Result<Vec<(String, Row)>, String> {
        let Some(NodeKind::QlDist(dir)) = path.last().map(|n| &n.kind) else { return Err("No such folder".into()) };
        let files = self.qldist_files(pg)?;
        match dir {
            Dir::Folder(d) => {
                let prefix = if d.is_empty() { String::new() } else { format!("{d}/") };
                let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
                for f in files.iter() {
                    if let Some(sub) = f.dir.strip_prefix(&prefix).and_then(|r| r.split('/').next()) {
                        *dirs.entry(sub.to_string()).or_default() += 1;
                    }
                }
                let mut rows: Vec<(String, Row)> =
                    dirs.into_iter().map(|(n, k)| (n.clone(), dir_row(Dir::Folder(format!("{prefix}{n}")), thousands(k as u64)))).collect();
                rows.sort_by_key(|(n, _)| n.to_lowercase());
                rows.extend(files.iter().filter(|f| f.dir == *d).map(|f| (f.name.clone(), file_row(f))));
                Ok(rows)
            }
            Dir::Search { dir, text } => {
                let t = text.to_lowercase();
                let found: Vec<&File> = files.iter().filter(|f| below(&f.dir, dir) && f.name.to_lowercase().contains(&t)).collect();
                self.cut(found.len().min(MAX_SEARCH), found.len() as u64);
                Ok(found.into_iter().take(MAX_SEARCH).map(|f| (f.name.clone(), file_row(f))).collect())
            }
        }
    }

    /// The files a copy of `row` (`name`) takes, each with its folder below the target.
    fn qldist_picked(&mut self, name: &str, row: &Row, pg: &ProgressCtx) -> Result<Vec<(String, File)>, String> {
        let top = pc_safe(name);
        Ok(match &row.target {
            RowTarget::Open(NodeKind::QlDist(Dir::Folder(d))) => {
                let files = self.qldist_files(pg)?;
                let folder = |f: &File| {
                    let rest = f.dir[d.len()..].split('/').filter(|s| !s.is_empty()).map(pc_safe);
                    std::iter::once(top.clone()).chain(rest).collect::<Vec<_>>().join("/")
                };
                files.iter().filter(|f| below(&f.dir, d)).map(|f| (folder(f), f.clone())).collect()
            }
            RowTarget::QlDist(f) => vec![(String::new(), (**f).clone())],
            _ => Vec::new(),
        })
    }

    fn qldist_node_lines(&self, d: &Dir, name: &str) -> Vec<String> {
        let mut out = match d {
            Dir::Folder(d) if d.is_empty() => vec![field("Site:", SITE), "THE DISTRIBUTION: Sinclair QL".into(), "games and programs".into()],
            Dir::Folder(_) => vec![field("Folder:", name)],
            Dir::Search { text, .. } => vec![field("Search:", text)],
        };
        if let (Dir::Folder(d), Some(files)) = (d, &self.qldist.files) {
            let (n, bytes) = files.iter().filter(|f| below(&f.dir, d)).fold((0u64, 0u64), |(n, b), f| (n + 1, b + u64::from(f.entry.size)));
            out.push(field("Files:", &thousands(n)));
            out.push(field("Size:", &format!("{} bytes", thousands(bytes))));
            out.push("Ctrl+R reads the list again".into());
        }
        out
    }
}

// ---------------------------------------------------------------- the panel

/// The drive menu's `sinclairql.net`: panel `side` shows the catalogue (a panel on it stays).
pub fn open_root(app: &mut App, side: Side) -> AppResult {
    if matches!(&app.panel(side).source, PanelSource::ZxArt { path, .. } if is_qldist(path)) {
        return Ok(());
    }
    super::show(app, side, root_path(), None)
}

/// Ctrl+R: the list is read from the site again.
pub fn reread(app: &mut App, path: Vec<Node>) -> AppResult {
    app.zxart.qldist = State::default();
    let _ = std::fs::remove_file(app.zxart.cache.path(LIST_KEY));
    let name = app.active().current().map(|i| i.name.clone());
    super::show(app, app.focus, path, name.as_deref())
}

/// Alt+F7: the files whose name contains `text`, in the folder the panel is in and below it.
pub fn search(app: &mut App, text: &str) -> AppResult {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let Some((_, mut path)) = super::active_path(app) else { return Ok(()) };
    path.retain(|n| matches!(&n.kind, NodeKind::QlDist(Dir::Folder(_))));
    let dir = match path.last().map(|n| &n.kind) {
        Some(NodeKind::QlDist(Dir::Folder(d))) => d.clone(),
        _ => String::new(),
    };
    path.push(Node { kind: NodeKind::QlDist(Dir::Search { dir, text: text.to_string() }), name: format!("Search {text}") });
    super::show(app, app.focus, path, None)
}

/// Enter on `item`: a folder opens, `..` goes up (at the top: back to the PC folder), a zip or
/// image is downloaded into the cache and opened read-only; any other file is left alone.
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
            RowTarget::QlDist(f) => {
                if !zxsn_core::zip::is_zip_name(&f.name) && !super::image_ext(&f.name) {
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

/// The file row `item` for the viewer: its name and data, downloaded when `fetch`.
pub fn file_data(app: &App, item: &Item, fetch: bool) -> Result<Option<(String, Vec<u8>)>, String> {
    let ItemKind::ZxArt(row) = &item.kind else { return Ok(None) };
    let RowTarget::QlDist(f) = &row.target else { return Ok(None) };
    let Some(file) = app.zxart.job_file(&f.job(), fetch, &app.progress)? else { return Ok(None) };
    if std::fs::metadata(&file).map_or(0, |m| m.len()) > MAX_FILE {
        return Err("The file is too large".into());
    }
    let data = std::fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    Ok(Some((f.name.clone(), data)))
}

fn field(label: &str, value: &str) -> String {
    format!("{label:<9} {value}")
}

/// The info panel lines of `item` of the active panel.
pub fn info_lines(app: &App, item: &Item) -> Vec<String> {
    let z = &app.zxart;
    let Some((_, path)) = super::active_path(app) else { return Vec::new() };
    match &item.kind {
        ItemKind::Parent => match path.last() {
            Some(Node { kind: NodeKind::QlDist(d), name }) => z.qldist_node_lines(d, name),
            _ => Vec::new(),
        },
        ItemKind::ZxArt(row) => match &row.target {
            RowTarget::Open(NodeKind::QlDist(d)) => z.qldist_node_lines(d, &item.name),
            RowTarget::QlDist(f) => {
                let cached = if z.cache.path(&f.cache_key()).is_file() { "yes" } else { "no (Enter, F3, F5 download it)" };
                vec![
                    field("File:", &f.name),
                    field("Size:", &format!("{} bytes", thousands(f.entry.size.into()))),
                    field("Folder:", &f.dir),
                    field("In zip:", &f.entry.path),
                    field("Cached:", cached),
                ]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- copy (F5)

/// True if a pick is a row of this panel.
pub fn is_pick(p: &PanelPick) -> bool {
    match p {
        PanelPick::ZxArt { row, .. } => matches!(row.target, RowTarget::QlDist(_) | RowTarget::Open(NodeKind::QlDist(_))),
        _ => false,
    }
}

/// F5 (or a drag) of `picks` of panel `from` into panel `to`: files at once, folders ask first.
pub fn copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, raw: bool, keep: bool) -> AppResult {
    let job_of = |t: &RowTarget| match t {
        RowTarget::QlDist(f) => Some(f.job()),
        _ => None,
    };
    flat::copy_files(app, from, picks, to, raw, keep, SITE, job_of, confirm_copy)
}

/// The files of `picks`, and for each pick those that are its (a range).
fn picked(app: &mut App, picks: &[PanelPick]) -> Result<(Vec<(String, File)>, super::Ranges), String> {
    let pg = app.progress.clone();
    let mut out = Vec::new();
    let mut ranges = Vec::new();
    for pick in picks {
        let PanelPick::ZxArt { name, row } = pick else { continue };
        let before = out.len();
        out.extend(app.zxart.qldist_picked(name, row, &pg)?);
        ranges.push((name.clone(), before..out.len()));
    }
    Ok((out, ranges))
}

/// The question before a copy of folders: how many files and bytes.
fn confirm_copy(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    super::Target::of(app, to)?;
    let (files, _) = picked(app, picks)?;
    if files.is_empty() {
        return Err("Nothing to copy".into());
    }
    let bytes: u64 = files.iter().map(|(_, f)| u64::from(f.entry.size)).sum();
    let mut lines = vec![format!("Copy {} files from {SITE}", thousands(files.len() as u64)), format!("({} bytes)?", thousands(bytes))];
    if files.len() > MANY_FILES {
        lines.push("This takes long: Esc stops it, F5 again goes on.".into());
    }
    app.mode = crate::app::Mode::Dialog(crate::dialog::confirm(lines, ops::Op::ZxArtCopy { from, picks: picks.to_vec(), to, keep }));
    Ok(())
}

/// The confirmed copy of folders `picks` into panel `to`, in the folders of the panel; a file
/// that is there already is skipped, one that fails is named at the end.
pub fn copy_all(app: &mut App, from: Side, picks: &[PanelPick], to: Side, keep: bool) -> AppResult {
    let target = super::Target::of(app, to)?;
    let (files, ranges) = picked(app, picks)?;
    // A file a unit, shown by its path; the names are settled here, the same every time.
    let mut seen = HashSet::new();
    let dests: Vec<Vec<String>> = files
        .iter()
        .map(|(folder, f)| {
            let mut d: Vec<String> = folder.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect();
            d.push(pc_safe(&f.name));
            unique_dest(&mut seen, d)
        })
        .collect();
    let names: Vec<String> = dests.iter().map(|d| d.join("/")).collect();
    let known = vec![flat::Known { files: 1, ..Default::default() }; files.len()];
    let mut plan = |_: &mut ZxArt, i: usize, _: &[String]| Ok(vec![Planned { dest: dests[i].clone(), job: files[i].1.job() }]);
    flat::copy_units(app, from, to, keep, SITE, "Files", &target, &names, &known, &ranges, &mut plan)
}
