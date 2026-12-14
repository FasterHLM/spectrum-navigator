//! TR-DOS BASIC catalog fields: `start` (+9) is the whole length (program and
//! variables, the autostart tail follows it), `length` (+11) the program
//! alone. Conversions to and from tape-like headers keep both.

use zxsn_core::bsdos::BsdosFile;
use zxsn_core::disk::SectorDisk;
use zxsn_core::mdos::MdosFile;
use zxsn_core::mgt::MgtFile;
use zxsn_core::plus3::Plus3File;
use zxsn_core::tap::Tap;
use zxsn_core::ZxFile;

/// A program `prog` long followed by variables, `total` bytes in all, with
/// the `0x80 0xAA line` tail after them, as TR-DOS stores it.
fn trdos_basic(prog: usize, total: usize, line: u16) -> ZxFile {
    let mut body: Vec<u8> = (0..total).map(|i| (i % 200) as u8 + 1).collect();
    body.extend_from_slice(&[0x80, 0xAA]);
    body.extend_from_slice(&line.to_le_bytes());
    let sectors = body.len().div_ceil(256);
    body.resize(sectors * 256, 0);
    ZxFile {
        name: b"prog    ".to_vec(),
        typ: b'B',
        start: total as u16,
        length: prog as u16,
        sectors: sectors as u8,
        line: None,
        body,
    }
}

fn same_basic(a: &ZxFile, b: &ZxFile) {
    assert_eq!((b.typ, b.start, b.length), (b'B', a.start, a.length));
    assert_eq!(b.data(), a.data());
    assert_eq!(zxsn_core::tap::basic_line(b), zxsn_core::tap::basic_line(a));
}

#[test]
fn to_tape_the_data_is_the_whole_length_param2_the_program() {
    let f = trdos_basic(120, 300, 7);
    let mut tap = Tap::new();
    tap.save(&f).unwrap();
    let h = tap.blocks[0].header().unwrap();
    assert_eq!((h.typ, h.data_len, h.param1, h.param2), (0, 300, 7, 120));
    assert_eq!(tap.blocks[1].data, f.body[..300]);
    let back = tap.load(1, 0).unwrap();
    same_basic(&f, &back);
    assert_eq!(&back.body[300..304], &[0x80, 0xAA, 7, 0]);
}

#[test]
fn plus3_mdos_bsdos_mgt_keep_both_lengths() {
    let f = trdos_basic(120, 300, 7);
    let p = Plus3File::from_zx(&f);
    let h = p.header.unwrap();
    assert_eq!((h.typ, h.length, h.param1, h.param2, p.data.len()), (0, 300, 7, 120, 300));
    same_basic(&f, &p.to_zx(0).unwrap());

    let m = MdosFile::from_zx(&f);
    assert_eq!((m.typ, m.param1, m.param2, m.data.len()), (b'P', 7, 120, 300));
    same_basic(&f, &m.to_zx().unwrap());

    let b = BsdosFile::from_zx(&f);
    assert_eq!((b.typ, b.param1, b.param2, b.data.len()), (0, 7, 120, 300));
    same_basic(&f, &b.to_zx(0).unwrap());

    let g = MgtFile::from_zx(&f);
    assert_eq!((g.param1(), g.param2()), (7, 120));
    same_basic(&f, &g.to_zx().unwrap());
}

#[test]
fn hde_boot_entry_keeps_its_loader() {
    // boot.B of Handy Disk Editor: 170 bytes, a 6-byte "program" whose line
    // has a false length; the loader is the "variables".
    let f = trdos_basic(6, 170, 1);
    let mut tap = Tap::new();
    tap.save(&f).unwrap();
    let h = tap.blocks[0].header().unwrap();
    assert_eq!((h.data_len, h.param1, h.param2), (170, 1, 6));
    same_basic(&f, &tap.load(1, 0).unwrap());
}

#[test]
fn hobeta_export_keeps_the_variables_and_the_tail() {
    let f = trdos_basic(6, 170, 1);
    let d = tempfile::tempdir().unwrap();
    let p = zxsn_core::copy::export(&f, d.path(), true).unwrap();
    // raw: program, variables and the 4-byte tail
    assert_eq!(std::fs::read(&p).unwrap(), f.body[..174]);
    let p = zxsn_core::copy::export(&f, d.path(), false).unwrap();
    let h = zxsn_core::hobeta::parse(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!((h.start, h.length, h.data()), (170, 6, f.data()));
}

/// A BASIC file as zxsn 2.0 and older wrote it: start = the program,
/// length = the whole, the tail after `length`.
fn old_zxsn_basic(prog: usize, total: usize, line: u16) -> ZxFile {
    let mut f = trdos_basic(prog, total, line);
    (f.start, f.length) = (prog as u16, total as u16);
    f
}

#[test]
fn old_zxsn_files_keep_their_variables_and_autostart() {
    let f = old_zxsn_basic(120, 300, 7);
    assert_eq!((f.data_len(), f.prog_len(), f.data().len()), (300, 120, 300));
    assert_eq!(zxsn_core::tap::basic_line(&f), 7);
    let mut tap = Tap::new();
    tap.save(&f).unwrap();
    let h = tap.blocks[0].header().unwrap();
    assert_eq!((h.data_len, h.param1, h.param2), (300, 7, 120));
    // back from tape it is a TR-DOS file the TR-DOS way
    let back = tap.load(1, 0).unwrap();
    assert_eq!((back.start, back.length, back.data()), (300, 120, f.data()));
    let p = Plus3File::from_zx(&f).header.unwrap();
    assert_eq!((p.length, p.param1, p.param2), (300, 7, 120));
    let d = tempfile::tempdir().unwrap();
    let raw = zxsn_core::copy::export(&f, d.path(), true).unwrap();
    assert_eq!(std::fs::read(raw).unwrap(), f.body[..304]);
}

#[test]
fn f4_on_an_old_zxsn_file_writes_the_tail_after_the_variables() {
    use zxsn_core::trdos::{new_trd, TrDos};
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    let f = old_zxsn_basic(120, 300, 7);
    t.save(&f).unwrap();
    let e = t.dir[0];
    t.edit_params(0, e, Some(9)).unwrap();
    let body = t.load(0).unwrap().body;
    assert_eq!(&body[300..304], &[0x80, 0xAA, 9, 0]);
    assert_eq!(body[..300], f.body[..300], "the variables are untouched");
    // a TR-DOS file: after `start`
    let g = trdos_basic(120, 300, 7);
    t.save(&g).unwrap();
    let e = t.dir[1];
    t.edit_params(1, e, Some(9)).unwrap();
    let body = t.load(1).unwrap().body;
    assert_eq!(&body[300..304], &[0x80, 0xAA, 9, 0]);
    assert_eq!(body[..300], g.body[..300]);
}

#[test]
fn start_equal_to_length_and_start_past_the_sectors() {
    // both fields the whole length (some copiers): all of it is data
    let mut f = trdos_basic(300, 300, 3);
    assert_eq!((f.data_len(), f.prog_len()), (300, 300));
    // start past the sectors (bogus): cut to the body everywhere, no error
    f.start = 65535;
    assert_eq!((f.data().len(), f.prog_len()), (512, 300));
    let mut tap = Tap::new();
    tap.save(&f).unwrap();
    assert_eq!(tap.blocks[0].header().unwrap().data_len, 512);
    assert_eq!(tap.blocks[1].data.len(), 512);
    assert_eq!(Plus3File::from_zx(&f).data.len(), 512);
    assert_eq!(MdosFile::from_zx(&f).data.len(), 512);
    let d = tempfile::tempdir().unwrap();
    let raw = zxsn_core::copy::export(&f, d.path(), true).unwrap();
    assert_eq!(std::fs::read(raw).unwrap().len(), 512, "a raw dump has no zeros past the body");
    let mut c = f.clone();
    (c.typ, c.length) = (b'C', 65535);
    let mut tap = Tap::new();
    tap.save(&c).unwrap();
    assert_eq!(tap.blocks[1].data.len(), 512);
}

#[test]
fn panel_rows_count_the_whole_basic_file() {
    use zxsn_core::image::Image;
    use zxsn_core::trdos::{new_trd, TrDos};
    let mut t = TrDos::open(new_trd(80, b"DISK").unwrap()).unwrap();
    t.save(&trdos_basic(6, 170, 1)).unwrap();
    t.save(&old_zxsn_basic(120, 300, 7)).unwrap();
    let img = Image::from_bytes(t.disk.to_bytes(), "trd").unwrap();
    let e = img.entries();
    assert_eq!((e[0].length, e[0].catalog_length(), e[0].cols[1].as_str()), (170, 6, "6"));
    assert_eq!((e[1].length, e[1].catalog_length()), (300, 300));
}
