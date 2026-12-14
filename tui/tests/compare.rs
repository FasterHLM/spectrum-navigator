//! Alt+F11 / Commands > Compare panels: the files that differ are selected.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App, Side};
use zxsn::keymap::default_keys;
use zxsn::menu;
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn names(app: &App, side: Side, marked: bool) -> Vec<String> {
    let p = app.panel(side);
    let mut v: Vec<String> = p
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| p.marked.contains(i) == marked)
        .filter(|(_, it)| !it.is_parent())
        .map(|(_, it)| it.name.trim_end().to_string())
        .collect();
    v.sort();
    v
}

fn two_folders() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    (d, a, b)
}

fn app_of(a: &Path, b: &Path) -> App {
    App::new(a.to_path_buf(), b.to_path_buf()).unwrap()
}

#[test]
fn marks_missing_and_different_size_by_name_in_any_case() {
    let (_d, a, b) = two_folders();
    fs::write(a.join("same.txt"), "abc").unwrap();
    fs::write(b.join("SAME.TXT"), "xyz").unwrap(); // same name in other case, same size
    fs::write(a.join("size.bin"), "1234").unwrap();
    fs::write(b.join("size.bin"), "12").unwrap();
    fs::write(a.join("only_left.dat"), "l").unwrap();
    fs::write(b.join("only_right.dat"), "r").unwrap();
    // Folders are not compared, even when only one panel has them.
    fs::create_dir(a.join("dir_left")).unwrap();
    fs::create_dir(b.join("dir_right")).unwrap();
    let mut app = app_of(&a, &b);
    // An old selection goes.
    app.handle(Action::MarkAll).unwrap();
    assert_eq!(app.handle(Action::ComparePanels), Err("3 different".to_string()));
    assert_eq!(names(&app, Side::Left, true), ["only_left.dat", "size.bin"]);
    assert_eq!(names(&app, Side::Right, true), ["only_right.dat", "size.bin"]);
    assert!(names(&app, Side::Left, false).contains(&"same.txt".to_string()));
    assert_eq!(app.status_note(), Some("3 different"));
    assert_eq!(app.error_window(), None);
}

#[test]
fn identical_panels() {
    let (_d, a, b) = two_folders();
    for p in [&a, &b] {
        fs::write(p.join("x.txt"), "12").unwrap();
        fs::create_dir(p.join("sub")).unwrap();
    }
    fs::write(a.join("Y.TXT"), "1").unwrap();
    fs::write(b.join("y.txt"), "2").unwrap();
    let mut app = app_of(&a, &b);
    app.handle(Action::MarkAll).unwrap();
    assert_eq!(app.handle(Action::ComparePanels), Err("Panels are identical".to_string()));
    assert!(app.panel(Side::Left).marked.is_empty() && app.panel(Side::Right).marked.is_empty());
    assert_eq!(app.status_note(), Some("Panels are identical"));
}

#[test]
fn a_panel_in_an_image_compares_by_shown_name_and_length() {
    let (_d, a, b) = two_folders();
    // Left: a TRD image with alpha (10 bytes) and beta (300); right: a PC folder
    // with ALPHA.C of 10 bytes, so only beta.C differs.
    let mut trd = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for (name, len) in [(b"alpha   ", 10usize), (b"beta    ", 300)] {
        let body = vec![7u8; len.div_ceil(256) * 256];
        let f = ZxFile { name: name.to_vec(), typ: b'C', start: 0x6000, length: len as u16, sectors: (body.len() / 256) as u8, line: None, body };
        trd.save(&f).unwrap();
    }
    fs::write(a.join("game.trd"), trd.disk.to_bytes()).unwrap();
    fs::write(b.join("ALPHA.C"), vec![0u8; 10]).unwrap();
    let mut app = app_of(&a, &b);
    app.handle(Action::Home).unwrap();
    while app.active().current().is_some_and(|i| i.name.trim_end() != "game.trd") {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    let shown: Vec<(String, Option<u64>)> =
        app.panel(Side::Left).items.iter().filter(|i| i.is_file()).map(|i| (i.mask_name(), i.file_len())).collect();
    assert_eq!(shown, [("alpha.C".to_string(), Some(10)), ("beta.C".to_string(), Some(300))]);
    assert_eq!(app.handle(Action::ComparePanels), Err("1 different".to_string()));
    let left = app.panel(Side::Left);
    let marked: Vec<String> = left.marked.iter().map(|&i| left.items[i].mask_name()).collect();
    assert_eq!(marked, ["beta.C"]);
    assert!(app.panel(Side::Right).marked.is_empty());
}

#[test]
fn key_menu_and_note_kind() {
    assert_eq!(default_keys().get("alt+f11"), Some(&Action::ComparePanels));
    let d = tempfile::tempdir().unwrap();
    let app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let e = menu::entries(2).iter().find(|e| menu::label(e) == "Compare panels").expect("Commands > Compare panels");
    assert_eq!(menu::key_of(&app.cfg, e.cmd.unwrap()).as_deref(), Some(if cfg!(target_os = "macos") { "Opt+F11" } else { "Alt+F11" }));
    assert!(zxsn::errbox::is_note("12 different") && zxsn::errbox::is_note("Panels are identical"));
    assert!(!zxsn::errbox::is_note("x different") && !zxsn::errbox::is_note("Not different"));
}
