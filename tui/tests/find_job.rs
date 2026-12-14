//! The file search (Alt+F7) as a background job: the `Find` window, Esc to stop it,
//! and what the panel shows after it.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use zxsn::app::{Action, App, Mode};
use zxsn::find::MAX_FOUND;
use zxsn::panel::PanelSource;
use zxsn::progress::{Job, Progress, ProgressCtx, SHOW_AFTER};

fn text(b: &Buffer) -> String {
    let mut s = String::new();
    for y in 0..b.area.height {
        for x in 0..b.area.width {
            s.push_str(b[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}

fn drawn(app: &mut App) {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
}

/// Alt+F7 and `text` typed into the line (left open: Enter runs the search).
fn type_find(app: &mut App, text: &str) {
    app.handle(Action::Find).unwrap();
    // The line starts with the last mask (`*.*` at first): it goes.
    app.handle(Action::Home).unwrap();
    for _ in 0..20 {
        app.handle(Action::Delete).unwrap();
    }
    for c in text.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    assert!(app.may_be_long(Action::Enter), "the frontends run the search as a job");
}

/// Enter in the find line as the frontends do it: as a job, waited for to the end.
fn run_find(app: &mut App) {
    if let Some(mut job) = Job::start_after(app, Duration::ZERO, |app| {
        let _ = app.handle(Action::Enter);
    }) {
        assert!(job.finish(app, Duration::from_secs(10)), "the search ends");
    }
}

/// `a/x1.tap`, `b/x2.tap`, `c/x3.tap`, `d/x4.tap`, `other.trd`.
fn tree(d: &Path) {
    for (dir, f) in [("a", "x1.tap"), ("b", "x2.tap"), ("c", "x3.tap"), ("d", "x4.tap")] {
        fs::create_dir(d.join(dir)).unwrap();
        fs::write(d.join(dir).join(f), b"x").unwrap();
    }
    fs::write(d.join("other.trd"), b"x").unwrap();
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().filter(|i| !i.is_parent()).map(|i| i.name.replace('\\', "/")).collect()
}

fn title(app: &mut App) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    text(t.backend().buffer())
}

#[test]
fn background_find_finds_files() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    drawn(&mut app);
    type_find(&mut app, "x");
    run_find(&mut app);
    assert!(matches!(app.active().source, PanelSource::Found { .. }), "{:?} {:?}", app.last_error, app.mode);
    assert_eq!(names(&app), ["a/x1.tap", "b/x2.tap", "c/x3.tap", "d/x4.tap"]);
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.last_error, None);
    let s = title(&mut app);
    assert!(s.contains("Find: *x*") && !s.contains("cancelled") && !s.contains("showing first"), "{s}");
}

#[test]
fn background_find_nothing_found_keeps_the_panel() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    type_find(&mut app, "nosuch");
    run_find(&mut app);
    let err = app.last_error.clone().unwrap_or_default();
    assert!(err.starts_with("Nothing found: *nosuch* in "), "{err}");
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(app.mode, Mode::Normal);
}

/// The search held in its third folder (`b`): the window is drawn, Esc and Yes stop
/// it, and the panel shows what was found before (`a/x1.tap`), marked as cancelled.
#[test]
fn cancel_in_the_window_shows_what_was_found_so_far() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    drawn(&mut app);
    type_find(&mut app, "x");
    let held = Arc::new(AtomicBool::new(false));
    let go = Arc::new(AtomicBool::new(false));
    let (h, g) = (held.clone(), go.clone());
    let mut job = Job::start_after(&mut app, Duration::ZERO, move |app| {
        app.progress.watch(move |p| {
            if p.file_no == 3 {
                h.store(true, Ordering::SeqCst);
                while !g.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            false
        });
        let _ = app.handle(Action::Enter);
    })
    .expect("held in the third folder");
    let t = Instant::now();
    while !held.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(held.load(Ordering::SeqCst));
    // The window: the mask, the folder, the counts, the time, no percentage.
    let area = Rect::new(0, 0, 80, 25);
    let mut b = Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + SHOW_AFTER);
    let s = text(&b);
    assert!(s.contains("Find") && s.contains("Searching for *x*"), "{s}");
    assert!(s.contains("Folders 3, images 1, found 1") && s.contains("Time 0:00:") && s.contains("[ Cancel ]"), "{s}");
    assert!(!s.contains('%'), "no percentage: {s}");
    // Esc asks, Yes stops.
    job.key(Action::Cancel);
    assert!(job.asking());
    job.key(Action::Enter);
    go.store(true, Ordering::SeqCst);
    assert!(job.finish(&mut app, Duration::from_secs(10)));
    assert!(matches!(app.active().source, PanelSource::Found { .. }), "{:?} {:?}", app.last_error, app.mode);
    assert_eq!(names(&app), ["a/x1.tap"]);
    assert_eq!(app.mode, Mode::Normal);
    let s = title(&mut app);
    assert!(s.contains("Find: *x* (cancelled)"), "{s}");
}

/// Cancelled before anything was found: the panel stays, the message says so.
#[test]
fn cancel_with_nothing_found_keeps_the_panel() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let pg = ProgressCtx::new();
    pg.watch(|p| p.file_no >= 2);
    app.progress = pg.clone();
    type_find(&mut app, "x");
    assert_eq!(app.handle(Action::Enter), Err("Find cancelled".to_string()));
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(pg.progress().file_no, 2, "stopped at once");
}

#[test]
fn reaching_the_limit_says_so() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..MAX_FOUND + 5 {
        fs::write(d.path().join(format!("f{i:04}.tap")), b"").unwrap();
    }
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    type_find(&mut app, "*.tap");
    run_find(&mut app);
    assert_eq!(names(&app).len(), MAX_FOUND);
    let s = title(&mut app);
    assert!(s.contains("showing first 1000"), "{s}");
}

#[test]
fn find_window_lines() {
    let mut p = Progress::new(Instant::now());
    p.start("Find", "*.trd", "", 0, 0);
    p.file("C:\\games\\a very long folder name\\deeper still", 0);
    p.file("C:\\games\\a very long folder name\\deeper still\\more", 0);
    p.completed = 7;
    let l = p.lines(Instant::now(), 30);
    assert_eq!(l[0], "Searching for *.trd");
    assert!(l[1].ends_with("deeper still\\more") && l[1].chars().count() <= 30, "{:?}", l[1]);
    assert_eq!(l[5], "Folders 2, found 7");
    assert!(l.iter().all(|s| !s.contains('%') && s.chars().count() <= 30), "{l:?}");
}
