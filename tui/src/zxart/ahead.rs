//! Requests made ahead of time: while a copy of folders works on one program,
//! a few threads ask the site for the programs that come next, so their answers
//! are there when the copy gets to them (one request after another, each waiting
//! for the answer, keeps the copy at a fraction of what the site allows).
//!
//! The threads together start at most one request per [`Ahead::spacing`]. A
//! request that fails is left for the copy to make again (with its retries).

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::net::Fetch;

/// Threads asking ahead.
pub const THREADS: usize = 3;
/// Requests waiting or answered, at most: more are not asked ahead.
pub const MAX_KEPT: usize = 24;

#[derive(Default)]
struct State {
    /// Asked, no answer yet.
    pending: HashSet<String>,
    /// Answered: the body, or `None` for a failed request.
    done: HashMap<String, Option<Vec<u8>>>,
    /// Answers [`Ahead::fresh`] gave already.
    seen: HashSet<String>,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    next: Mutex<Instant>,
}

/// The threads and what they have.
pub struct Ahead {
    shared: Arc<Shared>,
    tx: Option<Sender<String>>,
    fetch: Arc<dyn Fetch>,
    spacing: Duration,
    max: u64,
}

impl Ahead {
    /// Threads start with the first [`Ahead::ask`]; `max`: the body's limit.
    pub fn new(fetch: Arc<dyn Fetch>, spacing: Duration, max: u64) -> Ahead {
        let shared = Arc::new(Shared { state: Mutex::new(State::default()), changed: Condvar::new(), next: Mutex::new(Instant::now()) });
        Ahead { shared, tx: None, fetch, spacing, max }
    }

    fn start(&mut self) -> &Sender<String> {
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel::<String>();
            let rx = Arc::new(Mutex::new(rx));
            for n in 0..THREADS {
                let (rx, shared, fetch, spacing, max) = (Arc::clone(&rx), Arc::clone(&self.shared), Arc::clone(&self.fetch), self.spacing, self.max);
                let _ = std::thread::Builder::new().name(format!("zxart-ahead-{n}")).spawn(move || loop {
                    // The sender gone (the catalogue closed): the thread ends.
                    let Ok(url) = rx.lock().unwrap_or_else(|e| e.into_inner()).recv() else { return };
                    let wait = {
                        let mut next = shared.next.lock().unwrap_or_else(|e| e.into_inner());
                        let at = (*next).max(Instant::now());
                        *next = at + spacing;
                        at.saturating_duration_since(Instant::now())
                    };
                    std::thread::sleep(wait);
                    let body = fetch.get(&url, max, &mut |_| true).ok();
                    let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.pending.remove(&url);
                    st.done.insert(url, body);
                    shared.changed.notify_all();
                });
            }
            self.tx = Some(tx);
        }
        self.tx.as_ref().expect("started")
    }

    /// Asks for `urls` ahead, those not asked yet, while fewer than
    /// [`MAX_KEPT`] are waiting or kept.
    pub fn ask(&mut self, urls: impl IntoIterator<Item = String>) {
        let shared = Arc::clone(&self.shared);
        let mut fresh = Vec::new();
        {
            let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            for u in urls {
                if st.pending.len() + st.done.len() >= MAX_KEPT {
                    break;
                }
                if !st.pending.contains(&u) && !st.done.contains_key(&u) {
                    st.pending.insert(u.clone());
                    fresh.push(u);
                }
            }
        }
        let tx = self.start();
        for u in fresh {
            let _ = tx.send(u);
        }
    }

    /// The answer to `url` if it was asked ahead: waited for while it is on
    /// its way (`stop` says when to give up: a cancel). `None`: not asked, or
    /// the request failed (then the caller asks itself).
    pub fn take(&self, url: &str, stop: impl Fn() -> bool) -> Option<Vec<u8>> {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(body) = st.done.remove(url) {
                st.seen.remove(url);
                return body;
            }
            if !st.pending.contains(url) || stop() {
                return None;
            }
            st = self.shared.changed.wait_timeout(st, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// The answers come since the last call, not taken yet (a copy looks
    /// into them ahead: the names they need are asked for together).
    pub fn fresh(&self) -> Vec<Vec<u8>> {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        let State { done, seen, .. } = &mut *st;
        done.iter().filter_map(|(u, b)| if seen.insert(u.clone()) { b.clone() } else { None }).collect()
    }

    /// Forgets what was asked and not taken (a copy ended).
    pub fn clear(&self) {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        st.done.clear();
        st.seen.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zxart::net::NetError;

    #[derive(Default)]
    struct Fake {
        starts: Mutex<Vec<(String, Instant)>>,
    }

    impl Fetch for Fake {
        fn get(&self, url: &str, _max: u64, _seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
            self.starts.lock().unwrap().push((url.to_string(), Instant::now()));
            std::thread::sleep(Duration::from_millis(30));
            if url.ends_with("bad") {
                return Err(NetError::Other("no".into()));
            }
            Ok(url.as_bytes().to_vec())
        }
    }

    #[test]
    fn answers_come_from_the_threads_spaced() {
        let fake = Arc::new(Fake::default());
        let mut a = Ahead::new(fake.clone(), Duration::from_millis(20), 1 << 20);
        a.ask((0..6).map(|n| format!("u{n}")));
        a.ask(["u1".to_string()]);
        for n in 0..6 {
            assert_eq!(a.take(&format!("u{n}"), || false), Some(format!("u{n}").into_bytes()));
        }
        // Taken once: the next time it is not there.
        assert_eq!(a.take("u0", || false), None);
        let mut starts: Vec<Instant> = fake.starts.lock().unwrap().iter().map(|s| s.1).collect();
        assert_eq!(starts.len(), 6, "u1 asked once");
        starts.sort();
        assert!(starts[5] - starts[0] >= Duration::from_millis(4 * 20));
    }

    #[test]
    fn fresh_gives_each_answer_once() {
        let fake = Arc::new(Fake::default());
        let mut a = Ahead::new(fake, Duration::ZERO, 1 << 20);
        a.ask(["a".to_string(), "b".to_string()]);
        let _ = a.take("a", || false);
        let mut seen = Vec::new();
        while seen.is_empty() {
            seen = a.fresh();
        }
        assert_eq!(seen, [b"b".to_vec()]);
        assert!(a.fresh().is_empty());
        assert_eq!(a.take("b", || false), Some(b"b".to_vec()));
    }

    #[test]
    fn a_failure_or_a_url_never_asked_is_none() {
        let fake = Arc::new(Fake::default());
        let mut a = Ahead::new(fake, Duration::ZERO, 1 << 20);
        a.ask(["x/bad".to_string()]);
        assert_eq!(a.take("x/bad", || false), None);
        assert_eq!(a.take("never", || false), None);
    }

    #[test]
    fn no_more_than_max_kept() {
        let fake = Arc::new(Fake::default());
        let mut a = Ahead::new(fake.clone(), Duration::ZERO, 1 << 20);
        a.ask((0..MAX_KEPT + 10).map(|n| format!("u{n}")));
        assert!(a.take(&format!("u{}", MAX_KEPT - 1), || false).is_some());
        assert_eq!(a.take(&format!("u{}", MAX_KEPT), || false), None);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(fake.starts.lock().unwrap().len(), MAX_KEPT);
    }
}
