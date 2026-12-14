//! The file search (Alt+F7) inside disk and tape images: the `Inside images` box,
//! the rows `image › ENTRY`, Enter and F3 on them, and the setting in sn.toml.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Mode};
use zxsn::config::Config;
use zxsn::panel::{ItemKind, PanelSource};
use zxsn_core::disk::SectorDisk;
use zxsn_core::tap::Tap;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn zx(name: &[u8], length: u16, sectors: u8) -> ZxFile {
    let mut n = name.to_vec();
    n.resize(8, b' ');
    ZxFile { name: n, typ: b'C', start: 0x6000, length, sectors, line: None, body: vec![7; sectors as usize * 256] }
}

/// `Games/e/elite.trd` (ELITE, OTHER), `Games/elite2.tap` (one block `elite2`),
/// `Games/elite.txt`, `junk.trd` (not a disk).
fn tree(d: &Path) {
    fs::create_dir_all(d.join("Games").join("e")).unwrap();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    t.save(&zx(b"ELITE", 300, 2)).unwrap();
    t.save(&zx(b"OTHER", 300, 2)).unwrap();
    fs::write(d.join("Games").join("e").join("elite.trd"), t.disk.to_bytes()).unwrap();
    let mut tap = Tap::new();
    tap.save(&zx(b"elite2", 300, 2)).unwrap();
    fs::write(d.join("Games").join("elite2.tap"), tap.to_bytes()).unwrap();
    fs::write(d.join("Games").join("elite.txt"), b"hello").unwrap();
    fs::write(d.join("junk.trd"), b"not a disk").unwrap();
}

fn app_in(d: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), d.to_path_buf()).unwrap();
    app.config = Some(zxsn::cfgloc::ConfigLoc::at(d.join("sn.toml")));
    app
}

/// Alt+F7, the mask typed in (the box as it is), Enter.
fn find(app: &mut App, mask: &str) {
    app.handle(Action::Find).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..20 {
        app.handle(Action::Delete).unwrap();
    }
    for c in mask.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().filter(|i| !i.is_parent()).map(|i| i.name.replace('\\', "/")).collect()
}

#[test]
fn inside_images_is_on_by_default_and_finds_entries() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = app_in(d.path());
    assert!(app.cfg.find_in_images);
    find(&mut app, "elite");
    let n = names(&app);
    assert_eq!(
        n,
        [
            "Games/e/elite.trd",
            "Games/e/elite.trd › ELITE.C",
            "Games/elite.txt",
            "Games/elite2.tap",
            "Games/elite2.tap › elite2.B"
        ]
        .map(String::from)
    );
    let inner = app.active().items.iter().filter(|i| matches!(i.kind, ItemKind::Found { inner: Some(_), .. })).count();
    assert_eq!(inner, 2);
}

#[test]
fn box_off_finds_files_only() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = app_in(d.path());
    app.handle(Action::Find).unwrap();
    // Tab to the box, Space turns it off, Tab back to the line.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..20 {
        app.handle(Action::Delete).unwrap();
    }
    for c in "elite".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert!(!app.cfg.find_in_images);
    assert_eq!(names(&app), ["Games/e/elite.trd", "Games/elite.txt", "Games/elite2.tap"].map(String::from));
}

#[test]
fn enter_on_an_inner_result_opens_the_image_on_the_entry() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = app_in(d.path());
    find(&mut app, "other");
    assert_eq!(names(&app), ["Games/e/elite.trd › OTHER.C".to_string()]);
    app.active_mut().move_to(1);
    app.handle(Action::Enter).unwrap();
    let p = app.active();
    assert!(matches!(p.source, PanelSource::Image { .. }));
    assert_eq!(p.current().unwrap().mask_name(), "OTHER.C");
}

#[test]
fn f3_on_an_inner_result_views_the_entry() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = app_in(d.path());
    find(&mut app, "other");
    app.active_mut().move_to(1);
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
}

#[test]
fn copy_from_inner_results_is_refused() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let mut app = app_in(d.path());
    find(&mut app, "other");
    app.active_mut().move_to(1);
    let e = app.handle(Action::Copy).unwrap_err();
    assert!(e.contains("find results"), "{e}");
}

#[test]
fn the_box_is_kept_in_sn_toml() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let cfg = d.path().join("sn.toml");
    fs::write(&cfg, "[mine]\nanswer = 42\n").unwrap();
    let mut app = app_in(d.path());
    app.handle(Action::Find).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Char(' ')).unwrap();
    app.handle(Action::Enter).unwrap();
    let text = fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("find_in_images = false"), "{text}");
    assert!(text.contains("[mine]\nanswer = 42"), "{text}");
    let (c, msg) = Config::load_from(&cfg);
    assert!(!c.find_in_images);
    assert!(msg.is_none() || !msg.unwrap().contains("find_in_images"));
}

/// The search window names the image being looked into and counts the images.
#[test]
fn the_window_shows_the_image_being_read() {
    let d = tempfile::tempdir().unwrap();
    tree(d.path());
    let pg = zxsn::progress::ProgressCtx::new();
    pg.start(zxsn::progress::FIND, "*elite*", "", 0, 0);
    let found = zxsn::find::global_find(d.path(), "*elite*", true, &pg);
    assert!(found.hits.len() >= 3);
    let p = pg.progress();
    // elite.trd, elite2.tap and junk.trd (not a disk, still looked into).
    assert_eq!(p.images, 3);
    let lines = p.lines(std::time::Instant::now(), 60);
    assert!(lines.iter().any(|l| l.contains("images 3")), "{lines:?}");
    // Box off: no images, the count line as before.
    let pg = zxsn::progress::ProgressCtx::new();
    pg.start(zxsn::progress::FIND, "*elite*", "", 0, 0);
    zxsn::find::global_find(d.path(), "*elite*", false, &pg);
    assert_eq!(pg.progress().images, 0);
    assert!(pg.progress().lines(std::time::Instant::now(), 60).iter().any(|l| l.starts_with("Folders ") && !l.contains("images")));
}

/// Two entries by one name — a deleted older copy before the live one: the
/// result is the live one, and Enter lands on it, not on the deleted one.
#[test]
fn enter_lands_on_the_entry_found_not_a_namesake() {
    let d = tempfile::tempdir().unwrap();
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    t.save(&zx(b"GAME", 300, 2)).unwrap();
    t.delete(&[0], false).unwrap();
    t.save(&zx(b"GAME", 600, 3)).unwrap();
    fs::write(d.path().join("g.trd"), t.disk.to_bytes()).unwrap();
    let mut app = app_in(d.path());
    find(&mut app, "game");
    assert_eq!(names(&app), ["g.trd › GAME.C".to_string()]);
    app.active_mut().move_to(1);
    app.handle(Action::Enter).unwrap();
    let ItemKind::Zx { entry, idx, .. } = &app.active().current().unwrap().kind else { panic!("no image row") };
    assert_eq!((*idx, entry.deleted, entry.length), (1, false, 600), "the live GAME");
}
