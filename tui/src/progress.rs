//! The progress window of long operations (copy, move, delete, a new SD image), as in
//! FAR, and Esc to cancel them.
//!
//! An operation reports through the [`ProgressCtx`] the app holds (`App::progress`):
//! [`ProgressCtx::start`], [`ProgressCtx::file`], [`ProgressCtx::advance`], and asks
//! [`ProgressCtx::cancelled`] at its safe points (between files, between the reads of a
//! streamed file). Without a frontend watching (the tests) nothing is shown and nothing
//! cancels: the operation runs as it always did.
//!
//! The window runs an action that may take long through [`Job`]: the whole `App`
//! goes to a worker thread for the action, and the window
//! waits up to [`SHOW_AFTER`] for it. A quick action is back by then (exactly as if run
//! in place); a long one keeps running while the frontend draws the panels as they
//! were when it started, the window over them, and passes Esc and the mouse to the job.

use std::cell::Cell;
use std::fmt;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use crate::app::{Action, App, Mode};
use crate::config::Config;
use crate::layout::{draw_frame_in, tail, thousands, width};
use crate::mouse::{MouseEvent, MouseKind};
use crate::theme;

/// The window appears only for an operation that takes longer than this.
pub const SHOW_AFTER: Duration = Duration::from_millis(500);

/// The time left is shown once the operation runs this long (a guess from the
/// first moments jumps about).
const LEFT_AFTER: Duration = Duration::from_secs(5);

/// Titles downloaded before their mean size tells the time left (with fewer,
/// one large title throws it far off).
const MEAN_AFTER: u64 = 30;

/// Width of the window (less on a narrower screen) and its height.
const WIN_W: u16 = 66;
const WIN_H: u16 = 13;
/// The smallest screen the window is drawn on.
const MIN_W: u16 = 30;
const ASK_W: u16 = 31;
const ASK_H: u16 = 5;
const ASK_TEXT: &str = "Cancel the operation?";
const CANCEL: &str = "[ Cancel ]";
const YES: &str = "[ Yes ]";
const NO: &str = "[ No ]";
/// The box of an operation that has not reported its progress (yet).
const WORKING: &str = "Working...";
const WORKING_W: u16 = 16;
/// The title of the file search's window (Alt+F7).
pub const FIND: &str = "Find";

/// What a long operation has done so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// `Copy`, `Move`, `Delete`, `New image`: the window's title.
    pub title: String,
    /// The file being worked on.
    pub name: String,
    /// Where from and where to (either may be empty).
    pub from: String,
    pub to: String,
    pub file_size: u64,
    pub file_done: u64,
    /// The current file, from 1.
    pub file_no: usize,
    /// Files and bytes in all.
    pub files: usize,
    pub bytes: u64,
    /// Bytes of the files before the current one.
    pub done_before: u64,
    /// Files finished (written, deleted) so far: the count a cancel reports.
    pub completed: usize,
    pub begun: Instant,
    /// `start` was called: an operation the window is for.
    pub started: bool,
    /// What `files` counts: `Files`, or `Pages` of a list read from zxart.ee.
    pub unit: &'static str,
    /// The search: the image being looked into (empty between images) and
    /// how many were.
    pub image: String,
    pub images: usize,
    /// The file of `name` (a folder) being waited for: a line of its own, in
    /// the place of the file's bar (empty).
    pub item: String,
    /// What a copy of folders did so far (`Copied 12, there 340`): the line
    /// above the counts.
    pub tally: String,
    /// Of `completed`: the units (titles or their files) that came at once, with nothing to download
    /// (already in the folder, empty, failed). The time left leaves them out.
    pub instant: usize,
    /// The time those took (checking the folder, reading the lists): the time
    /// left leaves it out too. From the title done last (`last_done`) on.
    pub instant_time: Duration,
    pub last_done: Option<Instant>,
    /// The bytes that came meanwhile (the site's answers that told them there):
    /// the speed leaves them out with their time. `done_at_last`: [`done`](Self::done)
    /// when one was done last.
    pub instant_bytes: u64,
    pub done_at_last: u64,
    /// Bytes of the titles downloaded and done (not `instant`): their mean size.
    pub real_bytes: u64,
}

impl Progress {
    pub fn new(begun: Instant) -> Progress {
        Progress {
            title: String::new(),
            name: String::new(),
            from: String::new(),
            to: String::new(),
            file_size: 0,
            file_done: 0,
            file_no: 0,
            files: 0,
            bytes: 0,
            done_before: 0,
            completed: 0,
            begun,
            started: false,
            unit: "Files",
            image: String::new(),
            images: 0,
            item: String::new(),
            tally: String::new(),
            instant: 0,
            instant_time: Duration::ZERO,
            last_done: None,
            instant_bytes: 0,
            done_at_last: 0,
            real_bytes: 0,
        }
    }

    /// A new stage begins: the counts start again (the time goes on), so one action
    /// may download first and copy then.
    pub fn start(&mut self, title: &str, from: &str, to: &str, files: usize, bytes: u64) {
        *self = Progress::new(self.begun);
        self.title = title.to_string();
        self.from = from.to_string();
        self.to = to.to_string();
        self.files = files;
        self.bytes = bytes;
        self.started = true;
    }

    /// The next file, `size` bytes; the one before counts as done whole.
    pub fn file(&mut self, name: &str, size: u64) {
        // A file whose size was not known (0) counts what came of it.
        self.done_before += self.file_size.max(self.file_done);
        self.name = name.to_string();
        self.item.clear();
        self.file_size = size;
        self.file_done = 0;
        self.file_no += 1;
    }

    pub fn advance(&mut self, n: u64) {
        self.file_done = self.file_done.saturating_add(n);
    }

    /// Bytes done in all.
    pub fn done(&self) -> u64 {
        self.done_before.saturating_add(self.file_done)
    }

    pub fn file_percent(&self) -> u8 {
        percent(self.file_done, self.file_size)
    }

    /// By bytes; with no byte total (delete) by files finished.
    pub fn total_percent(&self) -> u8 {
        let (a, b) = self.total_parts();
        percent(a, b)
    }

    /// What the total bar measures: done and in all.
    fn total_parts(&self) -> (u64, u64) {
        if self.bytes > 0 {
            (self.done(), self.bytes)
        } else {
            (self.completed as u64, self.files as u64)
        }
    }

    /// A download of many files whose bytes are not known in advance (the
    /// catalogues' copies of folders): what came so far and the speed are shown.
    fn counting_bytes(&self) -> bool {
        self.bytes == 0 && (self.unit == "Programs" || (self.title == "Download" && self.files > 1))
    }

    /// Bytes a second since the start, less the time of titles with nothing to
    /// download and what came meanwhile (`instant_time`, `instant_bytes`).
    pub fn speed(&self, now: Instant) -> u64 {
        let ms = now.saturating_duration_since(self.begun).saturating_sub(self.instant_time).as_millis() as u64;
        if ms == 0 {
            return 0;
        }
        (u128::from(self.done().saturating_sub(self.instant_bytes)) * 1000 / u128::from(ms)) as u64
    }

    /// Seconds to the end: the titles left times their mean size at the speed
    /// so far (without sizes, the time so far per title or byte done, times
    /// what is left). Titles that came at once (`instant`) do not count, so the
    /// time is about right from the start and does not grow (their time does
    /// not count either, see `instant_time`): none before
    /// [`LEFT_AFTER`], with no total, or with nothing downloaded yet.
    pub fn left(&self, now: Instant) -> Option<u64> {
        let (a, b) = self.total_parts();
        let real = if self.bytes > 0 { a } else { a.saturating_sub(self.instant as u64) };
        let ms = now.saturating_duration_since(self.begun).saturating_sub(self.instant_time).as_millis();
        if self.title == FIND || b == 0 || a >= b || real == 0 || ms < LEFT_AFTER.as_millis() {
            return None;
        }
        // A copy of many that has downloaded nothing yet (all there, or from the
        // cache): nothing tells the time left.
        if self.title == "Download" && self.bytes == 0 && self.files > 1 && self.done() == 0 {
            return None;
        }
        // Titles by their mean size at the speed: the downloads run ahead of the
        // titles done (several at once), the bytes show the pace at once.
        let speed = self.speed(now);
        if self.bytes == 0 && self.real_bytes > 0 && real >= MEAN_AFTER && speed > 0 {
            return Some((u128::from(b - a) * u128::from(self.real_bytes) / u128::from(real) / u128::from(speed)) as u64);
        }
        Some((ms * u128::from(b - a) / u128::from(real) / 1000) as u64)
    }

    /// True once the operation has started and runs longer than [`SHOW_AFTER`].
    pub fn visible(&self, now: Instant) -> bool {
        self.started && now.saturating_duration_since(self.begun) >= SHOW_AFTER
    }

    /// The text lines of the window, each at most `w` characters: what is done, the
    /// file, from, to, the file's bar, files and bytes, the total bar, time and speed.
    /// Lines that do not apply are empty.
    pub fn lines(&self, now: Instant, w: usize) -> Vec<String> {
        let secs = now.saturating_duration_since(self.begun).as_secs();
        let time = format!("Time {}", hms(secs));
        if self.title == FIND {
            // The search (see `find::global_find`): `from` the mask, `name` the folder
            // being read, `file_no` folders read, `completed` names found. How many
            // folders there are is not known: no bar.
            // With images looked into: the one being read, and their count.
            let counts = if self.images > 0 {
                format!("Folders {}, images {}, found {}", self.file_no, self.images, self.completed)
            } else {
                format!("Folders {}, found {}", self.file_no, self.completed)
            };
            return vec![
                fit(&format!("Searching for {}", self.from), w),
                fit(&self.name, w),
                fit(&self.image, w),
                String::new(),
                String::new(),
                fit(&counts, w),
                String::new(),
                fit(&time, w),
            ];
        }
        let verb = match self.title.as_str() {
            "Copy" => "Copying",
            "Move" => "Moving",
            "Delete" => "Deleting",
            "New image" => "Creating",
            "Download" => "Downloading",
            t => t,
        };
        let opt = |label: &str, s: &str| if s.is_empty() { String::new() } else { fit(&format!("{label} {s}"), w) };
        // The current one, or those done when they run ahead (the files of titles).
        let files = format!("{} {} of {}", self.unit, self.file_no.max(self.completed), self.files);
        let count = if self.bytes > 0 {
            let bytes = format!("Bytes {} of {}", thousands(self.done().min(self.bytes)), thousands(self.bytes));
            spread(&files, &bytes, w)
        } else if self.counting_bytes() {
            // A copy of many programs: no byte total, what came so far.
            spread(&files, &format!("Bytes {}", thousands(self.done())), w)
        } else {
            fit(&files, w)
        };
        // The time left, once there is enough done to tell it.
        let time = match self.left(now) {
            Some(left) => format!("{time}  Left {}", hms(left)),
            None => time,
        };
        let time = if self.bytes > 0 || self.counting_bytes() { spread(&time, &format!("Speed {}", speed_text(self.speed(now))), w) } else { fit(&time, w) };
        // The folder and its file below it, then from, to (no file bar then).
        // A long path keeps its start and its end (`ZX Spectrum/Ga...(Author)`).
        let mut rows = vec![fit(verb, w), middle(&self.name, w)];
        // A copy of folders (its tally line set): the same rows all the way, the
        // file's line empty while none is known yet, so nothing jumps.
        if !self.tally.is_empty() || !self.item.is_empty() {
            rows.extend([middle(&self.item, w), opt("from", &self.from), opt("to", &self.to), fit(&self.tally, w)]);
        } else {
            let file_bar = if self.file_size > 0 { bar(self.file_done, self.file_size, w) } else { String::new() };
            rows.extend([opt("from", &self.from), opt("to", &self.to), file_bar]);
        }
        rows.extend([
            count,
            // No total known (a download of unknown length): what came so far, not a bar stuck at 0%.
            if self.bytes == 0 && self.files <= 1 && self.completed == 0 && self.done() > 0 {
                fit(&format!("Received {} bytes", thousands(self.done())), w)
            } else {
                let (a, b) = self.total_parts();
                bar(a, b, w)
            },
            time,
        ]);
        rows
    }
}

fn percent(a: u64, b: u64) -> u8 {
    if b == 0 {
        return 0;
    }
    (u128::from(a.min(b)) * 100 / u128::from(b)) as u8
}

/// `s` cut to its last `w` characters.
/// `s` in `w` characters, a long one cut in the middle (`Pontoon - Fru...(Side A).tzx`):
/// a file's name keeps its start and its end.
fn middle(s: &str, w: usize) -> String {
    if width(s) <= w || w < 9 {
        return fit(s, w);
    }
    let head = (w - 3) / 2;
    let mut start = String::new();
    for c in s.chars() {
        if width(&start) + width(c.encode_utf8(&mut [0; 4])) > head {
            break;
        }
        start.push(c);
    }
    format!("{start}...{}", tail(s, w - 3 - width(&start)))
}

fn fit(s: &str, w: usize) -> String {
    if width(s) <= w {
        s.to_string()
    } else {
        tail(s, w)
    }
}

/// `a` on the left and `b` on the right of `w` characters (or both, cut, when they do not fit).
fn spread(a: &str, b: &str, w: usize) -> String {
    let gap = w.saturating_sub(width(a) + width(b));
    if gap >= 2 {
        format!("{a}{}{b}", " ".repeat(gap))
    } else {
        fit(&format!("{a}  {b}"), w)
    }
}

/// The cell of the bar filled `n` eighths from the left (1 to 7): the window
/// draws it as the grid `░` with that much of it filled, to the pixel.
pub const EIGHTHS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];

/// A bar of `w` characters for `a` of `b`: the filled cells, a cell filled in
/// part (to an eighth: [`EIGHTHS`], so a long job shows it moving from the
/// start), the rest, and the percentage.
fn bar(a: u64, b: u64, w: usize) -> String {
    let pct = percent(a, b);
    let cells = w.saturating_sub(5);
    let eighths = if b == 0 { 0 } else { (u128::from(a.min(b)) * cells as u128 * 8 / u128::from(b)) as usize };
    // Something done shows at least an eighth.
    let eighths = if a > 0 && eighths == 0 && cells > 0 { 1 } else { eighths };
    let (full, part) = (eighths / 8, eighths % 8);
    let part: String = if part > 0 { EIGHTHS[part - 1].to_string() } else { String::new() };
    let rest = cells - full - usize::from(!part.is_empty());
    format!("{}{part}{} {pct:>3}%", "█".repeat(full), "░".repeat(rest))
}

/// `3:05:09`: hours, minutes, seconds.
fn hms(secs: u64) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// `n` bytes a second, as `10 B/s`, `1.5 KB/s`, `3.0 MB/s`.
pub fn speed_text(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if n < 1024 {
        format!("{n} B/s")
    } else if f < K * K {
        format!("{:.1} KB/s", f / K)
    } else {
        format!("{:.1} MB/s", f / K / K)
    }
}

/// Where the window and its buttons are on a screen `area` (empty rectangles when the
/// screen is too small); `asking`: the question box and its two buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Geometry {
    pub frame: Rect,
    pub cancel: Rect,
    pub ask: Rect,
    pub yes: Rect,
    pub no: Rect,
}

pub fn geometry(area: Rect, asking: bool) -> Geometry {
    if area.width < MIN_W || area.height < WIN_H {
        return Geometry::default();
    }
    let w = WIN_W.min(area.width);
    let frame = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - WIN_H) / 2, w, WIN_H);
    let cw = width(CANCEL) as u16;
    let cancel = Rect::new(frame.x + (w - cw) / 2, frame.y + WIN_H - 2, cw, 1);
    let mut g = Geometry { frame, cancel, ..Geometry::default() };
    if asking {
        let aw = ASK_W.min(w);
        let ask = Rect::new(frame.x + (w - aw) / 2, frame.y + (WIN_H - ASK_H) / 2, aw, ASK_H);
        let (yw, nw) = (width(YES) as u16, width(NO) as u16);
        let x = ask.x + aw.saturating_sub(yw + 2 + nw) / 2;
        g.ask = ask;
        g.yes = Rect::new(x, ask.y + 3, yw, 1);
        g.no = Rect::new(x + yw + 2, ask.y + 3, nw, 1);
    }
    g
}

/// Draws the panels as they were (`backdrop`, blank where it has no cells) and, once
/// the operation is shown ([`Progress::visible`]) or asked about, the window over them;
/// `ask`: the question with button 0 (Yes) or 1 (No) focused.
pub fn draw(buf: &mut Buffer, area: Rect, backdrop: Option<&Buffer>, p: &Progress, ask: Option<usize>, now: Instant) {
    buf.reset();
    if let Some(back) = backdrop {
        let both = area.intersection(back.area).intersection(buf.area);
        for y in both.top()..both.bottom() {
            for x in both.left()..both.right() {
                buf[(x, y)] = back[(x, y)].clone();
            }
        }
    }
    // Not started (yet): an operation without progress, or one still looking at its
    // sources. Past the threshold a small box says it is busy; Esc does nothing then.
    if !p.started && ask.is_none() {
        let on = area.intersection(buf.area);
        let w = WORKING_W.min(on.width);
        if now.saturating_duration_since(p.begun) >= SHOW_AFTER && on.width >= WORKING_W && on.height >= 3 {
            let r = Rect::new(on.x + (on.width - w) / 2, on.y + (on.height - 3) / 2, w, 3);
            draw_frame_in(buf, r, "", theme::progress_text());
            buf.set_string(r.x + (w - width(WORKING) as u16) / 2, r.y + 1, WORKING, theme::progress_text());
        }
        return;
    }
    if !(p.visible(now) || ask.is_some()) {
        return;
    }
    let g = geometry(area.intersection(buf.area), ask.is_some());
    if g.frame.is_empty() {
        return;
    }
    let r = g.frame;
    draw_frame_in(buf, r, &p.title, theme::progress_text());
    let inner = (r.width - 4) as usize;
    for (i, l) in p.lines(now, inner).iter().enumerate() {
        buf.set_string(r.x + 2, r.y + 1 + i as u16, l, theme::progress_text());
    }
    buf.set_string(g.cancel.x, g.cancel.y, CANCEL, if ask.is_some() { theme::progress_text() } else { theme::progress_button() });
    if let Some(focus) = ask {
        let a = g.ask;
        draw_frame_in(buf, a, "Cancel", theme::progress_text());
        let tw = width(ASK_TEXT) as u16;
        buf.set_string(a.x + a.width.saturating_sub(tw) / 2, a.y + 1, fit(ASK_TEXT, (a.width - 2) as usize), theme::progress_text());
        let style = |i: usize| if i == focus { theme::progress_button() } else { theme::dialog_button() };
        buf.set_string(g.yes.x, g.yes.y, YES, style(0));
        buf.set_string(g.no.x, g.no.y, NO, style(1));
    }
}

// ---------------------------------------------------------------- the shared context

type Hook = Box<dyn Fn(&Progress) -> bool + Send + Sync>;

struct Inner {
    state: Mutex<Progress>,
    cancel: AtomicBool,
    paused: Mutex<bool>,
    resume: Condvar,
    /// Called after every `file` and `advance`; `true` cancels (tests stop at a chosen point).
    hook: Mutex<Option<Hook>>,
    /// A frontend shows this one (a [`Job`] made it): the start keeps a picture of the panels.
    live: bool,
    backdrop: Mutex<Option<Buffer>>,
}

/// The progress of the running operation and its cancel flag, shared by the
/// operation (worker thread) and the frontend (UI thread). Cloning shares it.
#[derive(Clone)]
pub struct ProgressCtx {
    inner: Arc<Inner>,
}

impl fmt::Debug for ProgressCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgressCtx").field("progress", &self.progress()).field("cancelled", &self.is_cancelled()).finish()
    }
}

impl Default for ProgressCtx {
    fn default() -> ProgressCtx {
        ProgressCtx::new()
    }
}

/// A mutex's value, also after a thread panicked holding it.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl ProgressCtx {
    /// A context nobody shows (operations run as before).
    pub fn new() -> ProgressCtx {
        ProgressCtx::make(false)
    }

    /// A context a frontend shows.
    fn live() -> ProgressCtx {
        ProgressCtx::make(true)
    }

    fn make(live: bool) -> ProgressCtx {
        ProgressCtx {
            inner: Arc::new(Inner {
                state: Mutex::new(Progress::new(Instant::now())),
                cancel: AtomicBool::new(false),
                paused: Mutex::new(false),
                resume: Condvar::new(),
                hook: Mutex::new(None),
                live,
                backdrop: Mutex::new(None),
            }),
        }
    }

    pub fn is_live(&self) -> bool {
        self.inner.live
    }

    /// A copy of the progress now.
    pub fn progress(&self) -> Progress {
        lock(&self.inner.state).clone()
    }

    pub fn start(&self, title: &str, from: &str, to: &str, files: usize, bytes: u64) {
        lock(&self.inner.state).start(title, from, to, files, bytes);
    }

    /// A title downloaded is done: `bytes` its files.
    pub fn title_bytes(&self, bytes: u64) {
        lock(&self.inner.state).real_bytes += bytes;
    }

    /// The title just done came at once, with nothing to download: `n` of
    /// the units counted (it or its files).
    pub fn instant(&self, n: usize) {
        let mut st = lock(&self.inner.state);
        let since = st.last_done.unwrap_or(st.begun);
        st.instant_time += Instant::now().saturating_duration_since(since);
        st.instant_bytes += st.done().saturating_sub(st.done_at_last);
        st.instant += n;
        // Its time is counted once: the next one starts from here.
        st.last_done = Some(Instant::now());
        st.done_at_last = st.done();
    }

    pub fn file(&self, name: &str, size: u64) {
        let mut st = lock(&self.inner.state);
        st.file(name, size);
        // A new folder: no image is being read in it yet.
        st.image.clear();
        drop(st);
        self.check_hook();
    }

    /// The folder whose files are counted one by one is `name`: shown, not counted.
    pub fn folder(&self, name: &str) {
        let mut st = lock(&self.inner.state);
        st.file(name, 0);
        st.file_no -= 1;
        st.image.clear();
        drop(st);
        self.check_hook();
    }

    /// The current file was not downloaded (there already, or failed): its size
    /// does not count as bytes that came (what did come still does).
    pub fn skip_file(&self) {
        lock(&self.inner.state).file_size = 0;
    }

    /// What the copy did so far, for its line.
    pub fn set_tally(&self, tally: &str) {
        lock(&self.inner.state).tally = tally.to_string();
    }

    /// The file of the folder being waited for now (the counts stay).
    pub fn set_item(&self, item: &str) {
        lock(&self.inner.state).item = item.to_string();
    }

    /// The search looks into image `name` (the window shows it and counts it).
    pub fn image(&self, name: &str) {
        let mut st = lock(&self.inner.state);
        st.image = name.to_string();
        st.images += 1;
    }

    pub fn advance(&self, n: u64) {
        lock(&self.inner.state).advance(n);
        self.check_hook();
    }

    /// What the count line counts (`Pages` for a list read page by page); `start` sets `Files` again.
    pub fn set_unit(&self, unit: &'static str) {
        lock(&self.inner.state).unit = unit;
    }

    /// How many files (pages) there are in all, once known.
    pub fn set_files(&self, n: usize) {
        lock(&self.inner.state).files = n;
    }

    /// One more file finished.
    pub fn completed(&self) {
        let mut st = lock(&self.inner.state);
        st.completed += 1;
        st.last_done = Some(Instant::now());
        st.done_at_last = st.done();
    }

    /// `n` more done at once (a title's files that did not come one by one).
    pub fn add_completed(&self, n: usize) {
        if n > 0 {
            let mut st = lock(&self.inner.state);
            st.completed += n;
            st.last_done = Some(Instant::now());
            st.done_at_last = st.done();
        }
    }

    pub fn set_completed(&self, n: usize) {
        lock(&self.inner.state).completed = n;
    }

    fn check_hook(&self) {
        let hook = lock(&self.inner.hook);
        if let Some(h) = hook.as_ref() {
            let p = self.progress();
            if h(&p) {
                self.cancel();
            }
        }
    }

    /// Calls `f` after every file and advance; `true` from it cancels.
    pub fn watch(&self, f: impl Fn(&Progress) -> bool + Send + Sync + 'static) {
        *lock(&self.inner.hook) = Some(Box::new(f));
    }

    /// The operation's safe point: waits while the question is shown, then says
    /// whether to stop.
    pub fn cancelled(&self) -> bool {
        let mut paused = lock(&self.inner.paused);
        while *paused && !self.is_cancelled() {
            paused = self.inner.resume.wait(paused).unwrap_or_else(|e| e.into_inner());
        }
        self.is_cancelled()
    }

    /// The cancel flag, without waiting.
    pub fn is_cancelled(&self) -> bool {
        self.inner.cancel.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.inner.cancel.store(true, Ordering::SeqCst);
        self.set_paused(false);
    }

    /// Holds the operation at its next safe point (while the question is shown).
    pub fn set_paused(&self, on: bool) {
        *lock(&self.inner.paused) = on;
        self.inner.resume.notify_all();
    }

    /// `Cancelled: copied N of M` (Copy, Move), `Cancelled: deleted N of M`, else `Cancelled`.
    pub fn cancel_message(&self) -> String {
        let p = self.progress();
        let verb = match p.title.as_str() {
            "Copy" | "Move" => "copied",
            "Delete" => "deleted",
            _ => return "Cancelled".to_string(),
        };
        format!("Cancelled: {verb} {} of {}", p.completed, p.files)
    }

    pub fn set_backdrop(&self, b: Buffer) {
        *lock(&self.inner.backdrop) = Some(b);
    }

    pub fn backdrop(&self) -> Option<Buffer> {
        lock(&self.inner.backdrop).clone()
    }

    /// `r` that counts what is read into the current file and fails once cancelled.
    pub fn reader<R: Read>(&self, r: R) -> Tracked<'_, R> {
        Tracked { inner: r, ctx: self }
    }

    /// `w` that counts what is written into the current file and fails once cancelled.
    pub fn writer<W: Write>(&self, w: W) -> Tracked<'_, W> {
        Tracked { inner: w, ctx: self }
    }
}

/// A reader or writer that reports to a [`ProgressCtx`] (see `reader`, `writer`).
pub struct Tracked<'a, T> {
    inner: T,
    ctx: &'a ProgressCtx,
}

fn stopped() -> io::Error {
    io::Error::other("Cancelled")
}

impl<R: Read> Read for Tracked<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.ctx.cancelled() {
            return Err(stopped());
        }
        let n = self.inner.read(buf)?;
        self.ctx.advance(n as u64);
        Ok(n)
    }
}

impl<W: Write> Write for Tracked<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.ctx.cancelled() {
            return Err(stopped());
        }
        let n = self.inner.write(buf)?;
        self.ctx.advance(n as u64);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

// ---------------------------------------------------------------- the background job

/// An action running on a worker thread with the app; the frontend shows its window.
pub struct Job {
    /// The app while the worker has it, and when it gives it back.
    slot: Arc<Mutex<Option<App>>>,
    done: Receiver<()>,
    ctx: ProgressCtx,
    /// The question is shown, with button 0 (Yes) or 1 (No) focused.
    ask: Option<usize>,
    /// The app's settings (the keys) while the worker has it.
    cfg: Config,
    /// The window is being closed: quit once the operation has stopped.
    quit_after: bool,
    /// The folders of the two panels, to start again from if the worker dies.
    dirs: (PathBuf, PathBuf),
    /// Where the app saves its settings, kept for a fresh app too.
    config: Option<crate::cfgloc::ConfigLoc>,
    /// The worker died with the app; the app is a fresh one with the message.
    failed: bool,
    /// The screen size of the last draw (or click): no question where no window fits.
    area: Cell<Rect>,
}

impl Job {
    /// Runs `f` on `app` on a worker thread and waits up to [`SHOW_AFTER`] for it:
    /// `None` when it is done (`app` is back as `f` left it), else the running job.
    pub fn start(app: &mut App, f: impl FnOnce(&mut App) + Send + 'static) -> Option<Job> {
        Job::start_after(app, SHOW_AFTER, f)
    }

    /// [`Job::start`] waiting `wait`.
    pub fn start_after(app: &mut App, wait: Duration, f: impl FnOnce(&mut App) + Send + 'static) -> Option<Job> {
        let ctx = ProgressCtx::live();
        // The panels as they are now, until the operation's start takes them again: an
        // action that never reports progress (or not yet) still shows them. A dialog,
        // the menu or the input line the action answers is closed by it, so it is left out.
        let mode = match app.mode {
            Mode::Dialog(_) | Mode::Menu(_) | Mode::Input(_) => Some(std::mem::replace(&mut app.mode, Mode::Normal)),
            _ => None,
        };
        if let Some(b) = app.snapshot() {
            ctx.set_backdrop(b);
        }
        if let Some(m) = mode {
            app.mode = m;
        }
        app.progress = ctx.clone();
        let cfg = app.cfg.clone();
        let dirs = (app.left.pc_dir(), app.right.pc_dir());
        let config = app.config.clone();
        let slot = Arc::new(Mutex::new(Some(std::mem::replace(app, App::placeholder()))));
        let (tx, done) = mpsc::channel();
        let worker_slot = Arc::clone(&slot);
        let spawned = std::thread::Builder::new().name("zxsn-operation".into()).spawn(move || {
            let taken = lock(&worker_slot).take();
            if let Some(mut a) = taken {
                f(&mut a);
                *lock(&worker_slot) = Some(a);
            }
            let _ = tx.send(());
        });
        let mut job =
            Job { slot, done, ctx, ask: None, cfg, quit_after: false, dirs, config, failed: false, area: Cell::new(Rect::default()) };
        if spawned.is_err() {
            // No thread: the app never left the slot.
            job.take_back(app);
            app.last_error = Some("Cannot start the operation".into());
            return None;
        }
        if job.finish(app, wait) {
            None
        } else {
            Some(job)
        }
    }

    /// Waits up to `wait` for the operation; true when it is over and `app` is back.
    pub fn finish(&mut self, app: &mut App, wait: Duration) -> bool {
        match self.done.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => false,
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                self.take_back(app);
                true
            }
        }
    }

    fn take_back(&mut self, app: &mut App) {
        match lock(&self.slot).take() {
            Some(a) => *app = a,
            None => {
                // The worker died with the app (a bug): the panels start again from their
                // folders (or stay empty), and the status line says so.
                self.failed = true;
                let (l, r) = self.dirs.clone();
                if let Ok(a) = App::new(l, r) {
                    *app = a;
                }
                app.cfg = self.cfg.clone();
                app.config = self.config.clone();
                app.last_error = Some(FAILED.into());
            }
        }
        app.progress = ProgressCtx::new();
        if self.quit_after {
            app.quit = true;
        }
    }

    /// True if the worker died with the app (`App::last_error` says so).
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// The app's settings (for the keys) while it is away.
    pub fn cfg(&self) -> &Config {
        &self.cfg
    }

    pub fn progress(&self) -> Progress {
        self.ctx.progress()
    }

    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    /// A key: Esc (also F10) asks `Cancel the operation?`; in the question arrows and
    /// Tab move, Enter answers, `y`/`n` answer, Esc is No. Anything else does nothing.
    pub fn key(&mut self, a: Action) {
        let Some(focus) = self.ask else {
            if matches!(a, Action::Cancel | Action::Quit | Action::ForceQuit) {
                self.open_question();
            }
            return;
        };
        match a {
            Action::Left | Action::Right | Action::Tab | Action::Up | Action::Down => self.ask = Some(1 - focus),
            Action::Enter => self.answer(focus == 0),
            Action::Char('y' | 'Y') => self.answer(true),
            Action::Char('n' | 'N') | Action::Cancel => self.answer(false),
            _ => {}
        }
    }

    /// The question, only for an operation that can stop (it reports its progress) and
    /// on a screen where the window fits.
    fn open_question(&mut self) {
        let fits = !geometry(self.area.get(), true).frame.is_empty();
        if fits && self.ctx.progress().started && !self.ctx.is_cancelled() {
            self.ask = Some(0);
            self.ctx.set_paused(true);
        }
    }

    fn answer(&mut self, yes: bool) {
        self.ask = None;
        if yes {
            self.ctx.cancel();
        }
        self.ctx.set_paused(false);
    }

    /// A click on the window's buttons (on a screen `area`); anything else does nothing.
    pub fn mouse(&mut self, ev: MouseEvent, area: Rect) {
        self.area.set(area);
        if ev.kind != MouseKind::Click {
            return;
        }
        let at = Position::new(ev.col, ev.row);
        let g = geometry(area, self.asking());
        if self.asking() {
            if g.yes.contains(at) {
                self.answer(true);
            } else if g.no.contains(at) {
                self.answer(false);
            }
        } else if g.cancel.contains(at) {
            self.open_question();
        }
    }

    /// The window is closed: stop at the next safe point, without asking, and quit.
    pub fn close(&mut self) {
        self.quit_after = true;
        self.ask = None;
        self.ctx.cancel();
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect, now: Instant) {
        self.area.set(area);
        let back = self.ctx.backdrop();
        draw(buf, area, back.as_ref(), &self.ctx.progress(), self.ask, now);
    }
}

/// The status text after the worker died with the app.
pub const FAILED: &str = "The operation failed";
