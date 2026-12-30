//! The sinclairql.net panel: a fake site with a small zip that is given only in parts. No
//! network; one ignored test asks the real site for its list and one game (run by hand:
//! `cargo test -p zxsn --test qldist -- --ignored --nocapture`).

mod common;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::zip_stored;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::{PanelSource, SortMode};
use zxsn::zxart::cache::FileCache;
use zxsn::zxart::net::{Fetch, NetError};
use zxsn::zxart::qldist::URL;
use zxsn::zxart::ZxArt;

/// A zip with packed files, folders, an extra field only in the local headers, as the site's.
fn big_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = out.len() as u32;
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(data).unwrap();
        let (packed, method) = if data.is_empty() { (Vec::new(), 0u16) } else { (z.finish().unwrap(), 8) };
        let mut head = Vec::new();
        head.extend(20u16.to_le_bytes());
        head.extend(0u16.to_le_bytes());
        head.extend(method.to_le_bytes());
        head.extend([0; 4]);
        head.extend(crc32(data).to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(9u16.to_le_bytes());
        out.extend(name.as_bytes());
        out.extend([7; 9]);
        out.extend(&packed);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&head);
        list.extend([0; 12]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

#[derive(Default)]
struct Site {
    zip: Mutex<Vec<u8>>,
    asked: Mutex<Vec<String>>,
    wait: Mutex<u64>,
}

impl Fetch for Site {
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        let part = url.strip_prefix(URL).and_then(|r| r.strip_prefix("#bytes=")).expect("only parts of the zip are asked for").to_string();
        self.asked.lock().unwrap().push(part.clone());
        let zip = self.zip.lock().unwrap();
        let (from, to) = part.split_once('-').unwrap();
        let to: usize = to.parse().unwrap();
        let body = match from.parse::<usize>() {
            Ok(from) => zip[from..(to + 1).min(zip.len())].to_vec(),
            Err(_) => zip[zip.len().saturating_sub(to)..].to_vec(),
        };
        if body.len() as u64 > max {
            return Err(NetError::TooLarge);
        }
        // Time for the copy to come to the file it waits for.
        std::thread::sleep(std::time::Duration::from_millis(*self.wait.lock().unwrap()));
        if !seen(body.len() as u64) {
            return Err(NetError::Stopped);
        }
        Ok(body)
    }
}

fn set() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("THE_DISTRIBUTION/", vec![]),
        ("THE_DISTRIBUTION/index.htm", b"<html>".to_vec()),
        ("THE_DISTRIBUTION/gms/QXL.WIN", vec![1; 5000]),
        ("THE_DISTRIBUTION/gms/zips/", vec![]),
        ("THE_DISTRIBUTION/gms/zips/maze3d.zip", zip_stored(&[("maze_bas", b"10 REMark maze"), ("boot", b"1")])),
        ("THE_DISTRIBUTION/gms/zips/Arcanoid.zip", zip_stored(&[("a_exe", b"arc")])),
        ("THE_DISTRIBUTION/emu/zips/README.TXT", b"about the zips".to_vec()),
        ("THE_DISTRIBUTION/emu/zips/GRAPHICS/draw.zip", zip_stored(&[("draw_exe", &[3; 900])])),
        ("THE_DISTRIBUTION/emu/zips/PROGS/PAINTER/paint.zip", zip_stored(&[("p", b"paint")])),
        ("THE_DISTRIBUTION/emu/zips/../../evil.zip", b"evil".to_vec()),
    ]
}

struct Setup {
    dirs: tempfile::TempDir,
    out: PathBuf,
    app: App,
    site: Arc<Site>,
}

fn app_with(dirs: &tempfile::TempDir, site: Arc<dyn Fetch>) -> App {
    let home = dirs.path().join("home");
    let out = dirs.path().join("out");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&out).unwrap();
    let mut app = App::new(home, out).unwrap();
    app.set_drives(Vec::new());
    app.zxart = ZxArt::with(site, FileCache::new(dirs.path().join("cache"), 1 << 24));
    app.left.sort = SortMode::Unsorted;
    app
}

fn setup() -> Setup {
    let dirs = tempfile::tempdir().unwrap();
    let site = Arc::new(Site { zip: Mutex::new(big_zip(&set())), ..Default::default() });
    let app = app_with(&dirs, site.clone());
    let out = dirs.path().join("out");
    Setup { dirs, out, app, site }
}

fn names(app: &App) -> Vec<String> {
    app.left.items.iter().map(|i| i.name.clone()).collect()
}

fn title(app: &App) -> String {
    zxsn::layout::title(&app.left.source)
}

fn open(app: &mut App, name: &str) {
    let i = app.left.items.iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", names(app)));
    app.left.move_to(i);
    app.handle(Action::Enter).unwrap();
}

/// The last row of the drive menu.
fn to_root(app: &mut App) {
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::End).unwrap();
    app.handle(Action::Enter).unwrap();
}

#[test]
fn folders_and_a_game() {
    let mut s = setup();
    to_root(&mut s.app);
    assert_eq!((title(&s.app).as_str(), names(&s.app)), ("sinclairql.net/", vec!["..".into(), "Games".into(), "Programs".to_string()]));
    open(&mut s.app, "Programs");
    assert_eq!(names(&s.app), ["..", "GRAPHICS", "PROGS", "README.TXT"], "no path that climbs out");
    open(&mut s.app, "PROGS");
    assert_eq!(names(&s.app), ["..", "PAINTER"]);
    open(&mut s.app, "..");
    open(&mut s.app, "..");
    open(&mut s.app, "Games");
    assert_eq!(names(&s.app), ["..", "Arcanoid.zip", "maze3d.zip"]);
    assert_eq!(s.site.asked.lock().unwrap().len(), 1, "the list is read once");
    open(&mut s.app, "maze3d.zip");
    assert!(matches!(s.app.left.source, PanelSource::Zip { .. }), "{}", title(&s.app));
    assert_eq!(names(&s.app), ["..", "maze_bas", "boot"]);
    open(&mut s.app, "..");
    assert_eq!(title(&s.app), "sinclairql.net/Games/");
    assert_eq!(s.site.asked.lock().unwrap().len(), 2, "the game is one request");
    // Another start: the list comes from the cache.
    let mut app = app_with(&s.dirs, s.site.clone());
    to_root(&mut app);
    assert_eq!(names(&app).len(), 3);
    assert_eq!(s.site.asked.lock().unwrap().len(), 2);
    app.handle(Action::Reread).unwrap();
    assert_eq!(s.site.asked.lock().unwrap().len(), 3, "Ctrl+R asks the site");
}

#[test]
fn a_folder_is_copied() {
    let mut s = setup();
    to_root(&mut s.app);
    for want in ["Done: ", "Done: "] {
        let i = s.app.left.items.iter().position(|i| i.name == "Programs").unwrap();
        s.app.left.move_to(i);
        s.app.handle(Action::Copy).unwrap();
        while matches!(s.app.mode, Mode::Dialog(_)) {
            let r = s.app.handle(Action::Enter);
            if let Err(e) = r {
                assert!(e.starts_with(want), "{e}");
            }
        }
        let read = |p: &str| fs::read(s.out.join(p)).unwrap();
        assert_eq!(read("Programs/README.TXT"), b"about the zips");
        assert_eq!(read("Programs/GRAPHICS/draw.zip"), set()[7].1);
        assert_eq!(read("Programs/PROGS/PAINTER/paint.zip"), set()[8].1);
        assert_eq!(s.site.asked.lock().unwrap().len(), 4, "the list and three files; the second time nothing");
        s.app.last_error = None;
    }
    assert!(!s.dirs.path().join("evil.zip").exists());
}

#[test]
fn the_window_shows_the_folder_and_the_file_in_it() {
    let mut s = setup();
    to_root(&mut s.app);
    *s.site.wait.lock().unwrap() = 100;
    let lines = Arc::new(Mutex::new(Vec::new()));
    let (l, pg) = (lines.clone(), s.app.progress.clone());
    pg.watch(move |p| {
        if p.title == "Download" && !p.item.is_empty() {
            l.lock().unwrap().push((p.name.clone(), p.item.clone()));
        }
        false
    });
    let i = s.app.left.items.iter().position(|i| i.name == "Programs").unwrap();
    s.app.left.move_to(i);
    s.app.handle(Action::Copy).unwrap();
    while matches!(s.app.mode, Mode::Dialog(_)) {
        let _ = s.app.handle(Action::Enter);
    }
    let lines = lines.lock().unwrap();
    let want = [("Programs", "README.TXT"), ("Programs/GRAPHICS", "draw.zip"), ("Programs/PROGS/PAINTER", "paint.zip")];
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|(n, i)| want.contains(&(n.as_str(), i.as_str()))), "{lines:?}");
}

#[test]
fn a_search() {
    let mut s = setup();
    to_root(&mut s.app);
    zxsn::zxart::search(&mut s.app, "AIN").unwrap();
    assert_eq!(names(&s.app), ["..", "paint.zip"]);
    open(&mut s.app, "..");
    open(&mut s.app, "Games");
    zxsn::zxart::search(&mut s.app, "zip").unwrap();
    assert_eq!(names(&s.app), ["..", "Arcanoid.zip", "maze3d.zip"], "only below the folder");
}

#[test]
fn the_zip_changed_since_its_list_was_read() {
    let mut s = setup();
    to_root(&mut s.app);
    open(&mut s.app, "Games");
    let mut newer = set();
    newer.insert(1, ("THE_DISTRIBUTION/new.txt", vec![5; 40]));
    *s.site.zip.lock().unwrap() = big_zip(&newer);
    let i = s.app.left.items.iter().position(|i| i.name == "maze3d.zip").unwrap();
    s.app.left.move_to(i);
    let e = s.app.handle(Action::Enter).unwrap_err();
    assert!(e.contains("Ctrl+R"), "{e}");
    s.app.last_error = None;
    s.app.handle(Action::Reread).unwrap();
    open(&mut s.app, "maze3d.zip");
    assert!(matches!(s.app.left.source, PanelSource::Zip { .. }));
}

#[test]
fn a_list_longer_than_the_first_part() {
    let name: Vec<String> = (0..20_000).map(|i| format!("THE_DISTRIBUTION/gms/zips/a game with a long name to make the list long, number {i:05}.zip")).collect();
    let files: Vec<(&str, Vec<u8>)> = name.iter().map(|n| (n.as_str(), Vec::new())).collect();
    let mut s = setup();
    *s.site.zip.lock().unwrap() = big_zip(&files);
    to_root(&mut s.app);
    open(&mut s.app, "Games");
    assert_eq!(names(&s.app).len(), 20_001);
    assert_eq!(s.site.asked.lock().unwrap().len(), 2);
}

#[test]
#[ignore]
fn live_smoke() {
    let dirs = tempfile::tempdir().unwrap();
    let mut app = app_with(&dirs, Arc::new(zxsn::zxart::net::Http::new()));
    let t = std::time::Instant::now();
    to_root(&mut app);
    println!("root in {:?}: {:?}", t.elapsed(), names(&app));
    open(&mut app, "Programs");
    println!("{:?}", names(&app));
    open(&mut app, "..");
    open(&mut app, "Games");
    println!("{} games: {:?}", names(&app).len() - 1, &names(&app)[1..12]);
    let game = names(&app).into_iter().find(|n| n.to_lowercase().ends_with(".zip")).unwrap();
    let t = std::time::Instant::now();
    open(&mut app, &game);
    println!("{game} in {:?}: {:?}", t.elapsed(), names(&app));
    assert!(matches!(app.left.source, PanelSource::Zip { .. }));
}
