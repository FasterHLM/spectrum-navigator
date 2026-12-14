use std::fs;
use std::path::{Path, PathBuf};

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::dialog::Dialog;
use zxsn::panel::{ItemKind, PanelSource};
use zxsn_core::disk::SectorDisk;
use zxsn_core::hobeta;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::zip::ZipArchive;
use zxsn_core::ZxFile;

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

fn open_img(path: &Path) -> Image {
    Image::open(path).unwrap()
}

/// Left panel shows `src`, right panel shows image `trd` (inside `dst`); focus stays left.
fn app_to_image(src: &Path, dst: &Path, trd: &str) -> App {
    let mut app = App::new(src.to_path_buf(), dst.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, trd);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.right.source, PanelSource::Image { .. }));
    app.focus = Side::Left;
    app
}

fn go_to(app: &mut App, name: &str) {
    app.handle(Action::Home).unwrap();
    for _ in 0..app.active().items.len() {
        if app.active().items[app.active().cursor].name == name {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("{name} not in panel");
}

/// F2: the format of `name`'s extension, then the name.
fn new_image_named(app: &mut App, name: &str) {
    app.handle(Action::NewImage).unwrap();
    common::pick_format_ext(app, name);
    app.handle(Action::Enter).unwrap();
    type_text(app, name);
    app.handle(Action::Enter).unwrap();
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn mark_all_files(app: &mut App) {
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
}

fn in_dialog(app: &App) -> bool {
    matches!(app.mode, Mode::Dialog(_))
}

#[test]
fn copy_pc_to_trd() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "one.$c", &zx(b"one", b'C', 2));
    hob_file(src.path(), "two.$c", &zx(b"two", b'C', 3));
    trd_with(&dst.path().join("t.trd"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "Hobeta files need no block-size question");
    let img = open_img(&dst.path().join("t.trd"));
    assert_eq!(img.file_count(), 2);
    assert_eq!(img.free_sectors(), Some(2544 - 5));
    // The right panel was refreshed from disk.
    assert_eq!(app.right.items.len(), 3);
    assert!(app.left.marked.is_empty());
}

#[test]
fn copy_plain_file_asks_block_size_once() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("a.bin"), vec![1u8; 700]).unwrap();
    fs::write(src.path().join("b.bin"), vec![2u8; 100]).unwrap();
    trd_with(&dst.path().join("t.trd"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(in_dialog(&app));
    // The default (255) is replaced by the first typed character.
    type_text(&mut app, "2");
    app.handle(Action::Enter).unwrap();
    assert!(!in_dialog(&app));
    let img = open_img(&dst.path().join("t.trd"));
    // 700 bytes in pieces of 2 sectors: 512 + 188 (2 pieces), plus b.bin: 3 files.
    assert_eq!(img.file_count(), 3);
    let e = img.entries();
    assert_eq!(e[0].length, 512);
    assert_eq!(e[1].length, 188);
}

#[test]
fn copy_full_disk_shows_error() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "big.$c", &zx(b"big", b'C', 255));
    let fill: Vec<ZxFile> = (0..9).map(|i| zx(format!("f{i}").as_bytes(), b'C', 255)).collect();
    let path = dst.path().join("t.trd");
    trd_with(&path, &fill);
    let before = fs::read(&path).unwrap();
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    go_to(&mut app, "big.$c");
    app.handle(Action::Mark).unwrap();
    assert_eq!(app.handle(Action::Copy), Err("Disk full".to_string()));
    assert_eq!(app.last_error.as_deref(), Some("Disk full"));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn copy_full_directory_shows_error() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "x.$c", &zx(b"x", b'C', 1));
    let fill: Vec<ZxFile> = (0..128).map(|i| zx(format!("f{i}").as_bytes(), b'C', 1)).collect();
    let path = dst.path().join("t.trd");
    trd_with(&path, &fill);
    let before = fs::read(&path).unwrap();
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    go_to(&mut app, "x.$c");
    assert_eq!(app.handle(Action::Copy), Err("Directory full".to_string()));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn copy_image_to_pc_and_back_raw() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    trd_with(&src.path().join("s.trd"), &[zx(b"hello", b'C', 2)]);
    let mut app = App::new(src.path().to_path_buf(), dst.path().to_path_buf()).unwrap();
    go_to(&mut app, "s.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::CopyRaw).unwrap();
    let raw = fs::read(dst.path().join("hello.$c!")).unwrap();
    assert_eq!(raw.len(), 502);
    app.handle(Action::Copy).unwrap();
    let hob = fs::read(dst.path().join("hello.$c")).unwrap_or_else(|_| {
        let names: Vec<_> = fs::read_dir(dst.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        panic!("no unique name: {names:?}")
    });
    assert_eq!(hob.len(), 17 + 512);
}

#[test]
fn copy_image_to_image() {
    let d = tempfile::tempdir().unwrap();
    trd_with(&d.path().join("a.trd"), &[zx(b"one", b'C', 2), zx(b"two", b'B', 1)]);
    trd_with(&d.path().join("b.trd"), &[]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "b.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Copy).unwrap();
    let img = open_img(&d.path().join("b.trd"));
    assert_eq!(img.file_count(), 1);
    assert_eq!(img.entries()[0].name.trim_end(), "one");
    assert_eq!(app.right.items.len(), 2);
}

#[test]
fn pc_to_pc_copy_never_overwrites() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    fs::write(a.path().join("f.txt"), b"new").unwrap();
    fs::write(b.path().join("f.txt"), b"old").unwrap();
    let mut app = App::new(a.path().to_path_buf(), b.path().to_path_buf()).unwrap();
    go_to(&mut app, "f.txt");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(b.path().join("f.txt")).unwrap(), b"old");
    assert_eq!(fs::read_dir(b.path()).unwrap().count(), 2);
}

#[test]
fn delete_with_confirmation_and_cancel() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("gone.txt"), b"x").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "gone.txt");
    app.handle(Action::Delete).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Cancel).unwrap();
    assert!(d.path().join("gone.txt").exists());
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(!d.path().join("gone.txt").exists());
    assert!(app.left.items.iter().all(|i| i.name != "gone.txt"));
}

#[test]
fn delete_with_auto_move() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.cfg.copy.auto_move = true;
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let img = open_img(&path);
    assert_eq!(img.info().unwrap().deleted, 0);
    assert_eq!(img.file_count(), 1);
    assert_eq!(app.left.items.len(), 2);
}

#[test]
fn delete_without_auto_move_then_compact() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(open_img(&path).info().unwrap().deleted, 1);
    // F7 on an image: compact after the confirmation.
    app.handle(Action::Compact).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Enter).unwrap();
    assert_eq!(open_img(&path).info().unwrap().deleted, 0);
}

#[test]
fn new_trd_dialog() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    // Format first, then the name.
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { .. })));
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { fields, .. }) if fields.len() == 1));
    type_text(&mut app, "test");
    app.handle(Action::Enter).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Enter).unwrap();
    let p = d.path().join("test.trd");
    assert_eq!(fs::metadata(&p).unwrap().len(), 655360);
    assert!(app.left.items.iter().any(|i| i.name == "test.trd"));
    // Again: asks before overwriting, after the second window; Esc keeps the file.
    new_image_named(&mut app, "test");
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines[0], "File test.trd already exists.");
    app.handle(Action::Cancel).unwrap();
    assert!(!in_dialog(&app));
}

#[test]
fn new_trd_rejects_bad_tracks() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_image_named(&mut app, "x");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "81");
    assert_eq!(app.handle(Action::Enter), Err("Tracks must be 40 or 80".to_string()));
    assert!(!d.path().join("x.trd").exists());
}

#[test]
fn new_trd_asks_label_and_tracks() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_image_named(&mut app, "game.trd");
    let Mode::Dialog(Dialog::Input { title, fields, .. }) = &app.mode else { panic!("no second window") };
    assert_eq!(title, "New TRD");
    let f: Vec<_> = fields.iter().map(|f| (f.label.as_str(), f.text.as_str(), f.max)).collect();
    assert_eq!(f, [("Label", "game", 11), ("Tracks", "80", 2)]);
    let s = render(&app, 80, 25);
    assert!(s.contains("Label") && s.contains("Tracks"), "{s}");
    // The first character typed replaces the default.
    type_text(&mut app, "My Game 01");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let p = d.path().join("game.trd");
    assert_eq!(fs::metadata(&p).unwrap().len(), 655360);
    assert_eq!(&open_img(&p).info().unwrap().label, b"My Game 01 ");
    assert_eq!(app.left.items[app.left.cursor].name, "game.trd");
    // A long name: the default label is its first 11 characters.
    new_image_named(&mut app, "averylongname");
    let Mode::Dialog(Dialog::Input { fields, .. }) = &app.mode else { panic!("no second window") };
    assert_eq!(fields[0].text, "averylongna");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&open_img(&d.path().join("averylongname.trd")).info().unwrap().label, b"averylongna");
    // Esc in the second window: nothing is made.
    new_image_named(&mut app, "none");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(!d.path().join("none.trd").exists());
    // A character outside CP866 in the label.
    new_image_named(&mut app, "bad");
    type_text(&mut app, "€");
    assert_eq!(app.handle(Action::Enter), Err("Character '€' is not available in ZX names".to_string()));
    assert!(!d.path().join("bad.trd").exists());
}

#[test]
fn new_trd_40_tracks() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_image_named(&mut app, "small");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40");
    app.handle(Action::Enter).unwrap();
    let p = d.path().join("small.trd");
    assert_eq!(fs::metadata(&p).unwrap().len(), 327680);
    assert_eq!(&open_img(&p).info().unwrap().label, b"small      ");
}

#[test]
fn alt_l_label_11() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    let mut disk = new_trd(80, b"OLDLABEL123").unwrap().to_bytes();
    disk[0x8F5..0x900].copy_from_slice(b"OLDLABEL123");
    fs::write(&path, &disk).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Label).unwrap();
    let Mode::Dialog(Dialog::Input { fields, .. }) = &app.mode else { panic!("no dialog") };
    assert_eq!((fields[0].text.as_str(), fields[0].max), ("OLDLABEL123", 11));
    // Only 11 characters go in.
    type_text(&mut app, "ABCDEFGHIJKLMN");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&open_img(&path).info().unwrap().label, b"ABCDEFGHIJK");
    // An old image with zeros after the 8 standard bytes: the field shows the 8.
    disk[0x8F5..0x900].copy_from_slice(b"MYDISK  \0\0\0");
    fs::write(&path, &disk).unwrap();
    app.handle(Action::Reread).unwrap();
    app.handle(Action::Label).unwrap();
    let Mode::Dialog(Dialog::Input { fields, .. }) = &app.mode else { panic!("no dialog") };
    assert_eq!(fields[0].text, "MYDISK");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&open_img(&path).info().unwrap().label, b"MYDISK     ");
}

#[test]
fn pack_shrinks_file() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::TrdPack).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::Enter).unwrap();
    let len = fs::metadata(&path).unwrap().len();
    assert!(len < 655360, "{len}");
    assert_eq!(open_img(&path).file_count(), 2);
}

#[test]
fn clean_asks_and_keeps_files() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::TrdClean).unwrap();
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::TrdClean).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(open_img(&path).file_count(), 1);
    // Not a TRD under the cursor.
    go_to(&mut app, "..");
    assert!(app.handle(Action::TrdClean).is_err());
}

#[test]
fn rename_in_image() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    // F9 renames in place (F6 with a PC panel opposite moves the entry out).
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "newname");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "B");
    app.handle(Action::Enter).unwrap();
    let e = open_img(&path).entries();
    assert_eq!(e[0].name.trim_end(), "newname");
    assert_eq!(e[0].ext, "B");
}

#[test]
fn rename_on_pc_and_f6_moves_into_the_other_panel() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("sub")).unwrap();
    fs::write(d.path().join("a.txt"), b"a").unwrap();
    fs::write(d.path().join("b.txt"), b"b").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.txt");
    // F9 renames in place.
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "c.txt");
    app.handle(Action::Enter).unwrap();
    assert!(d.path().join("c.txt").exists() && !d.path().join("a.txt").exists());
    // Never overwrites.
    go_to(&mut app, "c.txt");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "b.txt");
    assert!(app.handle(Action::Enter).is_err());
    assert_eq!(fs::read(d.path().join("b.txt")).unwrap(), b"b");
    // F6 with both panels here: nothing to move to, no window.
    go_to(&mut app, "c.txt");
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same folder; F9 renames".to_string()));
    assert_eq!(app.mode, Mode::Normal);
    // The other panel in `sub`: F6 moves the file there, name kept.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "sub");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "c.txt");
    app.handle(Action::Move).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(d.path().join("sub").join("c.txt").exists() && !d.path().join("c.txt").exists());
}

#[test]
fn mkdir_on_pc() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Compact).unwrap();
    type_text(&mut app, "newdir");
    app.handle(Action::Enter).unwrap();
    assert!(d.path().join("newdir").is_dir());
    assert_eq!(app.left.items[app.left.cursor].name, "newdir");
    app.handle(Action::MkDir).unwrap();
    type_text(&mut app, "newdir");
    assert!(app.handle(Action::Enter).is_err());
}

#[test]
fn label_in_image() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Label).unwrap();
    type_text(&mut app, "NEWLBL");
    app.handle(Action::Enter).unwrap();
    assert_eq!(&open_img(&path).info().unwrap().label, b"NEWLBL     ");
}

#[test]
fn edit_params_keeps_basic_line_unless_changed() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    // TR-DOS BASIC: start = 100 bytes in all, length = an 80-byte program.
    let mut b = zx(b"prog", b'B', 2);
    (b.start, b.length) = (100, 80);
    trd_with(&path, &[b.clone(), zx(b"code", b'C', 1)]);
    let before = fs::read(&path).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    // Change only the program length of the BASIC file: its data must stay untouched.
    app.handle(Action::Down).unwrap();
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Tab).unwrap(); // type
    app.handle(Action::Tab).unwrap(); // start
    app.handle(Action::Tab).unwrap(); // length
    type_text(&mut app, "50");
    app.handle(Action::Enter).unwrap();
    let img = open_img(&path);
    assert_eq!((img.entries()[0].start, img.entries()[0].catalog_length()), (Some(100), 50));
    let after = fs::read(&path).unwrap();
    let data_start = 0x1000;
    assert_eq!(before[data_start..], after[data_start..], "file data changed");
    // Now change the line number too.
    app.handle(Action::EditParams).unwrap();
    for _ in 0..5 {
        app.handle(Action::Tab).unwrap();
    }
    type_text(&mut app, "10");
    app.handle(Action::Enter).unwrap();
    // the autostart tail follows the whole data (start), not the program
    let f = open_img(&path).load(0, &Default::default()).unwrap();
    assert_eq!(&f.body[100..104], &[0x80, 0xAA, 10, 0]);
    assert_eq!(f.body[50..54], [7; 4]);
}

#[test]
fn toggle_hobeta_header() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("data.bin"), vec![5u8; 300]).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "data.bin");
    app.handle(Action::ToggleHobeta).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert!(d.path().join("data.bin").exists());
    app.handle(Action::ToggleHobeta).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(!d.path().join("data.bin").exists());
    let hob = d.path().join("data.$c");
    assert_eq!(fs::metadata(&hob).unwrap().len(), 17 + 512);
    assert_eq!(app.left.items[app.left.cursor].name, "data.$c");
}

fn render(app: &App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn dialogs_draw_centred_at_80x25() {
    let d = tempfile::tempdir().unwrap();
    let path: PathBuf = d.path().join("t.trd");
    trd_with(&path, &[]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::TrdClean).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("Function: TRD clean"), "{s}");
    assert!(s.contains("Do you wish zero not used sectors?"), "{s}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::NewImage).unwrap();
    assert!(render(&app, 80, 25).contains("Standard TR-DOS disk image"));
    app.handle(Action::Enter).unwrap();
    assert!(render(&app, 80, 25).contains("Name"));
    let _ = render(&app, 79, 24);
    type_text(&mut app, "n");
    app.handle(Action::Enter).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("Tracks"), "{s}");
    // Tiny window: no panic.
    let _ = render(&app, 79, 24);
}

#[test]
fn plus_and_minus_are_typed_in_dialogs() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::MkDir).unwrap();
    app.handle(Action::Char('a')).unwrap();
    app.handle(Action::UnmarkMask).unwrap();
    app.handle(Action::Char('b')).unwrap();
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Char('c')).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(d.path().join("a-b+c").is_dir());
}

#[test]
fn reserved_and_trailing_names_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    for bad in ["con", "NUL.txt", "com1", "lpt9", "x."] {
        app.handle(Action::MkDir).unwrap();
        type_text(&mut app, bad);
        assert!(app.handle(Action::Enter).is_err(), "{bad}");
    }
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

fn trd_name_bytes(path: &Path, idx: usize) -> Vec<u8> {
    match open_img(path) {
        Image::Trd(t) => t.dir[idx].name.to_vec(),
        _ => panic!(),
    }
}

#[test]
fn rename_uses_the_cursor_entry_not_the_marks() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    let odd = [0x8F, 0x80, 0x01, b'x', b' ', b' ', b' ', b' '];
    trd_with(&path, &[zx(&odd, b'C', 1), zx(b"mid", b'C', 1), zx(b"last", b'C', 1)]);
    let last_before = trd_name_bytes(&path, 2);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    // The image in both panels: F6 has nowhere to move to; F9 renames in it.
    for _ in 0..2 {
        go_to(&mut app, "t.trd");
        app.handle(Action::Enter).unwrap();
        app.handle(Action::Tab).unwrap();
    }
    app.handle(Action::Down).unwrap(); // entry 0
    app.handle(Action::Down).unwrap();
    app.handle(Action::Mark).unwrap(); // marks entry 1, cursor on entry 2
    app.handle(Action::Up).unwrap();
    app.handle(Action::Up).unwrap(); // entry 0
    assert_eq!(app.handle(Action::Move), Err("Both panels show the same image; F9 renames".to_string()));
    app.handle(Action::RenameOnly).unwrap();
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "B");
    app.handle(Action::Enter).unwrap();
    // The odd name bytes are kept when only the type changes.
    assert_eq!(trd_name_bytes(&path, 0), odd.to_vec());
    assert_eq!(open_img(&path).entries()[0].ext, "B");
    assert_eq!(open_img(&path).entries()[1].ext, "C", "the marked entry is not renamed");
    assert_eq!(trd_name_bytes(&path, 2), last_before);
    assert_eq!(open_img(&path).entries()[2].ext, "C");
}

#[test]
fn zx_name_outside_cp866_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "日本");
    assert!(app.handle(Action::Enter).is_err());
    assert_eq!(open_img(&path).entries()[0].name.trim_end(), "one");
}

#[test]
fn edit_params_rejects_empty_name_and_big_line() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    let mut b = zx(b"prog", b'B', 2);
    (b.start, b.length) = (100, 80);
    trd_with(&path, &[b]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::EditParams).unwrap();
    app.handle(Action::Backspace).unwrap();
    for _ in 0..4 {
        app.handle(Action::Backspace).unwrap();
    }
    assert!(app.handle(Action::Enter).is_err());
    app.handle(Action::EditParams).unwrap();
    for _ in 0..5 {
        app.handle(Action::Tab).unwrap();
    }
    type_text(&mut app, "12345");
    // The field holds 4 digits only.
    app.handle(Action::Enter).unwrap();
    let f = open_img(&path).load(0, &Default::default()).unwrap();
    assert_eq!(u16::from_le_bytes([f.body[102], f.body[103]]), 1234);
}

#[test]
fn case_only_rename_of_folder() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("Folder")).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "Folder");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "folder");
    app.handle(Action::Enter).unwrap();
    let names: Vec<String> =
        fs::read_dir(d.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["folder".to_string()]);
}

/// Makes committing into `dir`/`file` fail; the returned closure undoes it.
#[cfg(windows)]
fn block_commit(_dir: &Path, file: &Path) -> impl FnOnce() {
    let file = file.to_path_buf();
    let mut p = fs::metadata(&file).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(&file, p).unwrap();
    move || {
        let mut p = fs::metadata(&file).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        fs::set_permissions(&file, p).unwrap();
    }
}

#[cfg(unix)]
fn block_commit(dir: &Path, _file: &Path) -> impl FnOnce() {
    use std::os::unix::fs::PermissionsExt;
    let dir = dir.to_path_buf();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    move || fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap()
}

#[test]
fn failed_commit_leaves_image_and_reloads_panels() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "x.$c", &zx(b"x", b'C', 1));
    let path = dst.path().join("t.trd");
    trd_with(&path, &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    // Changed behind the panel's back, then made impossible to replace.
    trd_with(&path, &[zx(b"a", b'C', 1), zx(b"b", b'C', 1)]);
    let before = fs::read(&path).unwrap();
    let restore = block_commit(dst.path(), &path);
    go_to(&mut app, "x.$c");
    let r = app.handle(Action::Copy);
    restore();
    if r.is_ok() {
        // Running as root: permissions do not stop the commit.
        return;
    }
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(app.right.items.len(), 3, "panel was reloaded from disk");
}

#[test]
fn same_image_in_both_panels_is_refreshed() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 1), zx(b"two", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    for _ in 0..2 {
        go_to(&mut app, "t.trd");
        app.handle(Action::Enter).unwrap();
        app.handle(Action::Tab).unwrap();
    }
    app.handle(Action::Down).unwrap();
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "renamed");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.right.items[1].name.trim_end(), "renamed");
    assert_eq!(app.left.items[1].name.trim_end(), "renamed");
}

#[test]
fn stale_panel_does_not_touch_another_entry() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    // The image is replaced behind the panel: another file now sits at that index.
    trd_with(&path, &[zx(b"new", b'B', 3), zx(b"other", b'C', 1)]);
    let before = fs::read(&path).unwrap();
    app.handle(Action::Delete).unwrap();
    let r = app.handle(Action::Enter);
    assert_eq!(r.unwrap_err(), "Image changed on disk");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(app.left.items[1].name.trim_end(), "new", "panel was refreshed");
}

#[test]
fn stale_panel_blocks_rename_and_edit_params() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Down).unwrap();
    for (n, act) in [(5, Action::RenameOnly), (6, Action::EditParams)] {
        app.handle(act).unwrap();
        type_text(&mut app, "x");
        trd_with(&path, &[zx(b"changed", b'C', n)]);
        let before = fs::read(&path).unwrap();
        let r = app.handle(Action::Enter);
        assert_eq!(r.unwrap_err(), "Image changed on disk");
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn reread_reloads_the_active_panel() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    assert_eq!(app.left.items.len(), 1);
    fs::write(d.path().join("new.txt"), b"x").unwrap();
    app.handle(Action::Reread).unwrap();
    assert_eq!(app.left.items.len(), 2);
}

#[test]
fn compact_runs_when_only_dead_entries_exist() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    // First entry marked dead without the counter in sector 9.
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] = 1;
    fs::write(&path, bytes).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    assert_eq!(open_img(&path).info().unwrap().deleted, 0);
    app.handle(Action::Compact).unwrap();
    assert!(in_dialog(&app));
}

#[test]
fn ctrl_pgup_leaves_image_and_space_marks() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("t.trd");
    trd_with(&path, &[zx(b"one", b'C', 1)]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    app.handle(Action::Down).unwrap();
    app.handle(Action::Mark).unwrap();
    assert_eq!(app.left.marked.len(), 1);
    app.handle(Action::Parent).unwrap();
    assert!(matches!(app.left.source, PanelSource::Pc { .. }));
    assert_eq!(app.left.current().unwrap().name, "t.trd");
}

#[test]
fn force_quit_from_every_mode() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"hello").unwrap();
    let new_app = || App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut app = new_app();
    go_to(&mut app, "a.txt");
    app.handle(Action::View).unwrap();
    app.handle(Action::ForceQuit).unwrap();
    assert!(app.quit, "viewer");
    let mut app = new_app();
    app.handle(Action::Help).unwrap();
    app.handle(Action::ForceQuit).unwrap();
    assert!(app.quit, "help");
    let mut app = new_app();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::MkDir).unwrap();
    app.handle(Action::NewImage).unwrap();
    assert!(in_dialog(&app));
    app.handle(Action::ForceQuit).unwrap();
    assert!(app.quit, "dialog");
    let mut app = new_app();
    app.handle(Action::LocalFind).unwrap();
    app.handle(Action::ForceQuit).unwrap();
    assert!(app.quit, "input");
}

// ---------------------------------------------------------------- DSK and TZX

use zxsn_core::disk::DskImage;
use zxsn_core::plus3::{Plus3File, Plus3Header};
use zxsn_core::transfer::Transfer;
use zxsn_core::tzx::{Tzx, TzxBlock};

fn p3(name: &str, ext: &str, header: Option<Plus3Header>, data: Vec<u8>) -> Plus3File {
    let mut n = [b' '; 8];
    n[..name.len()].copy_from_slice(name.as_bytes());
    let mut e = [b' '; 3];
    e[..ext.len()].copy_from_slice(ext.as_bytes());
    Plus3File { name: n, ext: e, user: 0, header, data }
}

fn dsk_with(path: &Path, files: &[Plus3File]) {
    let mut img = Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").unwrap();
    for f in files {
        img.save_transfer(&Transfer::Plus3(f.clone())).unwrap();
    }
    fs::write(path, img.to_bytes()).unwrap();
}

/// Opens image `left` in the left panel and `right` in the right one (both in `d`); focus left.
fn two_images(d: &Path, left: &str, right: &str) -> App {
    let mut app = App::new(d.to_path_buf(), d.to_path_buf()).unwrap();
    go_to(&mut app, left);
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, right);
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app
}

#[test]
fn copy_trd_to_dsk_and_back() {
    let d = tempfile::tempdir().unwrap();
    let files = [zx(b"one", b'C', 2), zx(b"two", b'C', 3)];
    trd_with(&d.path().join("a.trd"), &files);
    trd_with(&d.path().join("c.trd"), &[]);
    dsk_with(&d.path().join("b.dsk"), &[]);
    let mut app = two_images(d.path(), "a.trd", "b.dsk");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    let dsk = open_img(&d.path().join("b.dsk"));
    let names: Vec<String> = dsk.entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["ONE.C", "TWO.C"]);
    // Back: the DSK panel into the empty c.trd.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "c.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    let back = open_img(&d.path().join("c.trd"));
    assert_eq!(back.file_count(), 2);
    let cfg = Default::default();
    for (i, f) in files.iter().enumerate() {
        let b = back.load(i, &cfg).unwrap();
        assert!(b.name.trim_ascii_end().eq_ignore_ascii_case(&f.name));
        let n = f.length as usize;
        assert_eq!((b.typ, b.start, b.length, &b.body[..n]), (f.typ, f.start, f.length, &f.body[..n]));
    }
}

#[test]
fn dsk_big_file_to_trd_partial() {
    let d = tempfile::tempdir().unwrap();
    let h = Plus3Header { typ: 3, length: 1024, param1: 30000, param2: 32768 };
    let small = p3("SMALL", "BIN", Some(h), vec![3; 1024]);
    let big = p3("BIG", "BIN", None, vec![4; 70000]);
    dsk_with(&d.path().join("a.dsk"), &[small, big]);
    trd_with(&d.path().join("b.trd"), &[]);
    let mut app = two_images(d.path(), "a.dsk", "b.trd");
    mark_all_files(&mut app);
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("skipped 1"), "{err}");
    assert!(err.contains("BIG.BIN"), "{err}");
    assert!(!err.contains('\n'));
    assert_eq!(app.last_error.as_deref(), Some(err.as_str()));
    let trd = open_img(&d.path().join("b.trd"));
    assert_eq!(trd.file_count(), 1);
    assert_eq!(trd.entries()[0].name.trim_end(), "SMALL");
    assert_eq!(trd.entries()[0].start, Some(30000));
}

#[test]
fn pc_to_dsk_no_block_dialog() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::write(src.path().join("a.bin"), vec![1u8; 700]).unwrap();
    dsk_with(&dst.path().join("t.dsk"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.dsk");
    go_to(&mut app, "a.bin");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    let img = open_img(&dst.path().join("t.dsk"));
    assert_eq!(img.entries()[0].name, "A.BIN");
    assert_eq!(img.entries()[0].length, 700);
}

fn turbo() -> TzxBlock {
    let mut body = vec![0u8; 0x12];
    body[0x0F] = 3;
    body.extend_from_slice(&[1, 2, 3]);
    TzxBlock { id: 0x11, body }
}

#[test]
fn tzx_turbo_to_tap_skipped() {
    let d = tempfile::tempdir().unwrap();
    let mut tzx = Tzx::new();
    tzx.push_raw(turbo());
    tzx.save(&zx(b"prog", b'C', 1)).unwrap();
    fs::write(d.path().join("a.tzx"), tzx.to_bytes()).unwrap();
    fs::write(d.path().join("b.tap"), b"").unwrap();
    let mut app = two_images(d.path(), "a.tzx", "b.tap");
    // Rows: "..", Turbo, header, data. Mark Turbo and the data block.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Mark).unwrap();
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("Copied 1, skipped 1"), "{err}");
    assert!(err.contains("Turbo"), "{err}");
    let Image::Tap(tap) = open_img(&d.path().join("b.tap")) else { panic!("not TAP") };
    assert_eq!(tap.blocks.len(), 2);
}

#[test]
fn new_dsk_and_tzx() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    assert!(render(&app, 80, 25).contains("New image"));
    new_image_named(&mut app, "disk.dsk");
    let dsk = open_img(&d.path().join("disk.dsk"));
    assert!(matches!(dsk, Image::Dsk(_)));
    assert_eq!(dsk.free_kb(), Some(173));
    assert_eq!(app.left.items[app.left.cursor].name, "disk.dsk");
    new_image_named(&mut app, "tape.tzx");
    let Image::Tzx(t) = open_img(&d.path().join("tape.tzx")) else { panic!("not TZX") };
    assert!(t.blocks.is_empty());
    // Again: asks before overwriting.
    fs::write(d.path().join("tape.tzx"), b"keep").unwrap();
    new_image_named(&mut app, "tape.tzx");
    assert!(in_dialog(&app));
    app.handle(Action::Cancel).unwrap();
    assert_eq!(fs::read(d.path().join("tape.tzx")).unwrap(), b"keep");
    new_image_named(&mut app, "tape.tzx");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(open_img(&d.path().join("tape.tzx")), Image::Tzx(_)));
}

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

/// An Extended DSK whose track 3 has 8 sectors: +3DOS reads it, writes are refused.
fn irregular_dsk() -> Vec<u8> {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = 40;
    raw[0x31] = 1;
    let mut body = Vec::new();
    for c in 0..40u8 {
        let t = edsk_track(c, if c == 3 { 8 } else { 9 });
        raw[0x34 + c as usize] = (t.len() / 256) as u8;
        body.extend(t);
    }
    raw.extend(body);
    // +3 disk specification in the first sector of track 0.
    let at = 0x200;
    raw[at..at + 10].copy_from_slice(&[0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52]);
    raw
}

#[test]
fn dsk_read_only_refuses_write() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    hob_file(src.path(), "one.$c", &zx(b"one", b'C', 2));
    let path = dst.path().join("ro.dsk");
    fs::write(&path, irregular_dsk()).unwrap();
    let Image::Dsk(fs3) = open_img(&path) else { panic!("not DSK") };
    assert!(fs3.read_only);
    let before = fs::read(&path).unwrap();
    let mut app = app_to_image(src.path(), dst.path(), "ro.dsk");
    go_to(&mut app, "one.$c");
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.to_lowercase().contains("read-only"), "{err}");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn dsk_edit_params_and_rename() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.dsk");
    let h = Plus3Header { typ: 3, length: 100, param1: 30000, param2: 32768 };
    let code = p3("PIC", "SCR", Some(h), vec![1; 100]);
    let bare = p3("RAW", "", None, vec![2; 50]);
    dsk_with(&path, &[code, bare]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.dsk");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "RAW");
    assert_eq!(app.handle(Action::EditParams), Err("No +3DOS header".to_string()));
    go_to(&mut app, "PIC.SCR");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    // Type, then Start: 40000.
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    let Image::Dsk(fs3) = open_img(&path) else { panic!("not DSK") };
    assert_eq!(fs3.files[0].header, Some(Plus3Header { typ: 3, length: 100, param1: 40000, param2: 32768 }));
    // F9 (F6 with a PC panel opposite moves): NAME.EXT in one field.
    go_to(&mut app, "PIC.SCR");
    app.handle(Action::RenameOnly).unwrap();
    type_text(&mut app, "logo.bin");
    app.handle(Action::Enter).unwrap();
    assert_eq!(open_img(&path).entries()[0].name, "LOGO.BIN");
}

/// F4 on a +3DOS program: the second field is the program length (header
/// param 2, where the variables start), not a start address.
#[test]
fn dsk_edit_params_program_length() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.dsk");
    let h = Plus3Header { typ: 0, length: 120, param1: 10, param2: 100 };
    dsk_with(&path, &[p3("RUN", "", Some(h), vec![0; 120])]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.dsk");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "RUN");
    app.handle(Action::EditParams).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("Prog length"), "{s}");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "90");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let Image::Dsk(fs3) = open_img(&path) else { panic!("not DSK") };
    assert_eq!(fs3.files[0].header, Some(Plus3Header { typ: 0, length: 120, param1: 10, param2: 90 }));
}

#[test]
fn dsk_view_shows_data_without_header() {
    let d = tempfile::tempdir().unwrap();
    let h = Plus3Header { typ: 3, length: 5, param1: 30000, param2: 32768 };
    dsk_with(&d.path().join("a.dsk"), &[p3("T", "TXT", Some(h), b"hello".to_vec())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.dsk");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "T.TXT");
    app.handle(Action::ViewAlt).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("hello"), "{s}");
    assert!(!s.contains("PLUS3DOS"), "{s}");
}

#[test]
fn tzx_delete_jump_target_refused() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.tzx");
    let mut tzx = Tzx::new();
    tzx.push_raw(TzxBlock { id: 0x23, body: vec![1, 0] });
    tzx.push_raw(turbo());
    fs::write(&path, tzx.to_bytes()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.tzx");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "Turbo");
    app.handle(Action::Delete).unwrap();
    assert!(render(&app, 80, 25).contains("item \"Turbo\""));
    assert_eq!(app.handle(Action::Enter), Err("block is a jump target".to_string()));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn pc_tzx_into_tzx_block_by_block() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let mut one = Tzx::new();
    one.push_raw(turbo());
    fs::write(src.path().join("turbo.tzx"), one.to_bytes()).unwrap();
    fs::write(dst.path().join("t.tzx"), Tzx::new().to_bytes()).unwrap();
    let mut app = app_to_image(src.path(), dst.path(), "t.tzx");
    go_to(&mut app, "turbo.tzx");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    let Image::Tzx(t) = open_img(&dst.path().join("t.tzx")) else { panic!("not TZX") };
    assert_eq!(t.blocks, vec![turbo()]);
}

#[test]
fn tzx_to_tzx_copies_blocks_byte_exact() {
    let d = tempfile::tempdir().unwrap();
    let mut tzx = Tzx::new();
    tzx.save(&zx(b"prog", b'C', 1)).unwrap();
    tzx.push_raw(turbo());
    fs::write(d.path().join("a.tzx"), tzx.to_bytes()).unwrap();
    let mut dst = Tzx::new();
    dst.push_raw(TzxBlock { id: 0x30, body: vec![1, b'x'] });
    fs::write(d.path().join("b.tzx"), dst.to_bytes()).unwrap();
    let mut app = two_images(d.path(), "a.tzx", "b.tzx");
    // Rows: "..", header, data, Turbo; Mark moves down.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    for _ in 0..3 {
        app.handle(Action::Mark).unwrap();
    }
    app.handle(Action::Copy).unwrap();
    let Image::Tzx(t) = open_img(&d.path().join("b.tzx")) else { panic!("not TZX") };
    assert_eq!(t.blocks.len(), 4);
    assert_eq!(&t.blocks[1..], &tzx.blocks[..]);
}

#[test]
fn image_to_read_only_dsk_refused() {
    let d = tempfile::tempdir().unwrap();
    trd_with(&d.path().join("a.trd"), &[zx(b"one", b'C', 2)]);
    let path = d.path().join("ro.dsk");
    fs::write(&path, irregular_dsk()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = two_images(d.path(), "a.trd", "ro.dsk");
    mark_all_files(&mut app);
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.to_lowercase().contains("read-only"), "{err}");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn dsk_mask_sort_and_title_use_name_ext() {
    let d = tempfile::tempdir().unwrap();
    let h = Plus3Header { typ: 3, length: 5, param1: 30000, param2: 32768 };
    dsk_with(
        &d.path().join("a.dsk"),
        &[
            p3("PIC", "SCR", Some(h), b"hello".to_vec()),
            p3("RAW", "BIN", None, vec![2; 50]),
            p3("ZZZ", "ABC", Some(h), b"hello".to_vec()),
        ],
    );
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.dsk");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::MarkMask).unwrap();
    for _ in 0..3 {
        app.handle(Action::Backspace).unwrap();
    }
    type_text(&mut app, "*.SCR");
    app.handle(Action::Enter).unwrap();
    let marked: Vec<&str> = app.active().marked.iter().map(|&i| app.active().items[i].name.as_str()).collect();
    assert_eq!(marked, ["PIC.SCR"]);

    app.handle(Action::Sort(zxsn::panel::SortMode::Ext)).unwrap();
    let names: Vec<&str> = app.active().items[1..].iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["ZZZ.ABC", "RAW.BIN", "PIC.SCR"]);

    go_to(&mut app, "PIC.SCR");
    app.handle(Action::ViewAlt).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("PIC.SCR"), "{s}");
    assert!(!s.contains("PIC.SCR.C"), "{s}");
}

// ---------------------------------------------------------------- zip archives

mod common;

const README: &[u8] = b"Read me first, then play.";

/// `dir/g.zip`: a `demo/` folder with `b.scl`, `a.trd` (700 plain bytes), `readme.txt`
/// and a Hobeta file `x.$c`. Returns the archive bytes.
fn g_zip(dir: &Path) -> Vec<u8> {
    let f = zx(b"hob", b'C', 2);
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    let trd = vec![0x5Au8; 700];
    let entries: [(&str, &[u8]); 5] =
        [("demo/", b""), ("demo/b.scl", b"SINCLAIR"), ("a.trd", &trd), ("readme.txt", README), ("x.$c", &hob)];
    let bytes = common::zip_stored(&entries);
    fs::write(dir.join("g.zip"), &bytes).unwrap();
    bytes
}

fn zip_dir(app: &App) -> Option<String> {
    match &app.active().source {
        PanelSource::Zip { dir, .. } => Some(dir.clone()),
        _ => None,
    }
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().map(|i| i.name.clone()).collect()
}

/// Left panel inside `src/g.zip` (root), right panel on `dst`.
fn app_in_zip(src: &Path, dst: &Path) -> App {
    let mut app = App::new(src.to_path_buf(), dst.to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some(""));
    app
}

#[test]
fn enter_zip_and_back() {
    let d = tempfile::tempdir().unwrap();
    g_zip(d.path());
    let mut app = app_in_zip(d.path(), d.path());
    let n = names(&app);
    assert_eq!(n[0], "..");
    assert!(n.contains(&"demo".to_string()) && n.contains(&"a.trd".to_string()), "{n:?}");
    let demo = app.active().items.iter().find(|i| i.name == "demo").unwrap();
    assert!(matches!(demo.kind, ItemKind::ZipDir));
    let a = app.active().items.iter().find(|i| i.name == "a.trd").unwrap();
    assert!(matches!(a.kind, ItemKind::ZipFile { size: 700, .. }));
    // Enter on a file inside the archive does nothing here.
    go_to(&mut app, "a.trd");
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some(""));

    go_to(&mut app, "demo");
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some("demo/"));
    assert_eq!(names(&app), ["..", "b.scl"]);
    go_to(&mut app, "..");
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some(""));
    assert_eq!(app.active().current().unwrap().name, "demo");
    go_to(&mut app, "..");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(app.active().current().unwrap().name, "g.zip");
    // Ctrl+PgUp leaves the archive too.
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Parent).unwrap();
    assert_eq!(app.active().current().unwrap().name, "g.zip");
}

#[test]
fn zip_extract_to_pc() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    g_zip(src.path());
    let mut app = app_in_zip(src.path(), dst.path());
    go_to(&mut app, "a.trd");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    assert_eq!(fs::read(dst.path().join("a.trd")).unwrap(), vec![0x5Au8; 700]);
    app.handle(Action::Copy).unwrap();
    let files: Vec<PathBuf> = fs::read_dir(dst.path()).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(files.len(), 2, "{files:?}");
    for f in files {
        assert_eq!(fs::read(f).unwrap(), vec![0x5Au8; 700]);
    }
    // Folders are skipped; marked files all go.
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(dst.path().join("readme.txt").exists());
    assert!(!dst.path().join("demo").exists());
    assert!(app.right.items.iter().any(|i| i.name == "readme.txt"), "right panel refreshed");
}

#[test]
fn zip_hobeta_into_image() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    g_zip(src.path());
    trd_with(&dst.path().join("t.trd"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "x.$c");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "a Hobeta file needs no block-size question");
    let img = open_img(&dst.path().join("t.trd"));
    assert_eq!(img.file_count(), 1);
    assert_eq!(img.entries()[0].name.trim_end(), "hob");
    // A plain file asks for the block size.
    go_to(&mut app, "a.trd");
    app.handle(Action::Copy).unwrap();
    assert!(in_dialog(&app));
    type_text(&mut app, "2");
    app.handle(Action::Enter).unwrap();
    let img = open_img(&dst.path().join("t.trd"));
    assert_eq!(img.file_count(), 3);
    assert_eq!(img.entries()[1].name.trim_end(), "a");
    assert_eq!(img.entries()[2].length, 700 - 512);
}

#[test]
fn zip_is_read_only() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let before = g_zip(d.path());
    fs::write(pc.path().join("p.bin"), b"pc file").unwrap();
    let mut app = app_in_zip(d.path(), pc.path());
    go_to(&mut app, "a.trd");
    for a in [
        Action::Delete,
        Action::Move,
        Action::Compact,
        Action::Label,
        Action::ToggleHobeta,
        Action::TrdClean,
        Action::TrdPack,
        Action::EditParams,
    ] {
        assert_eq!(app.handle(a).unwrap_err(), "Archive is read-only", "{a:?}");
        assert_eq!(app.last_error.as_deref(), Some("Archive is read-only"));
        assert!(matches!(app.mode, Mode::Normal), "{a:?}");
    }
    assert_eq!(app.handle(Action::Find).unwrap_err(), "Not available in an archive");
    assert!(matches!(app.mode, Mode::Normal));
    // Copying into the archive from the PC panel.
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "p.bin");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Archive is read-only");
    assert_eq!(app.handle(Action::CopyRaw).unwrap_err(), "Archive is read-only");
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(fs::read(d.path().join("g.zip")).unwrap(), before);
}

#[test]
fn zip_view() {
    let d = tempfile::tempdir().unwrap();
    g_zip(d.path());
    let mut app = app_in_zip(d.path(), d.path());
    go_to(&mut app, "readme.txt");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("Read me first, then play."), "{s}");
    app.handle(Action::Cancel).unwrap();
    assert!(matches!(app.mode, Mode::Normal));
    app.handle(Action::ViewAlt).unwrap();
    assert!(render(&app, 80, 25).contains("Read me first"));
}

#[test]
fn zip_reread_when_archive_is_gone() {
    let d = tempfile::tempdir().unwrap();
    g_zip(d.path());
    let mut app = app_in_zip(d.path(), d.path());
    go_to(&mut app, "demo");
    app.handle(Action::Enter).unwrap();
    fs::write(d.path().join("g.zip"), b"not a zip at all").unwrap();
    let err = app.handle(Action::Reread).unwrap_err();
    assert!(err.starts_with("Cannot read"), "{err}");
    assert!(matches!(app.active().source, PanelSource::Pc { .. }));
    assert_eq!(app.active().current().unwrap().name, "g.zip");
}

#[test]
fn zip_stale_entry_is_refused() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    g_zip(src.path());
    let mut app = app_in_zip(src.path(), dst.path());
    go_to(&mut app, "a.trd");
    // The archive is replaced behind the panel: another file sits at that index.
    common::write_zip(&src.path().join("g.zip"), &[("demo/", b""), ("demo/b.scl", b"S"), ("other.bin", b"x")]);
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Archive changed on disk");
    assert_eq!(fs::read_dir(dst.path()).unwrap().count(), 0);
}

#[test]
fn zip_bad_entry_is_skipped_into_image() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let f = zx(b"hob", b'C', 2);
    let mut hob = hobeta::header(&f).to_vec();
    hob.extend_from_slice(&f.body);
    let mut bytes = common::zip_stored(&[("bad.bin", b"BADDATA-BADDATA"), ("x.$c", &hob)]);
    // Damage the stored data: the CRC no longer matches.
    let at = bytes.windows(7).position(|w| w == b"BADDATA").unwrap();
    bytes[at] = b'X';
    fs::write(src.path().join("g.zip"), &bytes).unwrap();
    trd_with(&dst.path().join("t.trd"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    mark_all_files(&mut app);
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(!in_dialog(&app));
    assert!(err.contains("Copied 1, skipped 1") && err.contains("bad.bin"), "{err}");
    let img = open_img(&dst.path().join("t.trd"));
    assert_eq!(img.file_count(), 1);
    assert_eq!(img.entries()[0].name.trim_end(), "hob");
}

#[test]
fn zip_stale_entry_refreshes_panel() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    g_zip(src.path());
    trd_with(&dst.path().join("t.trd"), &[]);
    let mut app = app_to_image(src.path(), dst.path(), "t.trd");
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "a.trd");
    common::write_zip(&src.path().join("g.zip"), &[("other.bin", b"x")]);
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Archive changed on disk");
    assert_eq!(names(&app), ["..", "other.bin"], "panel was refreshed");
    assert_eq!(open_img(&dst.path().join("t.trd")).file_count(), 0);
}

// ---------------------------------------------------------------- images inside zip archives

/// TRD image bytes holding `files`.
fn trd_bytes(files: &[ZxFile]) -> Vec<u8> {
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    for f in files {
        t.save(f).unwrap();
    }
    t.disk.to_bytes()
}

/// Entry `name` of the archive `zip`, unpacked.
fn zip_read(zip: &Path, name: &str) -> Vec<u8> {
    let z = ZipArchive::open(zip).unwrap();
    let e = z.entries.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("{name} not in archive"));
    z.read_entry(e.index).unwrap()
}

/// `dir/g.zip` with `a.trd` (one file `one`), `demo/b.trd` (empty) and `readme.txt`.
fn img_zip(dir: &Path) {
    let a = trd_bytes(&[zx(b"one", b'C', 2)]);
    let b = trd_bytes(&[]);
    common::write_zip(&dir.join("g.zip"), &[("a.trd", &a), ("demo/", b""), ("demo/b.trd", &b), ("readme.txt", README)]);
}

/// Opens `entry` (`"a.trd"` or `"demo/b.trd"`) of `g.zip` in the active panel, which shows the archive's folder.
fn enter_zip_image(app: &mut App, entry: &str) {
    go_to(app, "g.zip");
    app.handle(Action::Enter).unwrap();
    let mut parts: Vec<&str> = entry.split('/').collect();
    let last = parts.pop().unwrap();
    for p in parts {
        go_to(app, p);
        app.handle(Action::Enter).unwrap();
    }
    go_to(app, last);
    app.handle(Action::Enter).unwrap();
    match &app.active().source {
        PanelSource::Image { loc: ImageLoc::Zip { name, .. }, .. } => assert_eq!(name, entry),
        _ => panic!("{entry} did not open as an image"),
    }
}

fn hob_on_pc(dir: &Path, name: &str, zx_name: &[u8]) {
    hob_file(dir, name, &zx(zx_name, b'C', 2));
}

#[test]
fn open_trd_in_zip_and_copy_in() {
    let src = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let zip = src.path().join("g.zip");
    let (b_before, readme_before) = (zip_read(&zip, "demo/b.trd"), zip_read(&zip, "readme.txt"));
    hob_on_pc(pc.path(), "p.$c", b"pcfile");
    let mut app = App::new(src.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    assert!(render(&app, 80, 25).contains("g.zip/a.trd"));
    assert_eq!(app.left.items.len(), 2, "<< and one");
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "p.$c");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    let img = Image::from_bytes(zip_read(&zip, "a.trd"), "trd").unwrap();
    let names: Vec<String> = img.entries().iter().map(|e| e.name.trim_end().to_string()).collect();
    assert_eq!(names, ["one", "pcfile"]);
    assert_eq!(zip_read(&zip, "demo/b.trd"), b_before);
    assert_eq!(zip_read(&zip, "readme.txt"), readme_before);
    assert_eq!(app.left.items.len(), 3, "image panel refreshed");
    // `<<` goes back to the archive folder, cursor on the image.
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some(""));
    assert_eq!(app.active().current().unwrap().name, "a.trd");
}

#[test]
fn back_from_image_in_zip_folder() {
    let src = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "demo/b.trd");
    app.handle(Action::Parent).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some("demo/"));
    assert_eq!(app.active().current().unwrap().name, "b.trd");
    // Not an image: Enter does nothing.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "readme.txt");
    app.handle(Action::Enter).unwrap();
    assert_eq!(zip_dir(&app).as_deref(), Some(""));
}

#[test]
fn edit_twice_in_zip() {
    let src = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let zip = src.path().join("g.zip");
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    for name in ["first", "second"] {
        app.handle(Action::Home).unwrap();
        app.handle(Action::Down).unwrap();
        app.handle(Action::RenameOnly).unwrap();
        type_text(&mut app, name);
        app.handle(Action::Enter).unwrap();
        let img = Image::from_bytes(zip_read(&zip, "a.trd"), "trd").unwrap();
        assert_eq!(img.entries()[0].name.trim_end(), name);
    }
}

#[test]
fn stale_zip_refused() {
    let src = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let zip = src.path().join("g.zip");
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    let other = trd_bytes(&[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    common::write_zip(&zip, &[("a.trd", &other), ("readme.txt", README)]);
    let replaced = fs::read(&zip).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Delete).unwrap();
    assert!(in_dialog(&app));
    assert_eq!(app.handle(Action::Enter).unwrap_err(), "Image changed on disk");
    assert_eq!(fs::read(&zip).unwrap(), replaced);
    assert_eq!(app.left.items.len(), 3, "panel shows the archive as it is now");
}

#[test]
fn stale_zip_auto_move_compact_refreshes() {
    let src = tempfile::tempdir().unwrap();
    let zip = src.path().join("g.zip");
    let a = trd_bytes(&[zx(b"one", b'C', 2), zx(b"two", b'C', 1)]);
    common::write_zip(&zip, &[("a.trd", &a)]);
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    // The panel has a deleted file to move, then the archive changes behind it.
    app.cfg.copy.auto_move = true;
    let other = trd_bytes(&[zx(b"x", b'C', 1), zx(b"y", b'C', 1), zx(b"z", b'C', 1)]);
    common::write_zip(&zip, &[("a.trd", &other)]);
    let replaced = fs::read(&zip).unwrap();
    assert_eq!(app.handle(Action::Compact).unwrap_err(), "Image changed on disk");
    assert_eq!(fs::read(&zip).unwrap(), replaced);
    assert_eq!(app.left.items.len(), 4, "panel shows the archive as it is now");
}

/// `g.zip` whose `game.trd` cannot be unpacked for `why`.
fn broken_trd_zip(dir: &Path, why: &str) {
    let trd = trd_bytes(&[zx(b"one", b'C', 1)]);
    let mut bytes = common::zip_stored(&[("game.trd", &trd), ("readme.txt", README)]);
    match why {
        // A data byte changed: the CRC no longer matches.
        "crc" => bytes[30 + 8 + 100] ^= 0xFF,
        // Flag bit 0 in the local header and the central record.
        "encrypted" => {
            bytes[6] |= 1;
            let c = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
            bytes[c + 8] |= 1;
        }
        _ => unreachable!(),
    }
    fs::write(dir.join("g.zip"), bytes).unwrap();
}

#[test]
fn enter_on_broken_image_in_zip_says_why() {
    for (why, msg) in [("crc", "CRC mismatch"), ("encrypted", "encrypted entries are not supported")] {
        let src = tempfile::tempdir().unwrap();
        broken_trd_zip(src.path(), why);
        let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
        go_to(&mut app, "g.zip");
        app.handle(Action::Enter).unwrap();
        go_to(&mut app, "game.trd");
        assert!(app.handle(Action::Enter).is_err(), "{why}");
        assert!(app.last_error.as_deref().is_some_and(|e| e.contains(msg)), "{why}: {:?}", app.last_error);
        assert_eq!(zip_dir(&app).as_deref(), Some(""), "{why}: still in the archive");
        // A plain file still does nothing.
        go_to(&mut app, "readme.txt");
        app.handle(Action::Enter).unwrap();
        assert_eq!(app.last_error, None);
        assert_eq!(zip_dir(&app).as_deref(), Some(""));
    }
}

#[test]
fn copy_between_images_in_one_zip() {
    let src = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let zip = src.path().join("g.zip");
    let a_before = zip_read(&zip, "a.trd");
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    app.handle(Action::Tab).unwrap();
    enter_zip_image(&mut app, "demo/b.trd");
    app.handle(Action::Tab).unwrap();
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Copy).unwrap();
    let b = Image::from_bytes(zip_read(&zip, "demo/b.trd"), "trd").unwrap();
    assert_eq!(b.file_count(), 1);
    assert_eq!(b.entries()[0].name.trim_end(), "one");
    assert_eq!(zip_read(&zip, "a.trd"), a_before);
    assert_eq!(app.left.items.len(), 2);
    assert_eq!(app.right.items.len(), 2, "target panel shows the copy");
    // Both panels are fresh: copying again works.
    app.handle(Action::Copy).unwrap();
    let b = Image::from_bytes(zip_read(&zip, "demo/b.trd"), "trd").unwrap();
    assert_eq!(b.file_count(), 2);
    assert_eq!(app.right.items.len(), 3);
}

#[test]
fn dsk_and_tzx_in_zip() {
    let src = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let dsk = DskImage::blank_plus3().to_bytes();
    let tzx = Tzx::new().to_bytes();
    common::write_zip(&src.path().join("g.zip"), &[("d.dsk", &dsk), ("t.tzx", &tzx)]);
    let zip = src.path().join("g.zip");
    hob_on_pc(pc.path(), "p.$c", b"pcfile");
    // A tape holds the file as a header block and a data block.
    for (entry, ext, count) in [("d.dsk", "dsk", 1), ("t.tzx", "tzx", 2)] {
        let mut app = App::new(src.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
        enter_zip_image(&mut app, entry);
        app.handle(Action::Tab).unwrap();
        go_to(&mut app, "p.$c");
        app.handle(Action::Copy).unwrap();
        assert!(!in_dialog(&app), "{entry}");
        let img = Image::from_bytes(zip_read(&zip, entry), ext).unwrap();
        assert_eq!(img.file_count(), count, "{entry}");
    }
}

#[test]
fn unsupported_zip_write() {
    let src = tempfile::tempdir().unwrap();
    let a = trd_bytes(&[zx(b"one", b'C', 2)]);
    // A self-extracting archive: a stub before the zip.
    let mut bytes = b"MZ self-extractor stub".to_vec();
    bytes.extend_from_slice(&common::zip_stored(&[("a.trd", &a)]));
    let zip = src.path().join("g.zip");
    fs::write(&zip, &bytes).unwrap();
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Delete).unwrap();
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.contains("archive format not supported for writing"), "{err}");
    assert_eq!(fs::read(&zip).unwrap(), bytes);
}

#[test]
fn stale_zip_rename_and_label_refresh() {
    let src = tempfile::tempdir().unwrap();
    img_zip(src.path());
    let zip = src.path().join("g.zip");
    let mut app = App::new(src.path().to_path_buf(), src.path().to_path_buf()).unwrap();
    enter_zip_image(&mut app, "a.trd");
    // Same catalog, other bytes: only the CRC check of the save can tell.
    let replace = |label: &[u8]| {
        let mut t = TrDos::open(new_trd(80, label).unwrap()).unwrap();
        t.save(&zx(b"one", b'C', 2)).unwrap();
        common::write_zip(&zip, &[("a.trd", &t.disk.to_bytes()), ("readme.txt", README)]);
    };
    replace(b"OUTSIDE1");
    let rename = |app: &mut App| {
        app.handle(Action::Home).unwrap();
        app.handle(Action::Down).unwrap();
        app.handle(Action::RenameOnly).unwrap();
        type_text(app, "renamed");
        app.handle(Action::Enter)
    };
    assert_eq!(rename(&mut app).unwrap_err(), "Image changed on disk");
    rename(&mut app).unwrap();
    let img = Image::from_bytes(zip_read(&zip, "a.trd"), "trd").unwrap();
    assert_eq!(img.entries()[0].name.trim_end(), "renamed");

    replace(b"OUTSIDE2");
    let label = |app: &mut App| {
        app.handle(Action::Label).unwrap();
        type_text(app, "NEWLABEL");
        app.handle(Action::Enter)
    };
    assert_eq!(label(&mut app).unwrap_err(), "Image changed on disk");
    label(&mut app).unwrap();
    let img = Image::from_bytes(zip_read(&zip, "a.trd"), "trd").unwrap();
    assert_eq!(&img.info().unwrap().label[..], b"NEWLABEL   ");
}

/// A bad Hobeta start address only reports the error: the panels are not
/// read again, so the marks stay.
#[test]
fn bad_hobeta_start_keeps_marks() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"hello").unwrap();
    fs::write(d.path().join("b.txt"), b"hello").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.txt");
    app.handle(Action::Mark).unwrap();
    let marked = app.left.marked.clone();
    assert!(!marked.is_empty());
    app.mode = Mode::Dialog(zxsn::dialog::copy_settings(true, false, app.cfg.copy.hobeta_start_addr));
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    type_text(&mut app, "70000");
    assert!(app.handle(Action::Enter).is_err());
    assert!(app.last_error.is_some());
    assert_eq!(app.left.marked, marked);
    assert_eq!(app.cfg.copy.hobeta_start_addr, 32768);
}

// ---------------------------------------------------------------- TAP, SCL, SD images

fn new_named(app: &mut App, name: &str) {
    new_image_named(app, name);
}

#[test]
fn new_tap_is_empty_tape() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_named(&mut app, "t.tap");
    assert_eq!(fs::metadata(d.path().join("t.tap")).unwrap().len(), 0);
    assert_eq!(app.left.items[app.left.cursor].name, "t.tap");
    app.handle(Action::Enter).unwrap();
    let PanelSource::Image { img, .. } = &app.left.source else { panic!("not opened") };
    assert!(matches!(img, Image::Tap(_)));
    assert!(img.entries().is_empty());
}

#[test]
fn new_scl_opens() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_named(&mut app, "a.scl");
    let bytes = fs::read(d.path().join("a.scl")).unwrap();
    assert!(zxsn_core::scl::Scl::parse(&bytes).unwrap().to_bytes() == bytes);
    app.handle(Action::Enter).unwrap();
    let PanelSource::Image { img, .. } = &app.left.source else { panic!("not opened") };
    assert!(matches!(img, Image::Scl(_)));
    assert!(img.entries().is_empty());
}

#[test]
fn new_img_size_choice() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_named(&mut app, "x.img");
    let Mode::Dialog(Dialog::Choice { lines, buttons, focus, .. }) = &app.mode else { panic!("no size choice") };
    assert_eq!(lines, &["Image size"]);
    assert_eq!(buttons, &["512M", "1G", "2G", "4G", "8G", "16G", "32G"]);
    assert_eq!(*focus, 2);
    let s = render(&app, 80, 25);
    assert!(s.contains("New image") && s.contains("[ 2G ]") && s.contains("[ 32G ]"), "{s}");
    // Typed characters do nothing here: no size is picked by its first letter.
    type_text(&mut app, "3518G");
    let Mode::Dialog(Dialog::Choice { focus, .. }) = &app.mode else { panic!("size window closed") };
    assert_eq!(*focus, 2);
    assert!(!d.path().join("x.img").exists());
    // Arrows move, Enter takes.
    app.handle(Action::Right).unwrap();
    app.handle(Action::Left).unwrap();
    app.handle(Action::Left).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let p = d.path().join("x.img");
    assert_eq!(fs::metadata(&p).unwrap().len(), 1 << 30);
    assert!(zxsn_core::sd::probe(&p).is_some());
    let i = zxsn_core::sd::info(&p).unwrap();
    assert_eq!((i.fat, i.label.as_str()), ("FAT32", "ZXNEXT"));
    assert_eq!(app.left.items[app.left.cursor].name, "x.img");
    // Esc: no file.
    new_named(&mut app, "y.img");
    assert!(in_dialog(&app));
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(!d.path().join("y.img").exists());
}

#[test]
fn new_img_overwrite_asks_after_size() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.img");
    fs::write(&p, b"keep").unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    new_named(&mut app, "s.img");
    assert!(matches!(app.mode, Mode::Dialog(Dialog::Choice { .. })));
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Confirm { lines, .. }) = &app.mode else { panic!("no confirm") };
    assert_eq!(lines[0], "File s.img already exists.");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(fs::read(&p).unwrap(), b"keep");
}

#[test]
fn new_scl_tap_tzx_dsk_no_second_dialog() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let dsk = DskImage::blank_plus3().to_bytes().len() as u64;
    for (name, len) in [("a.scl", 13), ("t.tap", 0), ("x.tzx", 10), ("d.dsk", dsk)] {
        new_named(&mut app, name);
        assert_eq!(app.mode, Mode::Normal, "{name}");
        assert_eq!(fs::metadata(d.path().join(name)).unwrap().len(), len, "{name}");
        assert_eq!(app.left.items[app.left.cursor].name, name);
    }
}

// ---------------------------------------------------------------- F2: the format first

fn list_state(app: &App) -> (Vec<String>, usize) {
    let Mode::Dialog(Dialog::List { items, focus, .. }) = &app.mode else { panic!("no format list") };
    (items.iter().map(|i| i.0.clone()).collect(), *focus)
}

#[test]
fn new_image_format_first() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let Mode::Dialog(Dialog::List { title, items, focus, .. }) = &app.mode else {
        panic!("no format list")
    };
    assert_eq!(title, "New image");
    assert_eq!(items.len(), 21);
    assert_eq!(items[0].0, "TRD");
    assert!(items[0].1.contains("TR-DOS"), "{items:?}");
    assert_eq!(*focus, 0);
    let s = render(&app, 80, 25);
    assert!(s.contains("TRD  - Standard TR-DOS disk image"), "{s}");
    assert_eq!(
        list_state(&app).0,
        ["TRD", "SCL", "TAP", "TZX", "PZX", "MDR", "DSK", "D80", "D40", "MBD", "MBH", "MGT", "OPD", "KDI", "SAD", "DSK", "IMG", "MDV", "WIN", "IMG", "HDF"]
    );
    assert!(s.contains("WIN  - Sinclair QL hard disk (QXL.WIN)"), "{s}");
    assert!(s.contains("MDR  - ZX Microdrive cartridge"), "{s}");
    assert!(s.contains("IMG  - Sinclair QL disk (QDOS)"), "{s}");
    assert!(!s.contains("Spectrum disks"), "no group names: {s}");
    // Down x2 + Enter = TAP, then the name.
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::Input { fields, .. }) if fields.len() == 1));
    type_text(&mut app, "x");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(d.path().join("x.tap").is_file());
    assert_eq!(app.left.items[app.left.cursor].name, "x.tap");
}

#[test]
fn new_image_list_keys() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    // Clamped at both ends.
    app.handle(Action::Up).unwrap();
    assert_eq!(list_state(&app).1, 0);
    app.handle(Action::End).unwrap();
    assert_eq!(list_state(&app).1, 20);
    app.handle(Action::Down).unwrap();
    assert_eq!(list_state(&app).1, 20);
    app.handle(Action::Home).unwrap();
    assert_eq!(list_state(&app).1, 0);
    // A letter moves to the next item starting with it, cycling, without accepting.
    app.handle(Action::Char('t')).unwrap();
    assert_eq!(list_state(&app).1, 2);
    app.handle(Action::Char('T')).unwrap();
    assert_eq!(list_state(&app).1, 3);
    app.handle(Action::Char('t')).unwrap();
    assert_eq!(list_state(&app).1, 0);
    app.handle(Action::Char('z')).unwrap();
    assert_eq!(list_state(&app).1, 0);
    assert!(matches!(&app.mode, Mode::Dialog(Dialog::List { .. })));
}

#[test]
fn new_image_list_esc_creates_nothing() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn new_image_list_draws_at_80x25() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("New image"));
    let _ = render(&app, 79, 24);
    let _ = render(&app, 20, 5);
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let Mode::Dialog(dlg) = &app.mode else { unreachable!() };
    let g = dlg.geometry(ratatui::layout::Rect::new(0, 0, 80, 25));
    assert_eq!(g.rows.len(), 21);
    let buf = t.backend().buffer();
    // The focused row is a full-width bar; the others are not.
    let bg = |r: ratatui::layout::Rect| buf[(r.x, r.y)].bg;
    assert_eq!(bg(g.rows[0]), zxsn::theme::dialog_list_cursor().bg.unwrap());
    assert_eq!(bg(g.rows[1]), zxsn::theme::dialog_text().bg.unwrap());
    assert_eq!(bg(g.rows[2]), zxsn::theme::dialog_text().bg.unwrap());
}

/// F2 MBH: the name, then the number of disks (10 first, 20M); Esc there
/// makes nothing.
#[test]
fn new_mbh_asks_the_disk_count() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let name_it = |app: &mut App, name: &str| {
        app.handle(Action::NewImage).unwrap();
        common::pick_format_ext(app, "x.mbh");
        app.handle(Action::Enter).unwrap();
        type_text(app, name);
        app.handle(Action::Enter).unwrap();
    };
    for (name, picks, size) in [("hd", None, 10), ("two.MBH", Some(1), 2)] {
        name_it(&mut app, name);
        let Mode::Dialog(Dialog::Choice { title, buttons, focus, .. }) = &app.mode else { panic!("no disk count window: {:?}", app.mode) };
        assert_eq!((title.as_str(), buttons.len(), *focus), ("New MB-02 hard disk", 6, 4));
        if let Some(i) = picks {
            for _ in i..4 {
                app.handle(Action::Left).unwrap();
            }
        }
        app.handle(Action::Enter).unwrap();
        assert_eq!(app.mode, Mode::Normal);
        let file = if name.contains('.') { name.to_string() } else { format!("{name}.mbh") };
        let bytes = fs::read(d.path().join(&file)).unwrap();
        assert_eq!(bytes.len(), size * 2 * 1024 * 1024, "{file}");
        let img = Image::from_bytes(bytes, "mbh").unwrap();
        assert_eq!(img.entries().len(), size, "{file}");
    }
    name_it(&mut app, "none");
    app.handle(Action::Cancel).unwrap();
    assert!(!d.path().join("none.mbh").exists());
}

#[test]
fn new_image_ext_appended_or_kept() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    for (typed, fmt, made) in [
        ("game", 0, "game.trd"),
        ("Mix", 0, "Mix.trd"),
        ("UP.TRD", 0, "UP.TRD"),
        ("a.tap", 0, "a.tap.trd"),
        ("t", 2, "t.tap"),
        ("T.TZX", 3, "T.TZX"),
        ("cart2", 4, "cart2.pzx"),
        ("cart", 5, "cart.mdr"),
        ("d", 6, "d.dsk"),
        ("ufo", 7, "ufo.d80"),
        ("SMALL.D40", 8, "SMALL.D40"),
        ("bs", 9, "bs.mbd"),
        ("pd", 11, "pd.mgt"),
        ("sam", 14, "sam.sad"),
    ] {
        app.handle(Action::NewImage).unwrap();
        app.handle(Action::Home).unwrap();
        for _ in 0..fmt {
            app.handle(Action::Down).unwrap();
        }
        app.handle(Action::Enter).unwrap();
        type_text(&mut app, typed);
        app.handle(Action::Enter).unwrap();
        // TRD asks label and tracks.
        if fmt == 0 {
            app.handle(Action::Enter).unwrap();
        }
        assert_eq!(app.mode, Mode::Normal, "{typed}");
        assert!(d.path().join(made).is_file(), "{typed} -> {made}");
    }
    // QL: the extension is added, then the label is asked.
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..16 {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "ql");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert!(d.path().join("ql.img").is_file());
    // IMG: the extension is added too, after the size.
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..19 {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "card");
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Choice { title, lines, .. }) = &app.mode else {
        panic!("no size window")
    };
    assert_eq!(
        (title.as_str(), lines[0].as_str()),
        ("New image", "Image size")
    );
    let Mode::Dialog(Dialog::Choice { op, .. }) = &app.mode else {
        unreachable!()
    };
    assert!(format!("{op:?}").contains("card.img"), "{op:?}");
    // HDF: the same, with its own sizes (64M first).
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Home).unwrap();
    for _ in 0..20 {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "card");
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Choice { op, .. }) = &app.mode else {
        panic!("no size window")
    };
    assert!(format!("{op:?}").contains("card.hdf"), "{op:?}");
}

#[test]
fn new_image_esc_at_every_step_makes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    // Format window.
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    // Name window.
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "a");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    // TRD questions.
    new_image_named(&mut app, "b");
    app.handle(Action::Cancel).unwrap();
    // IMG size window.
    new_image_named(&mut app, "c.img");
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn new_image_list_scrolls_when_clipped() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 40, 5);
    for step in 0..8 {
        let Mode::Dialog(dlg) = &app.mode else { unreachable!() };
        let mut buf = ratatui::buffer::Buffer::empty(area);
        dlg.draw(&mut buf, area);
        let g = dlg.geometry(area);
        let (names, focus) = list_state(&app);
        assert_eq!(g.rows.len(), 3);
        assert!(g.first <= focus && focus < g.first + g.rows.len(), "step {step}: focus {focus} first {}", g.first);
        // The focused row is drawn as the bar, with its own name.
        let r = g.rows[focus - g.first];
        assert_eq!(buf[(r.x, r.y)].bg, zxsn::theme::dialog_list_cursor().bg.unwrap());
        let row: String = (r.x..r.x + r.width).map(|x| buf[(x, r.y)].symbol().to_string()).collect();
        assert!(row.contains(&names[focus]), "{row:?}");
        // The frame is intact: the bottom border is below the last row.
        let fb = g.frame.y + g.frame.height - 1;
        assert_eq!(buf[(g.frame.x, fb)].symbol(), "╚");
        if step < 5 {
            app.handle(Action::Down).unwrap();
        }
    }
    // Zero-height areas: no panic.
    let _ = render(&app, 40, 3);
    // Choosing from the scrolled window maps to the right format (End, Up = IMG).
    app.handle(Action::End).unwrap();
    app.handle(Action::Up).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(format!("{:?}", app.mode).contains("Img"), "{:?}", app.mode);
}

/// F2 always puts the cursor on TRD, whatever was chosen before.
#[test]
fn new_image_window_always_starts_on_trd() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let focus = |app: &App| match &app.mode {
        Mode::Dialog(zxsn::dialog::Dialog::List { items, focus, .. }) => items[*focus].0.clone(),
        m => panic!("{m:?}"),
    };
    app.handle(Action::NewImage).unwrap();
    assert_eq!(focus(&app), "TRD");
    common::pick_format_ext(&mut app, "a.tap");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::NewImage).unwrap();
    assert_eq!(focus(&app), "TRD");
}

/// F2 HDF: a 32M disk with a header and a FAT volume; Enter on it opens the FAT volume as a
/// folder (an SD panel), the same as an SD image.
#[test]
fn new_hdf_makes_a_header_and_opens_as_a_folder() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    app.handle(Action::Home).unwrap();
    // HDF: the last row.
    app.handle(Action::End).unwrap();
    app.handle(Action::Enter).unwrap();
    type_text(&mut app, "disk");
    app.handle(Action::Enter).unwrap();
    // 64M is first; one left is 32M.
    app.handle(Action::Left).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    let p = d.path().join("disk.hdf");
    let bytes = fs::read(&p).unwrap();
    assert_eq!(bytes.len(), (32 << 20) + 0x80);
    assert!(bytes.starts_with(b"RS-IDE\x1A"));
    assert!(zxsn_core::sd::probe(&p).is_some());
    let at = app.left.items.iter().position(|i| i.name == "disk.hdf").unwrap();
    app.left.cursor = at;
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Sd { .. }));
}

/// A PZX file from the PC into a PZX goes in block by block, no block size asked.
#[test]
fn pc_pzx_into_pzx_block_by_block() {
    let src = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let mut one = zxsn_core::pzx::Pzx::new();
    one.save(&zx(b"prog", b'C', 2)).unwrap();
    fs::write(src.path().join("one.pzx"), one.to_bytes()).unwrap();
    fs::write(dst.path().join("t.pzx"), zxsn_core::pzx::Pzx::new().to_bytes()).unwrap();
    let mut app = app_to_image(src.path(), dst.path(), "t.pzx");
    go_to(&mut app, "one.pzx");
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app));
    let Image::Pzx(t) = open_img(&dst.path().join("t.pzx")) else { panic!("not PZX") };
    assert_eq!(t.blocks[1..], one.blocks[1..]);
}

/// PZX to PZX copies rows byte for byte; the header row of a file stands for the file.
#[test]
fn pzx_rows_copy_between_tapes_and_out_to_tap() {
    let d = tempfile::tempdir().unwrap();
    let mut a = zxsn_core::pzx::Pzx::new();
    a.save(&zx(b"prog", b'C', 1)).unwrap();
    a.blocks.push(zxsn_core::pzx::PzxBlock { tag: *b"BRWS", body: b"here".to_vec() });
    fs::write(d.path().join("a.pzx"), a.to_bytes()).unwrap();
    fs::write(d.path().join("b.pzx"), zxsn_core::pzx::Pzx::new().to_bytes()).unwrap();
    fs::write(d.path().join("c.tap"), Vec::<u8>::new()).unwrap();
    let mut app = two_images(d.path(), "a.pzx", "b.pzx");
    // Rows: "..", Tape start, header, data, here; mark the last three.
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    for _ in 0..3 {
        app.handle(Action::Mark).unwrap();
    }
    app.handle(Action::Copy).unwrap();
    let Image::Pzx(t) = open_img(&d.path().join("b.pzx")) else { panic!("not PZX") };
    assert_eq!(t.blocks[1..], a.blocks[1..]);
    // Into a TAP: the file once (its header row stands for it), the browse row is skipped.
    let mut app = two_images(d.path(), "a.pzx", "c.tap");
    app.handle(Action::Home).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Down).unwrap();
    for _ in 0..3 {
        app.handle(Action::Mark).unwrap();
    }
    let r = app.handle(Action::Copy);
    assert!(matches!(&r, Err(m) if m.contains("Copied 1, skipped 1: Browse")), "{r:?}");
    let Image::Tap(t) = open_img(&d.path().join("c.tap")) else { panic!("not TAP") };
    assert_eq!(t.blocks.len(), 2);
}
