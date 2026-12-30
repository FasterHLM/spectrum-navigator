//! The vtrd.in panel against a fake site made of saved pages (tests/fixtures/vtrd):
//! the parsers, the folders, Enter on a zip, F5, search, read-only refusals,
//! errors. No network; one ignored test asks the real site (run it by hand:
//! `cargo test -p zxsn --test vtrd -- --ignored --nocapture`).

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{PanelSource, SortMode};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError};
use zxsn::zxart::vtrd::parse;
use zxsn::zxart::ZxArt;

fn fixture(name: &str) -> Vec<u8> {
    fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vtrd").join(name)).unwrap()
}

#[derive(Default)]
struct Site {
    pages: HashMap<String, Vec<u8>>,
    asked: Mutex<Vec<String>>,
    down: Option<NetError>,
}

impl Fetch for Site {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        self.asked.lock().unwrap().push(url.to_string());
        if let Some(e) = &self.down {
            return Err(e.clone());
        }
        let body = self.pages.get(url).cloned().ok_or(NetError::Status(404))?;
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
        self.asked.lock().unwrap().clone()
    }

    fn count(&self, part: &str) -> usize {
        self.asked().iter().filter(|u| u.contains(part)).count()
    }
}

const BASE: &str = "https://vtrd.in";

fn site() -> Site {
    let mut s = Site::default();
    let mut put = |url: &str, body: Vec<u8>| {
        s.pages.insert(format!("{BASE}/{url}"), body);
    };
    // Every section has a page; two are the saved ones.
    for (code, _) in zxsn::zxart::vtrd::sections() {
        let page = format!(
            "<html><body><table><tr bgcolor=\"#787878\"><td nowrap><a href=\"/gamez/x/X_{code}.zip\">&nbsp;&nbsp;Gen {code}</a></td><td>P'90</td><td>author</td><td>10</td><td></td></tr></table></body></html>"
        );
        put(&format!("games.php?t={code}"), page.into_bytes());
    }
    put("games.php?t=a", fixture("games_a.html"));
    put("games.php?t=full_ver", fixture("games_full_ver.html"));
    put("press.php?l=1", fixture("press_1.html"));
    put(
        "press.php?l=2",
        br##"<table><tr bgcolor="#787878"><td class="nowrap"><b>Zed Mag</b></td><td><span style="white-space: nowrap;"><a href="/press/zed/ZED_01.ZIP">01</a></span></td></tr></table>"##.to_vec(),
    );
    put("system.php", fixture("system.html"));
    put("gs.php", fixture("gs.html"));
    put("skin/demos_top.php", fixture("demos_top.html"));
    put("russian.php", fixture("russian.html"));
    put("other.php", fixture("other.html"));
    put("skin/party.php?year=2008", fixture("party_2008.html"));
    put("demo.php?party=63", fixture("demo_63.html"));
    put("demoz/demoz/R_ORGY08.ZIP", common::zip_stored(&[("ORGY.TXT", b"all works")]));
    put("system/ARHIV_1D.zip", common::zip_stored(&[("ARHIV.TXT", b"arh")]));
    put("release.php?r=08a7d66a67a9c71a7713b8b9d394c5d5", fixture("release.html"));
    // The zips.
    put("gamez/a/A_TO_Z_1.zip", common::zip_stored(&[("README.TXT", b"hello from vtrd")]));
    put("gamez/a/A_TO_Z_2.zip", common::zip_stored(&[("TWO.TXT", b"two")]));
    put("press/z80/Z80-01.ZIP", common::zip_stored(&[("Z80.TXT", b"issue")]));
    s
}

struct Setup {
    _dirs: tempfile::TempDir,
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
    let mut app = App::new(home, out.clone()).unwrap();
    app.set_drives(Vec::new());
    let site = Arc::new(site);
    app.zxart = ZxArt::with(site.clone(), FileCache::new(dirs.path().join("cache"), 1 << 20));
    app.left.sort = SortMode::Unsorted;
    app.right.sort = SortMode::Unsorted;
    Setup { _dirs: dirs, out, app, site }
}

fn setup() -> Setup {
    setup_with(site())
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

/// The vtrd.in root on the left panel, through the drive menu (its row is the fifth from the end).
fn to_root(app: &mut App) {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    app.handle(Action::Up).unwrap();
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

#[test]
fn games_page_rows() {
    let list = parse::parse_games(&parse::decode_page(&fixture("games_a.html")));
    assert_eq!(list.len(), 12);
    assert_eq!(list[0].title, "A to Z 1");
    assert_eq!(list[0].path, "/gamez/a/A_TO_Z_1.zip");
    assert_eq!(list[0].publisher, "IEC Software'85");
    assert_eq!(list[0].version, "g0blinish'24");
    assert_eq!(list[0].size(), Some(96 * 256));
    assert_eq!(list[0].release.as_deref(), Some("08a7d66a67a9c71a7713b8b9d394c5d5"));
    assert_eq!(list[2].title, "A.T.A.C. (Air To Air Combat) (-bad)");
    assert!(list.iter().any(|p| p.title == "Abbaye des Morts, l'"));
}

#[test]
fn russian_titles_and_entities() {
    let list = parse::parse_games(&parse::decode_page(&fixture("games_full_ver.html")));
    let titles: Vec<&str> = list.iter().map(|p| p.title.as_str()).collect();
    assert!(titles.contains(&"100 (Стольник)"), "{titles:?}");
    assert!(titles.contains(&"12 Тайных Книг"));
    assert!(titles.contains(&"Mobil & Gulf"));
    // The same page in windows-1251.
    let html = String::from_utf8(fixture("games_full_ver.html")).unwrap();
    let mut cp = Vec::new();
    for c in html.chars() {
        match c {
            'А'..='я' => cp.push(0xC0 + (c as u32 - 'А' as u32) as u8),
            c if c.is_ascii() => cp.push(c as u8),
            _ => cp.push(b'?'),
        }
    }
    let list = parse::parse_games(&parse::decode_page(&cp));
    assert!(list.iter().any(|p| p.title == "100 (Стольник)"));
}

#[test]
fn press_and_release_pages() {
    let mags = parse::parse_press(&parse::decode_page(&fixture("press_1.html")));
    let n: Vec<&str> = mags.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(n, ["#Z80", "20", "3Bit", "Acid Paper"]);
    assert_eq!(mags[0].issues.len(), 4);
    assert_eq!(mags[0].issues[0].title, "01");
    assert_eq!(mags[0].issues[0].path, "/press/z80/Z80-01.ZIP");
    assert_eq!(mags[0].issues[0].release.as_deref(), Some("a0200d34dabc4c8241493e353093d9f2"));
    let rel = parse::parse_release(&String::from_utf8(fixture("release.html")).unwrap());
    assert!(rel.iter().any(|l| l == "Made by IEC Software'85"), "{rel:?}");
    assert!(rel.iter().any(|l| l.starts_with("Size in sectors")), "{rel:?}");
}

#[test]
fn drive_menu_has_the_row_and_the_folders() {
    let Setup { _dirs, mut app, site, .. } = setup();
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    let rows = &m.rows;
    assert_eq!(rows[rows.len() - 6], zxsn::drives::Row::ZxArt);
    assert_eq!(rows[rows.len() - 5], zxsn::drives::Row::Vtrd);
    assert_eq!(rows[rows.len() - 4], zxsn::drives::Row::Zxaaa);
    assert_eq!(rows[rows.len() - 3], zxsn::drives::Row::Zxdb);
    assert_eq!(rows[rows.len() - 2], zxsn::drives::Row::Tosec);
    assert_eq!(rows[rows.len() - 1], zxsn::drives::Row::QlDist);
    app.handle(Action::Cancel).unwrap();
    to_root(&mut app);
    assert_eq!(title(&app), "vtrd.in/");
    assert_eq!(names(&app, Side::Left), ["..", "System", "Demoz", "Games", "Press", "GS"]);
    assert!(site.asked().is_empty());
    // The menu now shows the row as the current one.
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(m.rows.get(m.current.unwrap()), Some(&zxsn::drives::Row::Vtrd));
    app.handle(Action::Cancel).unwrap();
    open(&mut app, "Games");
    assert_eq!(title(&app), "vtrd.in/Games/");
    let n = names(&app, Side::Left);
    assert_eq!(&n[..7], ["..", "Russian games", "Demo versions", "Translations", "Remixes", "0-9", "A"]);
    assert_eq!((n.len(), n.last().unwrap().as_str()), (32, "Z"));
    open(&mut app, "A");
    assert_eq!(title(&app), "vtrd.in/Games/A/");
    let n = names(&app, Side::Left);
    assert_eq!(n[1], "A to Z 1");
    assert_eq!(n.len(), 13);
    // `..` goes up with the cursor on the folder; at the top back to the PC folder.
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "A");
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.left.current().unwrap().name, "Games");
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { .. }));
    // Going back is from memory; the row chosen again reads the site anew (as Ctrl+R).
    assert_eq!(site.count("games.php?t=a"), 1);
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    assert_eq!(site.count("games.php?t=a"), 2);
}

#[test]
fn russian_games_folder_and_repeated_titles() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "Russian games");
    let n = names(&app, Side::Left);
    // Two of one title: told apart by their version.
    assert!(n.contains(&"100 (Стольник) (FFC Computers, Softstar'96)".to_string()), "{n:?}");
    assert!(n.contains(&"100 (Стольник) (author)".to_string()), "{n:?}");
    assert!(n.contains(&"Mobil & Gulf".to_string()));
}

#[test]
fn enter_downloads_the_zip_and_opens_it_read_only() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    open(&mut app, "A to Z 1");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
    assert_eq!(names(&app, Side::Left), ["..", "README.TXT"]);
    assert_eq!(site.count("A_TO_Z_1.zip"), 1);
    // The release page was read too (its text is in the info panel).
    assert_eq!(site.count("release.php?r=08a7"), 1);
    // Read-only: a change is refused.
    assert!(app.handle(Action::MkDir).is_err());
    // `..` at the top of the zip: back to the list, the cursor on the program.
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::ZxArt { .. }));
    assert_eq!(title(&app), "vtrd.in/Games/A/");
    assert_eq!(app.left.current().unwrap().name, "A to Z 1");
    // Opened again: from the cache.
    app.handle(Action::Enter).unwrap();
    assert_eq!(site.count("A_TO_Z_1.zip"), 1);
}

#[test]
fn press_letters_magazines_and_issues() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Press");
    // Both pages are read for the letters: `#`, digits, then the letters.
    assert_eq!(names(&app, Side::Left), ["..", "#", "0-9", "A", "Z"]);
    assert_eq!(site.count("press.php"), 2);
    open(&mut app, "#");
    assert_eq!(names(&app, Side::Left), ["..", "#Z80"]);
    open(&mut app, "#Z80");
    assert_eq!(title(&app), "vtrd.in/Press/#/#Z80/");
    assert_eq!(names(&app, Side::Left).len(), 5);
    assert_eq!(names(&app, Side::Left)[1], "#Z80 01");
    open(&mut app, "#Z80 01");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
    assert_eq!(names(&app, Side::Left), ["..", "Z80.TXT"]);
    assert_eq!(site.count("press.php"), 2);
}

#[test]
fn search_in_a_section_and_in_all() {
    let Setup { _dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "a.t.a.c");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "vtrd.in/Games/A/Search a.t.a.c/");
    assert_eq!(names(&app, Side::Left), ["..", "A.T.A.C. (Air To Air Combat) (-bad)", "A.T.A.C. (Air To Air Combat)"]);
    // Only the section was asked.
    assert_eq!(site.count("games.php"), 1);
    // From the root: all the sections.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "vtrd.in/");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "gen ");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "vtrd.in/Search gen/");
    // 31 sections, `a` and `full_ver` are the saved pages (no `Gen`).
    assert_eq!(names(&app, Side::Left).len(), 1 + 29);
    assert_eq!(site.count("games.php"), 31);
    // A search of the magazines under Press.
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Press");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "acid");
    app.handle(Action::Enter).unwrap();
    assert_eq!(names(&app, Side::Left), ["..", "Acid Paper"]);
}

#[test]
fn f5_copies_the_zip_and_folders() {
    let Setup { _dirs, mut app, out, site, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    go(&mut app, "A to Z 2");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("A_TO_Z_2.zip")).unwrap(), common::zip_stored(&[("TWO.TXT", b"two")]));
    assert_eq!(site.count("A_TO_Z_2.zip"), 1);
    // A folder: asked first, then every file in the folders of the site.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "A");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    // The folder's other files are not on the fake site: they are named at the end.
    let _ = app.handle(Action::Enter);
    assert!(out.join("A/A_TO_Z_1.zip").is_file());
    assert!(out.join("A/A_TO_Z_2.zip").is_file());
    // Again: the files there (and those that fail) come at once, the time left
    // leaves them out; the sizes the site lists are not used (not the downloads').
    app.mode = Mode::Normal;
    app.handle(Action::Copy).unwrap();
    let _ = app.handle(Action::Enter);
    let p = app.progress.progress();
    assert_eq!(p.instant, p.files, "{p:?}");
}

#[test]
fn read_only_refusals() {
    let Setup { _dirs, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    for a in [Action::MkDir, Action::Delete, Action::Move, Action::RenameOnly] {
        let e = app.handle(a).unwrap_err();
        assert_eq!(e, "vtrd.in is read-only", "{a:?}");
    }
}

#[test]
fn offline_names_the_site() {
    let mut s = site();
    s.down = Some(NetError::Other("no route".into()));
    let Setup { _dirs, mut app, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "Games");
    go(&mut app, "A");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("vtrd.in"), "{e}");
    // The folder stays where it was.
    assert_eq!(title(&app), "vtrd.in/Games/");
}

/// The real site (by hand): one letter, the press lists, System, GS, Demoz.
#[test]
#[ignore]
fn live_smoke() {
    let dirs = tempfile::tempdir().unwrap();
    let home = dirs.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(dirs.path().join("out")).unwrap();
    let mut app = App::new(home, dirs.path().join("out")).unwrap();
    app.set_drives(Vec::new());
    app.zxart = ZxArt::with(Arc::new(Logged(zxsn::zxart::net::Http::new())), FileCache::new(dirs.path().join("cache"), 64 << 20));
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    println!("games A: {}", names(&app, Side::Left).len() - 1);
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Russian games");
    println!("russian games: {}", names(&app, Side::Left).len() - 1);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Press");
    println!("press letters: {:?}", &names(&app, Side::Left)[1..]);
    open(&mut app, "A");
    println!("magazines A: {}", names(&app, Side::Left).len() - 1);
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    for (dir, sub) in [("System", true), ("GS", false), ("Demoz", true)] {
        open(&mut app, dir);
        println!("{dir}: {} rows", names(&app, Side::Left).len() - 1);
        if sub {
            let first = names(&app, Side::Left)[1].clone();
            open(&mut app, &first);
            println!("  {first}: {} rows", names(&app, Side::Left).len() - 1);
            app.handle(Action::Parent).unwrap();
        }
        app.handle(Action::Parent).unwrap();
    }
    open(&mut app, "Demoz");
    open(&mut app, "2008");
    println!("parties 2008: {:?}", &names(&app, Side::Left)[1..]);
}

/// The real client, saying what it asks (for the live test).
struct Logged(zxsn::zxart::net::Http);

impl Fetch for Logged {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        let r = self.0.get(url, max, seen);
        println!("GET {url}: {}", r.as_ref().map(|b| format!("{} bytes", b.len())).unwrap_or_else(|e| e.to_string()));
        r
    }
}
