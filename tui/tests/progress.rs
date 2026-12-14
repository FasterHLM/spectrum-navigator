//! The progress window of long operations (copy, move, delete, new image) and Esc
//! to cancel them: the numbers, the window, the background job, and what a
//! cancelled operation leaves on disk.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::PanelSource;
use zxsn::progress::{self, Job, Progress, ProgressCtx, SHOW_AFTER};
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};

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

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn mark_all(app: &mut App) {
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
}

/// A context that cancels once `at` says so (checked on every file and advance).
fn cancel_when(app: &mut App, at: impl Fn(&Progress) -> bool + Send + Sync + 'static) -> ProgressCtx {
    let pg = ProgressCtx::new();
    pg.watch(at);
    app.progress = pg.clone();
    pg
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// True for the copy a virus scanner was seen to put briefly next to our temp file:
/// `.<name>.<pid>-<n>.zxsn-tmp.tmp`, in any case (`.BIG.IMG.27644-5.ZXSN-TMP.tmp`).
fn scanner_copy(n: &str) -> bool {
    let n = n.to_lowercase();
    let Some(rest) = n.strip_prefix('.').and_then(|r| r.strip_suffix(".zxsn-tmp.tmp")) else { return false };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    matches!(rest.rsplit_once('.'), Some((name, tag)) if !name.is_empty()
        && tag.split_once('-').is_some_and(|(pid, k)| digits(pid) && digits(k)))
}

/// [`files`] without a [`scanner_copy`]; everything else (our temp files too) counts.
fn own_files(dir: &Path) -> Vec<String> {
    files(dir).into_iter().filter(|n| !scanner_copy(n)).collect()
}

#[test]
fn scanner_copy_is_only_that_pattern() {
    assert!(scanner_copy(".BIG.IMG.27644-5.ZXSN-TMP.tmp"));
    assert!(scanner_copy(".t.trd.1-0.zxsn-tmp.tmp"));
    for n in [".big.img.27644-5.zxsn-tmp", "big.img", "x.tmp", ".big.img.a-5.zxsn-tmp.tmp", "..1-2.zxsn-tmp.tmp"] {
        assert!(!scanner_copy(n), "{n}");
    }
}

// ---------------------------------------------------------------- the numbers and the window

#[test]
fn progress_percent_speed_and_threshold() {
    let t0 = Instant::now();
    let mut p = Progress::new(t0);
    assert!(!p.visible(t0 + Duration::from_secs(5)), "not started: never shown");
    p.start("Copy", "C:\\src", "D:\\dst", 4, 1000);
    p.file("a.bin", 400);
    p.advance(100);
    assert_eq!((p.file_percent(), p.total_percent()), (25, 10));
    assert!(!p.visible(t0 + Duration::from_millis(400)), "shown only after {SHOW_AFTER:?}");
    assert!(p.visible(t0 + Duration::from_millis(600)));
    assert_eq!(p.speed(t0 + Duration::from_secs(2)), 50);
    // The next file counts the whole previous one as done (also if it was skipped).
    p.file("b.bin", 600);
    assert_eq!((p.file_no, p.done(), p.file_percent(), p.total_percent()), (2, 400, 0, 40));
    p.advance(600);
    assert_eq!((p.file_percent(), p.total_percent()), (100, 100));
    // No byte total (delete): by files.
    let mut d = Progress::new(t0);
    d.start("Delete", "C:\\src", "", 4, 0);
    d.file("x", 0);
    d.completed += 1;
    assert_eq!(d.total_percent(), 25);
}

#[test]
fn progress_lines() {
    let t0 = Instant::now();
    let mut p = Progress::new(t0);
    p.start("Copy", "C:\\src", "D:\\dst", 4, 4_000_000);
    p.file("game.trd", 1_000_000);
    p.advance(500_000);
    let lines = p.lines(t0 + Duration::from_secs(2), 60);
    let all = lines.join("\n");
    for want in ["Copying", "game.trd", "from C:\\src", "to D:\\dst", "50%", "Files 1 of 4", "Bytes 500,000 of 4,000,000", "Time 0:00:02", "Speed 244.1 KB/s"] {
        assert!(all.contains(want), "{want:?} not in\n{all}");
    }
    assert!(lines.iter().all(|l| l.chars().count() <= 60), "{all}");
    // Too early to tell the time left; at 10 s with 1/8 done, 70 s are left.
    assert!(!all.contains("Left"), "{all}");
    let lines = p.lines(t0 + Duration::from_secs(10), 60);
    let all = lines.join("\n");
    assert!(all.contains("Time 0:00:10  Left 0:01:10"), "{all}");
    assert!(lines.iter().all(|l| l.chars().count() <= 60), "{all}");
    // The catalogue's copy (the screen of 2,246 of 27,851 titles after 10:31): 10:31 x
    // (27,851 - 2,245) / 2,245 = about two hours left.
    let mut c = Progress::new(t0);
    c.start("Download", "TOSEC", "C:\\out", 27851, 0);
    c.unit = "Titles";
    c.file("Master Toolkit", 0);
    c.advance(90_599_608);
    c.completed = 2245;
    let all = c.lines(t0 + Duration::from_secs(631), 60).join("\n");
    assert!(all.contains("Time 0:10:31  Left 1:59:57") && all.contains("Speed 140.2 KB/s"), "{all}");
    assert_eq!(c.left(t0 + Duration::from_secs(631)), Some(7197));
    // 500 titles already in the folder come at once, then one a second: they do not
    // count, the time left is about right at once (not 2 minutes growing to an hour).
    let mut q = Progress::new(t0);
    q.start("Download", "TOSEC", "C:\\out", 1000, 0);
    q.unit = "Titles";
    q.completed = 500;
    q.instant = 500;
    assert_eq!(q.left(t0 + Duration::from_secs(10)), None, "nothing downloaded yet");
    q.completed = 519;
    q.advance(1000);
    assert_eq!(q.left(t0 + Duration::from_secs(20)), Some(506));
    q.completed = 749;
    assert_eq!(q.left(t0 + Duration::from_secs(250)), Some(252));
    // The screen of a resumed copy: 3,662 titles already there took 15 of the 23 s,
    // 32 came in the other 8 s: 24,157 titles left at 4 a second, not at 1.4.
    let mut r = Progress::new(t0);
    r.start("Download", "TOSEC", "C:\\out", 27851, 0);
    r.unit = "Titles";
    r.completed = 3694;
    r.instant = 3662;
    r.instant_time = Duration::from_secs(15);
    r.advance(1_627_129);
    assert_eq!(r.left(t0 + Duration::from_secs(23)), Some(6039));
    assert_eq!(r.speed(t0 + Duration::from_secs(23)), 203_391);
    // The screen at 36 s: 4,299 titles, the last 50 downloaded (2,000,000 bytes),
    // while five downloads run ahead (10,332,785 bytes came, 287 KB/s): 23,552 titles
    // of 40,000 bytes at that speed, under an hour (not the 5:36 of titles done).
    let mut d = Progress::new(t0);
    d.start("Download", "TOSEC", "C:\\out", 27851, 0);
    d.unit = "Titles";
    d.completed = 4299;
    d.instant = 4249;
    d.real_bytes = 2_000_000;
    d.advance(10_332_785);
    assert_eq!(d.left(t0 + Duration::from_secs(36)), Some(3282));
    // TOSEC: the lists give the bytes of every title. A large compilation first
    // does not throw the time off: 900,000,000 bytes left at 776,775 a second.
    let mut k = Progress::new(t0);
    k.start("Download", "TOSEC", "C:\\out", 27851, 0);
    k.unit = "Titles";
    k.completed = 4602;
    k.instant = 4600;
    k.real_bytes = 17_000_000;
    k.advance(17_865_835);
    // Two titles do not yet tell the mean size: the time per title so far.
    assert_eq!(k.left(t0 + Duration::from_secs(23)), Some(23 * 23249 / 2));
    // A folder's file waited for: the folder, the file below it, from and to.
    let mut i = Progress::new(t0);
    i.start("Download", "TOSEC", "C:\\out", 10, 0);
    i.file("Compilations/E/Educational", 0);
    i.item = "Hit-Pak (1987).tzx".into();
    let lines = i.lines(t0 + Duration::from_secs(1), 60);
    assert_eq!(&lines[..5], ["Downloading", "Compilations/E/Educational", "Hit-Pak (1987).tzx", "from TOSEC", "to C:\\out"]);
    assert_eq!(lines[5], "", "a blank line before the counts");
    // A copy of folders tells what it did so far there.
    i.tally = "Copied 120, there 2790, not offered 14".into();
    assert_eq!(i.lines(t0, 60)[5], "Copied 120, there 2790, not offered 14");
    // Its next folder, its file not known yet: the same rows, the file's line empty.
    let with = i.lines(t0, 60);
    i.file("Games/B/BraveStarr (1987)(Go!)", 0);
    let without = i.lines(t0, 60);
    assert_eq!(without.len(), with.len());
    assert_eq!((without[2].as_str(), without[5].as_str()), ("", "Copied 120, there 2790, not offered 14"));
    // A long name keeps its start and its end.
    i.item = "Pontoon - Fruit Machine + Pontoon (1982)(Astro)(16K)(Side A).tzx".into();
    let cut = &i.lines(t0, 40)[2];
    assert_eq!(cut, "Pontoon - Fruit Ma...o)(16K)(Side A).tzx");
    // A long folder keeps its start too (not `/A/Arcadia...`).
    i.file("ZX Spectrum/Magazines/A/Arcadia. Issue #4 (1991)(Chris Wainwright, Philip Brayshaw)", 0);
    assert_eq!(i.lines(t0, 60)[1], "ZX Spectrum/Magazines/A/Arca... Wainwright, Philip Brayshaw)");
    i.file("Next", 0);
    let rows = i.lines(t0, 60);
    assert_eq!((rows[2].as_str(), rows[3].as_str()), ("", "from TOSEC"), "a new folder: no file yet, the rows stay");
    // zxart.ee: the site's answers that told 9 s of programs there (1,000,000 bytes)
    // count in neither the time nor the bytes of the speed: 500,000 in 1 s.
    let mut z = Progress::new(t0);
    z.start("Download", "zxart.ee", "C:\\out", 100, 0);
    z.unit = "Programs";
    z.advance(1_500_000);
    z.instant_time = Duration::from_secs(9);
    z.instant_bytes = 1_000_000;
    assert_eq!(z.speed(t0 + Duration::from_secs(10)), 500_000);
    // A new stage counts again.
    q.start("Copy", "", "", 10, 0);
    q.completed = 5;
    assert_eq!(q.left(t0 + Duration::from_secs(260)), Some(260));
    // Delete: no bytes, no speed.
    let mut d = Progress::new(t0);
    d.start("Delete", "C:\\src", "", 3, 0);
    d.file("old.txt", 0);
    let all = d.lines(t0 + Duration::from_secs(1), 60).join("\n");
    assert!(all.contains("Deleting") && all.contains("Files 1 of 3"), "{all}");
    assert!(!all.contains("Bytes") && !all.contains("Speed") && !all.contains("to "), "{all}");
    // A catalogue's copy of folders (any unit: titles, files): those done (they run
    // ahead of the current one), bytes so far and
    // the speed, and a bar that shows 1.5% already.
    for unit in ["Titles", "Files", "Programs"] {
        let mut c = Progress::new(t0);
        c.start("Download", "TOSEC", "C:\\out", 27851, 0);
        c.unit = unit;
        c.file("Basicode 2", 0);
        c.advance(2048);
        c.completed = 425;
        let lines = c.lines(t0 + Duration::from_secs(2), 60);
        let all = lines.join("\n");
        assert!(all.contains(&format!("{unit} 425 of 27851")), "{all}");
        assert!(all.contains("Bytes 2,048") && all.contains("Speed 1.0 KB/s"), "{all}");
        let bar = lines.iter().find(|l| l.ends_with('%')).unwrap();
        assert!(bar.starts_with("▊░") && bar.ends_with("  1%"), "{bar}");
        assert_eq!(bar.chars().count(), 60, "{bar}");
    }
    assert_eq!(progress::speed_text(1536), "1.5 KB/s");
    assert_eq!(progress::speed_text(3 * 1024 * 1024), "3.0 MB/s");
    assert_eq!(progress::speed_text(10), "10 B/s");
}

#[test]
fn window_is_drawn_after_the_threshold_only() {
    let t0 = Instant::now();
    let mut p = Progress::new(t0);
    p.start("Copy", "C:\\src", "D:\\dst", 2, 100);
    p.file("a", 50);
    let area = Rect::new(0, 0, 80, 25);
    let mut back = Buffer::empty(area);
    back.set_string(0, 0, "PANELS", ratatui::style::Style::default());
    let mut b = Buffer::empty(area);
    progress::draw(&mut b, area, Some(&back), &p, None, t0 + Duration::from_millis(100));
    assert_eq!(b, back, "before the threshold only the panels");
    progress::draw(&mut b, area, Some(&back), &p, None, t0 + Duration::from_secs(1));
    let s = text(&b);
    assert!(s.contains("PANELS") && s.contains("Copy") && s.contains("Files 1 of 2") && s.contains("[ Cancel ]"), "{s}");
    progress::draw(&mut b, area, Some(&back), &p, Some(0), t0 + Duration::from_secs(1));
    let s = text(&b);
    assert!(s.contains("Cancel the operation?") && s.contains("[ Yes ]") && s.contains("[ No ]"), "{s}");
    // Small and odd sizes, no backdrop: no panic.
    for (w, h) in [(10, 5), (1, 1), (0, 0), (200, 60)] {
        let area = Rect::new(0, 0, w, h);
        let mut b = Buffer::empty(area);
        progress::draw(&mut b, area, None, &p, Some(1), t0 + Duration::from_secs(1));
        progress::draw(&mut b, area, Some(&back), &p, None, t0 + Duration::from_secs(1));
    }
}

// ---------------------------------------------------------------- the background job

#[test]
fn quick_work_finishes_before_the_threshold() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let job = Job::start(&mut app, |app| app.last_error = Some("done".into()));
    assert!(job.is_none());
    assert_eq!(app.last_error.as_deref(), Some("done"));
    assert_eq!(app.left.pc_dir(), d.path(), "the same app came back");
}

#[test]
fn long_work_runs_in_the_background_and_esc_asks() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let job = Job::start_after(&mut app, Duration::from_millis(10), |app| {
        let pg = app.progress.clone();
        app.progress_start("Copy", "C:\\src", "D:\\dst", 2, 0);
        pg.file("a", 0);
        while !pg.cancelled() {
            std::thread::sleep(Duration::from_millis(2));
        }
        app.last_error = Some(pg.cancel_message());
    });
    let mut job = job.expect("still running");
    assert!(!job.finish(&mut app, Duration::from_millis(20)), "waits for Esc");
    // The window is there, with a backdrop of the panels.
    let area = Rect::new(0, 0, 80, 25);
    let mut b = Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + SHOW_AFTER);
    assert!(text(&b).contains("Copy"), "{}", text(&b));
    // Esc asks; No (Esc again) goes on.
    job.key(Action::Cancel);
    assert!(job.asking());
    job.key(Action::Cancel);
    assert!(!job.asking());
    assert!(!job.finish(&mut app, Duration::from_millis(20)));
    // Other keys do nothing.
    job.key(Action::Copy);
    job.key(Action::Down);
    assert!(!job.asking());
    // Esc, Enter: Yes (the first button) stops it.
    job.key(Action::Cancel);
    let mut b = Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + SHOW_AFTER);
    assert!(text(&b).contains("Cancel the operation?"));
    job.key(Action::Enter);
    assert!(job.finish(&mut app, Duration::from_secs(5)));
    assert_eq!(app.last_error.as_deref(), Some("Cancelled: copied 0 of 2"));
    assert_eq!(app.left.pc_dir(), d.path());
}

#[test]
fn job_buttons_by_mouse() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut job = Job::start_after(&mut app, Duration::ZERO, |app| {
        let pg = app.progress.clone();
        app.progress_start("Delete", "C:\\src", "", 1, 0);
        while !pg.cancelled() {
            std::thread::sleep(Duration::from_millis(2));
        }
    })
    .expect("running");
    let area = Rect::new(0, 0, 80, 25);
    // Wait until the window shows (it is started).
    let t = Instant::now();
    while !job.progress().started && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
    }
    let click = |job: &mut Job, r: Rect| job.mouse(MouseEvent { kind: MouseKind::Click, col: r.x, row: r.y }, area);
    let g = progress::geometry(area, false);
    click(&mut job, g.cancel);
    assert!(job.asking());
    let g = progress::geometry(area, true);
    click(&mut job, g.no);
    assert!(!job.asking());
    click(&mut job, Rect::new(0, 0, 1, 1));
    assert!(!job.asking(), "elsewhere: nothing");
    click(&mut job, g.cancel);
    let g = progress::geometry(area, true);
    click(&mut job, g.yes);
    assert!(job.finish(&mut app, Duration::from_secs(5)));
}

#[test]
fn closing_the_window_cancels_and_quits_afterwards() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut job = Job::start_after(&mut app, Duration::ZERO, |app| {
        let pg = app.progress.clone();
        app.progress_start("Copy", "", "", 1, 0);
        while !pg.cancelled() {
            std::thread::sleep(Duration::from_millis(2));
        }
    })
    .expect("running");
    job.close();
    assert!(job.finish(&mut app, Duration::from_secs(5)));
    assert!(app.quit);
}

#[test]
fn long_actions_are_known() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    assert!(app.may_be_long(Action::Copy) && app.may_be_long(Action::CopyRaw));
    assert!(!app.may_be_long(Action::Down) && !app.may_be_long(Action::Delete));
    go_to(&mut app, "a.txt");
    app.handle(Action::Delete).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    assert!(app.may_be_long(Action::Enter));
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Menu).unwrap();
    assert!(app.may_be_long(Action::Enter));
}

// ---------------------------------------------------------------- cancelled operations

fn hob(dir: &Path, name: &str, n: u8) {
    let f = zxsn_core::ZxFile { name: format!("{name:<8}").into_bytes(), typ: b'C', start: 0, length: 256, sectors: 1, line: None, body: vec![n; 256] };
    let mut d = zxsn_core::hobeta::header(&f).to_vec();
    d.extend_from_slice(&f.body);
    fs::write(dir.join(format!("{name}.$c")), d).unwrap();
}

/// PC files into a TRD, cancelled at the second file: the image is written once, at the
/// end, so it is not changed at all.
#[test]
fn cancelled_copy_into_trd_leaves_it_unchanged() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    for (i, n) in ["one", "two", "three"].iter().enumerate() {
        hob(src.path(), n, i as u8);
    }
    let trd = dst.path().join("t.trd");
    fs::write(&trd, TrDos::open(new_trd(80, b"T").unwrap()).unwrap().disk.to_bytes()).unwrap();
    let before = fs::read(&trd).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark_all(&mut app);
    cancel_when(&mut app, |p| p.file_no >= 2);
    let r = app.handle(Action::Copy);
    assert_eq!(r, Err("Cancelled: copied 0 of 3".to_string()));
    assert_eq!(app.last_error.as_deref(), Some("Cancelled: copied 0 of 3"));
    assert_eq!(fs::read(&trd).unwrap(), before, "not committed");
    assert_eq!(own_files(dst.path()), ["t.trd"], "no temp file");
    // Without a cancel the same copy goes through.
    app.progress = ProgressCtx::new();
    mark_all(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(Image::open(&trd).unwrap().file_count(), 3);
}

fn sd_img(dir: &Path) -> std::path::PathBuf {
    let img = dir.join("t.img");
    sd::create_image(&img, 32).unwrap();
    img
}

/// PC files into an SD image, cancelled inside the second (large) file: the first
/// stays, the half-written second is removed, the third never starts.
#[test]
fn cancelled_copy_into_sd_keeps_whole_files_only() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("a.bin"), vec![1u8; 1000]).unwrap();
    fs::write(src.path().join("b.bin"), vec![2u8; 300_000]).unwrap();
    fs::write(src.path().join("c.bin"), vec![3u8; 1000]).unwrap();
    let img = sd_img(dst.path());
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Sd { .. }));
    app.focus = Side::Left;
    mark_all(&mut app);
    cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    let r = app.handle(Action::Copy);
    assert_eq!(r, Err("Cancelled: copied 1 of 3".to_string()));
    let names: Vec<String> = sd::list(&img, "").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["a.bin"], "no partial b.bin, no c.bin");
    assert_eq!(sd::read_file(&img, "a.bin", 1 << 20).unwrap(), vec![1u8; 1000]);
    // The volume is still consistent: the space of the partial file is free again.
    let w = SdWriter::open(&img, None).unwrap();
    w.close().unwrap();
    assert!(sd::info(&img).unwrap().free > 30 * 1024 * 1024 - 1024 * 1024);
}

/// An SD file onto the PC, cancelled inside it: no half file on the PC.
#[test]
fn cancelled_copy_from_sd_to_pc_leaves_no_partial_file() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let img = sd_img(src.path());
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("a.bin", &[1u8; 1000], SystemTime::now()).unwrap();
    w.write_new("b.bin", &vec![2u8; 300_000], SystemTime::now()).unwrap();
    w.close().unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    mark_all(&mut app);
    cancel_when(&mut app, |p| p.name == "b.bin" && p.file_done > 0);
    let r = app.handle(Action::Copy);
    assert_eq!(r, Err("Cancelled: copied 1 of 2".to_string()));
    assert_eq!(files(dst.path()), ["a.bin"]);
}

/// PC to PC, cancelled inside the second file: the first is copied, no half second.
#[test]
fn cancelled_copy_pc_to_pc_leaves_no_partial_file() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("a.bin"), vec![1u8; 1000]).unwrap();
    fs::write(src.path().join("b.bin"), vec![2u8; 300_000]).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    mark_all(&mut app);
    cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    let r = app.handle(Action::Copy);
    assert_eq!(r, Err("Cancelled: copied 1 of 2".to_string()));
    assert_eq!(files(dst.path()), ["a.bin"]);
    assert_eq!(fs::read(dst.path().join("a.bin")).unwrap(), vec![1u8; 1000]);
}

/// The streamed PC to PC copy keeps the file's time.
#[test]
fn pc_to_pc_copy_keeps_the_time() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let a = src.path().join("a.bin");
    fs::write(&a, b"abc").unwrap();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    fs::File::options().write(true).open(&a).unwrap().set_modified(t).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.bin");
    app.handle(Action::Copy).unwrap();
    let m = fs::metadata(dst.path().join("a.bin")).unwrap();
    assert_eq!(m.modified().unwrap(), t);
    assert_eq!(fs::read(dst.path().join("a.bin")).unwrap(), b"abc");
}

/// A move cancelled part way removes only what was copied.
#[test]
fn cancelled_move_removes_only_what_was_copied() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("a.bin"), vec![1u8; 1000]).unwrap();
    fs::write(src.path().join("b.bin"), vec![2u8; 300_000]).unwrap();
    let img = sd_img(dst.path());
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    mark_all(&mut app);
    app.handle(Action::Move).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)), "Move N file(s)?");
    let pg = cancel_when(&mut app, |p| p.file_no == 2 && p.file_done > 0);
    let r = app.handle(Action::Enter);
    assert_eq!(r, Err("Cancelled: copied 1 of 2".to_string()));
    assert_eq!(pg.progress().title, "Move");
    assert_eq!(files(src.path()), ["b.bin"], "a.bin moved, b.bin stays");
    let names: Vec<String> = sd::list(&img, "").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["a.bin"]);
}

/// Delete on a PC panel, cancelled at the second file.
#[test]
fn cancelled_delete_stops_between_files() {
    let d = tempfile::tempdir().unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(d.path().join(n), n).unwrap();
    }
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    mark_all(&mut app);
    app.handle(Action::Delete).unwrap();
    cancel_when(&mut app, |p| p.file_no >= 2);
    let r = app.handle(Action::Enter);
    assert_eq!(r, Err("Cancelled: deleted 1 of 3".to_string()));
    assert_eq!(files(d.path()), ["b.txt", "c.txt"]);
}

/// Delete in an SD image, cancelled at the second file: the image is closed cleanly.
#[test]
fn cancelled_delete_in_sd() {
    let d = tempfile::tempdir().unwrap();
    let img = sd_img(d.path());
    let mut w = SdWriter::open(&img, None).unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        w.write_new(n, n.as_bytes(), SystemTime::now()).unwrap();
    }
    w.close().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    mark_all(&mut app);
    app.handle(Action::Delete).unwrap();
    cancel_when(&mut app, |p| p.file_no >= 2);
    let r = app.handle(Action::Enter);
    assert_eq!(r, Err("Cancelled: deleted 1 of 3".to_string()));
    let mut names: Vec<String> = sd::list(&img, "").unwrap().into_iter().map(|e| e.name).collect();
    names.sort();
    assert_eq!(names, ["b.txt", "c.txt"]);
    SdWriter::open(&img, None).unwrap().close().unwrap();
}

/// F2 IMG reports its progress and, cancelled, leaves no file (nor a temp file).
#[test]
fn new_sd_image_reports_progress_and_cancels() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let new_img = |app: &mut App, name: &str| {
        app.handle(Action::NewImage).unwrap();
        // The SD card image: the row before the last (HDF).
        app.handle(Action::End).unwrap();
        app.handle(Action::Up).unwrap();
        app.handle(Action::Enter).unwrap();
        for c in name.chars() {
            app.handle(Action::Char(c)).unwrap();
        }
        app.handle(Action::Enter).unwrap();
        // 512M: the first size (the cursor starts on 2G).
        app.handle(Action::Left).unwrap();
        app.handle(Action::Left).unwrap();
        app.handle(Action::Enter)
    };
    let pg = cancel_when(&mut app, |p| p.done() > 64 * 1024);
    let r = new_img(&mut app, "big");
    assert_eq!(r, Err("Cancelled".to_string()));
    assert_eq!(pg.progress().title, "New image");
    assert_eq!(own_files(d.path()), Vec::<String>::new());
    // Not cancelled: made, with the progress at the end.
    let pg = ProgressCtx::new();
    app.progress = pg.clone();
    new_img(&mut app, "big").unwrap();
    assert_eq!(own_files(d.path()), ["big.img"]);
    let p = pg.progress();
    assert!(p.started && p.done() > 0 && p.bytes > 0, "{p:?}");
}

#[test]
fn help_describes_the_progress_window() {
    let lines = zxsn::help::lines(&zxsn::config::Config::default());
    let text = lines.join("\n");
    assert!(text.contains("progress") && text.contains("Esc") && text.contains("Cancelled: copied N of M"), "{text}");
    assert!(lines.iter().all(|l| l.chars().count() <= 74));
}

// ---------------------------------------------------------------- review fixes

fn drawn(app: &mut App) {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
}

/// Waits (on the worker) until `go` is set; reports no progress.
fn wait_for(go: &std::sync::Arc<std::sync::atomic::AtomicBool>) -> impl FnOnce(&mut App) + Send + 'static {
    let go = go.clone();
    move |_| {
        while !go.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// An action that runs long without reporting progress (or before it does) shows the
/// panels as they were, without the dialog it answered, and a small busy box; Esc
/// asks nothing (there is nothing that would stop).
#[test]
fn long_action_without_progress_shows_the_panels_and_a_busy_box() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.txt");
    app.handle(Action::Delete).unwrap();
    drawn(&mut app);
    let go = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut job = Job::start_after(&mut app, Duration::ZERO, wait_for(&go)).expect("running");
    let area = Rect::new(0, 0, 80, 25);
    let mut b = Buffer::empty(area);
    job.draw(&mut b, area, Instant::now());
    let s = text(&b);
    assert!(s.contains("a.txt") && !s.contains("Working"), "panels, no box yet: {s}");
    assert!(!s.contains("Do you wish"), "the answered dialog is left out: {s}");
    job.draw(&mut b, area, Instant::now() + SHOW_AFTER);
    let s = text(&b);
    assert!(s.contains("a.txt") && s.contains("Working..."), "{s}");
    job.key(Action::Cancel);
    assert!(!job.asking());
    go.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(job.finish(&mut app, Duration::from_secs(5)));
    assert!(matches!(app.mode, Mode::Dialog(_)), "the app came back as the action left it");
}

/// On a screen too small for the window Esc opens no (invisible) question.
#[test]
fn no_question_where_the_window_does_not_fit() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut job = Job::start_after(&mut app, Duration::ZERO, |app| {
        let pg = app.progress.clone();
        app.progress_start("Copy", "", "", 1, 0);
        while !pg.cancelled() {
            std::thread::sleep(Duration::from_millis(2));
        }
    })
    .expect("running");
    let t = Instant::now();
    while !job.progress().started && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
    }
    let small = Rect::new(0, 0, 20, 10);
    let mut b = Buffer::empty(small);
    job.draw(&mut b, small, Instant::now() + SHOW_AFTER);
    job.key(Action::Cancel);
    assert!(!job.asking(), "too small: no question");
    let area = Rect::new(0, 0, 80, 25);
    let mut b = Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + SHOW_AFTER);
    job.key(Action::Cancel);
    assert!(job.asking());
    job.key(Action::Enter);
    assert!(job.finish(&mut app, Duration::from_secs(5)));
}

/// A worker that dies leaves a usable app (its folders again) with the message shown,
/// not a quit.
#[test]
fn a_dead_worker_leaves_the_message() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut job = Job::start_after(&mut app, Duration::ZERO, |_| panic!("test: the worker dies")).unwrap_or_else(|| {
        panic!("the worker died before the wait ended: the job should still be returned or finished")
    });
    assert!(job.finish(&mut app, Duration::from_secs(5)));
    assert!(job.failed());
    assert_eq!(app.last_error.as_deref(), Some(progress::FAILED));
    assert!(!app.quit);
    assert_eq!(app.left.pc_dir(), d.path());
}

/// The streamed PC copy keeps the read-only flag (and on Unix the modes).
#[test]
fn pc_to_pc_copy_keeps_permissions() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let a = src.path().join("a.bin");
    fs::write(&a, vec![5u8; 3 << 20]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&a, fs::Permissions::from_mode(0o750)).unwrap();
    }
    let mut ro = fs::metadata(&a).unwrap().permissions();
    ro.set_readonly(true);
    fs::set_permissions(&a, ro).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.bin");
    app.handle(Action::Copy).unwrap();
    let out = dst.path().join("a.bin");
    assert_eq!(fs::read(&out).unwrap(), vec![5u8; 3 << 20], "several 1 MiB pieces");
    let p = fs::metadata(&out).unwrap().permissions();
    assert!(p.readonly());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(p.mode() & 0o777, 0o550);
    }
    // Writable again, so the temp folders can go.
    for f in [&a, &out] {
        let mut w = fs::metadata(f).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        w.set_readonly(false);
        fs::set_permissions(f, w).unwrap();
    }
}

#[test]
fn titles_there_count_their_time_once_so_the_time_left_shows() {
    // Many titles all there (nothing downloaded): each skips only its own time,
    // not again the time since the last file that came.
    let pg = zxsn::progress::ProgressCtx::new();
    pg.start("Download", "TOSEC", "C:\\out", 1000, 0);
    std::thread::sleep(Duration::from_millis(40));
    for _ in 0..20 {
        pg.instant(0);
    }
    let p = pg.progress();
    assert!(p.instant_time <= Instant::now().saturating_duration_since(p.begun), "{:?}", p.instant_time);
}
