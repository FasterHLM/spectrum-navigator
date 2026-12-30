//! Downloading catalogue files (ZXDB, TOSEC) for a copy of folders: the file hosts are asked for
//! a few files at a time ([`PARALLEL`]) by a small pool of threads that put
//! them into the cache, while the one that copies writes what comes, in order.
//! The hosts are small hobby servers, so the copy is polite to them: all the
//! threads together start at most [`REQUESTS_PER_SEC`] requests a second, and a
//! host that answers HTTP 429 or 503 is left alone for a while ([`Pacing`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::cache::FileCache;
use super::net::{self, Fetch, NetError};
use super::zxdb::looks_like_challenge;
use crate::progress::ProgressCtx;

/// Largest file taken.
pub const MAX_FILE: u64 = 256 << 20;
/// The refusal for a challenge page where a file was asked for.
pub const CHALLENGE: &str = "Cannot download: the site asks for a browser check";

/// One file to get: where it is kept in the cache, the addresses it can be had
/// from (tried in order), and how the catalogue names it in messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Job {
    /// The cache key (`zxdb/pub/...`).
    pub key: String,
    pub urls: Vec<String>,
    /// The file's name (messages).
    pub name: String,
    /// Bytes listed (0: not given).
    pub size: u64,
    /// The catalogue: it takes the place of the site's name in an error.
    pub site: &'static str,
    /// What follows the name when no host has the file (`: not on the ZXDB file servers`).
    pub gone: &'static str,
    /// A page of HTML where a file was asked for is a browser check (ZXDB's
    /// hosts): that host is left for the next one.
    pub challenge: bool,
    /// The answer is a part of a zip that holds this file of it.
    pub member: Option<zxsn_core::zip::remote::RemoteEntry>,
}

impl Job {
    pub fn size(&self) -> Option<u64> {
        (self.size > 0).then_some(self.size)
    }
}

/// An error of the network for the status line, naming `site`.
fn net_error(site: &str, e: NetError) -> String {
    e.to_string().replace("zxart.ee", site)
}

/// Files downloaded at a time in a copy of folders.
pub const PARALLEL: usize = 2;
/// Files downloaded at a time from archive.org (TOSEC): each file there is
/// taken out of a large zip on its side, which takes seconds, so more at once.
pub const PARALLEL_ARCHIVE: usize = 5;

/// Files downloaded at a time in a copy of folders of the catalogue `site`.
pub fn workers(site: &str) -> usize {
    if site == super::tosec::SITE {
        PARALLEL_ARCHIVE
    } else {
        PARALLEL
    }
}
/// Requests started a second at most, by all the threads together.
pub const REQUESTS_PER_SEC: u32 = 8;
/// The first wait after HTTP 429/503 without `Retry-After`; it doubles each time.
pub const BACKOFF_START: Duration = net::RETRY_WAITS[0];
/// The longest wait after HTTP 429/503 (`Retry-After` is cut to it too).
pub const BACKOFF_MAX: Duration = net::RETRY_AFTER_MAX;
/// Times a file is asked for again from one host after HTTP 429/503.
pub const RETRIES: u32 = net::RETRY_WAITS.len() as u32;
/// HTTP 429/503 answers in a copy after which only one file is asked for at a time
/// for [`SINGLE_FOR`]; then all the threads again.
pub const SINGLE_AFTER: usize = 4;
pub const SINGLE_FOR: Duration = Duration::from_secs(120);

/// How often a waiting thread looks at the cancel flag.
const TICK: Duration = Duration::from_millis(50);

/// The limits of a copy ([`Pacing::default`]: the constants above; tests give small ones).
#[derive(Debug, Clone, Copy)]
pub struct Pacing {
    /// The least time between two request starts.
    pub spacing: Duration,
    pub backoff_start: Duration,
    pub backoff_max: Duration,
    pub retries: u32,
    pub single_after: usize,
    pub single_for: Duration,
}

impl Default for Pacing {
    fn default() -> Pacing {
        Pacing {
            spacing: Duration::from_secs(1) / REQUESTS_PER_SEC,
            backoff_start: BACKOFF_START,
            backoff_max: BACKOFF_MAX,
            retries: RETRIES,
            single_after: SINGLE_AFTER,
            single_for: SINGLE_FOR,
        }
    }
}

impl Pacing {
    /// The wait before asking again after the `attempt`th (from 0) busy answer.
    pub fn delay(&self, retry_after: Option<u64>, attempt: u32) -> Duration {
        let d = match retry_after {
            Some(s) => Duration::from_secs(s),
            None => self.backoff_start.saturating_mul(1u32 << attempt.min(16)),
        };
        d.min(self.backoff_max)
    }
}

/// What the threads of a copy share to keep to [`Pacing`].
struct Pace {
    cfg: Pacing,
    /// The earliest start of the next request.
    next: Mutex<Instant>,
    /// Busy answers so far (since the last single stretch).
    busy: AtomicUsize,
    /// When the copy went single (one thread) the last time.
    single_since: Mutex<Option<Instant>>,
}

impl Pace {
    /// Waits for this thread's turn to start a request; false if cancelled meanwhile.
    fn turn(&self, pg: &ProgressCtx) -> bool {
        let at = {
            let mut next = lock(&self.next);
            let at = (*next).max(Instant::now());
            *next = at + self.cfg.spacing;
            at
        };
        loop {
            let now = Instant::now();
            if pg.is_cancelled() {
                return false;
            }
            if now >= at {
                return true;
            }
            std::thread::sleep((at - now).min(TICK));
        }
    }

    /// No request starts for `d`, from any thread.
    fn pause(&self, d: Duration) {
        let mut next = lock(&self.next);
        *next = (*next).max(Instant::now() + d);
    }

    /// One thread only: after [`Pacing::single_after`] busy answers, for
    /// [`Pacing::single_for`]; then all again (the count starts anew).
    fn single(&self) -> bool {
        if self.busy.load(Ordering::SeqCst) < self.cfg.single_after {
            return false;
        }
        let mut since = lock(&self.single_since);
        let at = *since.get_or_insert_with(Instant::now);
        if at.elapsed() < self.cfg.single_for {
            return true;
        }
        *since = None;
        self.busy.store(0, Ordering::SeqCst);
        false
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The cache keys being downloaded now: a second thread asking for one waits
/// for the first and takes its file.
#[derive(Default)]
struct Claims {
    keys: Mutex<HashSet<String>>,
    freed: Condvar,
}

struct Claim<'a> {
    claims: &'a Claims,
    key: String,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        lock(&self.claims.keys).remove(&self.key);
        self.claims.freed.notify_all();
    }
}

/// What gets ZXDB files into the cache, usable from several threads.
#[derive(Clone)]
pub(in crate::zxart) struct Downloader {
    pub(super) fetch: Arc<dyn Fetch>,
    pub(super) cache: FileCache,
    /// Files open in a panel: never evicted.
    pub(super) in_use: Vec<PathBuf>,
    /// Files of a copy that are in the cache (or coming) and not yet written
    /// to the target: never evicted either, whatever another thread's `put` frees.
    held: Option<Arc<Mutex<Vec<PathBuf>>>>,
    claims: Arc<Claims>,
    /// A copy of folders keeps to the limits; a single file does not wait.
    pace: Option<Arc<Pace>>,
    /// Hosts that did not answer (a connection timed out) in this copy: left out
    /// for the files that have another host, so one host down (ZXDB's
    /// spectrumcomputing.co.uk, 40 s a try) does not stop the copy on every file.
    down: Arc<Mutex<HashSet<String>>>,
}

impl Downloader {
    /// `hold`: files stay protected from eviction until [`Downloader::release`].
    pub(super) fn new(fetch: Arc<dyn Fetch>, cache: FileCache, in_use: Vec<PathBuf>, hold: bool) -> Downloader {
        Downloader { fetch, cache, in_use, held: hold.then(Default::default), claims: Arc::default(), pace: None, down: Arc::default() }
    }

    /// Requests of this downloader (and its clones) keep to `cfg`.
    pub(super) fn paced(mut self, cfg: Pacing) -> Downloader {
        self.pace = Some(Arc::new(Pace { cfg, next: Mutex::new(Instant::now()), busy: AtomicUsize::new(0), single_since: Mutex::new(None) }));
        self
    }

    /// Too many busy answers: only one thread works from now on.
    fn single(&self) -> bool {
        self.pace.as_ref().is_some_and(|p| p.single())
    }

    /// One GET of `url`; after HTTP 429/503 waits (all threads do) and asks again, a few times.
    fn get(&self, url: &str, pg: &ProgressCtx) -> Result<Vec<u8>, NetError> {
        let Some(pace) = &self.pace else { return net::get_cancellable(&self.fetch, url, MAX_FILE, pg) };
        let mut attempt = 0;
        loop {
            if !pace.turn(pg) {
                return Err(NetError::Stopped);
            }
            let r = net::get_cancellable(&self.fetch, url, MAX_FILE, pg);
            // As every request of sn ([`net::worth_retrying`]): asked again after a
            // wait, which all the threads keep to.
            let retry_after = match &r {
                Err(NetError::Busy { retry_after, .. }) => *retry_after,
                // A host that does not answer: asked once more, at once, by this
                // thread only (the others go on); then the copy leaves it out.
                Err(NetError::Other(m)) if m.contains("timeout") || m.contains("onnect") => {
                    if attempt >= 1 {
                        return r;
                    }
                    attempt += 1;
                    continue;
                }
                Err(e) if net::worth_retrying(e) => None,
                _ => return r,
            };
            pace.busy.fetch_add(1, Ordering::SeqCst);
            if attempt >= pace.cfg.retries {
                return r;
            }
            pace.pause(pace.cfg.delay(retry_after, attempt));
            attempt += 1;
        }
    }

    /// The file is copied: the cache may evict it.
    pub(super) fn release(&self, path: &Path) {
        if let Some(h) = &self.held {
            let mut h = lock(h);
            if let Some(i) = h.iter().position(|p| p == path) {
                h.swap_remove(i);
            }
        }
    }

    fn keep(&self) -> Vec<PathBuf> {
        let mut keep = self.in_use.clone();
        if let Some(h) = &self.held {
            keep.extend(lock(h).iter().cloned());
        }
        keep
    }

    /// `f`'s file in the cache, downloaded now when it is not there. A host
    /// that fails, or answers a page asking for a browser check instead of
    /// the file, is left for the next one.
    pub(super) fn download(&self, f: &Job, pg: &ProgressCtx) -> Result<PathBuf, String> {
        let key = f.key.as_str();
        let path = self.cache.path(key);
        // Protected before anything else: a file found is as safe as one put.
        if let Some(h) = &self.held {
            lock(h).push(path.clone());
        }
        let r = self.fetch_into(key, f, pg);
        if r.is_err() {
            self.release(&path);
        }
        r
    }

    fn fetch_into(&self, key: &str, f: &Job, pg: &ProgressCtx) -> Result<PathBuf, String> {
        if let Some(p) = self.cache.get(key) {
            return Ok(p);
        }
        let _claim = {
            let mut keys = lock(&self.claims.keys);
            while keys.contains(key) {
                if pg.is_cancelled() {
                    return Err(net_error(f.site, NetError::Stopped));
                }
                keys = self.claims.freed.wait_timeout(keys, TICK).unwrap_or_else(|e| e.into_inner()).0;
            }
            keys.insert(key.to_string());
            Claim { claims: &self.claims, key: key.to_string() }
        };
        // Downloaded meanwhile by the thread that had the claim.
        if let Some(p) = self.cache.get(key) {
            return Ok(p);
        }
        let mut challenged = false;
        let mut last = None;
        let host = |u: &str| u.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("").to_ascii_lowercase();
        for (i, url) in f.urls.iter().enumerate() {
            let others = f.urls.iter().enumerate().any(|(j, u)| j != i && !lock(&self.down).contains(&host(u)));
            if others && lock(&self.down).contains(&host(url)) {
                continue;
            }
            match self.get(url, pg) {
                Ok(data) if f.challenge && looks_like_challenge(&data) => challenged = true,
                Ok(data) => {
                    let data = match &f.member {
                        Some(m) => zxsn_core::zip::remote::take(&data, m).map_err(|e| format!("{}: {e}. Ctrl+R reads the list again", f.name))?,
                        None => data,
                    };
                    // Nothing is written once the copy is stopped.
                    if pg.is_cancelled() {
                        return Err(net_error(f.site, NetError::Stopped));
                    }
                    return self.cache.put_keeping(key, &data, &self.keep()).map_err(|e| format!("Cannot keep {}: {e}", f.name));
                }
                Err(e @ (NetError::Stopped | NetError::TooLarge)) => return Err(net_error(f.site, e)),
                Err(e) => {
                    if matches!(&e, NetError::Other(m) if m.contains("timeout") || m.contains("onnect")) {
                        lock(&self.down).insert(host(url));
                    }
                    last = Some(e);
                }
            }
        }
        Err(match last {
            _ if challenged => CHALLENGE.to_string(),
            Some(NetError::Status(404 | 403 | 410)) => format!("{}{}", f.name, f.gone),
            Some(e) => net_error(f.site, e),
            None => "No file".to_string(),
        })
    }
}

type Queue = (Mutex<VecDeque<(usize, Job)>>, Condvar);

/// `workers` threads taking files in the order given. Dropping the pool
/// stops them (queued files are left) and waits for the ones at work, which
/// notice a cancel at once, so no half-written file stays behind.
pub(super) struct Pool {
    pub(super) dl: Downloader,
    queue: Arc<Queue>,
    stop: Arc<AtomicBool>,
    results: mpsc::Receiver<(usize, Result<PathBuf, String>)>,
    ready: HashMap<usize, Result<PathBuf, String>>,
    handles: Vec<JoinHandle<()>>,
    next: usize,
}

impl Pool {
    pub(super) fn new(dl: Downloader, pg: &ProgressCtx, workers: usize) -> Pool {
        let queue: Arc<Queue> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, results) = mpsc::channel();
        let mut handles = Vec::new();
        for idx in 0..workers.max(1) {
            let (queue, stop, tx, dl, pg) = (Arc::clone(&queue), Arc::clone(&stop), tx.clone(), dl.clone(), pg.clone());
            let h = std::thread::Builder::new().name("catalogue-get".into()).spawn(move || loop {
                let job = {
                    let mut q = lock(&queue.0);
                    loop {
                        if stop.load(Ordering::SeqCst) {
                            return;
                        }
                        // After many busy answers the first thread goes on alone.
                        if idx == 0 || !dl.single() {
                            if let Some(j) = q.pop_front() {
                                break j;
                            }
                        }
                        q = queue.1.wait_timeout(q, TICK).unwrap_or_else(|e| e.into_inner()).0;
                    }
                };
                let r = if pg.is_cancelled() { Err(net_error(job.1.site, NetError::Stopped)) } else { dl.download(&job.1, &pg) };
                if tx.send((job.0, r)).is_err() {
                    return;
                }
            });
            if let Ok(h) = h {
                handles.push(h);
            }
        }
        Pool { dl, queue, stop, results, ready: HashMap::new(), handles, next: 0 }
    }

    /// Queues `f`; the number to [`Pool::wait`] for.
    pub(super) fn submit(&mut self, f: Job) -> usize {
        let id = self.next;
        self.next += 1;
        lock(&self.queue.0).push_back((id, f));
        self.queue.1.notify_one();
        id
    }

    /// The outcome of job `id`; `None` when the copy was cancelled meanwhile.
    pub(super) fn wait(&mut self, id: usize, pg: &ProgressCtx) -> Option<Result<PathBuf, String>> {
        loop {
            if let Some(r) = self.ready.remove(&id) {
                return Some(r);
            }
            match self.results.recv_timeout(TICK) {
                Ok((i, r)) => {
                    self.ready.insert(i, r);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Also waits while the question is shown.
                    if pg.cancelled() {
                        return None;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Some(Err("The download failed".into())),
            }
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.queue.1.notify_all();
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake host: counts the requests, remembers when they started, can be busy first, slow.
    #[derive(Default)]
    struct Fake {
        starts: Mutex<Vec<Instant>>,
        busy_first: usize,
        /// What the busy answers are (`None`: HTTP 429).
        fail: Option<NetError>,
        retry_after: Option<u64>,
        slow: Duration,
        /// A host that never answers (its connections time out).
        down: Option<&'static str>,
        asked: Mutex<Vec<String>>,
    }

    impl Fetch for Fake {
        fn get(&self, url: &str, _max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
            lock(&self.asked).push(url.to_string());
            if self.down.is_some_and(|h| url.contains(h)) {
                return Err(NetError::Other("timeout: connect".into()));
            }
            let n = {
                let mut s = lock(&self.starts);
                s.push(Instant::now());
                s.len()
            };
            if n <= self.busy_first {
                return Err(self.fail.clone().unwrap_or(NetError::Busy { status: 429, retry_after: self.retry_after }));
            }
            std::thread::sleep(self.slow);
            let _ = seen(4);
            Ok(b"data".to_vec())
        }
    }

    fn file(n: usize) -> Job {
        Job {
            key: format!("zxdb/pub/t/f{n}.zip"),
            urls: ["a", "b", "c"].map(|h| format!("https://{h}.example/pub/t/f{n}.zip")).to_vec(),
            name: format!("f{n}.zip"),
            site: "ZXDB",
            gone: ": not on the ZXDB file servers",
            ..Job::default()
        }
    }

    fn small() -> Pacing {
        Pacing { spacing: Duration::from_millis(40), backoff_start: Duration::from_millis(20), backoff_max: Duration::from_millis(80), retries: 3, single_after: 2, single_for: Duration::from_secs(60) }
    }

    fn downloader(fake: &Arc<Fake>, dir: &Path, pacing: Pacing) -> Downloader {
        let fetch: Arc<dyn Fetch> = fake.clone();
        Downloader::new(fetch, FileCache::new(dir.join("c"), 1 << 20), Vec::new(), true).paced(pacing)
    }

    #[test]
    fn delays_follow_retry_after_or_double_up_to_the_limit() {
        let p = small();
        assert_eq!(p.delay(None, 0), Duration::from_millis(20));
        assert_eq!(p.delay(None, 1), Duration::from_millis(40));
        assert_eq!(p.delay(None, 5), Duration::from_millis(80));
        assert_eq!(p.delay(Some(0), 3), Duration::ZERO);
        assert_eq!(p.delay(Some(3600), 0), Duration::from_millis(80));
        let d = Pacing::default();
        assert_eq!(d.delay(Some(5), 0), Duration::from_secs(5));
        assert_eq!(d.delay(None, 0), BACKOFF_START);
        assert_eq!(d.delay(Some(9999), 0), BACKOFF_MAX);
        assert_eq!(d.spacing, Duration::from_millis(125));
    }

    #[test]
    fn requests_of_all_threads_keep_the_spacing() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake::default());
        let pg = ProgressCtx::new();
        let mut pool = Pool::new(downloader(&fake, t.path(), small()), &pg, PARALLEL);
        let ids: Vec<usize> = (0..6).map(|n| pool.submit(file(n))).collect();
        for id in ids {
            assert!(pool.wait(id, &pg).unwrap().is_ok());
        }
        let mut starts = lock(&fake.starts).clone();
        starts.sort();
        assert_eq!(starts.len(), 6);
        // Slots are 40 ms apart; a thread may wake a little late for its slot (a
        // busy CI runner), so two starts can come closer than that, but the six
        // together still span the five slots, less one slot of lateness at most.
        let span = starts[5] - starts[0];
        assert!(span >= Duration::from_millis(4 * 40), "{span:?}");
    }

    #[test]
    fn a_busy_host_is_waited_for_and_asked_again() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { busy_first: 2, ..Fake::default() });
        let pg = ProgressCtx::new();
        let dl = downloader(&fake, t.path(), Pacing { single_after: 99, ..small() });
        let begun = Instant::now();
        let p = dl.download(&file(1), &pg).unwrap();
        assert!(p.is_file());
        assert_eq!(lock(&fake.starts).len(), 3);
        // 20 ms, then 40 ms: nothing is asked sooner.
        assert!(begun.elapsed() >= Duration::from_millis(60), "{:?}", begun.elapsed());
        assert!(!dl.single());
    }

    #[test]
    fn a_server_error_or_a_connect_timeout_is_asked_again_too() {
        for fail in [NetError::Status(500), NetError::Status(502), NetError::Other("timeout: connect".into())] {
            let t = tempfile::tempdir().unwrap();
            let fake = Arc::new(Fake { busy_first: 2, fail: Some(fail.clone()), ..Fake::default() });
            let pg = ProgressCtx::new();
            let dl = downloader(&fake, t.path(), Pacing { single_after: 99, ..small() });
            assert!(dl.download(&file(1), &pg).unwrap().is_file(), "{fail:?}");
            assert_eq!(lock(&fake.starts).len(), 3, "{fail:?}");
        }
        // Not found is not asked again.
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { busy_first: 1, fail: Some(NetError::Status(404)), ..Fake::default() });
        let pg = ProgressCtx::new();
        let _ = downloader(&fake, t.path(), small()).download(&file(1), &pg);
        assert!(lock(&fake.starts).len() <= 4, "its other hosts only");
    }

    #[test]
    fn a_host_that_does_not_answer_is_left_out_for_the_rest_of_the_copy() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { down: Some("a.example"), ..Fake::default() });
        let pg = ProgressCtx::new();
        let dl = downloader(&fake, t.path(), small());
        for n in 0..3 {
            assert!(dl.download(&file(n), &pg).unwrap().is_file());
        }
        let asked = lock(&fake.asked).clone();
        // The first file: the host asked twice, then the next one; the rest: not asked.
        assert_eq!(asked.iter().filter(|u| u.contains("a.example")).count(), 2, "{asked:?}");
        assert_eq!(asked.len(), 2 + 3, "{asked:?}");
        assert!(!dl.single(), "no busy answers: all the threads go on");
        // A file with that host only is still asked there.
        let only = Job { urls: vec!["https://a.example/pub/t/x.zip".into()], key: "zxdb/pub/t/x.zip".into(), ..file(9) };
        assert!(dl.download(&only, &pg).is_err());
        assert_eq!(lock(&fake.asked).len(), 5 + 2);
    }

    #[test]
    fn single_lasts_its_time_then_all_threads_again() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { busy_first: 2, ..Fake::default() });
        let pg = ProgressCtx::new();
        let dl = downloader(&fake, t.path(), Pacing { single_for: Duration::from_millis(100), ..small() });
        dl.download(&file(1), &pg).unwrap();
        assert!(dl.single(), "two busy answers");
        std::thread::sleep(Duration::from_millis(150));
        assert!(!dl.single(), "its time is over");
        assert!(!dl.single(), "and the count starts anew");
    }

    #[test]
    fn a_host_always_busy_gives_up_on_the_file_and_the_copy_goes_single() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { busy_first: usize::MAX, ..Fake::default() });
        let pg = ProgressCtx::new();
        let dl = downloader(&fake, t.path(), small());
        let e = dl.download(&file(1), &pg).unwrap_err();
        assert!(e.contains("429"), "{e}");
        // 3 hosts, each asked 1 + 3 times.
        assert_eq!(lock(&fake.starts).len(), 12);
        assert!(dl.single());
        assert!(!t.path().join("c").join("zxdb").join("pub").join("t").join("f1.zip").exists());
    }

    #[test]
    fn a_cancel_cuts_the_wait_short() {
        let t = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake { busy_first: usize::MAX, retry_after: Some(30), ..Fake::default() });
        let pg = ProgressCtx::new();
        let dl = downloader(&fake, t.path(), Pacing { backoff_max: Duration::from_secs(30), ..small() });
        let pg2 = pg.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            pg2.cancel();
        });
        let begun = Instant::now();
        assert!(dl.download(&file(1), &pg).is_err());
        assert!(begun.elapsed() < Duration::from_secs(3), "{:?}", begun.elapsed());
    }
}
