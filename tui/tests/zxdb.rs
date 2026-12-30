//! The ZXDB panel on the local database: a fake GitHub serves a tiny dump
//! (tests/fixtures/zxdb/tiny.sql) as the zip the real one is, the panel
//! downloads it once, builds its index and lists from it; the files come from
//! a fake of the file hosts. No network; one ignored test uses the real ones
//! (run by hand: `cargo test -p zxsn --test zxdb -- --ignored --nocapture`).

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{PanelSource, SortMode};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError};
use zxsn::zxart::zxdb;
use zxsn::zxart::ZxArt;

fn tiny_sql() -> Vec<u8> {
    fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zxdb/tiny.sql")).unwrap()
}

#[test]
fn file_addresses_and_what_is_not_offered() {
    assert_eq!(
        zxdb::file_urls("/pub/sinclair/games/h/HeadOverHeels.tzx.zip"),
        [
            "https://zxinfo.dk/media/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
            "https://spectrumcomputing.co.uk/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
            "https://worldofspectrum.org/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
        ]
    );
    // /zxdb/ files are not on the old World of Spectrum.
    assert_eq!(zxdb::file_urls("/zxdb/sinclair/entries/0036900/X.tzx.zip").len(), 2);
    assert!(zxdb::not_offered("Available").is_none());
    assert!(zxdb::not_offered("").is_none());
    assert!(zxdb::not_offered("Never released - recovered").is_none());
    assert!(zxdb::not_offered("Distribution denied").unwrap().contains("denied"));
    assert!(zxdb::not_offered("Distribution denied - still for sale").is_some());
    assert!(zxdb::not_offered("Never released").unwrap().contains("Never"));
}

#[test]
fn a_browser_check_page_is_no_file() {
    assert!(zxdb::looks_like_challenge(b"<!doctype html><html><title>Making sure you're not a bot!</title>"));
    assert!(zxdb::looks_like_challenge(b"\xEF\xBB\xBF  <HTML><body>Protected by Anubis"));
    assert!(!zxdb::looks_like_challenge(&common::zip_stored(&[("ANUBIS.TXT", b"a game called Anubis")])));
    assert!(!zxdb::looks_like_challenge(b"\x13\x00\x00\x00 TAP data"));
    assert!(!zxdb::looks_like_challenge(b""));
}

// ------------------------------------------------------------------ the panel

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

const TZX: &str = "https://zxinfo.dk/media/pub/sinclair/games/h/HeadOverHeels.tzx.zip";
const CHALLENGE_PAGE: &[u8] = b"<!doctype html><html><title>Making sure you're not a bot!</title></html>";

fn tzx_zip() -> Vec<u8> {
    common::zip_stored(&[("HeadOverHeels.tzx", b"ZXTape!tape data")])
}

fn site() -> Site {
    let mut s = Site::default();
    s.pages.insert(zxdb::update::DUMP_URL.to_string(), common::zip_stored(&[("ZXDB_mysql.sql", &tiny_sql())]));
    s.pages.insert(TZX.to_string(), tzx_zip());
    s.pages.insert("https://zxinfo.dk/media/pub/sinclair/games/h/HeadOverHeels.tap.zip".into(), common::zip_stored(&[("HeadOverHeels.tap", b"tap")]));
    s
}

struct Setup {
    dirs: tempfile::TempDir,
    out: PathBuf,
    app: App,
    site: Arc<Site>,
}

fn app_with(dirs: &tempfile::TempDir, site: Arc<dyn Fetch>) -> App {
    let home = dirs.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let mut app = App::new(home, dirs.path().join("out")).unwrap();
    app.set_drives(Vec::new());
    app.zxart = ZxArt::with(site, FileCache::new(dirs.path().join("cache"), 1 << 20));
    app.left.sort = SortMode::Unsorted;
    app.right.sort = SortMode::Unsorted;
    app
}

fn setup_with(site: Site) -> Setup {
    let dirs = tempfile::tempdir().unwrap();
    let out = dirs.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let site = Arc::new(site);
    let app = app_with(&dirs, site.clone());
    Setup { dirs, out, app, site }
}

fn setup() -> Setup {
    setup_with(site())
}

fn names(app: &App) -> Vec<String> {
    app.left.items.iter().map(|i| i.name.clone()).collect()
}

fn title(app: &App) -> String {
    zxsn::layout::title(&app.left.source)
}

fn go(app: &mut App, name: &str) {
    let i = app.left.items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", names(app)));
    app.left.move_to(i);
}

fn open(app: &mut App, name: &str) {
    go(app, name);
    app.handle(Action::Enter).unwrap();
}

/// The drive menu's ZXDB row (TOSEC's and sinclairql.net's follow), up to the question.
fn to_question(app: &mut App) {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    // TOSEC is the one before it.
    app.handle(Action::Up).unwrap();
    let _ = app.handle(Action::Enter);
}

/// The drive menu's ZXDB row when the download fails: its message.
fn open_err(app: &mut App) -> String {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    // sinclairql.net's row is the last.
    app.handle(Action::Up).unwrap();
    // TOSEC is the one before it.
    app.handle(Action::Up).unwrap();
    app.handle(Action::Enter).unwrap_err()
}

/// The ZXDB root on the left panel: the database is downloaded when it is not there.
fn to_root(app: &mut App) {
    to_question(app);
    if matches!(app.mode, Mode::Dialog(_)) {
        app.handle(Action::Enter).unwrap();
    }
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(title(app), "ZXDB/");
}

const HOH: &str = "Head over Heels (1987)(Ocean Software Ltd)";

fn to_hoh(app: &mut App) {
    to_root(app);
    open(app, "ZX Spectrum 48K");
    open(app, "H");
    go(app, HOH);
    app.handle(Action::Enter).unwrap();
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

#[test]
fn the_database_is_downloaded_once_without_a_question_then_kept() {
    let Setup { dirs, mut app, site, .. } = setup();
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(m.rows[m.rows.len() - 4..], [zxsn::drives::Row::Zxaaa, zxsn::drives::Row::Zxdb, zxsn::drives::Row::Tosec, zxsn::drives::Row::QlDist]);
    app.handle(Action::Cancel).unwrap();
    // The first opening downloads at once: no question, one download, the root.
    to_question(&mut app);
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(title(&app), "ZXDB/");
    assert_eq!(site.asked(), [zxdb::update::DUMP_URL]);
    assert_eq!(names(&app), ["..", "ZX Spectrum 48K", "ZX Spectrum 128K", "Pentagon, Scorpion", "ZX80, ZX81", "Other machines"]);
    // A new start (a new program, the same cache), the network gone: no question.
    let down = Arc::new(Site { down: Some(NetError::Status(502)), ..Site::default() });
    let mut app2 = app_with(&dirs, down.clone());
    to_root(&mut app2);
    assert!(down.asked().is_empty());
    open(&mut app2, "ZX Spectrum 128K");
    assert_eq!(names(&app2), ["..", "H"]);
}

#[test]
fn machines_letters_and_programs_come_from_the_index() {
    let Setup { dirs: _keep, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    assert_eq!(title(&app), "ZXDB/ZX Spectrum 48K/");
    assert_eq!(names(&app), ["..", "0-9", "H"]);
    open(&mut app, "H");
    assert_eq!(title(&app), "ZXDB/ZX Spectrum 48K/H/");
    assert_eq!(
        names(&app)[1..],
        [
            "Hard Drivin' (1989)(Domark Ltd)",
            "Head over Heels (1987)(Ocean Software Ltd)",
            "Head over Heels (1996)(Zenobi Software)",
            "Heartland (19xx)(-)",
            "Hunchback Returns (1984)(-)",
        ]
    );
    // A title with no letter or digit first: the `#` folder.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Other machines");
    assert_eq!(names(&app), ["..", "#", "J"]);
    open(&mut app, "#");
    assert_eq!(names(&app)[1..], ["'Allo 'Allo (19xx)(-)"]);
    // Only the dump was asked for.
    assert_eq!(site.asked().len(), 1);
    // `..` at the top goes back to the PC folder.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { .. }));
}

#[test]
fn two_programs_of_one_name_get_their_ids() {
    let sql = String::from_utf8(tiny_sql())
        .unwrap()
        .replace("(5, 'Head over Heels', 0, 3,", "(5, 'Head over Heels', 0, 4,")
        .replace("(5, 0, 1996,", "(5, 0, 1987,")
        .replace("(5, 0, 4, 1)", "(5, 0, 3, 1)");
    let mut s = site();
    s.pages.insert(zxdb::update::DUMP_URL.to_string(), common::zip_stored(&[("d.sql", sql.as_bytes())]));
    let Setup { dirs: _keep, mut app, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 128K");
    open(&mut app, "H");
    let n = names(&app);
    assert_eq!(n.len(), 3, "{n:?}");
    assert_eq!(n[1], HOH);
    assert!(n[2].ends_with(" #5"), "{n:?}");
}

fn up_to_root(app: &mut App) {
    while title(app) != "ZXDB/" {
        app.handle(Action::Parent).unwrap();
    }
}

#[test]
fn program_folder_lists_files_and_denied_ones_have_none() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_hoh(&mut app);
    assert_eq!(title(&app), format!("ZXDB/ZX Spectrum 48K/H/{HOH}/"));
    assert_eq!(names(&app)[1..], ["HeadOverHeels.tap.zip", "HeadOverHeels.tzx.zip", "HeadOverHeels disk.dsk.zip"]);
    // A program whose distribution is denied: no files, the status line says why.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Hard Drivin' (1989)(Domark Ltd)");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("denied"), "{e}");
    assert_eq!(app.error_window(), None, "a note in the status line, not an error window");
    assert_eq!(names(&app), [".."]);
    app.handle(Action::Parent).unwrap();
    // Never released.
    go(&mut app, "Heartland (19xx)(-)");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Never released"), "{e}");
    // A recovered one has its files.
    up_to_root(&mut app);
    open(&mut app, "Other machines");
    open(&mut app, "J");
    open(&mut app, "Jupiter Thing (1990)(-)");
    assert_eq!(names(&app)[1..], ["JupiterThing.tap.zip"]);
}

#[test]
fn enter_downloads_the_zip_and_opens_it_read_only() {
    let Setup { dirs: _keep, mut app, site, .. } = setup();
    to_hoh(&mut app);
    open(&mut app, "HeadOverHeels.tzx.zip");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
    assert_eq!(names(&app), ["..", "HeadOverHeels.tzx"]);
    assert_eq!(site.count(TZX), 1);
    assert!(app.handle(Action::MkDir).is_err());
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::ZxArt { .. }));
    assert_eq!(app.left.current().unwrap().name, "HeadOverHeels.tzx.zip");
    // Again: from the cache.
    app.handle(Action::Enter).unwrap();
    assert_eq!(site.count(TZX), 1);
}

fn site_all_challenged() -> Site {
    let mut s = site();
    for host in ["https://zxinfo.dk/media", "https://spectrumcomputing.co.uk", "https://worldofspectrum.org"] {
        s.pages.insert(format!("{host}/pub/sinclair/games/h/HeadOverHeels.tzx.zip"), CHALLENGE_PAGE.to_vec());
    }
    s
}

#[test]
fn a_browser_check_goes_to_the_next_host_and_is_never_kept() {
    let mut s = site();
    s.pages.insert(TZX.to_string(), CHALLENGE_PAGE.to_vec());
    s.pages.insert("https://spectrumcomputing.co.uk/pub/sinclair/games/h/HeadOverHeels.tzx.zip".into(), tzx_zip());
    let Setup { dirs: _keep, mut app, site, .. } = setup_with(s);
    to_hoh(&mut app);
    open(&mut app, "HeadOverHeels.tzx.zip");
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
    assert_eq!(site.count("spectrumcomputing.co.uk"), 1);

    let Setup { dirs: d2, mut app, .. } = setup_with(site_all_challenged());
    to_hoh(&mut app);
    go(&mut app, "HeadOverHeels.tzx.zip");
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Cannot download: the site asks for a browser check");
    assert!(matches!(&app.left.source, PanelSource::ZxArt { .. }));
    assert!(!d2.path().join("cache/zxdb/pub/sinclair/games/h/HeadOverHeels.tzx.zip").exists());
}

/// A letter copied: programs with no files to give (denied, never released)
/// get their folder all the same, empty, as on zxart.ee.
#[test]
fn programs_without_files_are_copied_as_empty_folders() {
    let Setup { dirs: _keep, mut app, out, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    go(&mut app, "H");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    let _ = app.handle(Action::Enter);
    for name in ["Hard Drivin' (1989)(Domark Ltd)", "Heartland (19xx)(-)"] {
        let d = out.join("H").join(name);
        assert!(d.is_dir(), "{} made", d.display());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0, "{} empty", d.display());
    }
    assert!(out.join("H").join(HOH).join("HeadOverHeels.tzx.zip").is_file());
}

#[test]
fn a_copy_updates_the_database_first_when_github_has_a_newer_dump() {
    assert_eq!(zxdb::update::iso_secs("1970-01-02T00:00:01Z"), Some(86_401));
    assert_eq!(zxdb::update::iso_secs("2026-11-26T10:00:00Z"), Some(1_795_687_200));
    assert_eq!(zxdb::update::iso_secs("nonsense"), None);
    let commits = |date: &str| format!(r#"[{{"sha":"a1","commit":{{"committer":{{"date":"{date}"}}}}}}]"#);
    for (date, again) in [("2001-01-01T00:00:00Z", false), ("2999-01-01T00:00:00Z", true)] {
        let mut s = site();
        s.pages.insert(zxdb::update::COMMITS_URL.to_string(), commits(date).into_bytes());
        let Setup { dirs: _keep, mut app, out, site, .. } = setup_with(s);
        app.right.open_dir(out.clone(), None).unwrap();
        to_hoh(&mut app);
        app.handle(Action::Parent).unwrap();
        go(&mut app, HOH);
        let dumps = site.count(zxdb::update::DUMP_URL);
        app.handle(Action::Copy).unwrap();
        let _ = app.handle(Action::Enter);
        assert!(site.asked().iter().any(|u| u == zxdb::update::COMMITS_URL), "{date}");
        assert_eq!(site.count(zxdb::update::DUMP_URL) > dumps, again, "{date}");
        // The copy went on either way.
        assert!(out.join(HOH).join("HeadOverHeels.tap.zip").is_file(), "{date}");
    }
}

#[test]
fn f5_copies_files_programs_letters_and_machines() {
    let Setup { dirs: _keep, mut app, out, site, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_hoh(&mut app);
    go(&mut app, "HeadOverHeels.tzx.zip");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("HeadOverHeels.tzx.zip")).unwrap(), tzx_zip());
    assert_eq!(site.count(TZX), 1);
    // A program folder: asked first, then its files in a folder of its name
    // (only the .tap and .tzx are on the fake site: the rest is named at the end).
    app.handle(Action::Parent).unwrap();
    go(&mut app, HOH);
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    let _ = app.handle(Action::Enter);
    assert!(out.join(HOH).join("HeadOverHeels.tap.zip").is_file());
    assert_eq!(fs::read(out.join(HOH).join("HeadOverHeels.tzx.zip")).unwrap(), tzx_zip());
    assert!(!out.join(HOH).join("HeadOverHeels disk.dsk.zip").exists());
    // A letter folder is allowed (asked first, with the number of programs).
    app.handle(Action::Parent).unwrap();
    go(&mut app, "H");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!() };
    assert!(format!("{d:?}").contains("Copy 5 programs"), "{d:?}");
    app.handle(Action::Cancel).unwrap();
    // A machine too, as on zxart.ee: asked first with all its programs.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "ZX Spectrum 48K");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!() };
    assert!(format!("{d:?}").contains("Copy 6 programs"), "{d:?}");
    app.handle(Action::Cancel).unwrap();
}

#[test]
fn search_in_a_machine_and_in_all() {
    let Setup { dirs: _keep, mut app, site, .. } = setup();
    to_root(&mut app);
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "head");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "ZXDB/Search head/");
    assert_eq!(names(&app)[1..], ["Head over Heels (1987)(Ocean Software Ltd)", "Head over Heels (1996)(Zenobi Software)"]);
    // Under a machine the search stays in it.
    app.handle(Action::Parent).unwrap();
    open(&mut app, "ZX Spectrum 128K");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "HEAD");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "ZXDB/ZX Spectrum 128K/Search HEAD/");
    assert_eq!(names(&app)[1..], [HOH]);
    open(&mut app, HOH);
    assert_eq!(names(&app).len(), 4);
    // Nothing went to the network but the dump.
    assert_eq!(site.asked().len(), 1);
}

#[test]
fn ctrl_r_updates_at_the_root_only() {
    let Setup { dirs: _keep, mut app, site, .. } = setup();
    to_root(&mut app);
    assert_eq!(site.count("github.com"), 1);
    // Ctrl+R at the root downloads again, without a question.
    app.handle(Action::Reread).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(site.count("github.com"), 2);
    assert_eq!(title(&app), "ZXDB/");
    // Below the root: the folder only, no question.
    open(&mut app, "ZX Spectrum 48K");
    app.handle(Action::Reread).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(site.count("github.com"), 2);
}

#[test]
fn read_only_refusals_and_download_errors_name_the_source() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    for a in [Action::MkDir, Action::Delete, Action::Move, Action::RenameOnly] {
        assert_eq!(app.handle(a).unwrap_err(), "ZXDB is read-only", "{a:?}");
    }
    let mut s = site();
    s.pages.clear();
    s.down = Some(NetError::Status(502));
    let Setup { dirs: _keep, mut app, .. } = setup_with(s);
    let e = open_err(&mut app);
    assert_eq!(e, "github.com answered HTTP 502");
    assert!(matches!(&app.left.source, PanelSource::Pc { .. }));
    // Not a dump: the message says so, nothing is kept.
    let mut s = site();
    s.pages.insert(zxdb::update::DUMP_URL.to_string(), common::zip_stored(&[("readme.txt", b"hello")]));
    let Setup { dirs, mut app, .. } = setup_with(s);
    let e = open_err(&mut app);
    assert!(e.contains("not a ZXDB dump"), "{e}");
    assert!(!dirs.path().join("cache/zxdb-db/index.bin").exists());
}

#[test]
fn info_panel_lines() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    let item = app.left.current().unwrap().clone();
    let l = zxsn::zxart::info_lines(&app, &item);
    for want in ["2024-03-15", "Programs:", "10", "Files:", "8"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
    open(&mut app, "ZX Spectrum 48K");
    open(&mut app, "H");
    go(&mut app, HOH);
    let item = app.left.current().unwrap().clone();
    let l = zxsn::zxart::info_lines(&app, &item);
    for want in ["Head over Heels", "1987", "Ocean Software Ltd", "Jon Ritman, Bernie Drummond", "Arcade Game: Adventure", "ZX-Spectrum 48K/128K", "Available", "0000001", "3"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
    app.handle(Action::Enter).unwrap();
    go(&mut app, "HeadOverHeels.tzx.zip");
    let item = app.left.current().unwrap().clone();
    let l = zxsn::zxart::info_lines(&app, &item);
    for want in ["38,570", "Tape image", "ZX-Spectrum 48K", "Ocean Software Ltd, 1987", "no (Enter"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
}

/// The real dump and files (by hand; needs the network): update, a letter, a file.
#[test]
#[ignore]
fn live_smoke() {
    let dirs = tempfile::tempdir().unwrap();
    fs::create_dir_all(dirs.path().join("out")).unwrap();
    let mut app = app_with(&dirs, Arc::new(zxsn::zxart::net::Http::new()));
    let t = std::time::Instant::now();
    to_root(&mut app);
    println!("database in {:?}: {:?}", t.elapsed(), &names(&app)[1..]);
    open(&mut app, "ZX Spectrum 48K");
    open(&mut app, "H");
    println!("letter H: {} programs", names(&app).len() - 1);
    let name = names(&app).into_iter().find(|n| n.starts_with("Head over Heels")).unwrap();
    open(&mut app, &name);
    println!("{name}: {:?}", &names(&app)[1..]);
    let first = names(&app).into_iter().find(|n| n.ends_with(".zip") || n.ends_with(".tzx")).unwrap();
    go(&mut app, &first);
    let r = app.handle(Action::Enter);
    println!("{first}: {r:?}, opened as zip: {}", matches!(app.left.source, PanelSource::Zip { .. }));
    let cached = walk(&dirs.path().join("cache/zxdb"));
    println!("cached: {cached:?}");
    assert!(!cached.is_empty(), "no file downloaded");
}

fn walk(d: &std::path::Path) -> Vec<(PathBuf, u64)> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk(&p));
            } else {
                v.push((p.clone(), fs::metadata(&p).map(|m| m.len()).unwrap_or(0)));
            }
        }
    }
    v
}

// ------------------------------------------------- a copy of folders, in parallel

const ME: &str = "https://zxinfo.dk/media";

/// The fake host made slow, watched: requests in flight (most at once), bytes served, and a
/// cancel after `cancel_at` requests.
struct SlowSite {
    site: Site,
    delay: std::time::Duration,
    now: std::sync::atomic::AtomicUsize,
    most: std::sync::atomic::AtomicUsize,
    served: std::sync::atomic::AtomicU64,
    calls: std::sync::atomic::AtomicUsize,
    cancel_at: usize,
    pg: Mutex<Option<zxsn::progress::ProgressCtx>>,
}

impl SlowSite {
    fn new(site: Site, delay_ms: u64) -> SlowSite {
        SlowSite {
            site,
            delay: std::time::Duration::from_millis(delay_ms),
            now: Default::default(),
            most: Default::default(),
            served: Default::default(),
            calls: Default::default(),
            cancel_at: usize::MAX,
            pg: Mutex::new(None),
        }
    }
}

impl Fetch for SlowSite {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        use std::sync::atomic::Ordering::SeqCst;
        if url == zxdb::update::DUMP_URL {
            return self.site.get(url, max, seen);
        }
        let n = self.calls.fetch_add(1, SeqCst) + 1;
        if n == self.cancel_at {
            if let Some(pg) = &*self.pg.lock().unwrap() {
                pg.cancel();
            }
        }
        let now = self.now.fetch_add(1, SeqCst) + 1;
        self.most.fetch_max(now, SeqCst);
        std::thread::sleep(self.delay);
        let r = self.site.get(url, max, seen);
        self.now.fetch_sub(1, SeqCst);
        if let Ok(b) = &r {
            self.served.fetch_add(b.len() as u64, SeqCst);
        }
        r
    }
}

fn many_files_site() -> Site {
    let mut s = site();
    for (p, body) in [
        ("/pub/sinclair/games/h/HardDrivin.tzx.zip", "hard"),
        ("/pub/sinclair/games/h/HunchbackReturns.tap.zip", "hunchback"),
        ("/pub/sinclair/games/0-9/3DDeathchase.tap.zip", "deathchase"),
    ] {
        s.pages.insert(format!("{ME}{p}"), common::zip_stored(&[("a.bin", body.as_bytes())]));
    }
    s
}

/// The 48K machine's copy asked for (the question answered), the slow site given.
fn copy_machine(slow: Arc<SlowSite>) -> (tempfile::TempDir, PathBuf, App, Result<(), String>) {
    let dirs = tempfile::tempdir().unwrap();
    let out = dirs.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let mut app = app_with(&dirs, slow.clone());
    *slow.pg.lock().unwrap() = Some(app.progress.clone());
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    go(&mut app, "ZX Spectrum 48K");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    let r = app.handle(Action::Enter);
    (dirs, out, app, r)
}

fn parts(d: &std::path::Path) -> Vec<PathBuf> {
    walk(d).into_iter().map(|(p, _)| p).filter(|p| p.extension().is_some_and(|e| e == "part")).collect()
}

#[test]
fn a_copy_of_folders_downloads_in_parallel_once_each_and_counts_bytes() {
    let slow = Arc::new(SlowSite::new(many_files_site(), 300));
    let (dirs, out, app, r) = copy_machine(slow.clone());
    // Some files are not on the site: the report names them.
    let e = r.unwrap_err();
    assert!(e.contains("Failed:"), "{e}");
    assert!(out.join("ZX Spectrum 48K").is_dir() || walk(&out).len() > 3, "{:?}", walk(&out));
    assert!(slow.most.load(std::sync::atomic::Ordering::SeqCst) >= 2, "downloads one after the other");
    assert!(slow.most.load(std::sync::atomic::Ordering::SeqCst) <= 2, "no more than 2 at a time");
    // Each address once at most (the file two programs share too), the tzx once.
    let asked = slow.site.asked();
    let mut once = asked.clone();
    once.sort();
    once.dedup();
    // A host that has no file is asked for the next one: only misses repeat nothing.
    assert_eq!(once.len(), asked.len(), "{asked:?}");
    assert_eq!(slow.site.count(TZX), 1);
    // The window counted the bytes that came.
    let served = slow.served.load(std::sync::atomic::Ordering::SeqCst);
    assert!(served > 0);
    assert_eq!(app.progress.progress().done(), served);
    assert!(app.progress.progress().lines(std::time::Instant::now(), 70).iter().any(|l| l.contains("Bytes")));
    assert!(parts(dirs.path()).is_empty());
}

#[test]
fn a_cancel_in_a_copy_of_folders_leaves_no_part_and_no_half_file() {
    let mut slow = SlowSite::new(many_files_site(), 80);
    slow.cancel_at = 3;
    let slow = Arc::new(slow);
    let (dirs, out, _app, r) = copy_machine(slow.clone());
    let e = r.unwrap_err();
    assert!(e.contains("Cancelled"), "{e}");
    assert!(parts(dirs.path()).is_empty(), "{:?}", parts(dirs.path()));
    // What was written is whole: a zip the site served.
    let bodies: Vec<Vec<u8>> = slow.site.pages.values().cloned().collect();
    for (p, _) in walk(&out) {
        assert!(bodies.contains(&fs::read(&p).unwrap()), "{}", p.display());
    }
    // Stopped soon: not all the requests were made.
    assert!(slow.calls.load(std::sync::atomic::Ordering::SeqCst) < 12);
}

#[test]
fn explore_marks() {
    let Setup { dirs: _keep, mut app, out, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    open(&mut app, "H");
    eprintln!("{:?}", names(&app));
    for i in 0..app.left.items.len() { if !app.left.items[i].is_parent() { app.left.toggle_mark_at(i); } }
    app.handle(Action::Copy).unwrap();
    let r = app.handle(Action::Enter);
    eprintln!("{r:?}");
    eprintln!("{:?}", app.left.marked.iter().map(|&i| app.left.items[i].name.clone()).collect::<Vec<_>>());
    eprintln!("{:?}", walk(&out));
}
fn marked(app: &App) -> Vec<String> {
    app.left.marked.iter().map(|&i| app.left.items[i].name.clone()).collect()
}

fn mark_all(app: &mut App) {
    for i in 0..app.left.items.len() {
        if !app.left.items[i].is_parent() {
            app.left.toggle_mark_at(i);
        }
    }
}

/// A copy of marked programs: those written whole lose their mark, the one that failed
/// (a file the servers do not have) keeps it, so F5 again takes it.
#[test]
fn copied_programs_lose_their_marks_and_failed_ones_keep_them() {
    let Setup { dirs: _keep, mut app, out, .. } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    open(&mut app, "H");
    mark_all(&mut app);
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Failed: 2"), "{e}");
    assert_eq!(marked(&app), ["Head over Heels (1987)(Ocean Software Ltd)", "Hunchback Returns (1984)(-)"]);
    assert!(out.join("Head over Heels (1996)(Zenobi Software)").is_dir());
}

/// Cancelled during the second letter: the first (written) is unmarked, the second keeps its mark.
#[test]
fn a_cancelled_copy_of_letters_keeps_the_marks_of_the_rest() {
    let mut slow = SlowSite::new(many_files_site(), 80);
    slow.cancel_at = 3;
    let slow = Arc::new(slow);
    let dirs = tempfile::tempdir().unwrap();
    let out = dirs.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let mut app = app_with(&dirs, slow.clone());
    *slow.pg.lock().unwrap() = Some(app.progress.clone());
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "ZX Spectrum 48K");
    let all = names(&app);
    mark_all(&mut app);
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Cancelled"), "{e}");
    assert_eq!(all, ["..", "0-9", "H"]);
    assert_eq!(marked(&app), ["H"]);
}
