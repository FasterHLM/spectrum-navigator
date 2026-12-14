//! Files from zxart.ee kept on disk: each release file is downloaded once.
//! The cache is bounded: past its limit the files used longest ago go
//! (their time is set on every use).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The limit of a cache nobody set otherwise.
pub const DEFAULT_LIMIT: u64 = 256 * 1024 * 1024;
/// The staging folders of copies: `stage-<process id>` (emptied after the copy).
pub const STAGE: &str = "stage";
/// The folder of the ZXDB index (and its download in progress): not counted, never evicted.
pub const INDEX_DIR: &str = "zxdb-db";
/// The folder of the TOSEC listings (one file a category): the same.
pub const TOSEC_DIR: &str = "tosec-db";
/// Half-written files and staging folders of other runs this old go.
const STALE: std::time::Duration = std::time::Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCache {
    pub dir: PathBuf,
    pub limit: u64,
}

impl FileCache {
    pub fn new(dir: PathBuf, limit: u64) -> FileCache {
        FileCache { dir, limit }
    }

    /// The cache of this user: `~/.cache/spectrum-navigator/zxart` on Linux
    /// (`$XDG_CACHE_HOME`), else in the user's temporary folder.
    pub fn default_dir() -> PathBuf {
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let base = std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
            if let Some(b) = base {
                return b.join("spectrum-navigator").join("zxart");
            }
        }
        std::env::temp_dir().join("spectrum-navigator-zxart")
    }

    /// Where the file `key` (`dl/123/name.zip`) is kept.
    pub fn path(&self, key: &str) -> PathBuf {
        let mut p = self.dir.clone();
        p.extend(key.split('/').filter(|s| !s.is_empty()));
        p
    }

    /// The file `key` if it is there (it counts as just used).
    pub fn get(&self, key: &str) -> Option<PathBuf> {
        let p = self.path(key);
        if !p.is_file() {
            return None;
        }
        touch(&p);
        Some(p)
    }

    /// Keeps `data` as file `key` (written whole, then renamed into place) and
    /// makes room: older files go while the cache is over its limit.
    pub fn put(&self, key: &str, data: &[u8]) -> io::Result<PathBuf> {
        self.put_keeping(key, data, &[])
    }

    /// [`FileCache::put`]; `keep` (files open now) are never evicted.
    pub fn put_keeping(&self, key: &str, data: &[u8], keep: &[PathBuf]) -> io::Result<PathBuf> {
        let p = self.path(key);
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        let mut part = p.clone().into_os_string();
        // Of this process and write: two threads (or programs) writing one key do not mix.
        static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        part.push(format!(".{}-{}.part", std::process::id(), WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let part = PathBuf::from(part);
        let write = || -> io::Result<()> {
            let mut f = fs::File::create(&part)?;
            f.write_all(data)?;
            f.sync_all()
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        // A file of that name from before (Windows does not rename over it).
        let _ = fs::remove_file(&p);
        if let Err(e) = fs::rename(&part, &p) {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        let mut keep = keep.to_vec();
        keep.push(p.clone());
        self.evict(&keep);
        Ok(p)
    }

    /// The folder a copy unpacks into ([`STAGE`]): not counted, never evicted.
    pub fn stage(&self) -> PathBuf {
        self.dir.join(format!("{STAGE}-{}", std::process::id()))
    }

    /// Removes what runs before left half done: `.part` files and staging
    /// folders of other processes older than an hour.
    pub fn clean_stale(&self) {
        let now = SystemTime::now();
        let old = |t: SystemTime| now.duration_since(t).is_ok_and(|d| d >= STALE);
        for (p, _, t) in files(&self.dir) {
            if p.extension().is_some_and(|e| e == "part") && old(t) {
                let _ = fs::remove_file(&p);
            }
        }
        let mine = self.stage();
        let Ok(rd) = fs::read_dir(&self.dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let stage = e.file_name().to_string_lossy().starts_with(STAGE);
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(now);
            if stage && p != mine && p.is_dir() && old(t) {
                let _ = fs::remove_dir_all(&p);
            }
        }
    }

    /// The files the limit is about: all but those of staging folders.
    fn kept(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        let staging = |p: &Path| {
            p.strip_prefix(&self.dir).ok().and_then(|r| r.components().next()).is_some_and(|c| {
                let n = c.as_os_str().to_string_lossy();
                n.starts_with(STAGE) || n == INDEX_DIR || n == TOSEC_DIR
            })
        };
        files(&self.dir).into_iter().filter(|(p, ..)| !staging(p)).collect()
    }

    /// Bytes the cache holds now.
    pub fn size(&self) -> u64 {
        self.kept().iter().map(|(_, len, _)| len).sum()
    }

    /// Removes the files used longest ago until the cache is within its limit;
    /// `keep` stay whatever their age.
    pub fn evict(&self, keep: &[PathBuf]) {
        let mut all = self.kept();
        let mut total: u64 = all.iter().map(|(_, len, _)| len).sum();
        if total <= self.limit {
            return;
        }
        all.sort_by_key(|(_, _, t)| *t);
        for (p, len, _) in all {
            if total <= self.limit {
                break;
            }
            if keep.contains(&p) {
                continue;
            }
            if fs::remove_file(&p).is_ok() {
                total = total.saturating_sub(len);
                // Folders left empty go too (not the cache's own).
                let mut d = p.parent();
                while let Some(dir) = d.filter(|d| *d != self.dir && d.starts_with(&self.dir)) {
                    if fs::remove_dir(dir).is_err() {
                        break;
                    }
                    d = dir.parent();
                }
            }
        }
    }
}

/// The time of `p` set to now (its last use).
fn touch(p: &Path) {
    if let Ok(f) = fs::OpenOptions::new().append(true).open(p) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Every file below `dir` (not following links): path, length, time.
fn files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut out = Vec::new();
    let mut todo = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = todo.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && depth < 16 {
                todo.push((e.path(), depth + 1));
            } else if m.is_file() {
                out.push((e.path(), m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn age(p: &Path, secs: u64) {
        let f = fs::OpenOptions::new().append(true).open(p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(secs)).unwrap();
    }

    #[test]
    fn oldest_files_go_past_the_limit() {
        let t = tempfile::tempdir().unwrap();
        let c = FileCache::new(t.path().join("c"), 250);
        let a = c.put("dl/1/a.zip", &[1; 100]).unwrap();
        let b = c.put("dl/2/b.zip", &[2; 100]).unwrap();
        age(&a, 300);
        age(&b, 200);
        // `a` used again: `b` is now the oldest.
        assert_eq!(c.get("dl/1/a.zip"), Some(a.clone()));
        let n = c.put("dl/3/c.zip", &[3; 100]).unwrap();
        assert!(a.is_file() && n.is_file());
        assert!(!b.exists(), "the file used longest ago goes");
        assert!(!t.path().join("c/dl/2").exists(), "and its empty folder");
        assert_eq!(c.size(), 200);
        // A file over the whole limit stays: it was just asked for.
        let big = c.put("dl/4/big.zip", &[4; 400]).unwrap();
        assert!(big.is_file());
        assert_eq!(c.size(), 400);
        // The staging folder is neither counted nor emptied.
        fs::create_dir_all(c.stage()).unwrap();
        fs::write(c.stage().join("s.tap"), [5; 900]).unwrap();
        c.evict(std::slice::from_ref(&big));
        assert_eq!(c.size(), 400);
        assert!(c.stage().join("s.tap").is_file());
        assert_eq!(c.get("dl/9/none"), None);
    }
}
