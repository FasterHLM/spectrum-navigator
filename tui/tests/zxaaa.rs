//! The zxaaa.net panel against a fake site made of small pages (the malformed
//! `alt="Title"</a>` form of the real ones, an absolute link, a link to another
//! host, a repeated link, Russian titles): the parsers, the folders, Enter on a
//! file, F5, no waits between pages (a clock the test keeps: nothing sleeps),
//! files with no pause, failures. No network.

mod common;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{PanelSource, SortMode};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError};
use zxsn::zxart::zxaaa::{parse, Clock, PAGE_GAP};
use zxsn::zxart::ZxArt;

const LATENCY: Duration = Duration::from_secs(1);

/// Time kept by the test: it moves when something waits and when a request is answered.
#[derive(Default)]
struct FakeClock {
    now: Mutex<Duration>,
    waits: Mutex<Vec<Duration>>,
}

impl FakeClock {
    fn advance(&self, d: Duration) {
        *self.now.lock().unwrap() += d;
    }

    fn waits(&self) -> Vec<Duration> {
        self.waits.lock().unwrap().clone()
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        *self.now.lock().unwrap()
    }

    fn wait(&self, d: Duration, _pg: &zxsn::progress::ProgressCtx) -> bool {
        self.waits.lock().unwrap().push(d);
        self.advance(d);
        true
    }
}

struct Site {
    pages: HashMap<String, Vec<u8>>,
    /// (address, time of the request) in order.
    log: Mutex<Vec<(String, Duration)>>,
    clock: Arc<FakeClock>,
    down: Option<NetError>,
    /// Addresses that answer HTTP 503 the first time.
    busy_once: Mutex<HashSet<String>>,
    /// What an address answers from its second request on (a list page with fresh links).
    later: Mutex<HashMap<String, Vec<u8>>>,
    /// Links that have expired since: they answer a page of HTML.
    expired: Mutex<HashSet<String>>,
    /// A file's answer takes this long for real (0: at once), to see the threads at once.
    file_time: Duration,
    /// Files being asked now, and the most at once.
    flying: std::sync::atomic::AtomicUsize,
    most: std::sync::atomic::AtomicUsize,
}

impl Fetch for Site {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        self.log.lock().unwrap().push((url.to_string(), self.clock.now()));
        let file = url.contains("get.php") || url.ends_with(".zip");
        if file && !self.file_time.is_zero() {
            use std::sync::atomic::Ordering;
            let now = self.flying.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(self.file_time);
            self.flying.fetch_sub(1, Ordering::SeqCst);
        }
        // The answer takes a second.
        self.clock.advance(LATENCY);
        if let Some(e) = &self.down {
            return Err(e.clone());
        }
        if self.busy_once.lock().unwrap().remove(url) {
            return Err(NetError::Busy { status: 503, retry_after: None });
        }
        let before = self.log.lock().unwrap().iter().filter(|(u, _)| u == url).count() > 1;
        if self.expired.lock().unwrap().contains(url) {
            return Ok(b"<!DOCTYPE html><html><body>link expired</body></html>".to_vec());
        }
        let body = match self.later.lock().unwrap().get(url).filter(|_| before) {
            Some(b) => b.clone(),
            None => self.pages.get(url).cloned().ok_or(NetError::Status(404))?,
        };
        if body.len() as u64 > max {
            return Err(NetError::TooLarge);
        }
        if !seen(body.len() as u64) {
            return Err(NetError::Stopped);
        }
        Ok(body)
    }
}

impl Site {
    fn asked(&self) -> Vec<String> {
        self.log.lock().unwrap().iter().map(|(u, _)| u.clone()).collect()
    }

    fn count(&self, part: &str) -> usize {
        self.asked().iter().filter(|u| u.contains(part)).count()
    }

    /// The requests for pages (`.html`) and the ones for files, with their times.
    fn times(&self, pages: bool) -> Vec<(String, Duration)> {
        self.log.lock().unwrap().iter().filter(|(u, _)| (u.ends_with(".html") || u.contains("view_demos.php")) == pages).cloned().collect()
    }
}

const BASE: &str = "https://zxaaa.net";

const DEMA: &str = r#"<html><body><table align='center'><tr><td><a href="/"><h3>MENU</h3></a></td><td><a href="INTRA.html"><h3>INTRO</h3></a></td>
<td><a href="DISKI.html">disks</a></td><td><a href="galer.html">pictures</a></td><td><a href="css/fon.css">css</a></td>
<td><a href="http://example.org/other.html"><img src="x.png" alt="Foreign" /></a></td></tr></table>
<table><tr><td><a href="AAA.html"><img src="GALERI/aaam.png" class="im" alt="A.A.A." /></a></td>
<td><a href="AIG.html"><img src="GALERI/aigm.png" class="im" alt="Русская &amp; группа" /></a></td>
<td><a href="AAA.html"><img src="GALERI/aaam.png" class="im" alt="A.A.A. again" /></a></td></tr></table></body></html>"#;

const INTRA: &str = r#"<html><body><a href="DEMA.html">demos</a>
<a href="AYGR.html"><img src="GALERI/ay.png" class="im" alt="AY Group" /></a></body></html>"#;

const DISKI: &str = r#"<html><body><a href="DISKAAA.html"><img src="GALERI/daaad.gif" title="AAA Collections" alt="Коллекции AAA" width=100></a>
<a href="DISKMIX.html"><img src="GALERI/dmix.gif" alt="Mixed disks" /></a></body></html>"#;

/// The malformed picture tags are the site's own: `alt="..."</a>`.
const AAA: &str = r#"<html><body><table align='center'><tr><td><img src="GALERI/aaa.png" alt="AAA (Gfx)" /</td><td>text <a href="galer.html">pictures</a></td></tr></table>
<table align='center'>
<tr><td><a href="DEMO/newmus1.zip"><img src="screen2/newmus1.png" class="im" alt="New Music 1"</a></td>
<td><a href="https://zxaaa.net/ARHIVE/abs.zip"><img src="screen2/abs.png" class="im" alt="Absolute &amp; Co"</a></td>
<td><a href="https://example.org/ARHIVE/evil.zip"><img src="screen2/evil.png" class="im" alt="Evil"</a></td></tr>
<tr><td><b>New Music 1</b></td><td><b>Absolute</b></td><td><b>Evil</b></td></tr>
<tr><td><a href="DEMO/newmus1.zip"><img src="screen2/newmus1.png" class="im" alt="New Music 1 (again)"</a></td>
<td><a href="DEMO/ru.zip"><img src="screen2/ru.png" class="im" alt="Привет, мир"</a></td>
<td><a href="INTRO/disk.TRD"><img src="screen2/d.png" class="im" alt="Intro Disk"</a></td></tr>
<tr><td><a href="OTHER/bare.zip">no picture</a></td></tr>
</table><textarea>an alt="stray" text</textarea></body></html>"#;

const AIG: &str = r#"<html><body><table><tr><td><a href="DEMO/aig1.zip"><img src="s/a.png" class="im" alt="AIG One"</a></td>
<td><a href="DEMO/missing.zip"><img src="s/m.png" class="im" alt="Missing"</a></td></tr></table></body></html>"#;

const AYGR: &str = r#"<html><body><a href="INTRO/ay1.zip"><img src="s/a.png" class="im" alt="AY Intro"</a></body></html>"#;

const DISKAAA: &str = r#"<html><body><a href="DISKI/d1.zip"><img src="s/d.png" class="im" alt="Disk One"</a></body></html>"#;

fn zip(name: &str, text: &str) -> Vec<u8> {
    common::zip_stored(&[(name, text.as_bytes())])
}

fn site_with(clock: &Arc<FakeClock>) -> Site {
    let mut pages: HashMap<String, Vec<u8>> = HashMap::new();
    let mut put = |url: &str, body: Vec<u8>| {
        pages.insert(format!("{BASE}/{url}"), body);
    };
    put("DEMA.html", DEMA.as_bytes().to_vec());
    put("INTRA.html", INTRA.as_bytes().to_vec());
    put("DISKI.html", DISKI.as_bytes().to_vec());
    put("AAA.html", AAA.as_bytes().to_vec());
    put("AIG.html", AIG.as_bytes().to_vec());
    put("AYGR.html", AYGR.as_bytes().to_vec());
    put("DISKAAA.html", DISKAAA.as_bytes().to_vec());
    put("DEMO/newmus1.zip", zip("README.TXT", "hello from zxaaa"));
    put("ARHIVE/abs.zip", zip("ABS.TXT", "abs"));
    put("DEMO/ru.zip", zip("RU.TXT", "ru"));
    put("INTRO/disk.TRD", vec![0u8; 512]);
    put("OTHER/bare.zip", zip("BARE.TXT", "bare"));
    put("DEMO/aig1.zip", zip("AIG.TXT", "aig"));
    put("INTRO/ay1.zip", zip("AY.TXT", "ay"));
    put("DISKI/d1.zip", zip("D1.TXT", "d1"));
    // The gallery: Gifts in two pages (the links of the first are old), Cracktros in one.
    put("view_demos.php?t=1&vers=500", gallery_page(1, 1, 2, &[(101, "Alpha Gift", "DEMO8/alpha.zip", "1997", "old"), (102, "2nd Gift", "DEMO8/second.zip", "1998", "old")]).into_bytes());
    put("view_demos.php?np=2&t=1&vers=500", gallery_page(1, 2, 2, &[(103, "Beta Gift", "GIFT/beta%20gift.zip", "2001", "ok"), (104, "Привет Gift", "DEMO8/privet.zip", "2002", "ok")]).into_bytes());
    put("view_demos.php?t=2&vers=500", gallery_page(2, 1, 1, &[(201, "Crack One", "CRACK/one.zip", "1995", "old")]).into_bytes());
    let mut later = HashMap::new();
    later.insert(format!("{BASE}/view_demos.php?t=1&vers=500"), gallery_page(1, 1, 2, &[(101, "Alpha Gift", "DEMO8/alpha.zip", "1997", "new"), (102, "2nd Gift", "DEMO8/second.zip", "1998", "new")]).into_bytes());
    later.insert(format!("{BASE}/view_demos.php?t=2&vers=500"), gallery_page(2, 1, 1, &[(201, "Crack One", "CRACK/one.zip", "1995", "new")]).into_bytes());
    // Links: the old signature is refused (403), for the cracktro a page of HTML answers.
    let get = |id: u32, f: &str, c: &str| format!("{BASE}/get.php?id={id}&f={f}&ncr&t=1&c={c}");
    for (id, f, body) in [(101, "DEMO8/alpha.zip", zip("ALPHA.TXT", "alpha")), (102, "DEMO8/second.zip", zip("SECOND.TXT", "second")), (201, "CRACK/one.zip", zip("ONE.TXT", "one"))] {
        pages.insert(get(id, f, "new"), body);
    }
    pages.insert(get(102, "DEMO8/second.zip", "newer"), zip("SECOND.TXT", "second"));
    pages.insert(get(201, "CRACK/one.zip", "old"), b"<!DOCTYPE html><html><body>link expired</body></html>".to_vec());
    pages.insert(get(103, "GIFT/beta%20gift.zip", "ok"), zip("BETA.TXT", "beta"));
    pages.insert(get(104, "DEMO8/privet.zip", "ok"), zip("PRIVET.TXT", "privet"));
    Site {
        pages,
        log: Mutex::default(),
        clock: Arc::clone(clock),
        down: None,
        busy_once: Mutex::default(),
        later: Mutex::new(later),
        expired: Mutex::default(),
        file_time: Duration::ZERO,
        flying: Default::default(),
        most: Default::default(),
    }
}

/// A gallery list page as the site writes it: a row per `(id, title, file, year, signature)`, the
/// download link as `get.php` (with `&amp;`), the paginator's script.
fn gallery_page(t: u8, np: usize, pages: usize, rows: &[(u32, &str, &str, &str, &str)]) -> String {
    let mut out = String::from("<html><body><div id=\"list\"><table id=\"vd\">\n<tr><th>Gift</th><th>Gfx</th><th>Video</th><th>Year</th><th>For</th><th>Author</th><th>City</th><th>Party</th><th>DC</th><th>Comm</th><th>Ext</th><th>Type</th></tr>\n");
    for (id, title, f, year, c) in rows {
        out.push_str(&format!(
            "  <tr class='odd'>\n<td><a href=\"view_demo.php?id={id}\">{title}</a><a href=\"/get.php?id={id}&amp;f={f}&amp;ncr&amp;t=1&amp;c={c}\"><img src=\"images/downloading.gif\" class=\"dwn\"></a></td><td class=\"gfx\"></td><td class=\"video\"></td><td><a href=\"?y={year}\">{year}</a></td><td><a href=\"?w=x\">x</a></td><td><a href=\"?a=Au\">Author {id}</a> </td><td><a href=\"?c=Moscow\">Moscow</a></td><td>Party {id}</td><td>0</td><td>0</td><td> </td><td>Gift</td></tr>\n"
        ));
    }
    out.push_str(&format!("</table></div><script>\n    pag1 = new Paginator('paginator1', {pages},500,{np},\"view_demos.php?np=%s&t={t}\");\n</script></body></html>"));
    out
}

struct Setup {
    _dirs: tempfile::TempDir,
    out: PathBuf,
    app: App,
    site: Arc<Site>,
    clock: Arc<FakeClock>,
}

fn setup_with(make: impl FnOnce(&Arc<FakeClock>) -> Site) -> Setup {
    let dirs = tempfile::tempdir().unwrap();
    let home = dirs.path().join("home");
    let out = dirs.path().join("out");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&out).unwrap();
    let mut app = App::new(home, out.clone()).unwrap();
    app.set_drives(Vec::new());
    let clock = Arc::new(FakeClock::default());
    let site = Arc::new(make(&clock));
    app.zxart = ZxArt::with(site.clone(), FileCache::new(dirs.path().join("cache"), 1 << 20));
    app.zxart.set_zxaaa_clock(clock.clone());
    app.left.sort = SortMode::Unsorted;
    app.right.sort = SortMode::Unsorted;
    Setup { _dirs: dirs, out, app, site, clock }
}

fn setup() -> Setup {
    setup_with(site_with)
}

fn names(app: &App, side: Side) -> Vec<String> {
    app.panel(side).items.iter().map(|i| i.name.clone()).collect()
}

fn title(app: &App) -> String {
    zxsn::layout::title(&app.left.source)
}

fn go(app: &mut App, name: &str) {
    let i = app.left.items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", names(app, Side::Left)));
    app.left.move_to(i);
}

fn open(app: &mut App, name: &str) {
    go(app, name);
    app.handle(Action::Enter).unwrap();
}

/// The zxaaa.net root on the left panel, through the drive menu (its row is the fourth from the end).
fn to_root(app: &mut App) {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    // Then come TOSEC and ZXDB; zxaaa.net is the one before them (under vtrd.in).
    app.handle(Action::Up).unwrap();
    app.handle(Action::Up).unwrap();
    let _ = app.handle(Action::Enter);
    assert_eq!(app.mode, Mode::Normal);
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

// ------------------------------------------------------------------ the parsers

#[test]
fn index_pages_name_the_groups() {
    let demos = parse::parse_links(DEMA, false);
    let n: Vec<(&str, &str)> = demos.iter().map(|l| (l.name.as_str(), l.page.as_str())).collect();
    // The navigation, the other host and the repeated page are left out; the name is the alt (entities decoded).
    assert_eq!(n, [("A.A.A.", "AAA.html"), ("Русская & группа", "AIG.html")]);
    let intros = parse::parse_links(INTRA, false);
    assert_eq!(intros.len(), 1);
    assert_eq!((intros[0].name.as_str(), intros[0].page.as_str()), ("AY Group", "AYGR.html"));
    // Discs: the title when there is one, else the alt.
    let disks = parse::parse_links(DISKI, true);
    let n: Vec<&str> = disks.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(n, ["AAA Collections", "Mixed disks"]);
    assert_eq!(parse::parse_links(DISKI, false)[0].name, "Коллекции AAA");
}

#[test]
fn group_page_files_with_the_open_alt_tag() {
    let files = parse::parse_files(AAA);
    let got: Vec<(&str, &str)> = files.iter().map(|f| (f.title.as_str(), f.url.as_str())).collect();
    assert_eq!(
        got,
        [
            ("New Music 1", "https://zxaaa.net/DEMO/newmus1.zip"),
            ("Absolute & Co", "https://zxaaa.net/ARHIVE/abs.zip"),
            ("Привет, мир", "https://zxaaa.net/DEMO/ru.zip"),
            ("Intro Disk", "https://zxaaa.net/INTRO/disk.TRD"),
            // No picture: no title, the server's name is used.
            ("", "https://zxaaa.net/OTHER/bare.zip"),
        ]
    );
    let n: Vec<String> = files.iter().map(|f| f.name()).collect();
    assert_eq!(n, ["New Music 1.zip", "Absolute & Co.zip", "Привет, мир.zip", "Intro Disk.TRD", "bare.zip"]);
    assert_eq!(files[0].server_name(), "newmus1.zip");
    assert_eq!(files[0].size(), None);
}

// ------------------------------------------------------------------ the panel

#[test]
fn drive_menu_row_and_the_folders() {
    let Setup { _dirs, mut app, site, .. } = setup();
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(m.rows[m.rows.len() - 5..m.rows.len() - 3], [zxsn::drives::Row::Vtrd, zxsn::drives::Row::Zxaaa]);
    app.handle(Action::Cancel).unwrap();
    to_root(&mut app);
    assert_eq!(title(&app), "zxaaa.net/");
    assert_eq!(names(&app, Side::Left), ["..", "Demos", "Gifts", "Cracktros", "Groups", "Intros", "Discs"]);
    assert!(site.asked().is_empty());
    // The menu shows the row as the current one.
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(m.rows.get(m.current.unwrap()), Some(&zxsn::drives::Row::Zxaaa));
    app.handle(Action::Cancel).unwrap();
    open(&mut app, "Groups");
    assert_eq!(title(&app), "zxaaa.net/Groups/");
    assert_eq!(names(&app, Side::Left), ["..", "A.A.A.", "Русская & группа"]);
    open(&mut app, "A.A.A.");
    assert_eq!(title(&app), "zxaaa.net/Groups/A.A.A./");
    assert_eq!(names(&app, Side::Left), ["..", "New Music 1.zip", "Absolute & Co.zip", "Привет, мир.zip", "Intro Disk.TRD", "bare.zip"]);
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "A.A.A.");
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { .. }));
    // Intros by the alt, Discs by the title; the row chosen again reads the pages anew (as Ctrl+R).
    to_root(&mut app);
    open(&mut app, "Intros");
    assert_eq!(names(&app, Side::Left), ["..", "AY Group"]);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Discs");
    assert_eq!(names(&app, Side::Left), ["..", "AAA Collections", "Mixed disks"]);
    open(&mut app, "AAA Collections");
    assert_eq!(names(&app, Side::Left), ["..", "Disk One.zip"]);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    assert_eq!(site.count("DEMA.html"), 2);
    assert_eq!(site.count("/AAA.html"), 2);
    // Chosen again while the panel is on it: the same folder, read again.
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    // The menu stands on the row already.
    assert_eq!(m.rows.get(m.current.unwrap()), Some(&zxsn::drives::Row::Zxaaa));
    let _ = app.handle(Action::Enter);
    assert_eq!(title(&app), "zxaaa.net/Groups/A.A.A./");
    assert_eq!(site.count("/AAA.html"), 3);
}

#[test]
fn enter_downloads_the_file_and_opens_it_read_only() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    open(&mut app, "New Music 1.zip");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
    assert_eq!(names(&app, Side::Left), ["..", "README.TXT"]);
    assert_eq!(site.count("newmus1.zip"), 1);
    assert!(app.handle(Action::MkDir).is_err());
    // `..` at the top of the zip: back to the list, the cursor on the file.
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "zxaaa.net/Groups/A.A.A./");
    assert_eq!(app.left.current().unwrap().name, "New Music 1.zip");
    // Opened again: from the cache.
    app.handle(Action::Enter).unwrap();
    assert_eq!(site.count("newmus1.zip"), 1);
    // An absolute link on the site.
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Absolute & Co.zip");
    assert_eq!(names(&app, Side::Left), ["..", "ABS.TXT"]);
    // Read-only in the folder too.
    app.handle(Action::Parent).unwrap();
    for a in [Action::MkDir, Action::Delete, Action::Move, Action::RenameOnly] {
        assert_eq!(app.handle(a).unwrap_err(), "zxaaa.net is read-only", "{a:?}");
    }
}

#[test]
fn info_lines_name_the_file_and_the_address() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    go(&mut app, "New Music 1.zip");
    let item = app.left.current().unwrap().clone();
    let l = zxsn::zxart::info_lines(&app, &item);
    assert!(l.iter().any(|x| x.starts_with("Title:") && x.ends_with("New Music 1")), "{l:?}");
    assert!(l.iter().any(|x| x.starts_with("File:") && x.ends_with("newmus1.zip")), "{l:?}");
    assert!(l.iter().any(|x| x.starts_with("Address:") && x.ends_with("zxaaa.net/DEMO/newmus1.zip")), "{l:?}");
    assert!(l.iter().any(|x| x.starts_with("Cached:") && x.contains("no")), "{l:?}");
    assert!(!l.iter().any(|x| x.starts_with("Size")), "{l:?}");
}

// ------------------------------------------------------------------ the pace

#[test]
fn pages_and_files_are_not_paced() {
    let Setup { _dirs, mut app, site, clock, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    open(&mut app, "New Music 1.zip");
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Русская & группа");
    let pages = site.times(true);
    assert_eq!(pages.iter().map(|(u, _)| u.rsplit('/').next().unwrap()).collect::<Vec<_>>(), ["DEMA.html", "AAA.html", "AIG.html"]);
    // Each request right after the one before it: no waits.
    let files = site.times(false);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].1, pages[1].1 + LATENCY);
    assert_eq!(pages[2].1, files[0].1 + LATENCY);
    assert!(clock.waits().is_empty(), "{:?}", clock.waits());
    assert_eq!(PAGE_GAP, std::time::Duration::ZERO);
}

#[test]
fn a_busy_page_is_asked_again_after_the_shared_wait() {
    let Setup { _dirs, mut app, site, clock, .. } = setup();
    site.busy_once.lock().unwrap().insert(format!("{BASE}/DEMA.html"));
    to_root(&mut app);
    open(&mut app, "Groups");
    assert_eq!(names(&app, Side::Left), ["..", "A.A.A.", "Русская & группа"]);
    assert_eq!(site.count("DEMA.html"), 2);
    // The 2 s of the shared rule only.
    assert_eq!(clock.waits(), [zxsn::zxart::net::RETRY_WAITS[0]]);
}

#[test]
fn the_window_of_a_gallery_of_pages_names_zxaaa() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Gifts");
    let p = app.progress.progress();
    assert_eq!((p.title.as_str(), p.from.as_str()), ("Loading", "zxaaa.net"));
}

#[test]
fn ctrl_r_reads_pages_again() {
    let Setup { _dirs, mut app, site, clock, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    assert_eq!(site.count("DEMA.html"), 1);
    app.handle(Action::Reread).unwrap();
    assert_eq!(site.count("DEMA.html"), 2);
    assert!(clock.waits().is_empty());
}

#[test]
fn ctrl_r_on_another_site_keeps_these_pages() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    assert_eq!(site.count("DEMA.html"), 1);
    // The right panel on zxart.ee (the test site has none of it: an error, no matter), Ctrl+R there.
    app.handle(Action::Drives(Side::Right)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    for _ in 0..4 {
        app.handle(Action::Up).unwrap();
    }
    let _ = app.handle(Action::Enter);
    app.mode = Mode::Normal;
    app.focus = Side::Right;
    let _ = app.handle(Action::Reread);
    app.mode = Mode::Normal;
    // zxaaa.net's pages are kept.
    app.focus = Side::Left;
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Groups");
    assert_eq!(site.count("DEMA.html"), 1);
}

// ------------------------------------------------------------------ F5

#[test]
fn f5_copies_a_file_a_group_and_a_whole_list() {
    let Setup { _dirs, mut app, out, site, clock, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    go(&mut app, "Привет, мир.zip");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("Привет, мир.zip")).unwrap(), zip("RU.TXT", "ru"));
    assert_eq!(site.count("ru.zip"), 1);
    // A group: asked first, then its files in the folder of the group.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "A.A.A.");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(_) = app.mode else { panic!("{:?}", app.mode) };
    let waits_before = clock.waits().len();
    let r = app.handle(Action::Enter).unwrap_err();
    // Pages were read already: the copy asks for no page and waits for none.
    assert_eq!(clock.waits().len(), waits_before);
    assert!(r.starts_with("Done: copied 5 files"), "{r}");
    // The folder of a group is named as a PC folder (no trailing dot).
    assert_eq!(fs::read(out.join("A.A.A/New Music 1.zip")).unwrap(), zip("README.TXT", "hello from zxaaa"));
    assert_eq!(fs::read(out.join("A.A.A/Absolute & Co.zip")).unwrap(), zip("ABS.TXT", "abs"));
    assert!(out.join("A.A.A/Intro Disk.TRD").is_file());
    assert!(out.join("A.A.A/bare.zip").is_file());
    // The files came back to back: a second each (the fake answer), no pause.
    let files = site.times(false);
    let times: Vec<Duration> = files.iter().skip(1).map(|(_, t)| *t).collect();
    for w in times.windows(2) {
        assert_eq!(w[1] - w[0], LATENCY, "{files:?}");
    }
    // The whole of Groups: the other group's page is the only one asked, the
    // missing file is named and the copy goes on.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Groups");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(_) = app.mode else { panic!("{:?}", app.mode) };
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Copied 6 files"), "{r}");
    assert!(r.contains("Failed: 1"), "{r}");
    assert!(r.contains("Groups/Русская & группа/Missing.zip: Missing.zip: not on zxaaa.net any more"), "{r}");
    assert!(out.join("Groups/Русская & группа/AIG One.zip").is_file());
    assert!(!out.join("Groups/Русская & группа/Missing.zip").exists());
    assert_eq!(site.count("AIG.html"), 1);
    // The tally line of the window.
    let p = app.progress.progress();
    assert_eq!(p.tally, "Copied 6, there 0, failed 1", "{p:?}");
    assert_eq!(p.files, 7);
    // Again: the files there come at once, only the missing one is asked for.
    let asked = site.asked().len();
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Copied 0 files, 6 there already") && r.contains("Failed: 1"), "{r}");
    assert_eq!(site.asked().len(), asked + 1, "{:?}", site.asked());
    assert_eq!(app.progress.progress().tally, "Copied 0, there 6, failed 1");
}

#[test]
fn a_file_there_whole_counts_as_there_and_is_not_downloaded() {
    let Setup { _dirs, mut app, out, site, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    // A zip there already (it opens), a cut one (it does not).
    fs::create_dir_all(out.join("Discs/AAA Collections")).unwrap();
    fs::write(out.join("Discs/AAA Collections/Disk One.zip"), zip("D1.TXT", "d1")).unwrap();
    to_root(&mut app);
    go(&mut app, "Discs");
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    // `Mixed disks` has no page on the fake site: named, not counted as a file.
    assert!(r.starts_with("Copied 0 files, 1 there already"), "{r}");
    assert!(r.contains("Failed: 1") && r.contains("Discs/Mixed disks"), "{r}");
    assert_eq!(site.count("d1.zip"), 0);
    // Cut short: downloaded again.
    fs::write(out.join("Discs/AAA Collections/Disk One.zip"), b"PK\x03\x04cut").unwrap();
    go(&mut app, "Discs");
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Copied 1 files"), "{r}");
    assert_eq!(fs::read(out.join("Discs/AAA Collections/Disk One.zip")).unwrap(), zip("D1.TXT", "d1"));
    assert_eq!(site.count("d1.zip"), 1);
}

#[test]
fn a_failing_page_in_a_whole_list_is_named_and_the_copy_goes_on() {
    let Setup { _dirs, mut app, out, site, clock, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    go(&mut app, "Groups");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(_) = app.mode else { panic!("{:?}", app.mode) };
    // Every page of Groups was asked once (the index and two groups), with no waits.
    assert_eq!(site.times(true).len(), 3);
    assert!(clock.waits().is_empty());
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.contains("Failed: 1") && r.contains("Missing.zip"), "{r}");
    // Groups/<group>/<title>.zip, in the layout of the site.
    assert!(out.join("Groups/A.A.A/New Music 1.zip").is_file());
    assert!(out.join("Groups/Русская & группа/AIG One.zip").is_file());
    // No page again for the copy itself.
    assert_eq!(site.times(true).len(), 3);
}

#[test]
fn an_unreadable_group_page_is_failed_not_fatal() {
    let Setup { _dirs, mut app, out, site, .. } = setup_with(|c| {
        let mut s = site_with(c);
        s.pages.remove(&format!("{BASE}/AIG.html"));
        s
    });
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    go(&mut app, "Groups");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(_) = &app.mode else { panic!("{:?}", app.mode) };
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Copied 5 files"), "{r}");
    assert!(r.contains("Failed: 1") && r.contains("Groups/Русская & группа"), "{r}");
    // The page was asked once for the question and the copy together.
    assert_eq!(site.count("AIG.html"), 1);
    assert!(out.join("Groups/A.A.A/bare.zip").is_file());
}

// ------------------------------------------------------------------ the rest

#[test]
fn search_among_the_pages_read() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    open(&mut app, "A.A.A.");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "MUSIC");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "zxaaa.net/Groups/A.A.A./Search MUSIC/");
    assert_eq!(names(&app, Side::Left), ["..", "New Music 1.zip"]);
    assert_eq!(site.count(".html"), 2);
}

#[test]
fn search_with_no_page_read_asks_for_none() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Groups");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "music");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Open a folder first"), "{e}");
    assert_eq!(site.count(".html"), 1);
}

#[test]
fn offline_names_the_site() {
    let Setup { _dirs, mut app, .. } = setup_with(|c| {
        let mut s = site_with(c);
        s.down = Some(NetError::Other("no route".into()));
        s
    });
    to_root(&mut app);
    go(&mut app, "Groups");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("zxaaa.net") && !e.contains("zxart.ee"), "{e}");
    assert_eq!(title(&app), "zxaaa.net/");
}

// ------------------------------------------------------------------ the gallery

fn fixture(name: &str) -> String {
    fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zxaaa").join(name)).unwrap()
}

#[test]
fn gallery_page_rows_and_paginator() {
    // A saved page of the site (Gifts, trimmed to three rows).
    let html = fixture("gifts_p1.html");
    assert_eq!(parse::parse_pages(&html), Some(3));
    let rows = parse::parse_gallery(&html, (1, 1));
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].id, 16393);
    assert_eq!(rows[0].title, "Rein 19 Gift (Pentagon Fix)");
    assert_eq!(rows[0].path, "DEMO8/rein19_fix.zip");
    assert!(rows[0].url.starts_with("https://zxaaa.net/get.php?id=16393&f=DEMO8/rein19_fix.zip&ncr&t="), "{}", rows[0].url);
    assert_eq!((rows[0].year.as_str(), rows[0].author.as_str()), ("1997", "North Star Group"));
    assert_eq!(rows[0].city, "Kirovsk/Olenegorsk/Apatity");
    assert_eq!(rows[0].name(), "Rein 19 Gift (Pentagon Fix).zip");
    assert_eq!(rows[2].title, "HB48 (512k)");
    assert_eq!(rows[2].src, Some((1, 1)));
    // The made-up pages: `&amp;` in the links, the file percent-encoded.
    let rows = parse::parse_gallery(&gallery_page(1, 2, 2, &[(103, "Beta Gift", "GIFT/beta%20gift.zip", "2001", "ok")]), (1, 2));
    assert_eq!(rows[0].path, "GIFT/beta gift.zip");
    assert_eq!(rows[0].name(), "Beta Gift.zip");
    assert_eq!(rows[0].party, "Party 103");
}

#[test]
fn root_order_and_the_letters_of_a_gallery() {
    let Setup { _dirs, mut app, site, clock, .. } = setup();
    to_root(&mut app);
    assert_eq!(names(&app, Side::Left), ["..", "Demos", "Gifts", "Cracktros", "Groups", "Intros", "Discs"]);
    assert!(site.asked().is_empty());
    open(&mut app, "Gifts");
    assert_eq!(title(&app), "zxaaa.net/Gifts/");
    // Both pages (500 rows each on the real site) are read for the letters: `#`, digits, A..Z.
    assert_eq!(names(&app, Side::Left), ["..", "#", "0-9", "A", "B"]);
    assert_eq!(site.asked(), [format!("{BASE}/view_demos.php?t=1&vers=500"), format!("{BASE}/view_demos.php?np=2&t=1&vers=500")]);
    assert!(clock.waits().is_empty());
    open(&mut app, "A");
    assert_eq!(title(&app), "zxaaa.net/Gifts/A/");
    assert_eq!(names(&app, Side::Left), ["..", "Alpha Gift.zip"]);
    // The year is the info column.
    go(&mut app, "Alpha Gift.zip");
    let zxsn::panel::ItemKind::ZxArt(row) = &app.left.current().unwrap().kind else { panic!() };
    assert_eq!(row.info, "1997");
    app.handle(Action::Parent).unwrap();
    open(&mut app, "B");
    assert_eq!(names(&app, Side::Left), ["..", "Beta Gift.zip"]);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "#");
    assert_eq!(names(&app, Side::Left), ["..", "Привет Gift.zip"]);
    // Kept for the session: no more requests.
    assert_eq!(site.times(true).len(), 2);
    // Ctrl+R reads the pages again.
    app.handle(Action::Reread).unwrap();
    assert_eq!(site.times(true).len(), 4);
}

#[test]
fn gallery_info_lines() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Gifts");
    open(&mut app, "B");
    go(&mut app, "Beta Gift.zip");
    let item = app.left.current().unwrap().clone();
    let l = zxsn::zxart::info_lines(&app, &item);
    let has = |k: &str, v: &str| l.iter().any(|x| x.starts_with(k) && x.ends_with(v));
    assert!(has("Title:", "Beta Gift") && has("Year:", "2001") && has("Author:", "Author 103"), "{l:?}");
    assert!(has("Party:", "Party 103") && has("City:", "Moscow"), "{l:?}");
    assert!(has("File:", "beta gift.zip") && has("Address:", "zxaaa.net/GIFT/beta gift.zip"), "{l:?}");
}

#[test]
fn enter_asks_for_the_link_and_a_dead_one_reads_the_page_again() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Gifts");
    open(&mut app, "B");
    // A good link on the first try.
    open(&mut app, "Beta Gift.zip");
    assert_eq!(names(&app, Side::Left), ["..", "BETA.TXT"]);
    assert_eq!(site.count("get.php?id=103"), 1);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    // The first page's links are old (HTTP 403): its page is read again, the file asked for once more.
    open(&mut app, "A");
    open(&mut app, "Alpha Gift.zip");
    assert_eq!(names(&app, Side::Left), ["..", "ALPHA.TXT"]);
    let asked = site.asked();
    assert!(asked[asked.len() - 3].ends_with("&t=1&c=old") && asked[asked.len() - 2].ends_with("view_demos.php?t=1&vers=500") && asked[asked.len() - 1].ends_with("&t=1&c=new"), "{asked:?}");
    let pages = site.times(true);
    assert_eq!(pages.len(), 3);
    // The other row of that page uses the fresh link at once.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "0-9");
    open(&mut app, "2nd Gift.zip");
    assert_eq!(names(&app, Side::Left), ["..", "SECOND.TXT"]);
    assert_eq!(site.times(true).len(), 3);
}

#[test]
fn a_fresh_link_that_expires_in_its_turn_reads_the_page_once_more() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Gifts");
    open(&mut app, "A");
    open(&mut app, "Alpha Gift.zip");
    assert_eq!(names(&app, Side::Left), ["..", "ALPHA.TXT"]);
    assert_eq!(site.times(true).len(), 3);
    // An hour on, the fresh links have expired too; the page gives newer ones.
    let get = |id: u32, f: &str, c: &str| format!("{BASE}/get.php?id={id}&f={f}&ncr&t=1&c={c}");
    site.expired.lock().unwrap().insert(get(102, "DEMO8/second.zip", "new"));
    site.later.lock().unwrap().insert(
        format!("{BASE}/view_demos.php?t=1&vers=500"),
        gallery_page(1, 1, 2, &[(101, "Alpha Gift", "DEMO8/alpha.zip", "1997", "newer"), (102, "2nd Gift", "DEMO8/second.zip", "1998", "newer")]).into_bytes(),
    );
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "0-9");
    open(&mut app, "2nd Gift.zip");
    assert_eq!(names(&app, Side::Left), ["..", "SECOND.TXT"]);
    let asked = site.asked();
    assert!(asked[asked.len() - 3].ends_with("&t=1&c=new") && asked[asked.len() - 2].ends_with("view_demos.php?t=1&vers=500") && asked[asked.len() - 1].ends_with("&t=1&c=newer"), "{asked:?}");
}

#[test]
fn a_page_of_html_instead_of_the_file_reads_the_list_again() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Cracktros");
    assert_eq!(names(&app, Side::Left), ["..", "C"]);
    open(&mut app, "C");
    open(&mut app, "Crack One.zip");
    assert_eq!(names(&app, Side::Left), ["..", "ONE.TXT"]);
    assert_eq!(site.count("view_demos.php"), 2);
    assert_eq!(site.count("get.php?id=201"), 2);
}

#[test]
fn f5_copies_a_gallery_in_letter_folders() {
    let Setup { _dirs, mut app, out, site, clock, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    go(&mut app, "Gifts");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(_) = app.mode else { panic!("{:?}", app.mode) };
    // The pages were read for the question; nothing waits.
    assert!(clock.waits().is_empty());
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Done: copied 4 files"), "{r}");
    assert_eq!(fs::read(out.join("Gifts/B/Beta Gift.zip")).unwrap(), zip("BETA.TXT", "beta"));
    assert_eq!(fs::read(out.join("Gifts/A/Alpha Gift.zip")).unwrap(), zip("ALPHA.TXT", "alpha"));
    assert!(out.join("Gifts/0-9/2nd Gift.zip").is_file());
    assert!(out.join("Gifts/#/Привет Gift.zip").is_file());
    // The old links were refused: the first page was read again for the rest of them, once.
    assert_eq!(site.count("view_demos.php?t=1"), 2);
    // (Files come four at once: which old links were asked before the page came
    // depends on the threads, but none is asked twice.)
    assert!(site.count("get.php?id=102&f=DEMO8/second.zip&ncr&t=1&c=old") <= 1);
    assert!(site.count("get.php?id=101&f=DEMO8/alpha.zip&ncr&t=1&c=old") <= 1);
    // Again: all four there, nothing asked.
    let asked = site.asked().len();
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Done: copied 0 files, 4 there already"), "{r}");
    assert_eq!(site.asked().len(), asked);
    assert_eq!(app.progress.progress().tally, "Copied 0, there 4, failed 0");
    // One letter, by its folder.
    open(&mut app, "Gifts");
    go(&mut app, "B");
    fs::remove_dir_all(out.join("A")).ok();
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Done: copied 1 files"), "{r}");
    assert!(out.join("B/Beta Gift.zip").is_file());
}

#[test]
fn search_in_a_gallery() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Gifts");
    open(&mut app, "A");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "gift");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "zxaaa.net/Gifts/Search gift/");
    assert_eq!(names(&app, Side::Left), ["..", "Alpha Gift.zip", "2nd Gift.zip", "Beta Gift.zip", "Привет Gift.zip"]);
}

#[test]
fn a_copy_downloads_several_files_at_once() {
    let Setup { _dirs, mut app, out, site, .. } = setup_with(|c| Site { file_time: Duration::from_millis(150), ..site_with(c) });
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    go(&mut app, "Gifts");
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Done: copied 4 files"), "{r}");
    // Four files, asked by the threads together, not one after another.
    let most = site.most.load(std::sync::atomic::Ordering::SeqCst);
    assert!((2..=zxsn::zxart::zxaaa::THREADS).contains(&most), "{most}");
}

#[test]
fn a_group_of_year_pages_shows_and_copies_them_as_folders() {
    // Bis From Rush: its page links only to its years (`javascript:jumpto`).
    let Setup { _dirs, mut app, out, .. } = setup_with(|c| {
        let mut s = site_with(c);
        let put = |s: &mut Site, url: &str, body: Vec<u8>| {
            s.pages.insert(format!("{BASE}/{url}"), body);
        };
        let intra = INTRA.replace("</body>", r#"<a href="intbis.html"><img src="G/b.png" class="im" alt="Bis From Rush" /></a></body>"#);
        put(&mut s, "INTRA.html", intra.into_bytes());
        put(&mut s, "intbis.html", br#"<html><body><a href="javascript:gotoshow()">show</a>
            <a href="javascript:jumpto('intbis1998.html')"><b>[1998]</b></a> <a href="javascript:jumpto('intbis1999.html')"><b>[1999]</b></a></body></html>"#.to_vec());
        put(&mut s, "intbis1998.html", br#"<a href="INTRO/r1998.zip"><img src="INTRO/r.png" alt="BIS 1998 (1)"></a>"#.to_vec());
        put(&mut s, "intbis1999.html", br#"<a href="INTRO/r1999.zip"><img src="INTRO/r.png" alt="BIS 1999 (1)"></a>"#.to_vec());
        put(&mut s, "INTRO/r1998.zip", zip("R98.TXT", "98"));
        put(&mut s, "INTRO/r1999.zip", zip("R99.TXT", "99"));
        s
    });
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Intros");
    open(&mut app, "Bis From Rush");
    assert_eq!(names(&app, Side::Left), ["..", "1998", "1999"]);
    open(&mut app, "1998");
    assert_eq!(names(&app, Side::Left), ["..", "BIS 1998 (1).zip"]);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Bis From Rush");
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter).unwrap_err();
    assert!(r.starts_with("Done: copied 2 files"), "{r}");
    assert_eq!(fs::read(out.join("Bis From Rush/1998/BIS 1998 (1).zip")).unwrap(), zip("R98.TXT", "98"));
    assert!(out.join("Bis From Rush/1999/BIS 1999 (1).zip").is_file());
}
