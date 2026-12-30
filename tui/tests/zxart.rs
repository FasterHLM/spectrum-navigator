//! The zxart.ee panel against a fake site: the platforms, the catalogue
//! tree, letter folders, programs, releases and their files, F5, F3, Enter
//! on an image, the read-only refusals, errors and the progress window. No
//! network; two ignored tests ask the real site (run them by hand:
//! `cargo test -p zxsn --test zxart -- --ignored --nocapture`).

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{ItemKind, PanelSource, SortMode};
use zxsn::zxart::api::{self, prods_url, releases_url};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError};
use zxsn::zxart::{self, ZxArt};

/// The fake site: answers by URL, and what was asked.
#[derive(Default)]
struct Site {
    pages: HashMap<String, Vec<u8>>,
    asked: Mutex<Vec<String>>,
    /// Every request fails so (offline).
    down: Option<NetError>,
    /// A URL holding this hangs for 10 s (a dead connection).
    slow: Option<&'static str>,
    /// Every list from its start, whatever `start` asks (a server ignoring it).
    ignore_start: bool,
    /// The next requests that many fail with HTTP 500 (a server that hiccups).
    hiccups: Mutex<u32>,
    /// URLs holding one of these always fail with HTTP 500 (a broken record).
    broken: Vec<&'static str>,
}

impl Fetch for Site {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        self.asked.lock().unwrap().push(url.to_string());
        if let Some(e) = &self.down {
            return Err(e.clone());
        }
        {
            let mut h = self.hiccups.lock().unwrap();
            if *h > 0 {
                *h -= 1;
                return Err(NetError::Status(500));
            }
        }
        if self.broken.iter().any(|b| url.contains(b)) {
            return Err(NetError::Status(500));
        }
        if self.slow.is_some_and(|s| url.contains(s)) {
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
        let url = if self.ignore_start { regex_start(url) } else { url.to_string() };
        // A platform's list not given: the list without the platform (`;zxProdHardware=...` left out).
        let body = match self.pages.get(&url) {
            Some(b) => b.clone(),
            None => self.pages.get(&strip_hw(&url)).cloned().ok_or(NetError::Status(404))?,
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
    fn page(&mut self, url: String, json: &str) {
        self.pages.insert(url, json.as_bytes().to_vec());
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn count(&self, part: &str) -> usize {
        self.asked().iter().filter(|u| u.contains(part)).count()
    }
}

/// A TAP: a code header named `name` and its data block.
fn tap(name: &str, data: &[u8]) -> Vec<u8> {
    let block = |b: Vec<u8>| {
        let mut out = ((b.len() + 1) as u16).to_le_bytes().to_vec();
        let x = b.iter().fold(0u8, |a, c| a ^ c);
        out.extend(&b);
        out.push(x);
        out
    };
    let mut h = vec![0u8, 3];
    let mut n = name.as_bytes().to_vec();
    n.resize(10, b' ');
    h.extend(n);
    h.extend((data.len() as u16).to_le_bytes());
    h.extend(32768u16.to_le_bytes());
    h.extend(32768u16.to_le_bytes());
    let mut d = vec![0xFF];
    d.extend(data);
    let mut out = block(h);
    out.extend(block(d));
    out
}

const ZIP_URL: &str = "https://zxart.ee/releasefile/id:1000/Arkanoid.zip";
const TAP_URL: &str = "https://zxart.ee/releasefile/id:1001/game.tap";
const PAID_URL: &str = "https://zxart.ee/releasefile/id:1100/alien.zip";

struct Files {
    ark_tap: Vec<u8>,
    readme: Vec<u8>,
    inner: Vec<u8>,
    game_tap: Vec<u8>,
}

fn files() -> Files {
    Files { ark_tap: tap("ark", &[1, 2, 3, 4]), readme: b"hello".to_vec(), inner: b"inside".to_vec(), game_tap: tap("game", &[9; 10]) }
}

/// The catalogue under ZX Spectrum: Games (large: letter folders) and Demo
/// (small: its programs); Odd has none. In Games, `A` holds Arkanoid (two
/// releases: a zip with a loader's data, a folder and a zip in it, and a plain
/// TAP) and Alien (sold).
fn site() -> Site {
    let f = files();
    let mut s = Site::default();
    let zx = zxart::platform::filter(0).unwrap();
    count_page(&mut s, &zx, 1002);
    count_page(&mut s, &format!("zxProdCategory=10;{zx}"), 1000);
    count_page(&mut s, &format!("zxProdCategory=20;{zx}"), 2);
    count_page(&mut s, &format!("zxProdCategory=30;{zx}"), 0);
    s.page(
        api::categories_url(),
        r#"{"totalAmount":5,"responseData":{"zxProdCategory":[
            {"id":10,"title":"Games","categories":[11,12]},{"id":11,"title":"Action"},
            {"id":12,"title":"Puzzle"},{"id":20,"title":"Demo"},{"id":30,"title":"Odd","categories":"none"}]},
            "responseStatus":"success"}"#,
    );
    s.page(
        prods_url("zxProdCategory=10;zxProdFirstLetter=a", 0, 200, false),
        r#"{"totalAmount":2,"responseData":{"zxProd":[
            {"id":100,"title":"Arkanoid","year":1987,"legalStatus":"unknown","releasesIds":[1000,1001],
             "authorsInfo":[{"authorId":500,"roles":["code"]},{"authorId":501}],
             "categoriesString":"Games\/Action","description":"Bat &amp; ball.<br>Second line."},
            {"id":101,"title":"Alien","year":2022,"legalStatus":"insales","releasesIds":[1100]}]}}"#,
    );
    s.page(
        prods_url("zxProdCategory=20", 0, 200, false),
        r#"{"totalAmount":2,"responseData":{"zxProd":[{"id":200,"title":"Demo One"},{"id":201,"title":"Demo One"}]}}"#,
    );
    // Games (1000 programs) by title: symbols before the digits (the `#` folder),
    // other alphabets after `Z` (from the end).
    s.page(
        prods_url("zxProdCategory=10", 0, 200, false),
        r#"{"totalAmount":1000,"responseData":{"zxProd":[{"id":300,"title":"\"Q\" game"},{"id":301,"title":"1942"}]}}"#,
    );
    s.page(
        prods_url("zxProdCategory=10", 0, 200, true),
        r#"{"totalAmount":1000,"responseData":{"zxProd":[{"id":302,"title":"Яблоко"},{"id":303,"title":"Zork"}]}}"#,
    );
    s.page(
        releases_url(100, 0, 50),
        &format!(
            r#"{{"totalAmount":2,"responseData":{{"zxRelease":[
            {{"id":1000,"title":"Arkanoid","file":"{ZIP_URL}","fileName":"Arkanoid.zip","year":1987,
              "releaseFormat":["tap"],"hardwareRequired":["zx48","zx128"],"releaseType":"original","prodId":100,
              "releaseStructure":[{{"id":1,"parentId":0,"fileName":"Arkanoid%2Ezip","type":"zip","size":999,"items":[
                {{"id":2,"parentId":1,"fileName":"ark.tap","type":"tap","size":{},"items":[{{"id":3,"fileName":"data01","type":"file"}}]}},
                {{"id":4,"parentId":1,"fileName":"docs","type":"folder","items":[{{"id":5,"fileName":"readme.txt","type":"file","size":5}}]}},
                {{"id":6,"parentId":1,"fileName":"extra.zip","type":"zip","items":[{{"id":7,"fileName":"inner.txt","type":"file","size":6}}]}},
                {{"id":9,"parentId":1,"fileName":"data.bin","type":"file","size":4}}]}}]}},
            {{"id":1001,"title":"Arkanoid","version":"128","file":"{TAP_URL}","fileName":"game.tap","prodId":100,
              "releaseStructure":[{{"id":8,"parentId":0,"fileName":"game.tap","type":"tap","size":{}}}]}}]}}}}"#,
            f.ark_tap.len(),
            f.game_tap.len()
        ),
    );
    s.page(api::authors_url(&[500, 501]), r#"{"responseData":{"author":[{"id":500,"title":"Some Author"},{"id":501,"title":"Other"}]}}"#);
    s.page(
        releases_url(101, 0, 50),
        &format!(r#"{{"responseData":{{"zxRelease":[{{"id":1100,"title":"Alien","file":"{PAID_URL}","fileName":"alien.zip","prodId":101}}]}}}}"#),
    );
    s.page(
        prods_url("zxProdSearch=ark%20n", 0, 200, false),
        r#"{"totalAmount":1,"responseData":{"zxProd":[{"id":100,"title":"Arkanoid","year":1987,"releasesIds":[1000,1001]}]}}"#,
    );
    let inner = common::zip_stored(&[("inner.txt", &f.inner)]);
    let zip = common::zip_stored(&[("ark.tap", &f.ark_tap), ("docs/", b""), ("docs/readme.txt", &f.readme), ("extra.zip", &inner), ("data.bin", b"DATA")]);
    s.pages.insert(ZIP_URL.into(), zip);
    s.pages.insert(TAP_URL.into(), f.game_tap.clone());
    s.pages.insert(PAID_URL.into(), common::zip_stored(&[("alien.tap", b"x")]));
    s
}

struct Setup {
    _dirs: tempfile::TempDir,
    home: PathBuf,
    out: PathBuf,
    app: App,
    site: Arc<Site>,
}

fn setup_with(site: Site) -> Setup {
    let dirs = tempfile::tempdir().unwrap();
    let home = dirs.path().join("home");
    let out = dirs.path().join("out");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&out).unwrap();
    let mut app = App::new(home.clone(), out.clone()).unwrap();
    app.set_drives(Vec::new());
    let site = Arc::new(site);
    app.zxart = ZxArt::with(site.clone(), FileCache::new(dirs.path().join("cache"), 1 << 20));
    app.left.sort = SortMode::Unsorted;
    app.right.sort = SortMode::Unsorted;
    Setup { _dirs: dirs, home, out, app, site }
}

fn setup() -> Setup {
    setup_with(site())
}

fn names(app: &App, side: Side) -> Vec<String> {
    app.panel(side).items.iter().map(|i| i.name.clone()).collect()
}

/// The screen as drawn at 80x25, line by line.
fn screen(app: &App) -> Vec<String> {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let b = t.backend().buffer();
    (0..25).map(|y| (0..80).map(|x| b[(x, y)].symbol().to_string()).collect()).collect()
}

fn title(app: &App) -> String {
    zxsn::layout::title(&app.left.source)
}

/// The left panel on row `name` and Enter.
fn open(app: &mut App, name: &str) {
    go(app, name);
    app.handle(Action::Enter).unwrap();
}

fn go(app: &mut App, name: &str) {
    let i = app.left.items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", names(app, Side::Left)));
    app.left.move_to(i);
}

/// The catalogue's root on the left panel, through the drive menu.
fn to_root(app: &mut App) {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    // Before it: TOSEC, ZXDB, zxaaa.net, vtrd.in; zxart.ee is the one before them.
    for _ in 0..4 {
        app.handle(Action::Up).unwrap();
    }
    // A failure is in the status line (`last_error`).
    let _ = app.handle(Action::Enter);
    assert_eq!(app.mode, Mode::Normal);
}

/// The program folder of Arkanoid.
const ARK: &str = "Arkanoid (1987)(Some Author, Other)";

/// The ZX Spectrum platform.
fn to_zx(app: &mut App) {
    to_root(app);
    open(app, "ZX Spectrum");
}

/// Down to the release folder `Arkanoid` (the zip: a loader's data in it, so kept whole).
fn to_release(app: &mut App) {
    to_zx(app);
    open(app, "Games");
    open(app, "A");
    open(app, ARK);
    open(app, "Arkanoid");
}

#[test]
fn drive_menu_opens_the_platforms_and_letter_folders() {
    let Setup { _dirs, mut app, home, site, .. } = setup();
    // The drive menu ends with the catalogues: zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC, sinclairql.net.
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(
        m.rows[m.rows.len() - 6..],
        [zxsn::drives::Row::ZxArt, zxsn::drives::Row::Vtrd, zxsn::drives::Row::Zxaaa, zxsn::drives::Row::Zxdb, zxsn::drives::Row::Tosec, zxsn::drives::Row::QlDist]
    );
    app.handle(Action::Cancel).unwrap();
    to_root(&mut app);
    assert_eq!(title(&app), "zxart.ee/");
    // The root: the platforms only; nothing asked yet.
    let n = names(&app, Side::Left);
    assert_eq!(n.len(), 1 + zxart::platform::PLATFORMS.len());
    assert_eq!(&n[..4], ["..", "ZX Spectrum", "ZX Spectrum Next", "SAM Coupé"]);
    assert_eq!(n.last().unwrap(), "Sprinter");
    assert!(site.asked().is_empty(), "{:?}", site.asked());
    open(&mut app, "ZX Spectrum");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/");
    // Its top categories with programs (no sub-categories; Odd has none).
    assert_eq!(names(&app, Side::Left), ["..", "Games", "Demo"]);
    // A large category: the letter folders.
    open(&mut app, "Games");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/Games/");
    let n = names(&app, Side::Left);
    assert_eq!(&n[..4], ["..", "#", "0-9", "A"]);
    assert_eq!((n.len(), n.last().unwrap().as_str()), (29, "Z"));
    open(&mut app, "A");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/Games/A/");
    assert_eq!(names(&app, Side::Left), ["..", ARK, "Alien (2022)(-)"]);
    // `..` goes up, the cursor on the folder left; at the top back to the PC folder.
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "A");
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "Games");
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "ZX Spectrum");
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { dir } if *dir == home));
    // Each answer was asked once: going back is from memory.
    assert_eq!(site.count("zxProdCategory/export"), 1);
    assert_eq!(site.count("zxProdFirstLetter=a"), 1);
    // A small category: the letters it has, then its programs (a repeated name numbered).
    to_zx(&mut app);
    open(&mut app, "Demo");
    assert_eq!(names(&app, Side::Left), ["..", "D"]);
    open(&mut app, "D");
    assert_eq!(names(&app, Side::Left), ["..", "Demo One (19xx)(-)", "Demo One (19xx)(-) [2]"]);
}

#[test]
fn other_folder_takes_both_ends_of_the_title_order() {
    let Setup { _dirs, mut app, .. } = setup();
    to_zx(&mut app);
    open(&mut app, "Games");
    open(&mut app, "#");
    assert_eq!(names(&app, Side::Left), ["..", "Q game (19xx)(-)", "Яблоко (19xx)(-)"]);
}

#[test]
fn programs_releases_and_files() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_zx(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    open(&mut app, ARK);
    assert_eq!(title(&app), format!("zxart.ee/ZX Spectrum/Games/A/{ARK}/"));
    // The zip has a loader's data: a folder of its own; the plain TAP a dump name.
    assert_eq!(names(&app, Side::Left), ["..", "Arkanoid", "128.tap"]);
    let ItemKind::ZxArt(row) = &app.left.items[2].kind else { panic!() };
    assert_eq!(row.size(), Some(files().game_tap.len() as u64));
    // Drawn: the title with the path.
    let s = screen(&app);
    assert!(s[0].contains("(1987)(Some Author, Other)/ "), "{}", s[0]);
    assert!(s.iter().any(|l| l.starts_with("║Arkanoid") && l.contains("SUB-DIR║")), "{s:#?}");
    // The info panel of the program (`..`): authors by name, the description as text.
    app.left.move_to(0);
    let item = app.left.current().unwrap().clone();
    let info = zxart::info_lines(&app, &item);
    assert!(info.contains(&"Authors: Some Author, Other".to_string()), "{info:?}");
    assert!(info.contains(&"Bat & ball.".to_string()), "{info:?}");
    assert!(info.contains(&"Second line.".to_string()), "{info:?}");
    // The release kept whole: its folders (a zip in it too), then its files; nothing downloaded.
    open(&mut app, "Arkanoid");
    assert_eq!(names(&app, Side::Left), ["..", "docs", "extra.zip", "ark.tap", "data.bin"]);
    let ItemKind::ZxArt(row) = &app.left.items[3].kind else { panic!() };
    assert_eq!(row.size(), Some(files().ark_tap.len() as u64));
    open(&mut app, "docs");
    assert_eq!(title(&app), format!("zxart.ee/ZX Spectrum/Games/A/{ARK}/Arkanoid/docs/"));
    assert_eq!(names(&app, Side::Left), ["..", "readme.txt"]);
    assert_eq!(site.count("releasefile"), 0);
}

#[test]
fn f5_downloads_once_and_copies_files_and_folders() {
    let Setup { _dirs, mut app, out, site, .. } = setup();
    let f = files();
    to_release(&mut app);
    // One file.
    go(&mut app, "ark.tap");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("ark.tap")).unwrap(), f.ark_tap);
    assert_eq!(site.count("releasefile"), 1);
    // A file inside the zip in the zip, from its folder.
    open(&mut app, "extra.zip");
    go(&mut app, "inner.txt");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("inner.txt")).unwrap(), f.inner);
    assert_eq!(site.count("releasefile"), 1, "the release file is kept");
    // A whole release folder: a folder of its name with everything in it, names as they are.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Arkanoid");
    app.handle(Action::Copy).unwrap();
    let rel = out.join("Arkanoid");
    assert_eq!(fs::read(rel.join("ark.tap")).unwrap(), f.ark_tap);
    assert_eq!(fs::read(rel.join("data.bin")).unwrap(), b"DATA");
    assert_eq!(fs::read(rel.join("docs").join("readme.txt")).unwrap(), f.readme);
    assert_eq!(fs::read(rel.join("extra.zip").join("inner.txt")).unwrap(), f.inner);
    // The right panel shows it, the cursor on it.
    assert_eq!(app.right.current().unwrap().name, "Arkanoid");
    // A whole program (marked in the letter folder): the folder as the panel shows it.
    app.handle(Action::Parent).unwrap();
    go(&mut app, ARK);
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Copy).unwrap();
    assert!(app.left.marked.is_empty(), "marks go after the copy");
    let prog = out.join(ARK);
    assert_eq!(fs::read(prog.join("Arkanoid").join("docs").join("readme.txt")).unwrap(), f.readme);
    assert_eq!(fs::read(prog.join("128.tap")).unwrap(), f.game_tap);
    assert_eq!(site.count("releasefile"), 2, "each release once");
}

#[test]
fn f5_into_an_image_copies_the_files() {
    let Setup { _dirs, mut app, out, .. } = setup();
    let f = files();
    // The right panel: a TAP image.
    fs::write(out.join("t.tap"), tap("first", &[0; 3])).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    let i = app.right.items.iter().position(|i| i.name == "t.tap").unwrap();
    app.right.move_to(i);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Image { .. }));
    app.handle(Action::Tab).unwrap();
    to_release(&mut app);
    go(&mut app, "ark.tap");
    app.handle(Action::Copy).unwrap();
    let rows = names(&app, Side::Right);
    assert!(rows.iter().any(|n| n.starts_with("ark")), "{rows:?}");
    assert!(fs::read(out.join("t.tap")).unwrap().len() > f.ark_tap.len());
}

#[test]
fn paid_and_fileless_releases_are_refused_without_a_request() {
    let Setup { _dirs, mut app, site, out, .. } = setup();
    to_zx(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    go(&mut app, "Alien (2022)(-)");
    let e = app.handle(Action::Copy).unwrap_err();
    assert!(e.starts_with("Paid release"), "{e}");
    app.handle(Action::Cancel).unwrap(); // closes the error window
    // Its folder is empty: a sold release is not offered.
    open(&mut app, "Alien (2022)(-)");
    assert_eq!(names(&app, Side::Left), [".."]);
    assert_eq!(site.count("releasefile"), 0);
    assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    while title(&app) != "zxart.ee/ZX Spectrum/" {
        app.handle(Action::Parent).unwrap();
    }
    go(&mut app, "Demo");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)), "a category is copied whole after a question");
}

#[test]
fn the_panel_is_read_only() {
    let Setup { _dirs, mut app, .. } = setup();
    to_release(&mut app);
    go(&mut app, "ark.tap");
    for a in [Action::Delete, Action::Move, Action::RenameOnly, Action::Compact, Action::Label, Action::NewImage] {
        assert_eq!(app.handle(a).unwrap_err(), zxart::READ_ONLY, "{a:?}");
    }
    // Into the catalogue from the PC panel.
    app.handle(Action::Tab).unwrap();
    fs::write(app.right.pc_dir().join("x.txt"), b"x").unwrap();
    app.handle(Action::Reread).unwrap();
    let i = app.right.items.iter().position(|i| i.name == "x.txt").unwrap();
    app.right.move_to(i);
    assert_eq!(app.handle(Action::Copy).unwrap_err(), zxart::READ_ONLY);
}

#[test]
fn f3_views_and_enter_opens_an_image_from_the_cache() {
    let Setup { _dirs, mut app, home, .. } = setup();
    to_release(&mut app);
    open(&mut app, "docs");
    go(&mut app, "readme.txt");
    app.handle(Action::View).unwrap();
    let Mode::Viewer(v) = &app.mode else { panic!("{:?}", app.mode) };
    assert_eq!(v.data(), b"hello");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Parent).unwrap();
    // Enter on a TAP: the image, then `<<` back to the release.
    open(&mut app, "ark.tap");
    assert!(matches!(&app.left.source, PanelSource::Image { .. }), "{}", title(&app));
    assert_eq!(app.left.pc_dir(), home, "saved as the folder before the catalogue");
    app.capture_setup();
    assert_eq!(app.cfg.setup.left.dir, Some(home.clone()));
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), format!("zxart.ee/ZX Spectrum/Games/A/{ARK}/Arkanoid/"));
    assert_eq!(app.left.current().unwrap().name, "ark.tap");
    // Enter on a text file does nothing.
    open(&mut app, "docs");
    open(&mut app, "readme.txt");
    assert_eq!(title(&app), format!("zxart.ee/ZX Spectrum/Games/A/{ARK}/Arkanoid/docs/"));
    // The setup saves the PC folder, not the catalogue.
    app.capture_setup();
    assert_eq!(app.cfg.setup.left.dir, Some(home));
}

#[test]
fn search_by_title() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    app.handle(Action::Find).unwrap();
    for c in "ark n".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "zxart.ee/Search ark n/");
    // At the root: the whole site.
    assert_eq!(names(&app, Side::Left), ["..", "Arkanoid (1987)(-)"]);
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "zxart.ee/");
}

#[test]
fn errors_leave_the_panel_as_it_was() {
    let down = Site { down: Some(NetError::Other("offline".into())), ..Site::default() };
    let Setup { _dirs, mut app, .. } = setup_with(down);
    // The root needs no request; its folders do.
    to_root(&mut app);
    assert_eq!(app.last_error, None);
    go(&mut app, "ATM");
    assert!(app.handle(Action::Enter).unwrap_err().contains("offline"));
    app.handle(Action::Cancel).unwrap(); // closes the error window
    assert_eq!(title(&app), "zxart.ee/");
    // A folder the site does not know (HTTP 404) and an answer that is not JSON.
    let mut s = site();
    s.page(prods_url("zxProdCategory=20", 0, 200, false), "<html>busy</html>");
    let Setup { _dirs, mut app, .. } = setup_with(s);
    to_zx(&mut app);
    go(&mut app, "Demo");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("not JSON"), "{e}");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/");
    app.handle(Action::Cancel).unwrap(); // closes the error window
    open(&mut app, "Games");
    go(&mut app, "B");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("404"), "{e}");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/Games/");
}

#[test]
fn ctrl_r_asks_again() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_zx(&mut app);
    open(&mut app, "Demo");
    open(&mut app, "D");
    go(&mut app, "Demo One (19xx)(-) [2]");
    app.handle(Action::Reread).unwrap();
    assert_eq!(site.count("limit:200/order:title,asc/filter:zxProdCategory=20;"), 2, "{:?}", site.asked());
    assert_eq!(app.left.current().unwrap().name, "Demo One (19xx)(-) [2]");
}

#[test]
fn release_structure_nested_or_flat() {
    let v: serde_json::Value = serde_json::from_str(
        r#"[{"id":1,"parentId":0,"fileName":"a%20b.zip","type":"zip","size":10},
            {"id":2,"parentId":1,"fileName":"dir","type":"folder"},
            {"id":3,"parentId":2,"fileName":"f.trd","type":"trd","size":"7"},
            {"id":4,"parentId":1,"fileName":"g.tap","type":"tap"}]"#,
    )
    .unwrap();
    let t = api::tree(v.as_array().unwrap());
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].name, "a b.zip");
    let mut kids: Vec<&str> = t[0].children.iter().map(|n| n.name.as_str()).collect();
    kids.sort();
    assert_eq!(kids, ["dir", "g.tap"]);
    let dir = t[0].children.iter().find(|n| n.name == "dir").unwrap();
    assert!(dir.is_folder());
    assert_eq!((dir.children[0].name.as_str(), dir.children[0].size), ("f.trd", 7));
    // A loop of parents and junk stay as they are.
    let v: serde_json::Value = serde_json::from_str(r#"[{"id":1,"parentId":2},{"id":2,"parentId":1},5,null]"#).unwrap();
    assert_eq!(api::tree(v.as_array().unwrap()).len(), 1, "one loop: one top");
}

/// The real site, a few small requests: the categories, one page of a
/// category, the releases of its first program. By hand only.
#[test]
#[ignore]
fn live_site() {
    let dirs = tempfile::tempdir().unwrap();
    let home = dirs.path().to_path_buf();
    let mut app = App::new(home.clone(), home.clone()).unwrap();
    app.set_drives(Vec::new());
    app.zxart = ZxArt::with(Arc::new(zxart::net::Http::new()), FileCache::new(dirs.path().join("cache"), 1 << 24));
    to_zx(&mut app);
    assert_eq!(app.last_error, None);
    let n = names(&app, Side::Left);
    assert!(n.contains(&"Games".to_string()), "{n:?}");
    // Games is large: letter folders; `Q` is small enough for one page.
    open(&mut app, "Games");
    open(&mut app, "Q");
    assert_eq!(app.last_error, None);
    assert!(app.left.items.len() > 2, "{:?}", names(&app, Side::Left));
    app.left.move_to(1);
    app.handle(Action::Enter).unwrap();
    println!("{}: {:?}", title(&app), names(&app, Side::Left));
    assert!(matches!(app.left.source, PanelSource::ZxArt { .. }));
    // F5 on the first release with a file: one small download, unpacked into the PC folder.
    let mut r = Err(String::new());
    for i in 1..app.left.items.len().min(4) {
        app.left.move_to(i);
        r = app.handle(Action::Copy);
        if r.is_ok() {
            break;
        }
    }
    let got: Vec<String> = fs::read_dir(&home).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    println!("F5: {r:?}, {got:?}");
    assert!(got.iter().any(|n| n != "cache"), "{got:?}");
}

#[test]
fn esc_cancels_a_request_at_once() {
    use std::time::{Duration, Instant};
    let mut s = site();
    s.slow = Some("zxProdCategory=20");
    let Setup { _dirs, mut app, .. } = setup_with(s);
    to_zx(&mut app);
    go(&mut app, "Demo");
    assert!(app.may_be_long(Action::Enter), "the panel's commands run as long operations");
    let job = zxsn::progress::Job::start_after(&mut app, Duration::ZERO, |app| {
        if let Err(e) = app.handle(Action::Enter) {
            app.last_error = Some(e);
        }
    });
    let mut job = job.expect("still loading");
    let t = Instant::now();
    while !job.progress().started && t.elapsed() < Duration::from_secs(5) {
        std::thread::yield_now();
    }
    let area = ratatui::layout::Rect::new(0, 0, 80, 25);
    let mut b = ratatui::buffer::Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + zxsn::progress::SHOW_AFTER);
    let shown: String = b.content().iter().map(|c| c.symbol()).collect();
    assert!(shown.contains("Loading"), "{shown}");
    job.key(Action::Cancel);
    assert!(job.asking());
    let t = Instant::now();
    job.key(Action::Enter);
    assert!(job.finish(&mut app, Duration::from_secs(3)));
    assert!(t.elapsed() < Duration::from_secs(3));
    assert_eq!(app.last_error.as_deref(), Some("Cancelled"));
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/");
}

/// `url` without its `;zxProdHardware=...` filter.
fn strip_hw(url: &str) -> String {
    match url.find(";zxProdHardware=") {
        Some(i) => {
            let rest = &url[i + 1..];
            let end = rest.find(['/', ';']).unwrap_or(rest.len());
            format!("{}{}", &url[..i], &rest[end..])
        }
        None => url.to_string(),
    }
}

/// `url` with its `start:N` as `start:0`.
fn regex_start(url: &str) -> String {
    match url.find("/start:") {
        Some(i) => {
            let rest = &url[i + 7..];
            let end = rest.find('/').unwrap_or(rest.len());
            format!("{}/start:0{}", &url[..i], &rest[end..])
        }
        None => url.to_string(),
    }
}

#[test]
fn a_server_ignoring_start_ends_the_paging_and_says_so() {
    let mut s = site();
    s.ignore_start = true;
    s.page(
        prods_url("zxProdSearch=many", 0, 200, false),
        r#"{"totalAmount":1000,"responseData":{"zxProd":[{"id":900,"title":"One"},{"id":901,"title":"Two"}]}}"#,
    );
    let Setup { _dirs, mut app, site, .. } = setup_with(s);
    to_root(&mut app);
    app.handle(Action::Find).unwrap();
    for c in "many".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Showing 2 of 1000");
    assert_eq!(names(&app, Side::Left), ["..", "One (19xx)(-)", "Two (19xx)(-)"]);
    // The first page, and one more that brought nothing new.
    assert_eq!(site.count("zxProdSearch=many"), 2);
}

#[test]
fn answers_over_the_limit_are_refused() {
    let mut s = site();
    let big = format!(r#"{{"responseData":{{"zxProd":[]}},"pad":"{}"}}"#, "x".repeat(16 << 20));
    s.pages.insert(prods_url("zxProdCategory=20", 0, 200, false), big.into_bytes());
    let Setup { _dirs, mut app, .. } = setup_with(s);
    to_zx(&mut app);
    go(&mut app, "Demo");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Too large"), "{e}");
    assert_eq!(title(&app), "zxart.ee/ZX Spectrum/");
}

#[test]
fn f5_into_an_sd_image_keeps_the_folders() {
    let Setup { _dirs, mut app, out, .. } = setup();
    let img = out.join("card.img");
    zxsn_core::sd::create_image(&img, 32).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    let i = app.right.items.iter().position(|i| i.name == "card.img").unwrap();
    app.right.move_to(i);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Sd { .. }));
    app.handle(Action::Tab).unwrap();
    to_release(&mut app);
    go(&mut app, "docs");
    app.handle(Action::Copy).unwrap();
    let list = zxsn_core::sd::list(&img, "docs/").unwrap();
    assert_eq!(list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["readme.txt"]);
    // The staging folder is gone afterwards.
    let stage = app.zxart.cache.stage();
    assert!(!stage.exists(), "{}", stage.display());
}

#[test]
fn files_dropped_on_the_catalogue_are_refused() {
    let Setup { _dirs, mut app, home, .. } = setup();
    fs::write(home.join("x.tap"), tap("x", &[1])).unwrap();
    to_root(&mut app);
    let e = app.drop_files(vec![home.join("x.tap")], None).unwrap_err();
    assert_eq!(e, zxart::READ_ONLY);
}

#[test]
fn an_image_from_the_cache_is_read_only_and_opened_once() {
    let Setup { _dirs, mut app, home, site, .. } = setup();
    fs::write(home.join("x.tap"), tap("x", &[1])).unwrap();
    to_release(&mut app);
    // A text file: not downloaded for Enter.
    open(&mut app, "docs");
    open(&mut app, "readme.txt");
    assert_eq!(site.count("releasefile"), 0);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "ark.tap");
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    assert_eq!(site.count("releasefile"), 1);
    // Changes are refused, F5 into it too (a drop as well); the key bar has no F8.
    app.left.move_to(1);
    for a in [Action::Delete, Action::RenameOnly, Action::Label, Action::EditParams, Action::Compact] {
        assert_eq!(app.handle(a).unwrap_err(), zxart::CACHE_COPY, "{a:?}");
    }
    assert_eq!(app.drop_files(vec![home.join("x.tap")], None).unwrap_err(), zxart::CACHE_COPY);
    app.handle(Action::Tab).unwrap();
    let labels = zxsn::keybar::panel_labels(&app.cfg, &app.left, zxsn::app::Mods::None);
    assert_eq!(labels[7], None, "F8 blank in the cache copy");
    app.handle(Action::Tab).unwrap();
    // F5 out of it works as from any image.
    app.left.move_to(1);
    app.handle(Action::Copy).unwrap();
    // `<<` and Enter again: the same copy, nothing downloaded again.
    let PanelSource::Image { loc, .. } = &app.left.source else { panic!() };
    let first = loc.display();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "ark.tap");
    let PanelSource::Image { loc, .. } = &app.left.source else { panic!() };
    assert_eq!(loc.display(), first);
    assert_eq!(site.count("releasefile"), 1);
    // The open copy is never evicted (the cache is 1 MB in these tests).
    zxart::sync(&mut app);
    let big = vec![0u8; 900 << 10];
    app.zxart.cache.put_keeping("dl/77/big.bin", &big, &app.zxart.in_use.clone()).unwrap();
    app.zxart.cache.put_keeping("dl/78/big.bin", &big, &app.zxart.in_use.clone()).unwrap();
    assert!(std::path::Path::new(&first).is_file(), "{first}");
}

// ------------------------------------------------------------ platforms

const SAM: &str = "zxProdHardware=samcoupe";
const ATM: &str = "zxProdHardware=atm,atm2";

fn count_page(s: &mut Site, filter: &str, n: u64) {
    s.page(prods_url(filter, 0, 1, false), &format!(r#"{{"totalAmount":{n},"responseData":{{"zxProd":[]}}}}"#));
}

/// The fake site with the platform answers: SAM Coupé has two games
/// (Arkanoid of a group, `bomb` of no one), ATM 1500 games and 3 demos.
fn plat_site() -> Site {
    let mut s = site();
    count_page(&mut s, SAM, 2);
    count_page(&mut s, &format!("zxProdCategory=10;{SAM}"), 2);
    count_page(&mut s, &format!("zxProdCategory=20;{SAM}"), 0);
    count_page(&mut s, &format!("zxProdCategory=30;{SAM}"), 0);
    s.page(
        prods_url(&format!("zxProdCategory=10;{SAM}"), 0, 200, false),
        r#"{"totalAmount":2,"responseData":{"zxProd":[
            {"id":100,"title":"Arkanoid","year":1987,"language":["en"],"groupsIds":[600],"publishersIds":[601],"releasesIds":[1000,1001]},
            {"id":110,"title":"bomb"}]}}"#,
    );
    s.page(api::names_url("group", &[600]), r#"{"responseData":{"group":[{"id":600,"title":"Ark Group"}]}}"#);
    // The crack's publisher is a group alias: asked as a group first.
    s.page(api::names_url("groupAlias", &[700]), r#"{"responseData":{"groupAlias":[{"id":700,"title":"Cracker"}]}}"#);
    let rel = String::from_utf8(s.pages[&releases_url(100, 0, 50)].clone()).unwrap();
    let rel = rel.replace(r#""version":"128","#, r#""version":"128","releaseType":"crack","publishersIds":[700],"#);
    s.page(releases_url(100, 0, 50), &rel);
    s.page(
        prods_url(&format!("zxProdSearch=ark;{SAM}"), 0, 200, false),
        r#"{"totalAmount":1,"responseData":{"zxProd":[{"id":100,"title":"Arkanoid","year":1987,"language":["en"],"groupsIds":[600],"releasesIds":[1000,1001]}]}}"#,
    );
    count_page(&mut s, ATM, 1503);
    count_page(&mut s, &format!("zxProdCategory=10;{ATM}"), 1500);
    count_page(&mut s, &format!("zxProdCategory=20;{ATM}"), 3);
    count_page(&mut s, &format!("zxProdCategory=30;{ATM}"), 0);
    s.page(prods_url(&format!("zxProdCategory=10;{ATM}"), 0, 200, false), r#"{"totalAmount":1500,"responseData":{"zxProd":[{"id":1,"title":"A0"}]}}"#);
    // Letter A: 450 programs, three pages.
    for start in [0u64, 200, 400] {
        let items: Vec<String> = (start..(start + 200).min(450)).map(|i| format!(r#"{{"id":{},"title":"A{i:03}"}}"#, 5000 + i)).collect();
        s.page(
            prods_url(&format!("zxProdCategory=10;{ATM};zxProdFirstLetter=a"), start, 200, false),
            &format!(r#"{{"totalAmount":450,"responseData":{{"zxProd":[{}]}}}}"#, items.join(",")),
        );
    }
    s
}

fn info(app: &App, name: &str) -> String {
    let i = app.left.items.iter().position(|i| i.name == name).unwrap();
    let ItemKind::ZxArt(row) = &app.left.items[i].kind else { panic!() };
    row.info.clone()
}

#[test]
fn a_platform_shows_its_categories_letters_and_programs_as_the_dump() {
    let Setup { _dirs, mut app, out, site, .. } = setup_with(plat_site());
    let f = files();
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    assert_eq!(title(&app), "zxart.ee/SAM Coup\u{e9}/");
    // Only the categories with programs for it, with their counts; no sub-categories.
    assert_eq!(names(&app, Side::Left), ["..", "Games"]);
    assert_eq!(info(&app, "Games"), "2");
    open(&mut app, "Games");
    assert_eq!(title(&app), "zxart.ee/SAM Coup\u{e9}/Games/");
    // A small category: only the letters it has.
    assert_eq!(names(&app, Side::Left), ["..", "A", "B"]);
    assert_eq!(info(&app, "B"), "1");
    open(&mut app, "B");
    assert_eq!(names(&app, Side::Left), ["..", "bomb (19xx)(-)"]);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "A");
    assert_eq!(names(&app, Side::Left), ["..", "Arkanoid (1987)(Ark Group)"]);
    // The program: the program files of both releases, flattened, under the
    // dump's names (texts left out, as there).
    open(&mut app, "Arkanoid (1987)(Ark Group)");
    assert_eq!(title(&app), "zxart.ee/SAM Coup\u{e9}/Games/A/Arkanoid (1987)(Ark Group)/");
    assert_eq!(names(&app, Side::Left), ["..", "(EN)(48K)", "128(EN)[h Cracker].tap"]);
    assert_eq!(site.count("releasefile"), 0);
    open(&mut app, "(EN)(48K)");
    assert_eq!(names(&app, Side::Left), ["..", "docs", "extra.zip", "ark.tap", "data.bin"]);
    app.handle(Action::Parent).unwrap();
    // F5 of the program folder: the same folder on the PC.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Arkanoid (1987)(Ark Group)");
    app.handle(Action::Copy).unwrap();
    let dir = out.join("Arkanoid (1987)(Ark Group)");
    assert_eq!(fs::read(dir.join("(EN)(48K)").join("ark.tap")).unwrap(), f.ark_tap);
    assert_eq!(fs::read(dir.join("128(EN)[h Cracker].tap")).unwrap(), f.game_tap);
    assert_eq!(fs::read(dir.join("(EN)(48K)").join("extra.zip").join("inner.txt")).unwrap(), f.inner);
    // Back at the root the platform shows its count; all from memory.
    while title(&app) != "zxart.ee/" {
        app.handle(Action::Parent).unwrap();
    }
    assert_eq!(info(&app, "SAM Coup\u{e9}"), "2");
    assert_eq!(site.count(&format!("limit:1/order:title,asc/filter:zxProdCategory=10;{SAM}")), 1);
    assert_eq!(site.count("zxProdHardware=atm"), 0, "other platforms are not asked");
}

#[test]
fn a_platform_of_several_codes_and_a_large_category() {
    let Setup { _dirs, mut app, site, .. } = setup_with(plat_site());
    to_root(&mut app);
    open(&mut app, "ATM");
    assert_eq!(names(&app, Side::Left), ["..", "Games", "Demo"]);
    assert_eq!((info(&app, "Games"), info(&app, "Demo")), ("1,500".to_string(), "3".to_string()));
    // One request for all the codes (OR on the site).
    assert!(site.asked().iter().all(|u| !u.contains("zxProdHardware=atm;") && !u.contains("zxProdHardware=atm2")));
    open(&mut app, "Games");
    let n = names(&app, Side::Left);
    assert_eq!((n.len(), n[1].as_str(), n[2].as_str(), n[28].as_str()), (29, "#", "0-9", "Z"));
    // A letter of 450 programs: three pages, the window counting them.
    let log = Arc::new(Mutex::new(Vec::new()));
    let l = log.clone();
    app.progress.watch(move |p| {
        l.lock().unwrap().push((p.unit, p.file_no, p.files, p.completed));
        false
    });
    open(&mut app, "A");
    assert_eq!(app.left.items.len(), 451);
    assert_eq!(app.left.items[1].name, "A000 (19xx)(-)");
    let p = app.progress.progress();
    assert_eq!((p.unit, p.file_no, p.files, p.completed), ("Pages", 3, 3, 3));
    let log = log.lock().unwrap();
    let done: Vec<usize> = log.iter().filter(|e| e.0 == "Pages" && e.2 == 3).map(|e| e.3).collect();
    assert!(done.contains(&1) && done.contains(&2), "{log:?}");
    assert!(done.windows(2).all(|w| w[0] <= w[1]), "{log:?}");
    let now = std::time::Instant::now();
    assert!(p.lines(now, 60).iter().any(|s| s.starts_with("Pages 3 of 3")), "{:?}", p.lines(now, 60));
}

#[test]
fn search_in_a_platform_searches_it_only() {
    let Setup { _dirs, mut app, site, .. } = setup_with(plat_site());
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    app.handle(Action::Find).unwrap();
    for c in "ark".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "zxart.ee/SAM Coup\u{e9}/Search ark/");
    assert_eq!(names(&app, Side::Left), ["..", "Arkanoid (1987)(Ark Group)"]);
    assert_eq!(site.count(&format!("zxProdSearch=ark;{SAM}")), 1);
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "zxart.ee/SAM Coup\u{e9}/");
}

#[test]
fn a_download_of_unknown_length_shows_the_bytes() {
    let mut p = zxsn::progress::Progress::new(std::time::Instant::now());
    p.start("Download", "zxart.ee", "", 1, 0);
    p.file("x.zip", 0);
    p.advance(5000);
    let lines = p.lines(p.begun, 60);
    assert!(lines.iter().any(|l| l == "Received 5,000 bytes"), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("0%")), "{lines:?}");
}

/// The real site through a counter of requests.
struct Counted {
    http: zxart::net::Http,
    asked: Mutex<Vec<String>>,
}

impl Fetch for Counted {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        self.asked.lock().unwrap().push(url.to_string());
        self.http.get(url, max, seen)
    }
}

/// The platforms on the real site, the requests of each step printed, and a
/// few folders printed to compare with the dump. By hand only.
#[test]
#[ignore]
fn live_platforms() {
    let dirs = tempfile::tempdir().unwrap();
    let home = dirs.path().to_path_buf();
    let mut app = App::new(home.clone(), home.clone()).unwrap();
    app.set_drives(Vec::new());
    let net = Arc::new(Counted { http: zxart::net::Http::new(), asked: Mutex::new(Vec::new()) });
    app.zxart = ZxArt::with(net.clone(), FileCache::new(dirs.path().join("cache"), 1 << 24));
    let mut last = 0;
    let mut step = |app: &App, what: &str| {
        let asked = net.asked.lock().unwrap();
        println!("[{} requests] {what}: {} | {} rows: {:?}", asked.len() - last, title(app), app.left.items.len() - 1, &names(app, Side::Left)[1..app.left.items.len().min(12)]);
        for u in &asked[last..] {
            println!("    {}", u.trim_start_matches("https://zxart.ee/api/"));
        }
        last = asked.len();
    };
    to_root(&mut app);
    step(&app, "root");
    open(&mut app, "SAM Coup\u{e9}");
    assert_eq!(app.last_error, None);
    step(&app, "platform");
    open(&mut app, "Games");
    step(&app, "category");
    open(&mut app, "A");
    assert_eq!(app.last_error, None);
    step(&app, "letter");
    app.left.move_to(1);
    app.handle(Action::Enter).unwrap();
    step(&app, "program");
    // The dump's ZX Spectrum/Applications/B/Budgeter (1983)(Timex Computer Corporation).
    while title(&app) != "zxart.ee/" {
        app.handle(Action::Parent).unwrap();
    }
    open(&mut app, "ZX Spectrum");
    step(&app, "platform");
    open(&mut app, "Applications");
    step(&app, "category");
    open(&mut app, "B");
    step(&app, "letter");
    let budgeter = names(&app, Side::Left).into_iter().find(|n| n.starts_with("Budgeter ("));
    println!("Budgeter folder: {budgeter:?}");
    if let Some(b) = budgeter {
        open(&mut app, &b);
        step(&app, "program");
        println!("files: {:?}", names(&app, Side::Left));
        app.handle(Action::Parent).unwrap();
    }
    for p in ["Q10 Tankbuster (", "Quann Tulla ("] {
        app.handle(Action::Parent).unwrap();
        app.handle(Action::Parent).unwrap();
        open(&mut app, "Games");
        open(&mut app, "Q");
        let f = names(&app, Side::Left).into_iter().find(|n| n.starts_with(p));
        println!("{p} folder: {f:?}");
        if let Some(f) = f {
            open(&mut app, &f);
            println!("files: {:?}", names(&app, Side::Left));
            app.handle(Action::Parent).unwrap();
        }
        step(&app, "letter Q and a program");
    }
}

// ------------------------------------------------------------ releases in a program folder

/// A release of program `prod` with a zip of `entries` at `url`, its structure listed.
/// Named entries of a zip.
type Entries<'a> = [(&'a str, &'a [u8])];

/// Every path under `dir` (folders too).
fn walkdir_all(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walkdir_all(&p));
        }
        out.push(p);
    }
    out
}

fn zip_release(id: u64, prod: u64, url: &str, entries: &Entries, nested: &[(&str, &Entries)]) -> (String, Vec<u8>) {
    let mut items: Vec<String> = entries.iter().map(|(n, d)| format!(r#"{{"fileName":"{n}","type":"file","size":{}}}"#, d.len())).collect();
    let mut files: Vec<(String, Vec<u8>)> = entries.iter().map(|(n, d)| (n.to_string(), d.to_vec())).collect();
    for (zn, inner) in nested {
        let kids: Vec<String> = inner.iter().map(|(n, d)| format!(r#"{{"fileName":"{n}","type":"file","size":{}}}"#, d.len())).collect();
        items.push(format!(r#"{{"fileName":"{zn}","type":"zip","items":[{}]}}"#, kids.join(",")));
        files.push((zn.to_string(), common::zip_stored(inner)));
    }
    let json = format!(
        r#"{{"id":{id},"title":"R","file":"{url}","fileName":"r{id}.zip","prodId":{prod},
          "releaseStructure":[{{"fileName":"r{id}.zip","type":"zip","size":10,"items":[{}]}}]}}"#,
        items.join(",")
    );
    let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    (json, common::zip_stored(&refs))
}

/// SAM Coupé's Demo: Twin (two equal releases), Nest (a zip in a zip and a
/// text), Loader (a Hobeta loader with data; a tape and a snapshot).
fn release_site() -> Site {
    let mut s = plat_site();
    count_page(&mut s, &format!("zxProdCategory=20;{SAM}"), 3);
    s.page(
        prods_url(&format!("zxProdCategory=20;{SAM}"), 0, 200, false),
        r#"{"totalAmount":3,"responseData":{"zxProd":[{"id":130,"title":"Twin","language":["en"]},
            {"id":131,"title":"Nest"},{"id":132,"title":"Loader","language":["en"]}]}}"#,
    );
    let url = |id: u64| format!("https://zxart.ee/releasefile/id:{id}/r.zip");
    let mut add = |prod: u64, rels: Vec<(String, Vec<u8>, u64)>| {
        let json: Vec<String> = rels.iter().map(|(j, _, _)| j.clone()).collect();
        s.page(releases_url(prod, 0, 50), &format!(r#"{{"totalAmount":{},"responseData":{{"zxRelease":[{}]}}}}"#, json.len(), json.join(",")));
        for (_, zip, id) in rels {
            s.pages.insert(url(id), zip);
        }
    };
    let t = tap("twin", &[7; 5]);
    let (a, za) = zip_release(1300, 130, &url(1300), &[("twin.tap", &t)], &[]);
    let (b, zb) = zip_release(1301, 130, &url(1301), &[("twin.tap", &t)], &[]);
    add(130, vec![(a, za, 1300), (b, zb, 1301)]);
    let (n, zn) = zip_release(1310, 131, &url(1310), &[("readme.txt", b"read")], &[("inner.zip", &[("x.tap", b"XTAP")])]);
    add(131, vec![(n, zn, 1310)]);
    let (l, zl) = zip_release(1320, 132, &url(1320), &[("boot.$b", b"BOOT"), ("data.$c", b"DATA")], &[]);
    let (g, zg) = zip_release(1321, 132, &url(1321), &[("g.tap", &t), ("g.z80", b"Z80!")], &[]);
    add(132, vec![(l, zl, 1320), (g, zg, 1321)]);
    s
}

fn to_sam_demo(app: &mut App) {
    to_root(app);
    open(app, "SAM Coup\u{e9}");
    open(app, "Demo");
}

#[test]
fn equal_releases_get_alternate_names_and_both_are_copied() {
    let Setup { _dirs, mut app, out, .. } = setup_with(release_site());
    to_sam_demo(&mut app);
    open(&mut app, "T");
    open(&mut app, "Twin (19xx)(-)");
    assert_eq!(names(&app, Side::Left), ["..", "(EN).tap", "(EN)[a].tap"]);
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Twin (19xx)(-)");
    app.handle(Action::Copy).unwrap();
    let dir = out.join("Twin (19xx)(-)");
    assert!(dir.join("(EN).tap").is_file() && dir.join("(EN)[a].tap").is_file());
}

#[test]
fn a_release_of_a_zip_in_a_zip_is_that_folder_once() {
    let Setup { _dirs, mut app, out, .. } = setup_with(release_site());
    to_sam_demo(&mut app);
    open(&mut app, "N");
    open(&mut app, "Nest (19xx)(-)");
    // The text is left out; the zip in it is its folder, once.
    assert_eq!(names(&app, Side::Left), ["..", "inner.zip"]);
    open(&mut app, "inner.zip");
    assert_eq!(names(&app, Side::Left), ["..", "x.tap"]);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Nest (19xx)(-)");
    app.handle(Action::Copy).unwrap();
    let dir = out.join("Nest (19xx)(-)");
    assert_eq!(fs::read(dir.join("inner.zip").join("x.tap")).unwrap(), b"XTAP");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "the zip once, no release folder");
}

#[test]
fn a_release_with_a_loader_stays_whole_and_kinds_count_apart() {
    let Setup { _dirs, mut app, out, .. } = setup_with(release_site());
    to_sam_demo(&mut app);
    open(&mut app, "L");
    open(&mut app, "Loader (19xx)(-)");
    // Hobeta files need each other by name: their own folder; a tape and a
    // snapshot are one of their kind each (no `Tape 1 of 2`).
    assert_eq!(names(&app, Side::Left), ["..", "(EN)", "(EN).tap", "(EN).z80"]);
    open(&mut app, "(EN)");
    assert_eq!(names(&app, Side::Left), ["..", "boot.$b", "data.$c"]);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Loader (19xx)(-)");
    app.handle(Action::Copy).unwrap();
    let dir = out.join("Loader (19xx)(-)");
    assert_eq!(fs::read(dir.join("(EN)").join("boot.$b")).unwrap(), b"BOOT");
    assert_eq!(fs::read(dir.join("(EN).z80")).unwrap(), b"Z80!");
}

#[test]
fn the_panel_sorts_as_pc_folders_and_unsorted_is_the_site_order() {
    let Setup { _dirs, mut app, .. } = setup_with(release_site());
    to_root(&mut app);
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    let n = names(&app, Side::Left);
    assert_eq!(&n[..4], ["..", "ATM", "eLeMeNt ZX", "GMX"]);
    assert_eq!(n.last().unwrap(), "ZX81");
    open(&mut app, "SAM Coup\u{e9}");
    assert_eq!(names(&app, Side::Left), ["..", "Demo", "Games"]);
    open(&mut app, "Demo");
    assert_eq!(names(&app, Side::Left), ["..", "L", "N", "T"]);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Sort(SortMode::Unsorted)).unwrap();
    assert_eq!(&names(&app, Side::Left)[..3], ["..", "ZX Spectrum", "ZX Spectrum Next"]);
    // Letters by name: `#`, `0-9`, `A`...
    app.handle(Action::Sort(SortMode::Name)).unwrap();
    open(&mut app, "ATM");
    open(&mut app, "Games");
    assert_eq!(&names(&app, Side::Left)[..4], ["..", "#", "0-9", "A"]);
}

#[test]
fn names_that_failed_are_asked_again() {
    // The group's name is not there (404): the folder has no credit, and the
    // next listing asks again (a name found later must not be thought absent).
    let mut s = plat_site();
    s.pages.remove(&api::names_url("group", &[600]));
    let Setup { _dirs, mut app, site, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    open(&mut app, "Games");
    open(&mut app, "A");
    assert_eq!(names(&app, Side::Left), ["..", "Arkanoid (1987)(-)"]);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "A");
    assert_eq!(site.count(&api::names_url("group", &[600])), 2);
}

#[test]
fn esc_cancels_counting_a_platform() {
    use std::time::{Duration, Instant};
    let mut s = plat_site();
    s.slow = Some("zxProdCategory=20;zxProdHardware=samcoupe");
    let Setup { _dirs, mut app, .. } = setup_with(s);
    to_root(&mut app);
    go(&mut app, "SAM Coup\u{e9}");
    let job = zxsn::progress::Job::start_after(&mut app, Duration::ZERO, |app| {
        if let Err(e) = app.handle(Action::Enter) {
            app.last_error = Some(e);
        }
    });
    let mut job = job.expect("still loading");
    let t = Instant::now();
    while !job.progress().started && t.elapsed() < Duration::from_secs(5) {
        std::thread::yield_now();
    }
    // Waits until the slow count is asked (the tree and the first counts come first).
    while !job.progress().name.contains("Demo") && t.elapsed() < Duration::from_secs(5) {
        std::thread::yield_now();
    }
    let area = ratatui::layout::Rect::new(0, 0, 80, 25);
    let mut b = ratatui::buffer::Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + zxsn::progress::SHOW_AFTER);
    job.key(Action::Cancel);
    assert!(job.asking());
    job.key(Action::Enter);
    assert!(job.finish(&mut app, Duration::from_secs(3)));
    assert_eq!(app.last_error.as_deref(), Some("Cancelled"));
    assert_eq!(title(&app), "zxart.ee/");
}

// ------------------------------------------------------------ copies of folders

/// The release site, `bomb` with no releases.
fn copy_site() -> Site {
    let mut s = release_site();
    s.page(releases_url(110, 0, 50), r#"{"totalAmount":0,"responseData":{"zxRelease":[]}}"#);
    s
}

/// F5 on the row under the cursor: the question's lines (the dialog stays open).
fn ask_copy(app: &mut App) -> Vec<String> {
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(zxsn::dialog::Dialog::Confirm { lines, .. }) = &app.mode else { panic!("{:?}", app.mode) };
    lines.clone()
}

#[test]
fn a_letter_folder_is_copied_as_the_dump() {
    let Setup { _dirs, mut app, out, site, .. } = setup_with(copy_site());
    let f = files();
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    open(&mut app, "Games");
    go(&mut app, "A");
    app.left.toggle_mark_at(app.left.cursor);
    assert_eq!(ask_copy(&mut app), ["Copy 1 programs from zxart.ee", "(one download per release)?"]);
    assert_eq!(site.count("releasefile"), 0, "nothing downloaded before the answer");
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 1 programs");
    assert!(app.left.marked.is_empty(), "a folder copied whole loses its mark");
    let prog = out.join("A").join("Arkanoid (1987)(Ark Group)");
    assert_eq!(fs::read(prog.join("(EN)(48K)").join("ark.tap")).unwrap(), f.ark_tap);
    assert_eq!(fs::read(prog.join("128(EN)[h Cracker].tap")).unwrap(), f.game_tap);
}

#[test]
fn a_page_one_broken_program_spoils_is_asked_one_by_one() {
    // ZX81's `Z` on zxart.ee: its page answers HTTP 500, each program alone but one
    // is given.
    let mut s = copy_site();
    s.broken = vec!["limit:200/order:title,asc/filter:zxProdCategory=10;zxProdHardware=samcoupe", "start:1/limit:1/order:title,asc/filter:zxProdCategory=10;zxProdHardware=samcoupe"];
    s.page(
        prods_url(&format!("zxProdCategory=10;{SAM}"), 0, 1, false),
        r#"{"totalAmount":2,"responseData":{"zxProd":[
            {"id":100,"title":"Arkanoid","year":1987,"legalStatus":"unknown","releasesIds":[1000,1001],
             "authorsInfo":[{"authorId":500,"roles":["code"]},{"authorId":501}]}]}}"#,
    );
    let Setup { _dirs, mut app, out, site, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    // The panel shows what came and says one is missing.
    go(&mut app, "Games");
    assert_eq!(app.handle(Action::Enter), Err("Showing 1 of 2".to_string()));
    go(&mut app, "A");
    app.left.toggle_mark_at(app.left.cursor);
    ask_copy(&mut app);
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Copied 1 programs"), "{e} {:#?}", site.asked());
    assert!(e.contains("Failed: 1\nA/program 2 of 2 (after \"Arkanoid\"): ") && e.contains("zxart.ee answered HTTP 500"), "{e}");
    assert!(fs::read_dir(out.join("A")).unwrap().flatten().any(|d| d.file_name().to_string_lossy().starts_with("Arkanoid")));
}

#[test]
fn a_folder_the_site_will_not_list_is_named_and_the_copy_goes_on() {
    let Setup { _dirs, mut app, site, .. } = setup_with(copy_site());
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    go(&mut app, "Games");
    app.left.toggle_mark_at(app.left.cursor);
    ask_copy(&mut app);
    // The next requests all answered HTTP 500, the repeats and the programs
    // asked one by one too.
    *site.hiccups.lock().unwrap() = 1000;
    let e = app.handle(Action::Enter).unwrap_err();
    // Named in the report, not a stop: the copy went on to its end. (The first
    // program came from the answer kept when the folder was counted.)
    assert!(e.starts_with("Copied 0 programs") && e.contains("Failed: 1\nGames/") && e.contains("zxart.ee answered HTTP 500"), "{e}");
}

#[test]
fn a_platform_is_asked_for_cancelled_and_resumed() {
    use std::time::{Duration, Instant};
    let mut s = copy_site();
    s.slow = Some("id:1301/");
    let Setup { _dirs, mut app, out, site, .. } = setup_with(s);
    to_root(&mut app);
    go(&mut app, "SAM Coup\u{e9}");
    // Asked and refused: nothing happens.
    let lines = ask_copy(&mut app);
    assert_eq!(lines[0], "Copy 2 programs from zxart.ee", "the platform's count");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    // Asked, run, cancelled while the second release of Twin hangs.
    ask_copy(&mut app);
    let job = zxsn::progress::Job::start_after(&mut app, Duration::ZERO, |app| {
        if let Err(e) = app.handle(Action::Enter) {
            app.last_error = Some(e);
        }
    });
    let mut job = job.expect("still copying");
    let t = Instant::now();
    while site.count("id:1301/") == 0 && t.elapsed() < Duration::from_secs(5) {
        std::thread::yield_now();
    }
    let p = job.progress();
    assert_eq!(p.unit, "Programs");
    assert!(p.lines(Instant::now(), 70).iter().any(|l| l.starts_with("Programs ") && l.contains("Bytes")), "{:?}", p.lines(Instant::now(), 70));
    let area = ratatui::layout::Rect::new(0, 0, 80, 25);
    let mut b = ratatui::buffer::Buffer::empty(area);
    job.draw(&mut b, area, Instant::now() + zxsn::progress::SHOW_AFTER);
    job.key(Action::Cancel);
    assert!(job.asking());
    job.key(Action::Enter);
    assert!(job.finish(&mut app, Duration::from_secs(3)));
    let e = app.last_error.clone().unwrap_or_default();
    assert!(e.starts_with("Cancelled"), "{e}");
    // What was copied stays.
    let sam = out.join("SAM Coup\u{e9}");
    assert!(sam.join("Games").join("A").join("Arkanoid (1987)(Ark Group)").join("128(EN)[h Cracker].tap").is_file());
    assert!(!sam.join("Demo").join("T").join("Twin (19xx)(-)").join("(EN)[a].tap").exists());
    // F5 again goes on: what is there is skipped, the rest copied.
    app.mode = Mode::Normal;
    let before = site.count("releasefile");
    ask_copy(&mut app);
    let e = app.handle(Action::Enter);
    let e = e.unwrap_err();
    assert!(e.contains("there already") && e.contains("1 not offered for download"), "{e}");
    assert!(sam.join("Demo").join("T").join("Twin (19xx)(-)").join("(EN)[a].tap").is_file());
    assert!(sam.join("Demo").join("L").join("Loader (19xx)(-)").join("(EN)").join("boot.$b").is_file());
    let _ = before;
    // Every program is asked of the site, there already or not: none is left out of
    // the time left (the time per program so far), and the sizes are not guessed.
    let p = app.progress.progress();
    assert_eq!((p.instant, p.real_bytes), (0, 0), "{p:?}");
    // The window's tally line counted those there already (before the last program).
    assert!(p.tally.starts_with("Copied ") && p.tally.contains("there "), "{p:?}");
}

#[test]
fn folders_go_into_an_sd_image_with_their_folders() {
    let Setup { _dirs, mut app, out, .. } = setup_with(copy_site());
    let img = out.join("card.img");
    zxsn_core::sd::create_image(&img, 32).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Reread).unwrap();
    let i = app.right.items.iter().position(|i| i.name == "card.img").unwrap();
    app.right.move_to(i);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Sd { .. }));
    app.handle(Action::Tab).unwrap();
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    open(&mut app, "Demo");
    go(&mut app, "T");
    assert_eq!(ask_copy(&mut app)[0], "Copy 1 programs from zxart.ee");
    assert_eq!(app.handle(Action::Enter).unwrap_err(), "Done: copied 1 programs");
    let list = zxsn_core::sd::list(&img, "T/Twin (19xx)(-)/").unwrap();
    let mut got: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
    got.sort();
    assert_eq!(got, ["(EN).tap", "(EN)[a].tap"]);
    // Into a Spectrum image folders are refused.
    app.mode = Mode::Normal;
}

/// A folder of the archive the site lists as a file (BaSoko's `UserLvls/`,
/// 41 bytes on the site, an empty folder in the zip): made as a folder, the
/// copy goes on; a program that fails is named and the others are copied.
/// Every file below `d`.
fn walk_files(d: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk_files(&p));
        } else {
            out.push(p);
        }
    }
    out
}

#[test]
fn a_folder_listed_as_a_file_is_made_and_a_failure_does_not_stop_the_copy() {
    let mut s = copy_site();
    let url = |id: u64| format!("https://zxart.ee/releasefile/id:{id}/r.zip");
    let t = tap("twin", &[7; 5]);
    // Twin: `lvls` a folder in the zip, a file on the site.
    let json = format!(
        r#"{{"totalAmount":1,"responseData":{{"zxRelease":[{{"id":1300,"title":"R","file":"{}","fileName":"r1300.zip","prodId":130,
          "releaseStructure":[{{"fileName":"r1300.zip","type":"zip","size":10,"items":[
            {{"fileName":"twin.tap","type":"file","size":{}}},{{"fileName":"lvls","type":"file","size":41}},{{"fileName":"run.bas","type":"file","size":3}}]}}]}}]}}}}"#,
        url(1300),
        t.len()
    );
    s.page(releases_url(130, 0, 50), &json);
    s.pages.insert(url(1300), common::zip_stored(&[("twin.tap", &t), ("lvls/", b""), ("run.bas", b"RUN")]));
    // Loader: a file the zip does not hold (a real failure), and one with a Russian
    // name: CP866 in the zip, listed by the site as CP437 reads it (not a failure).
    let (l, _) = zip_release(1320, 132, &url(1320), &[("boot.$b", b"BOOT"), ("êßΓ«α¿∩.txt", b"TXT"), ("bad.dat", b"QQQ"), ("** CUQ 34 SEP", b""), ("Arkanoid 1 (Nuevas fases) (Edicion portuguesa) (No running on black case) (Desprotegido por The soft", b"ARK"), ("- FLP", b""), ("gone.$c", b"GONE")], &[]);
    // As zxart.ee lists a name with a `/`: an empty folder (`- FLP/DISK 1`).
    let l = l.replace(r#"{"fileName":"- FLP","type":"file","size":0}"#, r#"{"fileName":"- FLP","type":"folder","size":46}"#);
    assert!(l.contains(r#""- FLP","type":"folder""#), "{l}");
    s.page(releases_url(132, 0, 50), &format!(r#"{{"totalAmount":1,"responseData":{{"zxRelease":[{l}]}}}}"#));
    let mut z = common::zip_stored(&[("boot.$b", b"BOOT"), ("XXXXXXX.txt", b"TXT"), ("bad.dat", b"QQQ"), ("** CUQ 34 SEP/OCT'91 **", b""), ("- FLP/DISK 1", b""), ("Arkanoid 1 (Nuevas fases) (Edicion portuguesa) (No running on black case) (Desprotegido por The software advanced stealers.tzx", b"ARK")]);
    // QL markers named with a `/` (the site cuts them there: made as folders) and a long
    // name the site cuts short (written whole).
    // bad.dat: its data no longer matches its CRC (a damaged archive): kept and named.
    let at = z.windows(3).position(|w| w == b"QQQ").unwrap();
    z[at + 2] = b'X';
    let ru = [0x88, 0xE1, 0xE2, 0xAE, 0xE0, 0xA8, 0xEF]; // "История" in CP866
    for at in (0..z.len() - 7).filter(|&i| &z[i..i + 7] == b"XXXXXXX").collect::<Vec<_>>() {
        z[at..at + 7].copy_from_slice(&ru);
    }
    s.pages.insert(url(1320), z);
    // Nest: its file is listed but the site answers 404 (Frogbert v11): not offered.
    s.pages.remove(&url(1310));
    let Setup { _dirs, mut app, out, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "SAM Coup\u{e9}");
    go(&mut app, "Demo");
    app.left.toggle_mark_at(app.left.cursor);
    ask_copy(&mut app);
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(app.left.marked.len(), 1, "a program of the folder failed: it keeps its mark");
    assert!(e.starts_with("Copied 1 programs, 1 not offered") && e.contains("Failed: 1") && e.contains("Loader (19xx)(-)") && e.contains("not in the archive"), "{e}");
    assert!(!e.contains("Nest") && !e.contains(".txt"), "{e}");
    assert!(e.contains("Damaged in the archive (size or CRC wrong), saved as unpacked: 1\nLoader (19xx)(-): bad.dat"), "{e}");
    // The window named the program's folder (as TOSEC's copy does), not its name alone.
    let p = app.progress.progress();
    assert!(p.name.starts_with("Demo/") && p.name.contains(" (19xx)(-)"), "{p:?}");
    let loader = walk_files(&out.join("Demo").join("L"));
    assert!(!e.contains("CUQ") && !e.contains("Arkanoid") && !e.contains("FLP"), "{e}");
    let flp: Vec<_> = walkdir_all(&out.join("Demo").join("L")).into_iter().filter(|p| p.ends_with("- FLP")).collect();
    assert!(flp.len() == 1 && flp[0].is_dir(), "the empty folder made: {flp:?}");
    assert!(loader.iter().any(|p| p.to_string_lossy().ends_with("stealers.tzx") && fs::read(p).unwrap() == b"ARK"), "{loader:?}");
    // Listed as an empty file or folder, the archive's `name/...`: made as the folder.
    let cuq: Vec<_> = walkdir_all(&out.join("Demo").join("L")).into_iter().filter(|p| p.ends_with("** CUQ 34 SEP") || p.to_string_lossy().contains("CUQ 34 SEP")).collect();
    assert!(!cuq.is_empty() && cuq.iter().all(|p| p.is_dir()), "{cuq:?}");
    assert!(loader.iter().any(|p| p.ends_with("bad.dat") && fs::read(p).unwrap() == b"QQX"), "{loader:?}");
    assert!(loader.iter().any(|p| p.ends_with("êßΓ«α¿∩.txt") && fs::read(p).unwrap() == b"TXT"), "{loader:?}");
    // Its folder is made all the same, empty (as the catalogue shows it).
    let nest = out.join("Demo").join("N").join("Nest (19xx)(-)");
    assert!(nest.is_dir() && fs::read_dir(&nest).unwrap().next().is_none(), "{nest:?}");
    let twin = out.join("Demo").join("T").join("Twin (19xx)(-)");
    let dir = fs::read_dir(&twin).unwrap().map(|e| e.unwrap().path()).find(|p| p.is_dir()).expect("the release folder");
    assert!(dir.join("lvls").is_dir(), "{:?}", fs::read_dir(&dir).unwrap().collect::<Vec<_>>());
    assert_eq!(fs::read(dir.join("run.bas")).unwrap(), b"RUN");
    // F5 again: Twin is there already (its folder counts), Loader fails again.
    app.mode = Mode::Normal;
    ask_copy(&mut app);
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Copied 0 programs, 1 there already, 1 not offered"), "{e}");
}

/// A program with a release the site lists but does not give (404), or a file whose
/// listed size is not its own, is copied once: F5 again finds it there and leaves
/// its files alone.
#[test]
fn a_program_with_a_release_not_given_is_not_copied_again() {
    let t = tap("twin", &[7; 5]);
    for listed in [t.len(), t.len() + 1] {
        let mut s = copy_site();
        let url = |id: u64| format!("https://zxart.ee/releasefile/id:{id}/r.zip");
        let rel = |id: u64| {
            format!(
                r#"{{"id":{id},"title":"R","file":"{}","fileName":"r{id}.zip","prodId":130,"releaseStructure":[{{"fileName":"r{id}.zip","type":"zip","size":10,
                  "items":[{{"fileName":"twin.tap","type":"file","size":{listed}}}]}}]}}"#,
                url(id)
            )
        };
        s.page(releases_url(130, 0, 50), &format!(r#"{{"totalAmount":2,"responseData":{{"zxRelease":[{},{}]}}}}"#, rel(1300), rel(1301)));
        s.pages.insert(url(1300), common::zip_stored(&[("twin.tap", &t)]));
        s.pages.remove(&url(1301));
        let Setup { _dirs, mut app, out, .. } = setup_with(s);
        to_root(&mut app);
        open(&mut app, "SAM Coup\u{e9}");
        open(&mut app, "Demo");
        go(&mut app, "T");
        ask_copy(&mut app);
        assert_eq!(app.handle(Action::Enter).unwrap_err(), "Done: copied 1 programs");
        let got = walk_files(&out);
        assert_eq!(got.len(), 1, "{got:?}");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        fs::File::options().write(true).open(&got[0]).unwrap().set_modified(old).unwrap();
        app.mode = Mode::Normal;
        ask_copy(&mut app);
        assert_eq!(app.handle(Action::Enter).unwrap_err(), "Done: copied 0 programs, 1 there already");
        assert_eq!(fs::metadata(&got[0]).unwrap().modified().unwrap(), old, "not written again");
        // Cut short: written again.
        fs::write(&got[0], b"cut").unwrap();
        app.mode = Mode::Normal;
        ask_copy(&mut app);
        assert_eq!(app.handle(Action::Enter).unwrap_err(), "Done: copied 1 programs");
        assert_eq!(fs::read(&got[0]).unwrap(), t);
    }
}

#[test]
fn file_addresses_with_spaces_and_letters_are_encoded() {
    use zxsn::zxart::net::safe_url;
    assert_eq!(
        safe_url("https://zxart.ee/releasefile/id:410942/BLOK BOY (ZX Spectrum Next).zip"),
        "https://zxart.ee/releasefile/id:410942/BLOK%20BOY%20(ZX%20Spectrum%20Next).zip"
    );
    assert_eq!(safe_url("https://zxart.ee/releasefile/id:1/Игра #2.zip"), "https://zxart.ee/releasefile/id:1/%D0%98%D0%B3%D1%80%D0%B0%20%232.zip");
    // What the API asks and escapes already there stay.
    let api = "https://zxart.ee/api/types:zxProd/start:0/filter:zxProdSearch=a%2Bb;zxProdHardware=zx48,zx128";
    assert_eq!(safe_url(api), api);
}

/// Enter on an SD image or a zip of a release: opened read-only from the
/// cache; `..` at its top goes back to the release folder, cursor on it.
#[test]
fn an_sd_image_and_a_zip_of_a_release_open_read_only() {
    let mut s = site();
    let d = tempfile::tempdir().unwrap();
    let sd_img = d.path().join("sd.mmc");
    zxsn_core::sd::create_image(&sd_img, 32).unwrap();
    let mut w = zxsn_core::sd::SdWriter::open(&sd_img, None).unwrap();
    w.mkdir_all("HOLYTOW2").unwrap();
    w.close().unwrap();
    let sd_bytes = fs::read(&sd_img).unwrap();
    let pack = common::zip_stored(&[("in/x.txt", b"X")]);
    s.page(
        releases_url(100, 0, 50),
        &format!(
            r#"{{"totalAmount":1,"responseData":{{"zxRelease":[
            {{"id":1000,"title":"Arkanoid","file":"{ZIP_URL}","fileName":"Arkanoid.zip","prodId":100,
              "releaseStructure":[{{"id":1,"parentId":0,"fileName":"Arkanoid.zip","type":"zip","size":999,"items":[
                {{"id":2,"fileName":"sd_zesarux.mmc","type":"file","size":{}}},
                {{"id":3,"fileName":"pack.zip","type":"file","size":{}}},
                {{"id":4,"fileName":"leeme.txt","type":"file","size":2}}]}}]}}]}}}}"#,
            sd_bytes.len(),
            pack.len()
        ),
    );
    s.pages.insert(ZIP_URL.into(), common::zip_stored(&[("sd_zesarux.mmc", &sd_bytes), ("pack.zip", &pack), ("leeme.txt", b"hi")]));
    let Setup { _dirs, mut app, home, site, .. } = setup_with(s);
    app.zxart = ZxArt::with(site.clone(), FileCache::new(_dirs.path().join("cache"), 1 << 27));
    to_zx(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    open(&mut app, ARK);
    let release = names(&app, Side::Left).into_iter().find(|n| n != "..").unwrap();
    open(&mut app, &release);
    let at = title(&app);
    // The SD image.
    open(&mut app, "sd_zesarux.mmc");
    assert!(matches!(app.left.source, PanelSource::Sd { .. }), "{}", title(&app));
    assert_eq!(names(&app, Side::Left), ["..", "HOLYTOW2"]);
    assert_eq!(app.left.pc_dir(), home);
    assert_eq!(app.handle(Action::MkDir).unwrap_err(), zxart::CACHE_COPY);
    app.last_error = None;
    open(&mut app, "HOLYTOW2");
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), at);
    assert_eq!(app.left.current().unwrap().name, "sd_zesarux.mmc");
    // The zip.
    open(&mut app, "pack.zip");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }), "{}", title(&app));
    assert_eq!(names(&app, Side::Left), ["..", "in"]);
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), at);
    assert_eq!(app.left.current().unwrap().name, "pack.zip");
    // A text file still does nothing.
    open(&mut app, "leeme.txt");
    assert_eq!(title(&app), at);
}

#[test]
fn a_server_error_is_asked_again_three_times() {
    // Three HTTP 500 in a row: the fourth request is answered, the platform is read.
    let Setup { _dirs, mut app, site, .. } = setup_with(plat_site());
    to_root(&mut app);
    *site.hiccups.lock().unwrap() = 3;
    go(&mut app, "SAM Coup\u{e9}");
    app.handle(Action::Enter).unwrap();
    assert_eq!(*site.hiccups.lock().unwrap(), 0);
    // Four: it gives up and says so.
    let Setup { _dirs, mut app, site, .. } = setup_with(plat_site());
    to_root(&mut app);
    *site.hiccups.lock().unwrap() = 4;
    go(&mut app, "SAM Coup\u{e9}");
    assert_eq!(app.handle(Action::Enter), Err("zxart.ee answered HTTP 500".to_string()));
}
