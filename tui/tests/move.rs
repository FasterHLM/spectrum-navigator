//! F6 moves to the other panel, as in FAR: the field holds the other panel's place;
//! between different kinds of storage it is a copy (the F5 way) and then the source
//! loses only what was copied whole.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zxsn::app::{Action, App, Mode, Side};
use zxsn::dialog::Dialog;
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::hobeta;
use zxsn_core::image::Image;
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

mod common;

fn zx(name: &[u8], typ: u8, sectors: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 0x6000,
        length: sectors as u16 * 256 - 10,
        sectors,
        line: None,
        body: vec![7; sectors as usize * 256],
    }
}

fn hob_file(dir: &Path, name: &str, f: &ZxFile) {
    let mut d = hobeta::header(f).to_vec();
    d.extend_from_slice(&f.body);
    fs::write(dir.join(name), d).unwrap();
}

fn trd_with(path: &Path, files: &[ZxFile]) {
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    fs::write(path, t.disk.to_bytes()).unwrap();
}

/// Names of the live entries of the image at `path`.
fn live(path: &Path) -> Vec<String> {
    Image::open(path).unwrap().entries().iter().filter(|e| !e.deleted).map(|e| e.name.trim_end().to_string()).collect()
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn mark(app: &mut App, names: &[&str]) {
    for n in names {
        go_to(app, n);
        let i = app.active().cursor;
        app.active_mut().marked.insert(i);
    }
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

/// Feeds key `c` through the real key path (resolver, then the app).
fn press(app: &mut App, c: char) -> Result<(), String> {
    let cfg = app.cfg.clone();
    let a = KeyResolver::new()
        .feed(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), &cfg, Ctx::from_mode(&app.mode), Instant::now())
        .unwrap_or_else(|| panic!("key {c} gave no action"));
    app.handle(a)
}

fn input_field(app: &App) -> (String, String) {
    match &app.mode {
        Mode::Dialog(Dialog::Input { fields, .. }) => (fields[0].label.clone(), fields[0].text.clone()),
        m => panic!("no input dialog: {m:?}"),
    }
}

fn confirm_lines(app: &App) -> Vec<String> {
    match &app.mode {
        Mode::Dialog(Dialog::Confirm { lines, .. }) => lines.clone(),
        m => panic!("no confirm dialog: {m:?}"),
    }
}

fn choice_lines(app: &App) -> Vec<String> {
    match &app.mode {
        Mode::Dialog(Dialog::Choice { lines, .. }) => lines.clone(),
        m => panic!("no choice dialog: {m:?}"),
    }
}

/// Enters `name` in the panel on `side`; the focus goes back to the left.
fn enter_on(app: &mut App, side: Side, name: &str) {
    app.focus = side;
    go_to(app, name);
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
}

fn sd_write(img: &Path, files: &[(&str, &[u8])]) {
    let mut w = SdWriter::open(img, None).unwrap();
    for (path, data) in files {
        if let Some((dir, _)) = path.rsplit_once('/') {
            w.mkdir_all(dir).unwrap();
        }
        w.write_new(path, data, SystemTime::now()).unwrap();
    }
    w.close().unwrap();
}

fn sd_exists(img: &Path, dir: &str, name: &str) -> bool {
    sd::list(img, dir).unwrap().iter().any(|e| e.name == name)
}

/// Left: PC folder `src`; right: SD image `img` (root), in folder `dst`.
fn pc_to_sd(src: &Path, dst: &Path) -> App {
    let mut app = App::new(src.to_path_buf(), dst.to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.img");
    app
}

fn new_sd(dir: &Path, mb: u32) -> PathBuf {
    let img = dir.join("t.img");
    sd::create_image(&img, mb).unwrap();
    img
}

#[test]
fn f6_single_prefills_other_panel() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    fs::write(a.path().join("x.txt"), b"x").unwrap();
    fs::write(a.path().join("y.txt"), b"y").unwrap();
    fs::write(a.path().join("z.txt"), b"z").unwrap();
    let mut app = App::new(a.path().to_path_buf(), b.path().to_path_buf()).unwrap();
    go_to(&mut app, "x.txt");
    app.handle(Action::Move).unwrap();
    assert_eq!(input_field(&app), ("Move to".to_string(), b.path().display().to_string()));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read(b.path().join("x.txt")).unwrap(), b"x");
    assert!(!a.path().join("x.txt").exists());
    // Several: the same place.
    mark(&mut app, &["y.txt", "z.txt"]);
    app.handle(Action::Move).unwrap();
    assert_eq!(input_field(&app), ("Move to".to_string(), b.path().display().to_string()));
    app.handle(Action::Enter).unwrap();
    assert!(b.path().join("y.txt").exists() && b.path().join("z.txt").exists());
    assert!(!a.path().join("y.txt").exists() && !a.path().join("z.txt").exists());
}

#[test]
fn f6_same_sd_prefills_folder() {
    let d = tempfile::tempdir().unwrap();
    let img = new_sd(d.path(), 32);
    sd_write(&img, &[("a.txt", b"a"), ("games/g.trd", b"g")]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    enter_on(&mut app, Side::Right, "t.img");
    enter_on(&mut app, Side::Right, "games");
    go_to(&mut app, "a.txt");
    app.handle(Action::Move).unwrap();
    assert_eq!(input_field(&app), ("Move to".to_string(), "/games/".to_string()));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(sd_exists(&img, "games/", "a.txt") && !sd_exists(&img, "", "a.txt"));
    assert_eq!(sd::read_file(&img, "games/a.txt", 10).unwrap(), b"a");
}

#[test]
fn f6_pc_to_trd_moves_hobeta() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "one.$c", &zx(b"one", b'C', 2));
    let trd = dst.path().join("t.trd");
    trd_with(&trd, &[]);
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.trd");
    go_to(&mut app, "one.$c");
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), [format!("Move 1 file(s) to {}?", trd.display())]);
    app.handle(Action::Enter).unwrap();
    // Hobeta: no block-size question.
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(live(&trd), ["one"]);
    assert!(!src.path().join("one.$c").exists());
    assert!(app.left.items.iter().all(|i| i.name != "one.$c"), "PC panel re-read");
}

#[test]
fn f6_trd_to_pc_deletes_from_image() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let trd = d.path().join("t.trd");
    trd_with(&trd, &[zx(b"one", b'C', 1), zx(b"two", b'C', 2), zx(b"three", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.trd");
    let rows: Vec<String> = app.left.items.iter().map(|i| i.name.clone()).collect();
    let one = rows.iter().find(|n| n.trim_end() == "one").unwrap().clone();
    let two = rows.iter().find(|n| n.trim_end() == "two").unwrap().clone();
    mark(&mut app, &[&one, &two]);
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), [format!("Move 2 file(s) to {}?", pc.path().display())]);
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let mut files: Vec<String> =
        fs::read_dir(pc.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    files.sort();
    assert_eq!(files.len(), 2, "{files:?}");
    for f in &files {
        assert!(hobeta::parse(&fs::read(pc.path().join(f)).unwrap()).is_some(), "{f} is Hobeta");
    }
    assert_eq!(live(&trd), ["three"]);
    // The panel shows the image as it is now.
    assert!(app.left.items.iter().all(|i| i.name.trim_end() != "one" && i.name.trim_end() != "two"));
}

#[test]
fn f6_pc_to_sd_skip_keeps_source() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let img = new_sd(dst.path(), 32);
    sd_write(&img, &[("a.txt", b"old a")]);
    fs::write(src.path().join("a.txt"), b"new a").unwrap();
    fs::write(src.path().join("b.txt"), b"new b").unwrap();
    let mut app = pc_to_sd(src.path(), dst.path());
    mark(&mut app, &["a.txt", "b.txt"]);
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), ["Move 2 file(s) to t.img/?"]);
    app.handle(Action::Enter).unwrap();
    assert_eq!(choice_lines(&app), ["File exists: a.txt"]);
    assert_eq!(press(&mut app, 's'), Ok(()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read(src.path().join("a.txt")).unwrap(), b"new a", "skipped: kept");
    assert_eq!(sd::read_file(&img, "a.txt", 10).unwrap(), b"old a");
    assert!(!src.path().join("b.txt").exists(), "moved");
    assert_eq!(sd::read_file(&img, "b.txt", 10).unwrap(), b"new b");
}

#[test]
fn f6_pc_folder_to_sd_partial_keeps_folder() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let img = new_sd(dst.path(), 32);
    let free = sd::info(&img).unwrap().free;
    let dir = src.path().join("src");
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.txt"), b"A").unwrap();
    fs::write(dir.join("sub").join("b.txt"), b"B").unwrap();
    fs::write(dir.join("big.bin"), vec![9u8; free as usize + 1024 * 1024]).unwrap();
    let mut app = pc_to_sd(src.path(), dst.path());
    go_to(&mut app, "src");
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), ["Move 1 file(s) to t.img/?"]);
    let r = app.handle(Action::Enter);
    assert_eq!(r, Err("Copied 2, skipped 1: src/big.bin (disk full)".to_string()));
    assert_eq!(sd::read_file(&img, "src/a.txt", 10).unwrap(), b"A");
    assert_eq!(sd::read_file(&img, "src/sub/b.txt", 10).unwrap(), b"B");
    // What went is gone from the PC (the emptied subfolder too); the rest stays.
    assert!(!dir.join("a.txt").exists());
    assert!(!dir.join("sub").exists());
    assert!(dir.join("big.bin").exists());
    assert_eq!(fs::metadata(dir.join("big.bin")).unwrap().len(), free + 1024 * 1024);
    // A folder copied whole goes.
    fs::remove_file(dir.join("big.bin")).unwrap();
    fs::create_dir(dir.join("more")).unwrap();
    fs::write(dir.join("more").join("c.txt"), b"C").unwrap();
    app.handle(Action::Reread).unwrap();
    go_to(&mut app, "src");
    app.handle(Action::Move).unwrap();
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert_eq!(sd::read_file(&img, "src/more/c.txt", 10).unwrap(), b"C");
    assert!(!dir.exists());
}

#[test]
fn f6_into_full_trd_keeps_skipped() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "one.$c", &zx(b"one", b'C', 1));
    // Too large for a TRD in blocks of 1 sector (999 pieces at most).
    fs::write(src.path().join("big.bin"), vec![1u8; 1000 * 256]).unwrap();
    let trd = dst.path().join("t.trd");
    trd_with(&trd, &[]);
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.trd");
    mark(&mut app, &["one.$c", "big.bin"]);
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    // The F5 block-size question.
    let Mode::Dialog(Dialog::Input { title, .. }) = &app.mode else { panic!("no block-size question: {:?}", app.mode) };
    assert_eq!(title, "Copy");
    type_text(&mut app, "1");
    assert_eq!(app.handle(Action::Enter), Err("Copied 1, skipped 1: big.bin (too large)".to_string()));
    assert_eq!(live(&trd), ["one"]);
    assert!(!src.path().join("one.$c").exists());
    assert!(src.path().join("big.bin").exists());
    // A full disk takes nothing: nothing leaves the PC.
    let fill: Vec<ZxFile> = (0..9).map(|i| zx(format!("f{i}").as_bytes(), b'C', 255)).collect();
    trd_with(&trd, &fill);
    hob_file(src.path(), "big.$c", &zx(b"big", b'C', 255));
    let before = fs::read(&trd).unwrap();
    app.handle(Action::Reread).unwrap();
    app.right.reload().unwrap();
    app.active_mut().marked.clear();
    go_to(&mut app, "big.$c");
    app.handle(Action::Move).unwrap();
    assert_eq!(app.handle(Action::Enter), Err("Disk full".to_string()));
    assert!(src.path().join("big.$c").exists());
    assert_eq!(fs::read(&trd).unwrap(), before);
}

#[test]
fn f6_cancel_moves_nothing() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let img = new_sd(dst.path(), 32);
    sd_write(&img, &[("b.txt", b"old b")]);
    for n in ["a.txt", "b.txt"] {
        fs::write(src.path().join(n), b"new").unwrap();
    }
    let before = fs::read(&img).unwrap();
    // Esc on the Move window.
    let mut app = pc_to_sd(src.path(), dst.path());
    mark(&mut app, &["a.txt", "b.txt"]);
    app.handle(Action::Move).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    // Cancel (key and Esc) on the Overwrite window.
    for by_key in [true, false] {
        app.handle(Action::Move).unwrap();
        app.handle(Action::Enter).unwrap();
        assert_eq!(choice_lines(&app), ["File exists: b.txt"]);
        if by_key {
            assert_eq!(press(&mut app, 'c'), Ok(()));
        } else {
            app.handle(Action::Cancel).unwrap();
        }
        assert_eq!(app.mode, Mode::Normal);
        assert!(src.path().join("a.txt").exists() && src.path().join("b.txt").exists(), "by key: {by_key}");
        assert!(fs::read(&img).unwrap() == before, "image changed (by key: {by_key})");
        mark(&mut app, &["a.txt", "b.txt"]);
    }
    // Esc on the block-size question of a move into a TRD.
    let trd = dst.path().join("t.trd");
    trd_with(&trd, &[]);
    fs::write(src.path().join("p.bin"), vec![1u8; 300]).unwrap();
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.trd");
    go_to(&mut app, "p.bin");
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.mode, Mode::Dialog(Dialog::Input { .. })));
    app.handle(Action::Cancel).unwrap();
    assert!(src.path().join("p.bin").exists());
    assert!(live(&trd).is_empty());
}

#[test]
fn f6_zip_and_find_refused() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("readme.txt", b"hello")]);
    fs::write(pc.path().join("p.txt"), b"p").unwrap();
    let zip_before = fs::read(d.path().join("g.zip")).unwrap();
    // From a zip folder.
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "g.zip");
    go_to(&mut app, "readme.txt");
    assert_eq!(app.handle(Action::Move), Err("Archive is read-only".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    // Into a zip folder.
    app.focus = Side::Right;
    go_to(&mut app, "p.txt");
    assert_eq!(app.handle(Action::Move), Err("Archive is read-only".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert!(pc.path().join("p.txt").exists());
    assert_eq!(fs::read(d.path().join("g.zip")).unwrap(), zip_before);
    // From find results, and into them.
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Find).unwrap();
    for _ in 0..3 {
        app.handle(Action::Backspace).unwrap();
    }
    type_text(&mut app, "p*");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Found { .. }));
    let i = app.active().items.iter().position(|it| !it.is_parent()).expect("a find result");
    app.active_mut().move_to(i);
    assert_eq!(app.handle(Action::Move), Err("Not available in find results".to_string()));
    app.focus = Side::Right;
    go_to(&mut app, "g.zip");
    assert_eq!(app.handle(Action::Move), Err("Not available in find results".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert!(pc.path().join("p.txt").exists() && d.path().join("g.zip").exists());
}

#[test]
fn f6_sd_folder_to_pc_moves_what_was_copied() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = new_sd(d.path(), 32);
    sd_write(&img, &[("dir/a.txt", b"a"), ("dir/sub/b.txt", b"b"), ("c.txt", b"c")]);
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    mark(&mut app, &["dir", "c.txt"]);
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), [format!("Move 2 file(s) to {}?", pc.path().display())]);
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert_eq!(fs::read(pc.path().join("dir").join("sub").join("b.txt")).unwrap(), b"b");
    assert_eq!(fs::read(pc.path().join("c.txt")).unwrap(), b"c");
    assert!(sd::list(&img, "").unwrap().is_empty());
    assert!(matches!(&app.left.source, PanelSource::Sd { stamp, .. } if *stamp == sd::stamp(&img).unwrap()));
}

#[test]
fn f6_never_moves_the_target_into_itself() {
    let d = tempfile::tempdir().unwrap();
    let trd = d.path().join("t.trd");
    trd_with(&trd, &[]);
    fs::create_dir(d.path().join("box")).unwrap();
    let img = new_sd(&d.path().join("box"), 32);
    let before = fs::read(&trd).unwrap();
    // A PC file into the image it is.
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.trd");
    go_to(&mut app, "t.trd");
    assert_eq!(app.handle(Action::Move), Err("Cannot move into itself".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read(&trd).unwrap(), before);
    // A PC folder into the SD image inside it.
    let mut app = App::new(d.path().to_path_buf(), d.path().join("box")).unwrap();
    enter_on(&mut app, Side::Right, "t.img");
    go_to(&mut app, "box");
    assert_eq!(app.handle(Action::Move), Err("Cannot move into itself".to_string()));
    assert!(img.exists());
}

/// `t.img` in `d` with `games/elite.trd` holding `one` and `two`; returns the image path.
fn sd_with_trd(d: &Path) -> PathBuf {
    let img = new_sd(d, 32);
    let trd = d.join("elite.trd");
    trd_with(&trd, &[zx(b"one", b'C', 1), zx(b"two", b'C', 1)]);
    sd_write(&img, &[("games/elite.trd", &fs::read(&trd).unwrap())]);
    fs::remove_file(trd).unwrap();
    img
}

/// Live entry names of the TRD at `path` inside SD image `img`.
fn sd_trd_live(img: &Path, path: &str) -> Vec<String> {
    let t = Image::from_bytes(sd::read_file(img, path, 1 << 20).unwrap(), "trd").unwrap();
    t.entries().iter().filter(|e| !e.deleted).map(|e| e.name.trim_end().to_string()).collect()
}

fn row(app: &App, name: &str) -> String {
    app.active().items.iter().find(|i| i.name.trim_end() == name).unwrap_or_else(|| panic!("{name} not in panel")).name.clone()
}

#[test]
fn f6_image_inside_sd_to_same_sd() {
    let d = tempfile::tempdir().unwrap();
    let img = sd_with_trd(d.path());
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    enter_on(&mut app, Side::Left, "games");
    enter_on(&mut app, Side::Left, "elite.trd");
    enter_on(&mut app, Side::Right, "t.img");
    let one = row(&app, "one");
    go_to(&mut app, &one);
    app.handle(Action::Move).unwrap();
    assert_eq!(confirm_lines(&app), ["Move 1 file(s) to t.img/?"]);
    assert_eq!(app.handle(Action::Enter), Ok(()));
    // In the SD root as Hobeta, gone from the TRD.
    let files: Vec<String> = sd::list(&img, "").unwrap().into_iter().filter(|e| !e.is_dir).map(|e| e.name).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(hobeta::parse(&sd::read_file(&img, &files[0], 1 << 20).unwrap()).is_some());
    assert_eq!(sd_trd_live(&img, "games/elite.trd"), ["two"]);
    assert!(matches!(&app.right.source, PanelSource::Sd { stamp, .. } if *stamp == sd::stamp(&img).unwrap()));
}

#[test]
fn f6_sd_file_to_image_inside_same_sd() {
    let d = tempfile::tempdir().unwrap();
    let img = sd_with_trd(d.path());
    let mut hob = Vec::new();
    let f = zx(b"hob", b'C', 1);
    hob.extend_from_slice(&hobeta::header(&f));
    hob.extend_from_slice(&f.body);
    sd_write(&img, &[("hob.$c", &hob)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    enter_on(&mut app, Side::Right, "t.img");
    enter_on(&mut app, Side::Right, "games");
    enter_on(&mut app, Side::Right, "elite.trd");
    go_to(&mut app, "hob.$c");
    app.handle(Action::Move).unwrap();
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert_eq!(sd_trd_live(&img, "games/elite.trd"), ["one", "two", "hob"]);
    assert!(!sd_exists(&img, "", "hob.$c"));
}

#[test]
fn f6_trd_to_sd_and_sd_to_trd() {
    let d = tempfile::tempdir().unwrap();
    let img = new_sd(d.path(), 32);
    let trd = d.path().join("t.trd");
    trd_with(&trd, &[zx(b"one", b'C', 1), zx(b"two", b'C', 1)]);
    // Image -> SD.
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.trd");
    enter_on(&mut app, Side::Right, "t.img");
    let one = row(&app, "one");
    go_to(&mut app, &one);
    app.handle(Action::Move).unwrap();
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert_eq!(live(&trd), ["two"]);
    let files: Vec<String> = sd::list(&img, "").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    // SD -> image.
    app.focus = Side::Right;
    go_to(&mut app, &files[0]);
    app.handle(Action::Move).unwrap();
    assert_eq!(app.handle(Action::Enter), Ok(()));
    assert_eq!(live(&trd), ["two", "one"]);
    assert!(sd::list(&img, "").unwrap().is_empty());
}

/// An Extended DSK track `cyl` of `nsec` 512-byte sectors (IDs 1..).
fn edsk_track(cyl: u8, nsec: u8) -> Vec<u8> {
    let mut t = vec![0u8; 0x100];
    t[..12].copy_from_slice(b"Track-Info\r\n");
    t[0x10] = cyl;
    t[0x14] = 2;
    t[0x15] = nsec;
    t[0x16] = 0x2A;
    t[0x17] = 0xE5;
    for i in 0..nsec as usize {
        let e = 0x18 + i * 8;
        t[e] = cyl;
        t[e + 2] = i as u8 + 1;
        t[e + 3] = 2;
        t[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
    }
    t.resize(0x100 + nsec as usize * 512, 0xE5);
    t
}

/// A +3 DSK whose track 3 has 8 sectors (read-only), with one 128-byte file `RAW`.
fn read_only_dsk() -> Vec<u8> {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 40;
    raw[0x31] = 1;
    for c in 0..40u8 {
        let t = edsk_track(c, if c == 3 { 8 } else { 9 });
        raw[0x34 + c as usize] = (t.len() / 256) as u8;
        raw.extend(t);
    }
    raw[0x200..0x20A].copy_from_slice(&[0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52]);
    // Track 1 (the directory, then block 2 at sector 5).
    let t1 = 0x100 + 0x1300;
    let mut e = vec![0u8];
    e.extend_from_slice(b"RAW        ");
    e.extend_from_slice(&[0, 0, 0, 1, 2]);
    e.resize(32, 0);
    raw[t1 + 0x100..t1 + 0x120].copy_from_slice(&e);
    raw[t1 + 0x100 + 4 * 512..t1 + 0x100 + 4 * 512 + 128].fill(b'R');
    raw
}

#[test]
fn f6_from_read_only_image_refused() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("ro.dsk");
    fs::write(&path, read_only_dsk()).unwrap();
    let Image::Dsk(fs3) = Image::open(&path).unwrap() else { panic!("not DSK") };
    assert!(fs3.read_only);
    assert_eq!(fs3.files.len(), 1);
    let before = fs::read(&path).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "ro.dsk");
    go_to(&mut app, "RAW");
    assert_eq!(app.handle(Action::Move), Err("Image is read-only".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read_dir(pc.path()).unwrap().count(), 0, "no copy made");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn f6_same_image_by_another_path_refuses_f9_renames() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    let trd = d.path().join("t.trd");
    trd_with(&trd, &[zx(b"one", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().join("sub").join("..")).unwrap();
    enter_on(&mut app, Side::Left, "t.trd");
    enter_on(&mut app, Side::Right, "t.trd");
    let (PanelSource::Image { loc: a, .. }, PanelSource::Image { loc: b, .. }) = (&app.left.source, &app.right.source) else {
        panic!("not in the image")
    };
    assert_ne!(a, b, "the test needs two paths");
    let one = row(&app, "one");
    go_to(&mut app, &one);
    // Nothing to move to: F6 says so and points to F9, with no window.
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same image; F9 renames".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(live(&trd), ["one"]);
    app.handle(Action::RenameOnly).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { title, .. }) if title == "Rename"), "{:?}", app.mode);
    type_text(&mut app, "renamed");
    app.handle(Action::Enter).unwrap();
    assert_eq!(live(&trd), ["renamed"]);
}

/// Sets the first field of the open input window to `text`.
fn set_field(app: &mut App, text: &str) {
    let Mode::Dialog(Dialog::Input { fields, .. }) = &mut app.mode else { panic!("no input dialog: {:?}", app.mode) };
    fields[0].text = text.to_string();
}

fn dialog_title(app: &App) -> String {
    match &app.mode {
        Mode::Dialog(Dialog::Input { title, .. }) => title.clone(),
        m => panic!("no input dialog: {m:?}"),
    }
}

/// F6 between two PC folders moves and never renames: the names stay, the field
/// takes another folder, a name that is not a folder is refused.
#[test]
fn f6_moves_without_rename() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    fs::create_dir(b.path().join("deep")).unwrap();
    fs::write(a.path().join("x.txt"), b"x").unwrap();
    fs::write(a.path().join("y.txt"), b"y").unwrap();
    let mut app = App::new(a.path().to_path_buf(), b.path().to_path_buf()).unwrap();
    go_to(&mut app, "x.txt");
    app.handle(Action::Move).unwrap();
    assert_eq!(dialog_title(&app), "Move");
    // A new name instead of a folder: refused, nothing renamed or moved.
    set_field(&mut app, &b.path().join("z.txt").display().to_string());
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.starts_with("No such folder"), "{err}");
    assert!(a.path().join("x.txt").exists());
    assert!(!b.path().join("z.txt").exists());
    // Another folder: the file goes there under its own name.
    go_to(&mut app, "x.txt");
    app.handle(Action::Move).unwrap();
    set_field(&mut app, &b.path().join("deep").display().to_string());
    app.handle(Action::Enter).unwrap();
    assert_eq!(fs::read(b.path().join("deep").join("x.txt")).unwrap(), b"x");
    assert!(!a.path().join("x.txt").exists());
    // The source folder itself: nothing to move to.
    go_to(&mut app, "y.txt");
    app.handle(Action::Move).unwrap();
    set_field(&mut app, &a.path().display().to_string());
    assert_eq!(app.handle(Action::Enter), Err("Both panels show the same folder; F9 renames".to_string()));
    assert!(a.path().join("y.txt").exists());
    // A name taken in the target: refused, the source stays.
    fs::write(b.path().join("y.txt"), b"old").unwrap();
    go_to(&mut app, "y.txt");
    app.handle(Action::Move).unwrap();
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.ends_with("already exists"), "{err}");
    assert_eq!(fs::read(b.path().join("y.txt")).unwrap(), b"old");
    assert!(a.path().join("y.txt").exists());
}

/// Both panels on one folder (PC or SD): F6 opens no window and points to the
/// rename key; F9 renames in place.
#[test]
fn f6_same_folder_refused_with_f9_hint() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("x.txt"), b"x").unwrap();
    // The same folder by another path.
    let mut app = App::new(d.path().to_path_buf(), d.path().join("sub").join("..")).unwrap();
    go_to(&mut app, "x.txt");
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same folder; F9 renames".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert!(d.path().join("x.txt").exists());
    // The hint names the key bound to rename now, or none.
    app.cfg.keys.remove("f9");
    app.cfg.keys.insert("alt+n".into(), Action::RenameOnly);
    let alt_n = zxsn::keymap::key_text("Alt+N");
    assert_eq!(app.handle(Action::Move), Err(format!("Both panels show the same folder; {alt_n} renames")));
    app.cfg.keys.remove("alt+n");
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same folder".to_string()));
    app.cfg = zxsn::config::Config::default();
    // F9 (through the key) renames in place.
    let a = KeyResolver::new()
        .feed(KeyEvent::new(KeyCode::F(9), KeyModifiers::NONE), &app.cfg, Ctx::from_mode(&app.mode), Instant::now())
        .unwrap();
    app.handle(a).unwrap();
    assert_eq!(dialog_title(&app), "Rename");
    set_field(&mut app, "y.txt");
    app.handle(Action::Enter).unwrap();
    assert!(d.path().join("y.txt").exists() && !d.path().join("x.txt").exists());

    // One SD image in both panels, the same folder.
    let img = new_sd(d.path(), 32);
    sd_write(&img, &[("a.txt", b"a")]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    enter_on(&mut app, Side::Right, "t.img");
    go_to(&mut app, "a.txt");
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same folder; F9 renames".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    assert!(sd_exists(&img, "", "a.txt"));
}

/// Within one SD image F6 moves into the folder of the field (the root too),
/// keeping the names; a name that is not a folder is refused.
#[test]
fn f6_sd_moves_without_rename() {
    let d = tempfile::tempdir().unwrap();
    let img = new_sd(d.path(), 32);
    sd_write(&img, &[("a.txt", b"a"), ("games/g.trd", b"g"), ("games/old/o.txt", b"o")]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Left, "t.img");
    enter_on(&mut app, Side::Right, "t.img");
    enter_on(&mut app, Side::Right, "games");
    go_to(&mut app, "a.txt");
    app.handle(Action::Move).unwrap();
    assert_eq!(dialog_title(&app), "Move");
    set_field(&mut app, "/b.txt");
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.starts_with("No such folder"), "{err}");
    assert!(sd_exists(&img, "", "a.txt") && !sd_exists(&img, "", "b.txt"));
    // A folder into itself.
    go_to(&mut app, "games");
    app.handle(Action::Move).unwrap();
    set_field(&mut app, "/games/old");
    assert_eq!(app.handle(Action::Enter), Err("Cannot move into itself".to_string()));
    app.handle(Action::Cancel).unwrap(); // closes the error window
    assert!(sd_exists(&img, "", "games"));
    // From the folder to the root: the field holds `/`.
    enter_on(&mut app, Side::Left, "games");
    enter_on(&mut app, Side::Right, "..");
    go_to(&mut app, "g.trd");
    app.handle(Action::Move).unwrap();
    assert_eq!(input_field(&app).1, "/");
    app.handle(Action::Enter).unwrap();
    assert!(sd_exists(&img, "", "g.trd") && !sd_exists(&img, "games/", "g.trd"));
    assert_eq!(sd::read_file(&img, "g.trd", 10).unwrap(), b"g");
}

/// A source file that cannot be removed does not keep the others (Windows: a file held open without delete sharing).
#[cfg(windows)]
#[test]
fn f6_removal_error_keeps_going() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "a.$c", &zx(b"a", b'C', 1));
    hob_file(src.path(), "b.$c", &zx(b"b", b'C', 1));
    let ro = src.path().join("a.$c");
    use std::os::windows::fs::OpenOptionsExt;
    // Others may read it, not delete it, while `_hold` is open.
    let _hold = fs::OpenOptions::new().read(true).share_mode(1).open(&ro).unwrap();
    let trd = dst.path().join("t.trd");
    trd_with(&trd, &[]);
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    enter_on(&mut app, Side::Right, "t.trd");
    mark(&mut app, &["a.$c", "b.$c"]);
    app.handle(Action::Move).unwrap();
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.starts_with("a.$c: "), "{err}");
    assert_eq!(live(&trd), ["a", "b"]);
    assert!(ro.exists());
    assert!(!src.path().join("b.$c").exists(), "the next one still went");
}
