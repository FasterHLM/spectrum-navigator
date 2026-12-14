//! The local database: where the index is kept, loading it, and the update
//! that downloads the dump from GitHub, reads it and writes a new index.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use super::index::Index;
use super::{build, SITE};
use crate::progress::ProgressCtx;
use crate::zxart::cache::{FileCache, INDEX_DIR};
use crate::zxart::net::{self, NetError};
use crate::zxart::ZxArt;

/// The dump of the database (a zip of one SQL file), on GitHub's default branch.
pub const DUMP_URL: &str = "https://github.com/zxdb/ZXDB/raw/master/ZXDB_mysql.sql.zip";
/// The last change of the dump: `[{"commit":{"committer":{"date":"2026-11-26T10:00:00Z"}}}]`.
pub const COMMITS_URL: &str = "https://api.github.com/repos/zxdb/ZXDB/commits?path=ZXDB_mysql.sql.zip&per_page=1";
/// About how large the download is (for the percent: the real size is not asked first).
pub const DUMP_SIZE: u64 = 27 << 20;
/// Largest download taken.
const MAX_ZIP: u64 = 160 << 20;
/// Where the dump comes from, in the progress window.
const FROM: &str = "github.com";

/// The index file of `cache`.
pub fn index_path(cache: &FileCache) -> PathBuf {
    cache.dir.join(INDEX_DIR).join("index.bin")
}

/// The index kept on disk: `None` when there is none yet.
pub fn load(cache: &FileCache) -> Result<Option<Index>, String> {
    let p = index_path(cache);
    if !p.is_file() {
        return Ok(None);
    }
    let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    if len > super::index::MAX_INDEX {
        return Err("The ZXDB index is too large: update the database".into());
    }
    let bytes = fs::read(&p).map_err(|e| format!("Cannot read {}: {e}", p.display()))?;
    Index::decode(&bytes).map(Some)
}

/// The seconds since 1970 of `2026-11-26T10:00:00Z` (GitHub's dates, UTC).
pub fn iso_secs(s: &str) -> Option<u64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13).unwrap_or(0), n(14..16).unwrap_or(0), n(17..19).unwrap_or(0));
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from 1970-01-01 (the civil calendar, March first).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// `2026-11-26` from a zip's DOS date.
fn date_text(d: u16) -> String {
    format!("{:04}-{:02}-{:02}", 1980 + (d >> 9), (d >> 5) & 15, d & 31)
}

/// An error of the network for the status line, naming where it came from.
fn net_error(e: NetError) -> String {
    match e {
        NetError::Status(s) => format!("{FROM} answered HTTP {s}"),
        NetError::Busy { status, .. } => format!("{FROM} answered HTTP {status}"),
        NetError::TooLarge => format!("Too large to take from {FROM}"),
        other => other.to_string().replace("zxart.ee", FROM),
    }
}

impl ZxArt {
    /// The index in memory, read from disk the first time; an error says what to do.
    pub(in crate::zxart) fn zxdb_index(&mut self) -> Result<Arc<Index>, String> {
        if let Some(ix) = &self.zxdb.index {
            return Ok(Arc::clone(ix));
        }
        match load(&self.cache)? {
            Some(ix) => {
                let ix = Arc::new(ix);
                self.zxdb.index = Some(Arc::clone(&ix));
                Ok(ix)
            }
            None => Err("The ZXDB database is not downloaded: Ctrl+R in the ZXDB folder".into()),
        }
    }

    /// True if the index is on disk (or loaded).
    pub fn zxdb_has_index(&self) -> bool {
        self.zxdb.index.is_some() || index_path(&self.cache).is_file()
    }

    /// Before a copy: the database downloaded again when GitHub has a newer dump
    /// than the index on disk (one small request; none answered, the index as it
    /// is). True if it was updated. A cancel stops the copy.
    pub(in crate::zxart) fn zxdb_update_if_newer(&mut self, pg: &ProgressCtx) -> Result<bool, String> {
        let p = index_path(&self.cache);
        let kept = fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
        let Some(kept) = kept else { return Ok(false) };
        let changed = net::get_cancellable(&self.fetch, COMMITS_URL, 1 << 20, pg)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.get(0)?.get("commit")?.get("committer")?.get("date")?.as_str().and_then(iso_secs));
        if pg.cancelled() {
            return Err(pg.cancel_message());
        }
        match changed {
            Some(t) if t > kept => match self.zxdb_update(pg) {
                Ok(()) => Ok(true),
                Err(_) if pg.cancelled() => Err(pg.cancel_message()),
                // Not got now: the copy goes on with the index there is.
                Err(_) => Ok(false),
            },
            _ => Ok(false),
        }
    }

    /// Downloads the dump, builds the index from it, keeps it on disk and in
    /// memory. The progress window shows the download, then the reading.
    pub fn zxdb_update(&mut self, pg: &ProgressCtx) -> Result<(), String> {
        let dir = self.cache.dir.join(INDEX_DIR);
        fs::create_dir_all(&dir).map_err(|e| format!("Cannot make {}: {e}", dir.display()))?;
        pg.start("Download", FROM, SITE, 1, DUMP_SIZE);
        pg.file("ZXDB_mysql.sql.zip", DUMP_SIZE);
        let zip = net::get_retrying(&self.fetch, DUMP_URL, MAX_ZIP, pg).map_err(net_error)?;
        let part = dir.join(format!("dump.{}.part", std::process::id()));
        fs::write(&part, &zip).map_err(|e| format!("Cannot write {}: {e}", part.display()))?;
        drop(zip);
        let built = build_from_zip(&part, pg);
        let _ = fs::remove_file(&part);
        let ix = built?;
        let bytes = ix.encode();
        let target = index_path(&self.cache);
        let tmp = dir.join(format!("index.{}.part", std::process::id()));
        fs::write(&tmp, &bytes).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
        let _ = fs::remove_file(&target);
        fs::rename(&tmp, &target).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Cannot write {}: {e}", target.display())
        })?;
        self.zxdb.index = Some(Arc::new(ix));
        self.zxdb.forget_lists();
        Ok(())
    }
}

/// The index of the SQL file in the zip `path`.
fn build_from_zip(path: &std::path::Path, pg: &ProgressCtx) -> Result<Index, String> {
    let z = zxsn_core::zip::ZipArchive::open(path).map_err(|_| "The download is not a ZXDB dump (not a zip)".to_string())?;
    let (i, e) = z
        .entries
        .iter()
        .enumerate()
        .find(|(_, e)| !e.is_dir && e.name.to_ascii_lowercase().ends_with(".sql"))
        .ok_or("The download is not a ZXDB dump (no SQL file in it)")?;
    pg.start("Reading", SITE, "", 1, e.size);
    pg.file(&e.name, e.size);
    let reader = z.entry_reader(i).map_err(|e| format!("Cannot read the dump: {e}"))?;
    let mut last = 0u64;
    build::build(reader, &date_text(e.dos_date), &mut |total| {
        pg.advance(total - last);
        last = total;
        !pg.cancelled()
    })
    .map_err(|e| if e == "Cancelled" { pg.cancel_message() } else { e })
}
