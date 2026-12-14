//! SAM Coupé disks in the panels: an 819200-byte `.dsk`, `.sad`, a zip
//! named `.dsk`, SAM rows, copying to the PC and to a TR-DOS disk.

use std::fs;
use std::path::Path;

use zxsn::app::{Action, App};
use zxsn::panel::PanelSource;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::mgt::sam::{Form, SAD_SIGNATURE};
use zxsn_core::mgt::{Mgt, MgtFile, TAIL_LEN};
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::new_trd;

mod common;

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u32).wrapping_mul(13).wrapping_add(seed as u32 ^ (i as u32 >> 7)) as u8).collect()
}

/// A SAM CODE file (`Mgt::load` form: SAM header, then the data).
fn sam_code(name: &[u8], body: Vec<u8>) -> MgtFile {
    let len = body.len();
    let mut tail = [0u8; TAIL_LEN];
    tail[236 - 210] = 1;
    tail[237 - 210..239 - 210].copy_from_slice(&0x8000u16.to_le_bytes());
    tail[239 - 210] = (len / 16384) as u8;
    tail[240 - 210..242 - 210].copy_from_slice(&((len % 16384) as u16).to_le_bytes());
    tail[242 - 210] = 0xFF;
    let m = ((len % 16384) as u16).to_le_bytes();
    let mut data = vec![19, m[0], m[1], 0x00, 0x80, 0xFF, 0xFF, (len / 16384) as u8, 1];
    data.extend(body);
    MgtFile { name: name.to_vec(), typ: 19, tail, data }
}

fn sam_disk() -> Mgt {
    let mut m = Mgt::blank();
    m.save(&sam_code(b"game", pattern(3000, 1))).unwrap();
    m.save(&MgtFile::code(b"spec", 30000, pattern(500, 2))).unwrap();
    m
}

fn to_sad(mgt: &[u8]) -> Vec<u8> {
    let mut out = SAD_SIGNATURE.to_vec();
    out.extend_from_slice(&[2, 80, 10, 8]);
    for side in 0..2 {
        for t in 0..80 {
            let o = (t * 2 + side) * 5120;
            out.extend_from_slice(&mgt[o..o + 5120]);
        }
    }
    out
}

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn names(app: &App) -> Vec<String> {
    app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect()
}

fn enter(d: &Path, pc: &Path, name: &str) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    app
}

#[test]
fn raw_sam_dsk_opens_as_mgt_and_copies_to_the_pc_without_tail() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("sam.dsk"), sam_disk().to_bytes()).unwrap();
    let mut app = enter(d.path(), pc.path(), "sam.dsk");
    assert!(matches!(&app.left.source, PanelSource::Image { img: Image::Mgt(_), .. }));
    assert_eq!(names(&app), ["<<", "game", "spec"]);
    go_to(&mut app, "game");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("game.samcode")).unwrap(), pattern(3000, 1));
}

#[test]
fn sad_opens_takes_a_file_and_stays_sad() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let path = d.path().join("sam.sad");
    fs::write(&path, to_sad(&sam_disk().to_bytes())).unwrap();
    fs::write(pc.path().join("new.bin"), pattern(1234, 3)).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "sam.sad");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "new.bin");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len(), 819222);
    assert!(bytes.starts_with(SAD_SIGNATURE));
    let Image::Mgt(m) = Image::open(&path).unwrap() else { panic!("not MGT") };
    assert_eq!(m.form(), Form::Sad);
    assert_eq!(m.entries().len(), 3);
    assert_eq!(m.read(2).unwrap(), pattern(1234, 3));
}

/// F2 rows by button and a part of the description (DSK is used twice).
const SAD_ROW: (&str, &str) = ("SAD", "");
const SAM_DSK_ROW: (&str, &str) = ("DSK", "SAM");

#[test]
fn f2_makes_a_blank_sam_dsk_that_takes_files() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(pc.path().join("new.bin"), pattern(700, 6)).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::NewImage).unwrap();
    common::pick_format(&mut app, SAM_DSK_ROW.0, SAM_DSK_ROW.1);
    app.handle(Action::Enter).unwrap();
    for c in "sam".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let path = d.path().join("sam.dsk");
    assert_eq!(fs::metadata(&path).unwrap().len(), 819200);
    // It opens as a SAM/MGT disk (not +3), takes a file and stays a plain DSK.
    go_to(&mut app, "sam.dsk");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Mgt(_), .. }));
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "new.bin");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::metadata(&path).unwrap().len(), 819200);
    let Image::Mgt(m) = Image::open(&path).unwrap() else { panic!("not MGT") };
    assert_eq!(m.form(), Form::Mgt);
    assert_eq!(m.read(0).unwrap(), pattern(700, 6));
}

#[test]
fn shift_f4_makes_a_blank_sad_that_takes_files() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(pc.path().join("new.bin"), pattern(700, 5)).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::NewImage).unwrap();
    common::pick_format(&mut app, SAD_ROW.0, SAD_ROW.1);
    app.handle(Action::Enter).unwrap();
    for c in "blank".chars() {
        app.handle(Action::Char(c)).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let path = d.path().join("blank.sad");
    let bytes = fs::read(&path).unwrap();
    assert_eq!(bytes.len(), 819222);
    assert!(bytes.starts_with(SAD_SIGNATURE));
    // It opens, takes a file and stays SAD.
    go_to(&mut app, "blank.sad");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Mgt(_), .. }));
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "new.bin");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let Image::Mgt(m) = Image::open(&path).unwrap() else { panic!("not MGT") };
    assert_eq!(m.form(), Form::Sad);
    assert_eq!(m.read(0).unwrap(), pattern(700, 5));
}

#[test]
fn zip_named_dsk_opens_as_a_zip() {
    let d = tempfile::tempdir().unwrap();
    let inner = sam_disk().to_bytes();
    common::write_zip(&d.path().join("game.dsk"), &[("game.dsk", &inner)]);
    let mut app = enter(d.path(), d.path(), "game.dsk");
    assert!(matches!(&app.left.source, PanelSource::Zip { .. }), "a zip, not an image");
    go_to(&mut app, "game.dsk");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Mgt(_), loc: ImageLoc::Zip { .. } }));
    assert_eq!(names(&app), ["<<", "game", "spec"]);
}

#[test]
fn sam_file_into_trdos_is_skipped_with_a_message() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("sam.dsk"), sam_disk().to_bytes()).unwrap();
    fs::write(d.path().join("t.trd"), new_trd(80, b"t").unwrap().to_bytes()).unwrap();
    let mut app = enter(d.path(), d.path(), "sam.dsk");
    app.handle(Action::Tab).unwrap();
    go_to(&mut app, "t.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
    let err = app.handle(Action::Copy).unwrap_err();
    assert_eq!(err, "Copied 1, skipped 1: game (not for this image)");
}

/// A SAM BASIC program `10 PRINT "SAM": 20 GO TO 10`, the 0xFF end, a
/// variable; autostart LINE 10 (directory bytes 242-244).
fn sam_basic(name: &[u8]) -> MgtFile {
    let mut body = vec![0, 10, 7, 0, 0xBB, b'"', b'S', b'A', b'M', b'"', 0x0D];
    body.extend_from_slice(&[0, 20, 10, 0, 0xB4, b'1', b'0', 0x0E, 0, 0, 10, 0, 0, 0x0D]);
    body.push(0xFF);
    body.extend_from_slice(b"a\x00\x00\x01\x00\x00");
    let len = body.len();
    let mut m = sam_code(name, body);
    m.typ = 16;
    m.data[0] = 16;
    m.tail[242 - 210] = 0;
    m.tail[243 - 210..245 - 210].copy_from_slice(&10u16.to_le_bytes());
    assert_eq!(m.data.len(), len + 9);
    m
}

fn screen(app: &App, rows: u16) -> Vec<String> {
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, rows)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    let b = term.backend().buffer().clone();
    (0..rows).map(|y| (0..80).map(|x| b[(x, y)].symbol().to_string()).collect::<String>().trim_end().to_string()).collect()
}

#[test]
fn sam_basic_lists_on_the_disk_and_on_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut m = Mgt::blank();
    m.save(&sam_basic(b"auto")).unwrap();
    fs::write(d.path().join("sam.mgt"), m.to_bytes()).unwrap();
    let mut app = enter(d.path(), pc.path(), "sam.mgt");
    go_to(&mut app, "auto");
    app.handle(Action::View).unwrap();
    let s = screen(&app, 6);
    assert!(s[0].contains("[SAM Basic  LINE 10]"), "{}", s[0]);
    assert_eq!(s[1..3], ["   10 PRINT \"SAM\"", "   20 GO TO 10"]);
    assert_eq!(s[3], "", "the variables are not listed");
    // to the PC as auto.sambasic: F3 lists it too (no autostart there)
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    if !matches!(app.mode, zxsn::app::Mode::Normal) {
        app.handle(Action::Enter).unwrap();
    }
    let mut app = App::new(pc.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "auto.sambasic");
    app.handle(Action::View).unwrap();
    let s = screen(&app, 6);
    assert!(s[0].contains("[SAM Basic]"), "{}", s[0]);
    assert_eq!(s[1], "   10 PRINT \"SAM\"");
}
