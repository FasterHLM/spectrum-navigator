//! PZX tapes: parsing, rows, F3/F5 forms, copies between tapes, write, delete, rename, damaged files.
//! Synthetic files built here, block by block, from the format description.

use zxsn_core::copy::{export_bytes, import_bytes_transfer, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::pzx::{Pzx, PzxBlock, PzxGroup};
use zxsn_core::tap::Tap;
use zxsn_core::transfer::Transfer;
use zxsn_core::tzx::Tzx;
use zxsn_core::{Error, ZxFile};

fn cfg() -> CopyCfg {
    CopyCfg::default()
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed)).collect()
}

fn code(name: &[u8], len: usize, start: u16) -> ZxFile {
    let mut body = pattern(len, 3);
    body.resize(len.div_ceil(256) * 256, 0);
    ZxFile { name: name.to_vec(), typ: b'C', start, length: len as u16, sectors: len.div_ceil(256) as u8, line: None, body }
}

fn basic(name: &[u8]) -> ZxFile {
    let mut body = pattern(120, 1);
    body.extend_from_slice(&[0x80, 0xAA, 10, 0]);
    body.resize(256, 0);
    ZxFile { name: name.to_vec(), typ: b'B', start: 120, length: 120, sectors: 1, line: None, body }
}

fn blk(tag: &[u8; 4], body: Vec<u8>) -> PzxBlock {
    PzxBlock { tag: *tag, body }
}

fn file_of(blocks: &[PzxBlock]) -> Vec<u8> {
    let mut out = Vec::new();
    for b in blocks {
        out.extend_from_slice(&b.tag);
        out.extend_from_slice(&(b.body.len() as u32).to_le_bytes());
        out.extend_from_slice(&b.body);
    }
    out
}

fn header(title: &str) -> PzxBlock {
    let mut body = vec![1, 0];
    body.extend_from_slice(title.as_bytes());
    body.push(0);
    body.extend_from_slice(b"Publisher\0Acme\0");
    blk(b"PZXT", body)
}

fn names(img: &Image) -> Vec<String> {
    img.entries().iter().map(|e| e.name.clone()).collect()
}

/// A tape with a header, a standard file, a turbo-ish DATA block, a pause, a browse point and a stop.
fn mixed() -> Vec<u8> {
    let mut p = Pzx::new();
    p.save(&code(b"screen", 300, 16384)).unwrap();
    let mut bytes = p.to_bytes();
    // Extra blocks: a pulse sequence, a DATA with other pulses, PAUS, BRWS, STOP, an unknown block.
    let extra = [
        blk(b"PULS", vec![0x10, 0x80, 0xE8, 0x03, 0x00, 0x00]),
        blk(b"DATA", {
            let mut b = (16u32 | 0x8000_0000).to_le_bytes().to_vec();
            b.extend_from_slice(&[0, 0, 2, 2]);
            for v in [500u16, 500, 1000, 1000] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&[0xAA, 0x55]);
            b
        }),
        blk(b"PAUS", 7_000_000u32.to_le_bytes().to_vec()),
        blk(b"BRWS", b"Level 2".to_vec()),
        blk(b"STOP", vec![0, 0]),
        blk(b"xtra", vec![1, 2, 3]),
    ];
    bytes.extend(file_of(&extra));
    bytes
}

#[test]
fn empty_tape_round_trips() {
    let p = Pzx::new();
    assert_eq!(p.to_bytes(), b"PZXT\x02\x00\x00\x00\x01\x00");
    let img = Image::from_bytes(p.to_bytes(), "pzx").unwrap();
    assert!(matches!(img, Image::Pzx(_)));
    // The header block is a row of its own.
    assert_eq!(names(&img), ["Tape start"]);
    assert_eq!(img.to_bytes(), p.to_bytes());
}

#[test]
fn header_title_and_info_are_read() {
    let bytes = file_of(&[header("My tape")]);
    let p = Pzx::parse(&bytes).unwrap();
    assert_eq!(p.version(), (1, 0));
    assert_eq!(p.title(), "My tape");
    assert_eq!(p.info(), ["Title: My tape", "Publisher: Acme"]);
    let img = Image::from_bytes(bytes, "pzx").unwrap();
    assert_eq!(names(&img), ["My tape"]);
}

#[test]
fn saved_files_are_rows_like_a_tap() {
    let mut p = Pzx::new();
    p.save(&basic(b"boot")).unwrap();
    p.save(&code(b"screen", 6912, 16384)).unwrap();
    let img = Image::from_bytes(p.to_bytes(), "pzx").unwrap();
    // Header block, data block of each file, the tape header first.
    assert_eq!(names(&img), ["Tape start", "boot", "Data", "screen", "Data"]);
    let e = img.entries();
    assert_eq!((e[1].ext.as_str(), e[3].ext.as_str()), ("P", "B"));
    assert_eq!(e[3].cols[0], "16,384");
    // Loading a data row takes the name and type of its header.
    let f = img.load(4, &cfg()).unwrap();
    assert_eq!((f.typ, f.start, f.length), (b'C', 16384, 6912));
    assert_eq!(f.data(), &pattern(6912, 3)[..]);
    let b = img.load(2, &cfg()).unwrap();
    assert_eq!((b.typ, b.line), (b'B', Some(10)));
    // The pulses are the ROM's: pilot of 8063 pulses for a header, 3223 for data.
    let Image::Pzx(t) = &img else { panic!() };
    let pilots: Vec<u16> = t.blocks.iter().filter(|b| &b.tag == b"PULS").map(|b| u16::from_le_bytes([b.body[0], b.body[1]])).collect();
    assert_eq!(pilots, [0x8000 + 8063, 0x8000 + 3223, 0x8000 + 8063, 0x8000 + 3223]);
    assert_eq!(t.blocks.iter().filter(|b| &b.tag == b"PAUS").count(), 4);
}

#[test]
fn data_block_has_the_rom_pulses_and_tail() {
    let mut p = Pzx::new();
    p.save(&code(b"x", 10, 40000)).unwrap();
    let d = p.blocks.iter().find(|b| &b.tag == b"DATA").unwrap();
    let b = &d.body;
    // 19 bytes of the header block, bit 31 (initial level) set.
    assert_eq!(u32::from_le_bytes([b[0], b[1], b[2], b[3]]), (19 * 8) | 0x8000_0000);
    assert_eq!(u16::from_le_bytes([b[4], b[5]]), 945);
    assert_eq!((b[6], b[7]), (2, 2));
    let s: Vec<u16> = (0..4).map(|i| u16::from_le_bytes([b[8 + 2 * i], b[9 + 2 * i]])).collect();
    assert_eq!(s, [855, 855, 1710, 1710]);
    assert_eq!(b.len(), 16 + 19);
    assert_eq!(b[16], 0, "flag byte of a header");
}

#[test]
fn non_standard_blocks_are_rows_of_their_own() {
    let img = Image::from_bytes(mixed(), "pzx").unwrap();
    assert_eq!(names(&img), ["Tape start", "screen", "Data", "Pulses", "Data", "Pause 2000 ms", "Level 2", "Stop the tape", "Unknown"]);
    let e = img.entries();
    assert_eq!(e[3].cols[0], "PULS");
    assert_eq!(e[8].cols, ["xtra", "3", ""]);
    // The turbo-ish DATA is not a standard row: a transfer of its blocks, not a file.
    let t = img.load_transfer(4, &cfg()).unwrap();
    let Transfer::PzxRaw(g) = &t else { panic!("{t:?}") };
    assert_eq!(g.blocks.len(), 1);
    assert!(matches!(img.load(4, &cfg()), Err(Error::Format(_))));
    // To the PC: a one-block .pzx that parses back with its header block.
    let (name, bytes) = export_bytes(&t, false, &cfg()).unwrap().unwrap();
    assert_eq!(name, "Data.pzx");
    let one = Pzx::parse(&bytes).unwrap();
    assert_eq!(one.blocks.len(), 2);
    assert_eq!(&one.blocks[1].tag, b"DATA");
}

#[test]
fn standard_rows_copy_out_as_files_and_in_as_blocks() {
    let img = Image::from_bytes(mixed(), "pzx").unwrap();
    // Out through the tape form to a TAP, a TZX and a TR-DOS style ZxFile.
    let mut tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    let mut tzx = Image::from_bytes(Tzx::new().to_bytes(), "tzx").unwrap();
    for dst in [&mut tap, &mut tzx] {
        let t = img.load_transfer(2, &cfg()).unwrap();
        assert!(matches!(t, Transfer::Zx(_)));
        let t = dst.accept(t, &cfg()).unwrap().unwrap();
        dst.save_transfer(&t).unwrap();
        assert_eq!(dst.file_count(), 2);
    }
    // A flow-less raw block of another tape format does not go into a PZX (skipped).
    let p = Image::from_bytes(Pzx::new().to_bytes(), "pzx").unwrap();
    let t = tzx.load_transfer_to(0, &p, &cfg()).unwrap();
    assert!(p.accept(t, &cfg()).unwrap().is_some());
    // A TAP into a PZX: a header and a data block.
    let mut src = Tap::new();
    src.save(&code(b"abc", 50, 30000)).unwrap();
    let tap_img = Image::from_bytes(src.to_bytes(), "tap").unwrap();
    let mut dst = Image::from_bytes(Pzx::new().to_bytes(), "pzx").unwrap();
    let t = tap_img.load_transfer(1, &cfg()).unwrap();
    let t = dst.accept(t, &cfg()).unwrap().unwrap();
    dst.check_room(std::slice::from_ref(&t)).unwrap();
    dst.save_transfer(&t).unwrap();
    assert_eq!(dst.file_count(), 3);
    let f = Image::from_bytes(dst.to_bytes(), "pzx").unwrap().load(2, &cfg()).unwrap();
    assert_eq!((f.typ, f.start, f.length), (b'C', 30000, 50));
}

#[test]
fn pzx_into_pzx_copies_rows_byte_for_byte() {
    let src = Image::from_bytes(mixed(), "pzx").unwrap();
    let mut dst = Image::from_bytes(Pzx::new().to_bytes(), "pzx").unwrap();
    for idx in 1..src.file_count() {
        let t = src.load_transfer_to(idx, &dst, &cfg()).unwrap();
        assert!(matches!(t, Transfer::PzxRaw(_)));
        let t = dst.accept(t, &cfg()).unwrap().unwrap();
        dst.check_room(std::slice::from_ref(&t)).unwrap();
        dst.save_transfer(&t).unwrap();
    }
    // Everything but the header block, in order.
    let (a, b) = (Pzx::parse(&src.to_bytes()).unwrap(), Pzx::parse(&dst.to_bytes()).unwrap());
    assert_eq!(a.blocks[1..], b.blocks[1..]);
    // A PZX file from the PC goes in block by block (the header block is dropped).
    let mut again = Image::from_bytes(Pzx::new().to_bytes(), "pzx").unwrap();
    let ts = import_bytes_transfer("game.pzx", &mixed(), &again, 255, &cfg()).unwrap();
    assert_eq!(ts.len(), src.file_count() - 1);
    for t in &ts {
        again.save_transfer(t).unwrap();
    }
    assert_eq!(Pzx::parse(&again.to_bytes()).unwrap().blocks[1..], a.blocks[1..]);
    // Not into a tape of another kind.
    let tap = Image::from_bytes(Vec::new(), "tap").unwrap();
    let t = src.load_transfer(4, &cfg()).unwrap();
    assert!(tap.accept(t, &cfg()).unwrap().is_none());
}

#[test]
fn delete_rename_and_the_header_row() {
    let mut p = Pzx::new();
    p.save(&basic(b"one")).unwrap();
    p.save(&code(b"two", 40, 50000)).unwrap();
    let mut img = Image::from_bytes(p.to_bytes(), "pzx").unwrap();
    img.rename(1, b"renamed", None).unwrap();
    assert_eq!(names(&img)[1], "renamed");
    // Still a valid tape, and the data row names itself after the new header.
    let img2 = Image::from_bytes(img.to_bytes(), "pzx").unwrap();
    assert_eq!(img2.load(2, &cfg()).unwrap().name[..7], *b"renamed");
    // A data row is not renamable.
    assert!(img.rename(2, b"x", None).is_err());
    // The header block stays; a file's rows go whole, with their pilot and pause.
    assert!(img.delete(&[0], &cfg()).is_err());
    img.delete(&[1, 2], &cfg()).unwrap();
    assert_eq!(names(&img), ["Tape start", "two", "Data"]);
    let Image::Pzx(t) = &img else { panic!() };
    assert_eq!(t.blocks.len(), 1 + 2 * 3);
    assert!(img.delete(&[9], &cfg()).is_err());
}

#[test]
fn rows_without_a_pilot_or_pause_still_list() {
    // A DATA block alone (a tape converted without pilots): a standard row of one block.
    let mut p = Pzx::new();
    p.save(&code(b"solo", 8, 1000)).unwrap();
    let blocks: Vec<PzxBlock> = p.blocks.iter().filter(|b| &b.tag == b"DATA").cloned().collect();
    assert_eq!(blocks.len(), 2);
    let mut all = vec![p.blocks[0].clone()];
    all.extend(blocks);
    let img = Image::from_bytes(file_of(&all), "pzx").unwrap();
    assert_eq!(names(&img), ["Tape start", "solo", "Data"]);
}

#[test]
fn damaged_files_are_refused() {
    // Not PZX at all.
    assert!(Pzx::parse(b"ZXTape!\x1A").is_err());
    // A block cut short.
    let good = mixed();
    for cut in [3, 9, good.len() - 1] {
        assert!(Pzx::parse(&good[..cut]).is_err(), "cut at {cut}");
    }
    // Header too short, wrong major version.
    assert!(Pzx::parse(&file_of(&[blk(b"PZXT", vec![1])])).is_err());
    assert!(Pzx::parse(&file_of(&[blk(b"PZXT", vec![2, 0])])).is_err());
    let Err(Error::Format(m)) = Image::from_bytes(file_of(&[blk(b"PZXT", vec![3, 1])]), "pzx") else { panic!() };
    assert!(m.contains("version 3.1"), "{m}");
    // A DATA block shorter than its counts, a size field past the end: listed as an unknown-sized row, never panics.
    let bad = file_of(&[header("t"), blk(b"DATA", vec![255, 255, 0, 0, 0, 0, 2, 2, 1])]);
    let img = Image::from_bytes(bad, "pzx").unwrap();
    assert_eq!(img.file_count(), 2);
    assert!(img.load(1, &cfg()).is_err());
    // A checksum that does not match is kept on a round trip.
    let mut p = Pzx::new();
    p.save(&code(b"x", 20, 1)).unwrap();
    let at = p.blocks.iter().rposition(|b| &b.tag == b"DATA").unwrap();
    let last = p.blocks[at].body.len() - 1;
    p.blocks[at].body[last] ^= 0xFF;
    let img = Image::from_bytes(p.to_bytes(), "pzx").unwrap();
    let Image::Pzx(t) = &img else { panic!() };
    assert!(t.entries()[2].bad_checksum);
    assert_eq!(img.to_bytes(), p.to_bytes());
}

#[test]
fn group_bytes_and_labels() {
    let g = PzxGroup { blocks: vec![blk(b"BRWS", b"hello".to_vec())] };
    assert_eq!(g.label(), "Browse");
    let b = g.to_file_bytes();
    let p = Pzx::parse(&b).unwrap();
    assert_eq!(p.blocks.len(), 2);
    assert_eq!(&p.blocks[1].tag, b"BRWS");
}
