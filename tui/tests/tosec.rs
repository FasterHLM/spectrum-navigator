//! The TOSEC panel on the contents pages of archive.org's zips: a fake archive.org
//! serves the file list of the item, the listing of a category (a real one of
//! Music, trimmed, in tests/fixtures/tosec; a small made-up one of Games) and
//! the files; the panel reads a category when it is opened and keeps it. No
//! network; one ignored test uses the real site (run by hand:
//! `cargo test -p zxsn --test tosec -- --ignored --nocapture`).

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{ItemKind, PanelSource, SortMode};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError, TOSEC_ITEM};
use zxsn::zxart::tosec::update::{file_url, files_url, listing_url};
use zxsn::zxart::ZxArt;

fn music_html() -> String {
    fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tosec/music-listing.html")).unwrap()
}

/// The contents page of a zip with `rows` (`path`, size: `None` for a folder), as archive.org writes it.
fn listing_html(cat: &str, rows: &[(&str, Option<u64>)]) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('\'', "&#39;");
    let mut out = String::from("<html><body><table class=\"archext\">\n<tr><th>file<th>as jpg<th>timestamp<th>size</tr>\n");
    out.push_str(&format!("<tr><td>{cat}/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n"));
    for (path, size) in rows {
        match size {
            None => out.push_str(&format!("<tr><td>{}/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n", esc(path))),
            Some(n) => {
                let inner = path.to_string();
                out.push_str(&format!(
                    "<tr><td><a href=\"{}\">{}</a><td><td>2023-09-29 16:49<td id=\"size\">{n}</tr>\n",
                    file_url(cat, &inner).strip_prefix("https:").unwrap(),
                    esc(path)
                ));
            }
        }
    }
    out.push_str("</table></body></html>\n");
    out
}

fn games_html() -> String {
    listing_html(
        "Games",
        &[
            ("Games/3D-Tanx", None),
            ("Games/Ant & Bee", None),
            ("Games/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tap", Some(1234)),
            ("Games/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tzx", Some(1300)),
            ("Games/Zork", None),
            ("Games/Zork/Zork (1984)(Infocom).tap", Some(500)),
            ("Games/Zork/Zork (1984)(Infocom) - manual.pdf", Some(70)),
            ("Games/[x] odd", None),
            ("Games/[x] odd/odd.tap", Some(7)),
        ],
    )
}

fn demos_html() -> String {
    listing_html("Demos", &[("Demos/Cube", None), ("Demos/Cube/Cube (2020)(Me).tap", Some(11)), ("Demos/Zoom", None), ("Demos/Zoom/Zoom.tap", Some(12))])
}

const FILES_JSON: &str = r#"{"result":[
    {"name":"Demos.zip","size":"1000","filecount":"5","format":"ZIP"},
    {"name":"Games.zip","size":"123456","filecount":"10","format":"ZIP"},
    {"name":"Music.zip","size":"205154","filecount":"294","format":"ZIP"},
    {"name":"zx_spectrum_tosec_set_september_2023_meta.xml","size":"1"}
]}"#;

/// A fake archive.org: the pages given, and for any file of a zip its address as the body.
#[derive(Default)]
struct Site {
    pages: Mutex<HashMap<String, Vec<u8>>>,
    asked: Mutex<Vec<String>>,
    down: Option<NetError>,
    /// Files that are not on the site (404).
    missing: Vec<String>,
}

impl Fetch for Site {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        self.asked.lock().unwrap().push(url.to_string());
        if let Some(e) = &self.down {
            return Err(e.clone());
        }
        let page = self.pages.lock().unwrap().get(url).cloned();
        let in_zip = url.strip_prefix(&format!("https://archive.org/download/{TOSEC_ITEM}/")).is_some_and(|r| r.split_once(".zip/").is_some_and(|(_, f)| !f.is_empty()))
            || url.strip_prefix(zx81_url().as_str()).is_some_and(|f| !f.is_empty());
        let body = match page {
            Some(b) => b,
            None if in_zip && !self.missing.iter().any(|m| url.contains(m.as_str())) => url.as_bytes().to_vec(),
            None => return Err(NetError::Status(404)),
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
    fn page(&self, url: String, body: Vec<u8>) {
        self.pages.lock().unwrap().insert(url, body);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn count(&self, part: &str) -> usize {
        self.asked().iter().filter(|u| u.contains(part)).count()
    }

    /// The listings (the pages the panel reads), not the files.
    fn lists(&self) -> usize {
        self.asked().iter().filter(|u| u.ends_with(".zip/") || u.ends_with("/files")).count()
    }
}

/// The address of the one zip of the ZX81 set.
fn zx81_url() -> String {
    listing_url("ZX81/Games")
}

/// The contents page of the ZX81 zip: two categories, the formats of Games together.
fn zx81_html() -> String {
    let root = "Sinclair ZX81 [TOSEC]";
    let p = format!("{root}/Sinclair ZX81 - Games - [P] (TOSEC-v2011-09-24_CM)");
    let m = format!("{root}/Sinclair ZX81 - Games - [Multipart] (TOSEC-v2011-09-24_CM)");
    let d = format!("{root}/Sinclair ZX81 - Demos (TOSEC-v2011-09-24_CM)");
    let mut out = String::from("<table>
<tr><th>file<th>as jpg<th>timestamp<th>size</tr>
");
    for dir in [root.to_string(), p.clone(), m.clone(), d.clone()] {
        out.push_str(&format!("<tr><td>{dir}/<td><td>d<td id=\"size\"></tr>
"));
    }
    for (path, n) in [
        (format!("{p}/Mazogs (1981)(Bug-Byte).zip"), 50),
        (format!("{p}/Mazogs (1981)(Bug-Byte)[a].zip"), 51),
        (format!("{m}/Big One (1983)(X).zip"), 9),
        (format!("{d}/Wave (1982)(Me).zip"), 3),
    ] {
        out.push_str(&format!("<tr><td><a href=\"//x\">{path}</a><td><td>d<td id=\"size\">{n}</tr>
"));
    }
    out + "</table>
"
}

fn site() -> Site {
    let s = Site::default();
    s.page(zx81_url(), zx81_html().into_bytes());
    s.page(files_url(), FILES_JSON.as_bytes().to_vec());
    s.page(listing_url("Music"), music_html().into_bytes());
    s.page(listing_url("Games"), games_html().into_bytes());
    s.page(listing_url("Demos"), demos_html().into_bytes());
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

/// The info column of row `name`.
fn info(app: &App, name: &str) -> String {
    let i = app.left.items.iter().find(|i| i.name == name).unwrap();
    match &i.kind {
        ItemKind::ZxArt(r) => r.info.clone(),
        _ => panic!(),
    }
}

fn size(app: &App, name: &str) -> Option<u64> {
    let i = app.left.items.iter().find(|i| i.name == name).unwrap();
    match &i.kind {
        ItemKind::ZxArt(r) => r.size(),
        _ => panic!(),
    }
}

/// The drive menu's TOSEC row (the one before the last: sinclairql.net's follows), opened.
fn to_root_result(app: &mut App) -> Result<(), String> {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    app.handle(Action::Up).unwrap();
    app.handle(Action::Enter)
}

/// The TOSEC root, then down its tree to the folder of the categories.
fn to_root(app: &mut App) {
    to_root_result(app).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(title(app), "TOSEC/");
    assert_eq!(names(app), ["..", "Sinclair"]);
    open(app, "Sinclair");
    assert_eq!(names(app), ["..", "QL", "ZX Spectrum", "ZX81"]);
    open(app, "ZX Spectrum");
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(title(app), CATS);
}

/// The title of the folder of the categories.
const CATS: &str = "TOSEC/Sinclair/ZX Spectrum/";

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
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

fn walk(d: &std::path::Path) -> Vec<String> {
    fn rec(d: &std::path::Path, base: &std::path::Path, out: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.push(format!("{rel}/"));
                rec(&p, base, out);
            } else {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    rec(d, d, &mut out);
    out.sort();
    out
}

// ------------------------------------------------------------------ the listing

#[test]
fn the_fixture_rows_become_the_urls_the_panel_asks() {
    // Every link of the real page is the address built from its text.
    let html = music_html();
    let mut n = 0;
    for chunk in html.split("<tr>").skip(1).filter(|c| c.starts_with("<td><a href=\"")) {
        let rest = &chunk["<td><a href=\"".len()..];
        let (href, rest) = rest.split_once("\">").unwrap();
        let text = rest.split_once("</a>").unwrap().0;
        let text = text.replace("&amp;", "&").replace("&#39;", "'");
        assert_eq!(format!("https:{href}"), file_url("Music", &text), "{text}");
        n += 1;
    }
    assert_eq!(n, 168);
}

// ------------------------------------------------------------------ the panel

#[test]
fn the_row_is_in_the_menu_and_the_first_opening_reads_the_categories_without_a_question() {
    let Setup { dirs, mut app, site, .. } = setup();
    app.handle(Action::Drives(Side::Left)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!() };
    assert_eq!(m.rows[m.rows.len() - 2..], [zxsn::drives::Row::Tosec, zxsn::drives::Row::QlDist]);
    app.handle(Action::Cancel).unwrap();
    to_root(&mut app);
    assert_eq!(site.asked(), [files_url()]);
    // The zips of the item, not its other files.
    assert_eq!(names(&app), ["..", "Demos", "Games", "Music"]);
    assert!(dirs.path().join("cache/tosec-db/categories.txt").is_file());
    // A new start with the network gone: from the cache folder.
    let down = Arc::new(Site { down: Some(NetError::Status(502)), ..Site::default() });
    let mut app2 = app_with(&dirs, down.clone());
    to_root(&mut app2);
    assert!(down.asked().is_empty());
    assert_eq!(names(&app2), ["..", "Demos", "Games", "Music"]);
}

#[test]
fn without_archive_org_the_known_categories_are_listed() {
    let s = Site { down: Some(NetError::Status(503)), ..Site::default() };
    let Setup { dirs, mut app, site, .. } = setup_with(s);
    to_root(&mut app);
    assert_eq!(
        names(&app)[1..],
        ["Applications", "Books", "Compilations", "Covertapes", "Demos", "Documentation", "Educational", "Firmware", "Games", "Magazines", "Music"]
    );
    // Not kept: the next start asks again.
    assert!(!dirs.path().join("cache/tosec-db/categories.txt").exists());
    // Asked again as every request is (net::RETRY_WAITS), then given up.
    assert_eq!(site.asked().len(), 1 + zxsn::zxart::net::RETRY_WAITS.len());
    // A category cannot be read: the message names the site, the panel stays.
    go(&mut app, "Games");
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "archive.org answered HTTP 503");
    assert_eq!(title(&app), CATS);
}

#[test]
fn a_category_is_read_when_opened_and_kept() {
    let Setup { dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    assert_eq!(site.lists(), 1);
    open(&mut app, "Music");
    // One request for the listing, no question.
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(site.lists(), 2);
    assert_eq!(site.count("Music.zip/"), 1);
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Music/");
    let letters: Vec<String> = ["0-9"].into_iter().map(String::from).chain(('A'..='P').chain('R'..='U').map(String::from)).collect();
    assert_eq!(names(&app)[1..], letters);
    assert!(dirs.path().join("cache/tosec-db/Music.bin").is_file());
    // Back and in again: memory, no request.
    app.handle(Action::Parent).unwrap();
    open(&mut app, "Music");
    assert_eq!(site.lists(), 2);
    // A new start with the network gone: the cache folder.
    let down = Arc::new(Site { down: Some(NetError::Status(502)), ..Site::default() });
    let mut app2 = app_with(&dirs, down.clone());
    to_root(&mut app2);
    open(&mut app2, "Music");
    assert_eq!(names(&app2)[1..], letters);
    assert!(down.asked().is_empty());
    open(&mut app2, "0-9");
    assert_eq!(names(&app2)[1..], ["128 Music", "3 Mega-Tunes", "48 Funkbox", "8-Bit Bach"]);
}

#[test]
fn letters_titles_and_files() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Music");
    open(&mut app, "0-9");
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Music/0-9/");
    assert_eq!(names(&app)[1..], ["128 Music", "3 Mega-Tunes", "48 Funkbox", "8-Bit Bach"]);
    // The info column of a title: its files.
    assert_eq!(info(&app, "8-Bit Bach"), "2 files");
    assert_eq!(info(&app, "3 Mega-Tunes"), "1 file");
    open(&mut app, "8-Bit Bach");
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Music/0-9/8-Bit Bach/");
    assert_eq!(names(&app)[1..], ["8-Bit Bach (2013)(Parsons, Neil)(128K)(ES)(en).tap", "8-Bit Bach (2013)(Parsons, Neil)(128K)(ES)(en).tzx"]);
    assert_eq!(size(&app, "8-Bit Bach (2013)(Parsons, Neil)(128K)(ES)(en).tap"), Some(34343));
    assert_eq!(size(&app, "8-Bit Bach (2013)(Parsons, Neil)(128K)(ES)(en).tzx"), Some(34377));
    assert_eq!(info(&app, "8-Bit Bach (2013)(Parsons, Neil)(128K)(ES)(en).tap"), "");
    // `..` up to the root and out.
    for _ in 0..2 {
        app.handle(Action::Parent).unwrap();
    }
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Music/");
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), CATS);
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "TOSEC/Sinclair/");
    app.handle(Action::Parent).unwrap();
    assert_eq!(title(&app), "TOSEC/");
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { .. }));
}

#[test]
fn names_with_entities_and_folders_without_files() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    assert_eq!(names(&app)[1..], ["#", "0-9", "A", "Z"]);
    open(&mut app, "A");
    assert_eq!(names(&app)[1..], ["Ant & Bee"]);
    open(&mut app, "Ant & Bee");
    assert_eq!(names(&app)[1..], ["Ant & Bee (1983)(Sinclair)[a].tap", "Ant & Bee (1983)(Sinclair)[a].tzx"]);
    for _ in 0..2 {
        app.handle(Action::Parent).unwrap();
    }
    open(&mut app, "0-9");
    assert_eq!(info(&app, "3D-Tanx"), "0 files");
    open(&mut app, "3D-Tanx");
    assert_eq!(names(&app), [".."]);
}

fn tap() -> Vec<u8> {
    let mut v = vec![19, 0];
    let mut header = vec![0u8, 3];
    header.extend_from_slice(b"test      ");
    header.extend_from_slice(&[4, 0, 0, 0, 4, 0]);
    let sum = header.iter().fold(0u8, |a, b| a ^ b);
    v.extend(header);
    v.push(sum);
    v.extend_from_slice(&[6, 0, 0xFF, 1, 2, 3, 4, 0xFF ^ 1 ^ 2 ^ 3 ^ 4]);
    v
}

#[test]
fn enter_downloads_an_image_and_opens_it_read_only_and_leaves_other_files_alone() {
    let s = site();
    s.page(file_url("Games", "Games/Zork/Zork (1984)(Infocom).tap"), tap());
    let Setup { dirs, mut app, site, .. } = setup_with(s);
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "Z");
    open(&mut app, "Zork");
    // A manual is no image: nothing is asked.
    let before = site.asked().len();
    go(&mut app, "Zork (1984)(Infocom) - manual.pdf");
    app.handle(Action::Enter).unwrap();
    assert_eq!(site.asked().len(), before);
    assert!(matches!(&app.left.source, PanelSource::ZxArt { .. }));
    // A tape opens from the cache.
    let url = file_url("Games", "Games/Zork/Zork (1984)(Infocom).tap");
    open(&mut app, "Zork (1984)(Infocom).tap");
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    assert_eq!(site.count(&url), 1);
    assert!(dirs.path().join("cache/tosec/Games/Zork/Zork (1984)(Infocom).tap").is_file());
    assert!(app.handle(Action::MkDir).is_err());
    // Back to the title, the cursor on the file; again: no new request.
    app.handle(Action::Parent).unwrap();
    assert!(matches!(&app.left.source, PanelSource::ZxArt { .. }));
    assert_eq!(app.left.current().unwrap().name, "Zork (1984)(Infocom).tap");
    app.handle(Action::Enter).unwrap();
    assert_eq!(site.count(&url), 1);
}

#[test]
fn f3_views_a_file_from_the_cache_or_downloads_it() {
    let Setup { dirs: _keep, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "#");
    open(&mut app, "[x] odd");
    go(&mut app, "odd.tap");
    let item = app.left.current().unwrap().clone();
    // Not asked for when only the cache is looked at.
    assert_eq!(zxsn::zxart::file_data(&app, &item, false).unwrap(), None);
    let before = site.asked().len();
    let (name, data) = zxsn::zxart::file_data(&app, &item, true).unwrap().unwrap();
    assert_eq!(name, "odd.tap");
    assert_eq!(data, file_url("Games", "Games/[x] odd/odd.tap").into_bytes());
    assert_eq!(site.asked().len(), before + 1);
    assert!(zxsn::zxart::file_data(&app, &item, false).unwrap().is_some());
}

// ------------------------------------------------------------------ Ctrl+R, search, refusals

#[test]
fn ctrl_r_reads_the_lists_again() {
    let Setup { dirs, mut app, site, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    assert_eq!(site.lists(), 2);
    // Inside a category: its listing again (the site has a new title), nothing else.
    site.page(listing_url("Games"), listing_html("Games", &[("Games/Ant & Bee", None), ("Games/Ant & Bee/a.tap", Some(1)), ("Games/Atic Atac", None)]).into_bytes());
    app.handle(Action::Reread).unwrap();
    assert_eq!(site.lists(), 3);
    assert_eq!(site.count("Games.zip/"), 2);
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Games/A/");
    assert_eq!(names(&app)[1..], ["Ant & Bee", "Atic Atac"]);
    // The stored date comes along with the listing.
    assert!(dirs.path().join("cache/tosec-db/Games.bin").is_file());
    open(&mut app, "Ant & Bee");
    assert_eq!(names(&app)[1..], ["a.tap"]);
    // At the root: the categories again, the listings dropped (read again when opened).
    open_root_again(&mut app);
    open(&mut app, "Music");
    let music = dirs.path().join("cache/tosec-db/Music.bin");
    assert!(music.is_file());
    app.handle(Action::Parent).unwrap();
    site.page(files_url(), br#"{"result":[{"name":"Music.zip","size":"1","filecount":"1"},{"name":"Zines.zip","size":"1","filecount":"1"}]}"#.to_vec());
    app.handle(Action::Reread).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(names(&app), ["..", "Music", "Zines"]);
    assert!(!music.exists(), "listings are dropped");
    assert!(!dirs.path().join("cache/tosec-db/Games.bin").exists());
    open(&mut app, "Music");
    assert_eq!(site.count("Music.zip/"), 2);
    // A failed Ctrl+R keeps what was there.
    let down = Arc::new(Site { down: Some(NetError::Status(500)), ..Site::default() });
    let mut app2 = app_with(&dirs, down);
    to_root(&mut app2);
    assert_eq!(names(&app2), ["..", "Music", "Zines"]);
    let e = app2.handle(Action::Reread).unwrap_err();
    assert_eq!(e, "archive.org answered HTTP 500");
    assert_eq!(names(&app2), ["..", "Music", "Zines"]);
}

fn open_root_again(app: &mut App) {
    while title(app) != CATS {
        app.handle(Action::Parent).unwrap();
    }
}

#[test]
fn the_zx81_set_is_split_into_categories_and_copied_from_its_zip() {
    let Setup { dirs, mut app, out, site } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root_result(&mut app).unwrap();
    open(&mut app, "Sinclair");
    open(&mut app, "ZX81");
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX81/");
    assert_eq!(names(&app), ["..", "Demos", "Games"]);
    // One read of the zip gives every category.
    assert_eq!(site.count(&zx81_url()), 1);
    open(&mut app, "Games");
    assert_eq!(names(&app), ["..", "B", "M"]);
    open(&mut app, "M");
    assert_eq!(info(&app, "Mazogs"), "2 files");
    open(&mut app, "Mazogs");
    assert_eq!(names(&app), ["..", "Mazogs (1981)(Bug-Byte).zip", "Mazogs (1981)(Bug-Byte)[a].zip"]);
    assert_eq!(size(&app, "Mazogs (1981)(Bug-Byte)[a].zip"), Some(51));
    assert_eq!(site.count(&zx81_url()), 1);
    // F5 of the machine: its folders, the files from inside the one zip.
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    app.handle(Action::Parent).unwrap();
    go(&mut app, "ZX81");
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Done: copied 4 files"), "{e}");
    let got = fs::read(out.join("ZX81/Games/M/Mazogs/Mazogs (1981)(Bug-Byte)[a].zip")).unwrap();
    let want = format!("{}Sinclair%20ZX81%20%5BTOSEC%5D%2FSinclair%20ZX81%20-%20Games%20-%20%5BP%5D%20%28TOSEC-v2011-09-24_CM%29%2FMazogs%20%281981%29%28Bug-Byte%29%5Ba%5D.zip", zx81_url());
    assert_eq!(String::from_utf8(got).unwrap(), want);
    assert!(out.join("ZX81/Demos/W/Wave/Wave (1982)(Me).zip").is_file());
    assert!(out.join("ZX81/Games/B/Big One/Big One (1983)(X).zip").is_file());
    // A new start: from the cache folder, nothing asked.
    let down = Arc::new(Site { down: Some(NetError::Status(502)), ..Site::default() });
    let mut app2 = app_with(&dirs, down.clone());
    to_root_result(&mut app2).unwrap();
    open(&mut app2, "Sinclair");
    open(&mut app2, "ZX81");
    open(&mut app2, "Games");
    assert_eq!(names(&app2), ["..", "B", "M"]);
    assert!(down.asked().is_empty());
}

#[test]
fn search_in_a_category_only() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    // At the root: a note, no error window.
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "ant");
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, zxsn::zxart::tosec::OPEN_CATEGORY);
    assert_eq!(app.error_window(), None);
    assert_eq!(title(&app), CATS);
    open(&mut app, "Games");
    open(&mut app, "Z");
    app.handle(Action::Find).unwrap();
    type_text(&mut app, "AN");
    app.handle(Action::Enter).unwrap();
    assert_eq!(title(&app), "TOSEC/Sinclair/ZX Spectrum/Games/Search AN/");
    assert_eq!(names(&app)[1..], ["3D-Tanx", "Ant & Bee"]);
    assert_eq!(info(&app, "Ant & Bee"), "2 files");
    open(&mut app, "Ant & Bee");
    assert_eq!(names(&app).len(), 3);
}

#[test]
fn read_only_refusals() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    open(&mut app, "Games");
    for a in [Action::MkDir, Action::Delete, Action::Move, Action::RenameOnly] {
        assert_eq!(app.handle(a).unwrap_err(), "TOSEC is read-only", "{a:?}");
    }
}

#[test]
fn info_panel_lines() {
    let Setup { dirs: _keep, mut app, .. } = setup();
    to_root(&mut app);
    let lines = |app: &App| zxsn::zxart::info_lines(app, &app.left.current().unwrap().clone());
    go(&mut app, "..");
    let l = lines(&app);
    for want in ["TOSEC", "September 2023", "archive.org", "Categories: 3", "Ctrl+R"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
    go(&mut app, "Games");
    let l = lines(&app);
    assert!(l.iter().any(|x| x.contains("123,456 bytes")), "{l:?}");
    app.handle(Action::Enter).unwrap();
    go(&mut app, "..");
    let l = lines(&app);
    for want in ["Titles:", "4", "Files:", "5", "Listing:"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
    open(&mut app, "Z");
    open(&mut app, "Zork");
    go(&mut app, "Zork (1984)(Infocom).tap");
    let l = lines(&app);
    for want in ["500 bytes", "Zork", "Games", "no (Enter"] {
        assert!(l.iter().any(|x| x.contains(want)), "{want} in {l:?}");
    }
}

// ------------------------------------------------------------------ F5

fn zork_tap() -> String {
    file_url("Games", "Games/Zork/Zork (1984)(Infocom).tap")
}

#[test]
fn f5_copies_files_titles_letters_and_categories() {
    let Setup { dirs: _keep, mut app, out, site } = setup();
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "Z");
    open(&mut app, "Zork");
    // A file: as it is.
    go(&mut app, "Zork (1984)(Infocom).tap");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(out.join("Zork (1984)(Infocom).tap")).unwrap(), zork_tap().into_bytes());
    assert_eq!(site.count(&zork_tap()), 1);
    // A title folder: asked first, then a folder of its name.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Zork");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!() };
    let text = format!("{d:?}");
    assert!(text.contains("Copy 1 titles from TOSEC") && text.contains("2 files, 570 bytes"), "{text}");
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 2 files");
    assert_eq!(fs::read(out.join("Zork").join("Zork (1984)(Infocom).tap")).unwrap(), zork_tap().into_bytes());
    assert!(out.join("Zork").join("Zork (1984)(Infocom) - manual.pdf").is_file());
    // Again: the files there of their listed sizes are not asked for (the fake
    // site's files are not of them: made so here).
    let tap = out.join("Zork").join("Zork (1984)(Infocom).tap");
    fs::write(&tap, [b'T'; 500]).unwrap();
    fs::write(out.join("Zork").join("Zork (1984)(Infocom) - manual.pdf"), [b'P'; 70]).unwrap();
    let asked = site.asked().len();
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 0 files, 2 there already");
    assert_eq!(site.asked().len(), asked);
    // They were looked for first: the window counts only the files to download.
    let p = app.progress.progress();
    assert_eq!((p.files, p.completed, p.file_no), (0, 0, 0));
    // One cut short (a copy stopped midway): copied again, the other one stays.
    fs::write(&tap, [b'T'; 200]).unwrap();
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 1 files, 1 there already");
    assert_eq!(fs::read(&tap).unwrap(), zork_tap().into_bytes());
    let p = app.progress.progress();
    assert_eq!((p.files, p.completed), (1, 1));
    assert!(p.lines(std::time::Instant::now(), 60).join("\n").contains("Files 1 of 1"));
    // No half-written file is left beside it.
    assert!(!out.join("Zork").join("Zork (1984)(Infocom).tap.sn-part").exists());
    // A letter: `Letter/Title/file`, a title with no files as an empty folder.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "0-9");
    app.handle(Action::Copy).unwrap();
    app.handle(Action::Enter).unwrap_err();
    assert!(out.join("0-9").join("3D-Tanx").is_dir());
    assert_eq!(fs::read_dir(out.join("0-9").join("3D-Tanx")).unwrap().count(), 0);
    // A whole category: `Category/Letter/Title/file`.
    app.handle(Action::Parent).unwrap();
    go(&mut app, "Games");
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!() };
    let text = format!("{d:?}");
    assert!(text.contains("Copy 4 titles from TOSEC") && text.contains("5 files, 3,111 bytes"), "{text}");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Done: copied 5 files"), "{e}");
    // The window counted the files (a title may have hundreds), not the titles.
    let p = app.progress.progress();
    assert_eq!((p.unit, p.files, p.completed), ("Files", 5, 5));
    let all = p.lines(std::time::Instant::now(), 60).join("\n");
    assert!(all.contains("Files 5 of 5"), "{all}");
    let tree = walk(&out.join("Games"));
    assert_eq!(
        tree,
        [
            "#/",
            "#/[x] odd/",
            "#/[x] odd/odd.tap",
            "0-9/",
            "0-9/3D-Tanx/",
            "A/",
            "A/Ant & Bee/",
            "A/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tap",
            "A/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tzx",
            "Z/",
            "Z/Zork/",
            "Z/Zork/Zork (1984)(Infocom) - manual.pdf",
            "Z/Zork/Zork (1984)(Infocom).tap",
        ]
    );
    assert_eq!(fs::read(out.join("Games/A/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tzx")).unwrap(), file_url("Games", "Games/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tzx").into_bytes());
}

#[test]
fn the_root_copies_every_category() {
    let s = site();
    // Only the small ones are on the fake site: Music is left out of the item.
    s.page(files_url(), br#"{"result":[{"name":"Demos.zip","size":"1","filecount":"4"},{"name":"Games.zip","size":"1","filecount":"9"}]}"#.to_vec());
    let Setup { dirs: _keep, mut app, out, .. } = setup_with(s);
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    mark_all(&mut app);
    app.handle(Action::Copy).unwrap();
    let Mode::Dialog(d) = &app.mode else { panic!() };
    let text = format!("{d:?}");
    assert!(text.contains("Copy 6 titles from TOSEC") && text.contains("7 files"), "{text}");
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.starts_with("Done: copied 7 files"), "{e}");
    assert!(out.join("Demos/C/Cube/Cube (2020)(Me).tap").is_file());
    assert!(out.join("Demos/Z/Zoom/Zoom.tap").is_file());
    assert!(out.join("Games/A/Ant & Bee").is_dir());
    // Copied picks lose their marks.
    assert_eq!(marked(&app), Vec::<String>::new());
}

#[test]
fn copied_titles_lose_their_marks_and_failed_ones_keep_them() {
    let s = Site { missing: vec!["odd.tap".into()], ..site() };
    let Setup { dirs: _keep, mut app, out, .. } = setup_with(s);
    app.right.open_dir(out.clone(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "#");
    mark_all(&mut app);
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Failed: 1") && e.contains("odd.tap: not in the TOSEC set"), "{e}");
    assert_eq!(marked(&app), ["[x] odd"]);
    assert!(!out.join("#").join("[x] odd").join("odd.tap").exists());
}

#[test]
fn f5_into_an_sd_image_keeps_the_folders() {
    let Setup { dirs, mut app, site, .. } = setup();
    let img = dirs.path().join("t.img");
    zxsn_core::sd::create_image(&img, 64).unwrap();
    app.right.open_sd(img.clone(), String::new(), None).unwrap();
    to_root(&mut app);
    open(&mut app, "Games");
    open(&mut app, "A");
    go(&mut app, "Ant & Bee");
    app.handle(Action::Copy).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(_)));
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 2 files");
    let path = "Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tap";
    let data = zxsn_core::sd::read_file(&img, path, 1 << 20).unwrap();
    assert_eq!(data, file_url("Games", "Games/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tap").into_bytes());
    // Again: there already, nothing asked.
    let asked = site.asked().len();
    app.handle(Action::Copy).unwrap();
    let e = app.handle(Action::Enter).unwrap_err();
    assert_eq!(e, "Done: copied 0 files, 2 there already");
    assert_eq!(site.asked().len(), asked);
    // They were looked for first: the window counts only the files to download.
    let p = app.progress.progress();
    assert_eq!((p.files, p.completed, p.file_no), (0, 0, 0));
    // A single file goes in too.
    open(&mut app, "Ant & Bee");
    go(&mut app, "Ant & Bee (1983)(Sinclair)[a].tzx");
    app.handle(Action::Copy).unwrap();
    assert!(zxsn_core::sd::read_file(&img, "Ant & Bee (1983)(Sinclair)[a].tzx", 1 << 20).is_ok());
}

// ------------------------------------------------------------------ the real site

/// The real item (by hand; needs the network): the categories, Music (small), one file.
#[test]
#[ignore]
fn live_smoke() {
    let dirs = tempfile::tempdir().unwrap();
    fs::create_dir_all(dirs.path().join("out")).unwrap();
    let mut app = app_with(&dirs, Arc::new(zxsn::zxart::net::Http::new()));
    let t = std::time::Instant::now();
    to_root(&mut app);
    println!("categories in {:?}: {:?}", t.elapsed(), &names(&app)[1..]);
    assert!(names(&app).contains(&"Music".to_string()));
    let t = std::time::Instant::now();
    open(&mut app, "Music");
    println!("Music listing in {:?}: {:?}", t.elapsed(), &names(&app)[1..]);
    open(&mut app, "0-9");
    println!("titles: {:?}", &names(&app)[1..]);
    open(&mut app, "8-Bit Bach");
    println!("files: {:?}", &names(&app)[1..]);
    let tap = names(&app).into_iter().find(|n| n.ends_with(".tap")).unwrap();
    go(&mut app, &tap);
    let item = app.left.current().unwrap().clone();
    let (name, data) = zxsn::zxart::file_data(&app, &item, true).unwrap().unwrap();
    println!("{name}: {} bytes, starts {:02X?}", data.len(), &data[..data.len().min(8)]);
    assert!(!data.is_empty() && data.len() as u64 == size(&app, &tap).unwrap());
    // The ZX81 and QL sets: one zip each.
    for m in ["ZX81", "QL"] {
        while title(&app) != "TOSEC/Sinclair/" {
            app.handle(Action::Parent).unwrap();
        }
        let t = std::time::Instant::now();
        open(&mut app, m);
        println!("{m} categories in {:?}: {:?}", t.elapsed(), &names(&app)[1..]);
        open(&mut app, "Games");
        let letter = names(&app).last().unwrap().clone();
        open(&mut app, &letter);
        let first = names(&app)[1].clone();
        println!("{m} {letter}: {} titles, first {first}", names(&app).len() - 1);
        open(&mut app, &first);
        let file = names(&app)[1].clone();
        go(&mut app, &file);
        let item = app.left.current().unwrap().clone();
        let (name, data) = zxsn::zxart::file_data(&app, &item, true).unwrap().unwrap();
        println!("{name}: {} bytes, starts {:02X?}", data.len(), &data[..data.len().min(4)]);
        assert!(data.starts_with(b"PK") && data.len() as u64 == size(&app, &file).unwrap());
    }
    let kept = walk(&dirs.path().join("cache"));
    println!("cache: {kept:?}");
}
