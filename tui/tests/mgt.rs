//! MGT (+D / DISCiPLE) images in the panels: rows, F3, copying both ways,
//! F4/F6/F8, F2, inside zip and SD, the read-only case, Esc.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::panel::PanelSource;
use zxsn::progress::ProgressCtx;
use zxsn_core::disk::SectorDisk;
use zxsn_core::image::Image;
use zxsn_core::loc::ImageLoc;
use zxsn_core::mgt::{Mgt, MgtFile, IMAGE_LEN, TAIL_LEN};
use zxsn_core::sd::{self, SdWriter};
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::{hobeta, ZxFile};

mod common;

/// `10 CLS` `20 STOP`.
fn basic() -> Vec<u8> {
    vec![0, 10, 2, 0, 0xFB, 0x0D, 0, 20, 2, 0, 0xE2, 0x0D]
}

fn mgt_bytes(files: &[MgtFile]) -> Vec<u8> {
    let mut m = Mgt::blank();
    for f in files {
        m.save(f).unwrap();
    }
    m.to_bytes()
}

/// `run` (BASIC, LINE 10), `code` (1000 bytes at 30000), `game` (48K snapshot).
fn sample() -> Vec<u8> {
    let prog = basic();
    let game = MgtFile { name: b"game".to_vec(), typ: 5, tail: [0; TAIL_LEN], data: vec![0xAB; 49152] };
    mgt_bytes(&[MgtFile::program(b"run", 10, prog.len() as u16, prog), MgtFile::code(b"code", 30000, vec![7; 1000]), game])
}

fn mgt(path: &Path) -> Mgt {
    match Image::open(path).unwrap() {
        Image::Mgt(m) => m,
        _ => panic!("not MGT"),
    }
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

fn go_to(app: &mut App, name: &str) {
    let i = app
        .active()
        .items
        .iter()
        .position(|it| it.name.trim_end() == name)
        .unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn type_text(app: &mut App, s: &str) {
    for c in s.chars() {
        app.handle(Action::Char(c)).unwrap();
    }
}

fn in_dialog(app: &App) -> bool {
    matches!(app.mode, Mode::Dialog(_))
}

fn mark_all_files(app: &mut App) {
    app.handle(Action::MarkMask).unwrap();
    app.handle(Action::Enter).unwrap();
}

/// Left panel inside image `left`, right panel inside image `right` (both in `d`); focus left.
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

/// Left panel inside image `name` in `d`, right panel on `pc`; focus left.
fn image_to_pc(d: &Path, name: &str, pc: &Path) -> App {
    let mut app = App::new(d.to_path_buf(), pc.to_path_buf()).unwrap();
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Mgt(_), .. }));
    app
}

/// Left panel on `pc`, right panel inside image `name` in `d`; focus left.
fn pc_to_image(pc: &Path, d: &Path, name: &str) -> App {
    let mut app = App::new(pc.to_path_buf(), d.to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, name);
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Left;
    app
}

fn zx(name: &[u8], typ: u8, start: u16, data: &[u8], line: Option<u16>) -> ZxFile {
    let mut body = data.to_vec();
    if let Some(l) = line {
        body.extend_from_slice(&[0x80, 0xAA]);
        body.extend_from_slice(&l.to_le_bytes());
    }
    let sectors = body.len().div_ceil(256);
    body.resize(sectors * 256, 0);
    ZxFile { name: name.to_vec(), typ, start, length: data.len() as u16, sectors: sectors as u8, line: None, body }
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

#[test]
fn enter_mgt_shows_files_columns_and_totals() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("plusd.mgt"), sample()).unwrap();
    let app = image_to_pc(d.path(), "plusd.mgt", d.path());
    let names: Vec<String> = app.left.items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "run", "code", "game"]);
    let s = render(&app, 80, 25);
    assert!(s.contains("Line"), "{s}");
    assert!(s.contains("30,000"), "{s}");
    assert!(s.contains("SNP 48k"), "{s}");
    let free = mgt(&d.path().join("plusd.mgt")).free_bytes() / 1024;
    assert!(s.contains(&format!("Files: 3, free: {free}K")), "{s}");
}

#[test]
fn f3_on_program_lists_basic_and_on_the_file_its_catalog() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mgt"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mgt", d.path());
    go_to(&mut app, "run");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    let s = render(&app, 80, 25);
    assert!(s.contains("LINE 10"), "{s}");
    assert!(s.contains("10 CLS"), "{s}");
    app.handle(Action::Cancel).unwrap();
    // A snapshot opens in hex.
    go_to(&mut app, "game");
    app.handle(Action::View).unwrap();
    assert!(matches!(app.mode, Mode::Viewer(_)));
    app.handle(Action::Cancel).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "a.mgt");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("MGT disk (+D/DISCiPLE), 3 files"), "{s}");
    assert!(s.contains("run"), "{s}");
}

#[test]
fn copy_mgt_to_pc_hobeta_raw_and_snapshot_as_is() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mgt"), sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mgt", pc.path());
    go_to(&mut app, "run");
    app.handle(Action::Copy).unwrap();
    let h = hobeta::parse(&fs::read(pc.path().join("run.$b")).unwrap()).unwrap();
    assert_eq!((h.typ, h.start, h.length), (b'B', 12, 12));
    assert_eq!(&h.body[12..16], &[0x80, 0xAA, 10, 0], "autostart line kept");
    go_to(&mut app, "code");
    app.handle(Action::CopyRaw).unwrap();
    assert_eq!(fs::read(pc.path().join("code.$c!")).unwrap(), vec![7; 1000]);
    go_to(&mut app, "game");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("game.snp48k")).unwrap(), vec![0xAB; 49152]);
}

#[test]
fn copy_pc_to_mgt_hobeta_plain_and_mgt_files_unpacked() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    hob_file(pc.path(), "game.$c", &zx(b"game    ", b'C', 25000, &[3; 300], None));
    fs::write(pc.path().join("picture.scr"), vec![1u8; 6912]).unwrap();
    fs::write(d.path().join("t.mgt"), mgt_bytes(&[])).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "t.mgt");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert!(!in_dialog(&app), "MGT takes PC files whole: no block-size question");
    assert_eq!(app.last_error, None);
    let m = mgt(&d.path().join("t.mgt"));
    let e = m.entries();
    assert_eq!(e.len(), 2);
    assert_eq!((&e[0].name[..4], e[0].typ, e[0].param1, e[0].length), (&b"game"[..], 4, 25000, 300));
    assert_eq!((&e[1].name[..7], e[1].typ, e[1].param1, e[1].length), (&b"picture"[..], 4, 32768, 6912));
    assert_eq!(app.right.items.len(), 3, "the image panel was refreshed");
    // F5 of an .mgt file into a TRD puts its files there (the snapshot skipped).
    let pc2 = tempfile::tempdir().unwrap();
    fs::write(pc2.path().join("disk.mgt"), sample()).unwrap();
    trd_with(&d.path().join("t.trd"), &[]);
    let mut app = pc_to_image(pc2.path(), d.path(), "t.trd");
    go_to(&mut app, "disk.mgt");
    let err = app.handle(Action::Copy).unwrap_err();
    assert_eq!(err, "Copied 1, skipped 1: game (not for this image)");
    let t = Image::open(&d.path().join("t.trd")).unwrap();
    let names: Vec<String> = t.entries().iter().map(|e| e.name.trim_end().to_string()).collect();
    assert_eq!(names, ["run", "code"]);
}

#[test]
fn copy_trd_to_mgt_and_back_keeps_types_snapshot_refused() {
    let d = tempfile::tempdir().unwrap();
    let prog = basic();
    trd_with(
        &d.path().join("a.trd"),
        &[zx(b"boot    ", b'B', 12, &prog, Some(20)), zx(b"pic     ", b'C', 16384, &[5; 6912], None)],
    );
    trd_with(&d.path().join("c.trd"), &[]);
    fs::write(d.path().join("b.mgt"), sample()).unwrap();
    let mut app = two_images(d.path(), "a.trd", "b.mgt");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let m = mgt(&d.path().join("b.mgt"));
    let e = m.entries();
    assert_eq!((e[3].typ, e[3].param1, e[3].param2, e[3].length), (1, 20, 12, 12), "program, autostart, no tail");
    assert_eq!(m.read(3).unwrap(), prog);
    assert_eq!((e[4].typ, e[4].param1, e[4].length), (4, 16384, 6912));
    // Back: MGT into the empty c.trd; the snapshot does not go.
    app.handle(Action::Parent).unwrap();
    go_to(&mut app, "c.trd");
    app.handle(Action::Enter).unwrap();
    app.handle(Action::Tab).unwrap();
    mark_all_files(&mut app);
    let err = app.handle(Action::Copy).unwrap_err();
    assert_eq!(err, "Copied 4, skipped 1: game (not for this image)");
    let back = Image::open(&d.path().join("c.trd")).unwrap();
    let cfg = Default::default();
    let b = back.load(2, &cfg).unwrap();
    assert_eq!((b.typ, b.start, b.length, &b.body[12..16]), (b'B', 12, 12, &[0x80, 0xAA, 20, 0][..]));
    let c = back.load(3, &cfg).unwrap();
    assert_eq!((c.typ, c.start, c.length), (b'C', 16384, 6912));
}

#[test]
fn copy_between_mgt_disks_keeps_snapshots() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.mgt"), sample()).unwrap();
    fs::write(d.path().join("b.mgt"), mgt_bytes(&[])).unwrap();
    let mut app = two_images(d.path(), "a.mgt", "b.mgt");
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let a = mgt(&d.path().join("a.mgt"));
    let b = mgt(&d.path().join("b.mgt"));
    assert_eq!(a.entries(), b.entries());
    for i in 0..3 {
        assert_eq!(a.read(i).unwrap(), b.read(i).unwrap());
    }
}

#[test]
fn copy_same_name_is_file_exists_and_image_unchanged() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    hob_file(pc.path(), "code.$c", &zx(b"code    ", b'C', 1, &[1; 10], None));
    let path = d.path().join("t.mgt");
    fs::write(&path, sample()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "t.mgt");
    go_to(&mut app, "code.$c");
    let err = app.handle(Action::Copy).unwrap_err();
    assert!(err.contains("File exists"), "{err}");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn params_rename_delete_no_label() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.mgt");
    fs::write(&path, sample()).unwrap();
    let mut app = image_to_pc(d.path(), "a.mgt", d.path());
    // F4 on code: Type, Start, Param 2; type S makes it a SCREEN$.
    go_to(&mut app, "code");
    app.handle(Action::EditParams).unwrap();
    assert!(in_dialog(&app));
    type_text(&mut app, "S");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "40000");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    let e = mgt(&path).entries();
    assert_eq!((e[1].typ, e[1].param1), (7, 40000));
    // F4 on the program: Type, Line, Prog length.
    go_to(&mut app, "run");
    app.handle(Action::EditParams).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("Line"), "{s}");
    app.handle(Action::Tab).unwrap();
    type_text(&mut app, "30");
    app.handle(Action::Enter).unwrap();
    assert_eq!(mgt(&path).entries()[0].param1, 30);
    // A bad type letter, and F4 on a snapshot: refused.
    go_to(&mut app, "run");
    app.handle(Action::EditParams).unwrap();
    type_text(&mut app, "Q");
    let err = app.handle(Action::Enter).unwrap_err();
    assert!(err.contains("P, N, C, B or S"), "{err}");
    go_to(&mut app, "game");
    let err = app.handle(Action::EditParams).unwrap_err();
    assert!(err.contains("no parameters"), "{err}");
    // F9: a 10-character name only.
    go_to(&mut app, "code");
    app.handle(Action::RenameOnly).unwrap();
    let s = render(&app, 80, 25);
    assert!(!s.contains("Type"), "{s}");
    type_text(&mut app, "screen-one");
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(&mgt(&path).entries()[1].name, b"screen-one");
    // Alt+L: no label on MGT.
    assert!(app.handle(Action::Label).is_err());
    assert!(!in_dialog(&app));
    // F8: gone, space back.
    let free = mgt(&path).free_bytes();
    go_to(&mut app, "game");
    app.handle(Action::Delete).unwrap();
    app.handle(Action::Enter).unwrap();
    let m = mgt(&path);
    assert_eq!(m.entries().len(), 2);
    assert_eq!(m.free_bytes(), free + 97 * 510);
}

#[test]
fn read_only_disk_refuses_writes() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut b = sample();
    b[255] = 1;
    let path = d.path().join("sam.mgt");
    fs::write(&path, &b).unwrap();
    hob_file(pc.path(), "new.$c", &zx(b"new     ", b'C', 1, &[1; 10], None));
    let mut app = pc_to_image(pc.path(), d.path(), "sam.mgt");
    assert!(render(&app, 80, 25).contains("read-only"));
    go_to(&mut app, "new.$c");
    assert_eq!(app.handle(Action::Copy).unwrap_err(), "Image is read-only");
    app.focus = Side::Right;
    go_to(&mut app, "code");
    app.handle(Action::Delete).unwrap();
    assert_eq!(app.handle(Action::Enter).unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(&path).unwrap(), b);
    // Files still copy out.
    app.handle(Action::Copy).unwrap();
    assert!(pc.path().join("code.$c").exists());
}

/// F2 rows: TRD SCL TAP TZX MDR DSK D80 D40 MBD MGT IMG.
fn new_named(app: &mut App, row: usize, name: &str) {
    app.handle(Action::NewImage).unwrap();
    for _ in 0..row {
        app.handle(Action::Down).unwrap();
    }
    app.handle(Action::Enter).unwrap();
    type_text(app, name);
    app.handle(Action::Enter).unwrap();
}

#[test]
fn shift_f4_makes_a_blank_mgt() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.handle(Action::NewImage).unwrap();
    let s = render(&app, 80, 25);
    assert!(s.contains("MGT  - +D/DISCiPLE disk"), "{s}");
    app.handle(Action::Cancel).unwrap();
    new_named(&mut app, 11, "plusd");
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(d.path().join("plusd.mgt")).unwrap(), vec![0; IMAGE_LEN]);
    assert_eq!(app.left.items[app.left.cursor].name, "plusd.mgt");
    assert!(mgt(&d.path().join("plusd.mgt")).entries().is_empty());
}

#[test]
fn mgt_inside_zip_opens() {
    let d = tempfile::tempdir().unwrap();
    common::write_zip(&d.path().join("g.zip"), &[("plusd.mgt", &sample())]);
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "g.zip");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "plusd.mgt");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.active().source, PanelSource::Image { img: Image::Mgt(_), loc: ImageLoc::Zip { .. } }));
    let names: Vec<String> = app.active().items.iter().map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["<<", "run", "code", "game"]);
}

#[test]
fn mgt_inside_sd_takes_copies_and_new_mgt() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("t.img");
    sd::create_image(&img, 64).unwrap();
    let mut w = SdWriter::open(&img, None).unwrap();
    w.write_new("plusd.mgt", &sample(), SystemTime::now()).unwrap();
    w.close().unwrap();
    hob_file(pc.path(), "new.$c", &zx(b"new     ", b'C', 1, &[1; 10], None));
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "t.img");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "plusd.mgt");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Image { img: Image::Mgt(_), loc: ImageLoc::Sd { .. } }));
    app.focus = Side::Left;
    go_to(&mut app, "new.$c");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let m = Mgt::parse(&sd::read_file(&img, "plusd.mgt", 1 << 20).unwrap()).unwrap();
    assert_eq!(m.entries().len(), 4);
    // F2 in the SD folder offers MGT too (no IMG row there).
    app.focus = Side::Right;
    app.handle(Action::Home).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.right.source, PanelSource::Sd { .. }));
    new_named(&mut app, 11, "blank");
    assert_eq!(app.last_error, None);
    let b = sd::read_file(&img, "BLANK.MGT", 1 << 20).or_else(|_| sd::read_file(&img, "blank.mgt", 1 << 20)).unwrap();
    assert_eq!(b, vec![0; IMAGE_LEN]);
}

/// PC files into an MGT, cancelled at the second file: the image is not touched.
#[test]
fn cancelled_copy_into_mgt_leaves_it_unchanged() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    for (i, n) in ["one", "two", "three"].iter().enumerate() {
        hob_file(pc.path(), &format!("{n}.$c"), &zx(format!("{n:<8}").as_bytes(), b'C', 0, &[i as u8; 256], None));
    }
    let path = d.path().join("t.mgt");
    fs::write(&path, sample()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut app = pc_to_image(pc.path(), d.path(), "t.mgt");
    mark_all_files(&mut app);
    let pg = ProgressCtx::new();
    pg.watch(|p| p.file_no >= 2);
    app.progress = pg;
    assert_eq!(app.handle(Action::Copy), Err("Cancelled: copied 0 of 3".to_string()));
    assert_eq!(fs::read(&path).unwrap(), before, "not committed");
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1, "no temp file");
}

/// Manual check, scripted, on a temp copy of the user's sample (the original
/// is only read): panel, F3, copy out as Hobeta and raw, a TR-DOS file in,
/// delete, a new blank MGT.
#[test]
#[ignore]
fn sample_via_app() {
    let src = Path::new(r"C:\zxdev\tools\emuls\Unreal\soft\DT+Tool.mgt");
    if !src.exists() {
        eprintln!("sample not found, skipped");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let img = d.path().join("DT+Tool.mgt");
    fs::copy(src, &img).unwrap();
    let before = mgt(&img);
    trd_with(&d.path().join("in.trd"), &[zx(b"zxsnchk ", b'C', 30000, &[0x55; 1500], None)]);
    let mut app = image_to_pc(d.path(), "DT+Tool.mgt", pc.path());
    eprintln!("{}", render(&app, 80, 25));
    go_to(&mut app, "DT+ TOOL");
    app.handle(Action::View).unwrap();
    let s = render(&app, 80, 25);
    eprintln!("{s}");
    assert!(s.contains("Basic"), "{s}");
    assert!(s.contains("10 "), "{s}");
    app.handle(Action::Cancel).unwrap();
    mark_all_files(&mut app);
    app.handle(Action::Copy).unwrap();
    mark_all_files(&mut app);
    app.handle(Action::CopyRaw).unwrap();
    let mut out: Vec<String> = fs::read_dir(pc.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    eprintln!("PC: {out:?}");
    assert_eq!(fs::read(pc.path().join("dt--cde.$c!")).unwrap(), before.read(1).unwrap());
    let h = hobeta::parse(&fs::read(pc.path().join("dt-_tool.$b")).unwrap()).unwrap();
    assert_eq!((h.typ, h.length), (b'B', 270));
    // LINE BIN in the program's line 100: the autostart line 0 is real.
    assert_eq!(&h.body[270..274], &[0x80, 0xAA, 0, 0]);
    // A TR-DOS file in from in.trd (right panel), then deleted: free space returns.
    let mut app2 = two_images(d.path(), "in.trd", "DT+Tool.mgt");
    mark_all_files(&mut app2);
    app2.handle(Action::Copy).unwrap();
    assert_eq!(app2.last_error, None);
    let mid = mgt(&img);
    assert_eq!(mid.entries().len(), 3);
    assert_eq!(mid.free_bytes(), before.free_bytes() - 3 * 510);
    app2.handle(Action::Tab).unwrap();
    go_to(&mut app2, "zxsnchk");
    app2.handle(Action::Delete).unwrap();
    app2.handle(Action::Enter).unwrap();
    let after = mgt(&img);
    assert_eq!(after.free_bytes(), before.free_bytes());
    for (i, e) in before.entries().iter().enumerate() {
        assert_eq!(after.read(i).unwrap(), before.read(i).unwrap(), "{i}");
        assert_eq!(after.entries()[i].name, e.name);
    }
    // A new blank MGT next to it.
    app2.handle(Action::Parent).unwrap();
    new_named(&mut app2, 9, "blank");
    assert_eq!(app2.last_error, None);
    assert_eq!(fs::read(d.path().join("blank.mgt")).unwrap(), vec![0; IMAGE_LEN]);
    assert_eq!(fs::read(src).unwrap().len(), IMAGE_LEN);
}
