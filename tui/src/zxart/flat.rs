//! Copies out of the catalogues that list plain files (ZXDB, TOSEC): F5 on
//! files, and the copy of folders (programs or titles with their files) written
//! while a few threads download the next ones ([`super::parallel`]). What the
//! catalogues differ in comes in as [`Job`]s and the folders' plans.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use super::parallel::{self, Downloader, Job};
use super::{pc_safe, Ranges, RowTarget, Target};
use crate::app::{App, AppResult, Side};
use crate::ops::{self, PanelPick};
use crate::panel::PanelSource;
use crate::progress::ProgressCtx;
use super::ZxArt;

/// One file of a copy: its place below the target (PC names) and what gets it.
pub(super) struct Planned {
    pub dest: Vec<String>,
    pub job: Job,
}

/// A name that is not in `seen` yet (`seen` takes it): `a.zip`, `a_2.zip`...
pub(super) fn unique_dest(seen: &mut HashSet<String>, mut dest: Vec<String>) -> Vec<String> {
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
    /// What downloads catalogue files into the cache (see [`parallel`]); `hold`: a
    /// copy of folders, whose files stay safe from eviction until written.
    pub(super) fn downloader(&self, hold: bool) -> Downloader {
        if !self.cleaned.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.cache.clean_stale();
        }
        Downloader::new(Arc::clone(&self.fetch), self.cache.clone(), self.in_use.clone(), hold)
    }

    /// `job`'s file on disk: from the cache, or downloaded now when `fetch`. A
    /// host that fails, or answers a page asking for a browser check instead of
    /// the file, is left for the next one.
    pub(super) fn job_file(&self, job: &Job, fetch: bool, pg: &ProgressCtx) -> Result<Option<PathBuf>, String> {
        if let Some(p) = self.cache.get(&job.key) {
            return Ok(Some(p));
        }
        if !fetch {
            return Ok(None);
        }
        if !self.batch {
            if pg.progress().title != "Download" {
                pg.start("Download", job.site, "", 1, job.size);
            }
            pg.file(&job.name, job.size);
        }
        self.downloader(false).download(job, pg).map(Some)
    }
}

/// F5 (or a drag) of `picks` of a catalogue panel `from` into panel `to`: files
/// (`job_of` gives the job of a file row) are downloaded into a staging folder
/// and copied from there (a PC folder as they are, an SD image with them,
/// another image as PC files); folders ask first (`confirm`).
#[allow(clippy::too_many_arguments)]
pub(super) fn copy_files(
    app: &mut App,
    from: Side,
    picks: &[PanelPick],
    to: Side,
    raw: bool,
    keep: bool,
    site: &str,
    job_of: fn(&RowTarget) -> Option<Job>,
    confirm: fn(&mut App, Side, &[PanelPick], Side, bool) -> AppResult,
) -> AppResult {
    match &app.panel(to).source {
        PanelSource::ZxArt { .. } => return Err(super::read_only(&app.panel(to).source).into()),
        PanelSource::Zip { .. } => return Err(ops::READ_ONLY.into()),
        PanelSource::Found { .. } => return Err("Not available in find results".into()),
        _ if super::cache_copy(app.panel(to)) => return Err(super::CACHE_COPY.into()),
        _ => {}
    }
    let rows = || {
        picks.iter().filter_map(|p| match p {
            PanelPick::ZxArt { row, .. } => Some(row),
            _ => None,
        })
    };
    if rows().any(|r| r.is_dir()) {
        return confirm(app, from, picks, to, keep);
    }
    let pg = app.progress.clone();
    let mut seen = HashSet::new();
    let files: Vec<(String, Job)> =
        rows().filter_map(|r| job_of(&r.target)).map(|j| (unique_dest(&mut seen, vec![pc_safe(&j.name)]).remove(0), j)).collect();
    if files.is_empty() {
        return Err("Nothing to copy".into());
    }
    super::sync(app);
    let stage = app.zxart.cache.stage();
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("Cannot make {}: {e}", stage.display()))?;
    let bytes: u64 = files.iter().filter_map(|(_, f)| f.size()).sum();
    let to_text = crate::layout::title(&app.panel(to).source);
    pg.start("Download", site, &to_text, files.len(), bytes);
    let mut staged = Vec::new();
    let mut tops = Vec::new();
    let r = (|| -> Result<(), String> {
        for (name, f) in &files {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            let file = app.zxart.job_file(f, true, &pg)?.ok_or("No file")?;
            pg.completed();
            let dest_path = stage.join(name);
            std::fs::copy(&file, &dest_path).map_err(|e| format!("Cannot write {}: {e}", dest_path.display()))?;
            tops.push(name.clone());
            staged.push(dest_path);
        }
        Ok(())
    })();
    if let Err(e) = r {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(e);
    }
    let r = super::deliver(app, &stage, &tops, &staged, to, raw);
    if !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        let _ = std::fs::remove_dir_all(&stage);
    }
    // Copied: unmarked, as FAR does; not copied (an error, a question still open): marked.
    if !keep && r.is_ok() && !matches!(app.mode, crate::app::Mode::Dialog(_)) {
        let names: Vec<String> = picks
            .iter()
            .filter_map(|p| match p {
                PanelPick::ZxArt { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        super::unmark(app, from, &names);
    }
    r
}

/// How a unit of a copy (a program, a title) is planned: its files below `top`.
pub(super) type PlanFn<'a> = dyn FnMut(&mut ZxArt, usize, &[String]) -> Result<Vec<Planned>, String> + 'a;

/// The copy of folders, confirmed: unit after unit (`folders`: the unit's folder
/// below the target, as the panel names them), each file downloaded (kept in
/// the cache) and written straight to `target`. A file that is there already
/// is skipped (a copy cut short goes on with F5 again); one that fails is named
/// at the end. `ranges`: for each pick the units that are its: picks whose
/// units were all written lose their marks.
#[allow(clippy::too_many_arguments)]
pub(super) fn copy_units(
    app: &mut App,
    from: Side,
    to: Side,
    keep: bool,
    site: &str,
    unit: &'static str,
    target: &Target,
    folders: &[String],
    known: &[Known],
    ranges: &Ranges,
    plan: &mut PlanFn,
) -> AppResult {
    let pg = app.progress.clone();
    let to_text = crate::layout::title(&app.panel(to).source);
    // The files at the target already, looked for first (the lists are read: no
    // network): the window counts only those to download, and tells the time
    // left by them.
    let mut known = known.to_vec();
    if !known.is_empty() {
        pg.start("Checking", site, &to_text, folders.len(), 0);
        pg.set_unit(unit);
        super::sync(app);
        let sd = match target {
            Target::Sd { img, .. } => Some(zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot read the SD image: {e}"))?),
            Target::Pc(_) => None,
        };
        for (i, name) in folders.iter().enumerate() {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            pg.file(name, 0);
            let top: Vec<String> = name.split('/').map(str::to_string).collect();
            if let Ok(plan) = plan(&mut app.zxart, i, &top) {
                known[i].there = plan.iter().filter(|p| at_target(target, sd.as_ref(), p)).count().min(known[i].files);
            }
            pg.add_completed(1);
        }
    }
    let known = &known[..];
    // Known files: the window counts them (a title may have hundreds), not units:
    // those to download.
    let (count, unit) = if known.is_empty() { (folders.len(), unit) } else { (known.iter().map(|k| k.files - k.there).sum(), "Files") };
    pg.start("Download", site, &to_text, count, 0);
    pg.set_unit(unit);
    pg.set_tally(&super::CopyDone::default().tally());
    super::sync(app);
    app.zxart.batch = true;
    let mut done = super::CopyDone::default();
    let r = write_all(app, target, folders, known, plan, &mut done, &pg, parallel::workers(site));
    app.zxart.batch = false;
    // The picks all of whose units were written (or there) lose their marks.
    if !keep {
        let whole: Vec<String> = ranges.iter().filter(|(_, r)| done.whole(r)).map(|(n, _)| n.clone()).collect();
        super::unmark(app, from, &whole);
    }
    let _ = app.panel_mut(to).reload();
    let files = |s: String| s.replace("programs", "files");
    match r {
        Err(e) => Err(format!("{e}\n\n{}", files(done.report()))),
        Ok(()) if done.failed.is_empty() => Err(format!("Done: {}", files(done.counts()))),
        Ok(()) => Err(files(done.report())),
    }
}

/// A unit of a copy: its plan, and for each planned file the download
/// queued for it (none: it is at the target already).
struct Work {
    name: String,
    plan: Result<Vec<Planned>, String>,
    jobs: Vec<Option<usize>>,
    /// Its bytes and files, as the list gives them.
    known: Known,
}

/// A unit's files as its list gives them, before the copy: the window counts
/// them. (The time left goes by the mean size of the files downloaded, as for
/// every catalogue, not by the sizes lists give.)
#[derive(Clone, Copy, Default)]
pub(super) struct Known {
    pub files: usize,
    /// Of them, at the target already before the copy: not counted.
    pub there: usize,
}

/// Units planned (and their files queued) ahead of the one being written.
const LOOKAHEAD: usize = 16;

/// The window's line above the file's: the unit's folder. A unit that is itself a
/// file (sinclairql.net) has the folder it is in, not its own path twice.
fn heading<'a>(name: &'a str, plan: &Result<Vec<Planned>, String>) -> &'a str {
    match plan {
        Ok(p) if p.len() == 1 && p[0].dest.join("/") == name => name.rsplit_once('/').map_or("", |(folder, _)| folder),
        _ => name,
    }
}

/// Writes the units in order while `workers` threads download the
/// files of the next ones. Bytes: the window counts what is downloaded (each
/// request adds the pieces it receives); a file that is in the cache already
/// or at the target adds nothing, as nothing came over the network.
#[allow(clippy::too_many_arguments)]
fn write_all(
    app: &mut App,
    target: &Target,
    folders: &[String],
    known: &[Known],
    plan_of: &mut PlanFn,
    done: &mut super::CopyDone,
    pg: &ProgressCtx,
    workers: usize,
) -> AppResult {
    let mut sd = match target {
        Target::Sd { img, .. } => Some(zxsn_core::sd::SdWriter::open(img, None).map_err(|e| format!("Cannot write the SD image: {e}"))?),
        Target::Pc(_) => None,
    };
    let r = (|| -> AppResult {
        let mut pool = parallel::Pool::new(app.zxart.downloader(true).paced(parallel::Pacing::default()), pg, workers);
        let mut ahead: VecDeque<Work> = VecDeque::new();
        let mut next = 0;
        let mut queued = 0usize;
        loop {
            if pg.cancelled() {
                return Err(pg.cancel_message());
            }
            // Plan more units and queue their downloads.
            while next < folders.len() && (ahead.is_empty() || (ahead.len() < LOOKAHEAD && queued < workers * 3)) {
                let name = &folders[next];
                let top: Vec<String> = name.split('/').map(str::to_string).collect();
                let plan = plan_of(&mut app.zxart, next, &top);
                next += 1;
                let jobs = match &plan {
                    Ok(plan) => plan
                        .iter()
                        .map(|p| {
                            if at_target(target, sd.as_ref(), p) {
                                None
                            } else {
                                queued += 1;
                                Some(pool.submit(p.job.clone()))
                            }
                        })
                        .collect(),
                    Err(_) => Vec::new(),
                };
                ahead.push_back(Work { name: name.clone(), plan, jobs, known: known.get(next - 1).copied().unwrap_or_default() });
            }
            let Some(work) = ahead.pop_front() else { break };
            // Files counted: the title is shown, not counted as one.
            let head = heading(&work.name, &work.plan);
            if known.is_empty() {
                pg.file(head, 0);
            } else {
                pg.folder(head);
            }
            pg.set_tally(&done.tally());
            // The window counts files (each as it is written) or units.
            let per_file = !known.is_empty();
            let units = if per_file { work.known.files - work.known.there } else { 1 };
            if !per_file && pg.progress().file_no > pg.progress().files {
                pg.set_files(pg.progress().file_no);
            }
            let plan = match work.plan {
                Ok(p) => p,
                Err(e) => {
                    if pg.cancelled() {
                        return Err(e);
                    }
                    done.bad.push(done.finished);
                    done.failed.push((work.name, e));
                    pg.instant(units);
                    pg.add_completed(units);
                    done.finished += 1;
                    continue;
                }
            };
            // Nothing to download (no files listed, denied, never released): the
            // folder is made all the same, empty, as zxart.ee does.
            if plan.is_empty() {
                let dest: Vec<String> = work.name.split('/').map(str::to_string).collect();
                if let Err(e) = make_dir(target, sd.as_mut(), &dest) {
                    done.bad.push(done.finished);
                    done.failed.push((work.name, e));
                } else {
                    done.sold += 1;
                }
                pg.instant(units);
                pg.add_completed(units);
                done.finished += 1;
                continue;
            }
            // Every file already in the folder: the title comes at once.
            let mut fetched = false;
            let mut fetched_bytes = 0;
            let mut counted = 0;
            for (p, job) in plan.iter().zip(work.jobs) {
                let shown = p.dest.join("/");
                let got = match job {
                    None => {
                        done.there += 1;
                        continue;
                    }
                    Some(id) => {
                        // Only the files downloaded are counted (those there were not).
                        if per_file {
                            if counted > 0 {
                                pg.completed();
                            }
                            counted += 1;
                        }
                        fetched = true;
                        queued -= 1;
                        // The file the copy waits for (the others come meanwhile).
                        pg.set_item(shown.strip_prefix(&format!("{head}/")).unwrap_or(&shown));
                        pool.wait(id, pg).ok_or_else(|| pg.cancel_message())?
                    }
                };
                match got {
                    Ok(file) => {
                        fetched_bytes += std::fs::metadata(&file).map_or(0, |m| m.len());
                        // The same file may have been written meanwhile (two units of one name).
                        let r = if at_target(target, sd.as_ref(), p) { Ok(false) } else { store(target, sd.as_mut(), p, &file) };
                        pool.dl.release(&file);
                        match r {
                            Ok(true) => done.copied += 1,
                            Ok(false) => done.there += 1,
                            Err(e) => {
                                done.bad.push(done.finished);
                                done.failed.push((shown, e));
                            }
                        }
                    }
                    Err(e) => {
                        if pg.cancelled() {
                            return Err(e);
                        }
                        done.bad.push(done.finished);
                        done.failed.push((shown, e));
                    }
                }
            }
            // The last file (or the files the list has more than the plan), or the unit.
            let last = if per_file { units.max(counted) - counted + usize::from(counted > 0) } else { 1 };
            if fetched {
                pg.title_bytes(fetched_bytes);
            } else {
                pg.instant(units.max(counted));
            }
            pg.add_completed(last);
            done.finished += 1;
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

/// The folder `dest` (below the target) made, with those above it: on the PC,
/// or in the SD image through the writer the copy holds open.
fn make_dir(target: &Target, sd: Option<&mut zxsn_core::sd::SdWriter>, dest: &[String]) -> Result<(), String> {
    match (target, sd) {
        (Target::Pc(dir), _) => {
            let mut f = dir.clone();
            f.extend(dest);
            std::fs::create_dir_all(&f).map_err(|e| format!("Cannot make {}: {e}", f.display()))
        }
        (Target::Sd { dir, .. }, Some(w)) => {
            let path = format!("{dir}{}", dest.join("/"));
            w.mkdir_all(&path).map_err(|e| format!("Cannot write {path}: {e}"))
        }
        _ => Ok(()),
    }
}

/// True if the planned file is at `target` already (whole: [`super::whole_at`]).
fn at_target(target: &Target, sd: Option<&zxsn_core::sd::SdWriter>, p: &Planned) -> bool {
    let name = p.dest.join("/");
    match (target, sd) {
        (Target::Pc(dir), _) => {
            let mut f = dir.clone();
            f.extend(&p.dest);
            super::whole_at(&f, p.job.size)
        }
        (Target::Sd { dir, .. }, Some(w)) => w.exists(&format!("{dir}{name}")) == Some(false),
        _ => false,
    }
}

/// The planned file, `file` in the cache, written to `target`; false when it was there already.
fn store(target: &Target, sd: Option<&mut zxsn_core::sd::SdWriter>, p: &Planned, file: &std::path::Path) -> Result<bool, String> {
    let name = p.dest.join("/");
    let data = std::fs::read(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    match (target, sd) {
        (Target::Pc(dir), _) => {
            let mut f = dir.clone();
            f.extend(&p.dest);
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("Cannot make {}: {e}", d.display()))?;
            }
            super::write_whole(&f, &data)?;
        }
        (Target::Sd { dir, .. }, Some(w)) => {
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
}
