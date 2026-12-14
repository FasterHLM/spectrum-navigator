//! TS-Config `.spg` programs: the header (1.x and 0.x), the blocks, the
//! MegaLZ and Hrust depackers, the read-only image and its copies.

use zxsn_core::catalog;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::depack::{self, DepackError};
use zxsn_core::image::Image;
use zxsn_core::spg::{self, Pack, RowKind, Spg};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

/// A MegaLZ stream writer: bit bytes are put where the depacker reads them.
struct Mlz {
    out: Vec<u8>,
    bitpos: usize,
    left: u32,
}

impl Mlz {
    fn new(first: u8) -> Mlz {
        Mlz { out: vec![first, 0], bitpos: 1, left: 8 }
    }
    fn bit(&mut self, b: u32) {
        if self.left == 0 {
            self.bitpos = self.out.len();
            self.out.push(0);
            self.left = 8;
        }
        self.left -= 1;
        if b != 0 {
            self.out[self.bitpos] |= 1 << self.left;
        }
    }
    fn bits(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            self.bit((v >> i) & 1);
        }
    }
    fn byte(&mut self, b: u8) {
        self.out.push(b);
    }
    fn lit(&mut self, b: u8) {
        self.bit(1);
        self.byte(b);
    }
    fn end(mut self) -> Vec<u8> {
        self.bits(0b011, 3);
        self.bits(0, 8);
        self.bit(1);
        self.out
    }
}

/// A Hrust 1 stream writer: 16-bit words reserved when the depacker loads them.
struct Hst {
    out: Vec<u8>,
    wordpos: usize,
    left: u32,
}

impl Hst {
    fn new(first: u8) -> Hst {
        Hst { out: vec![0, 0, first], wordpos: 0, left: 16 }
    }
    fn bit(&mut self, b: u32) {
        self.left -= 1;
        if b != 0 {
            let w = u16::from_le_bytes([self.out[self.wordpos], self.out[self.wordpos + 1]]) | (1 << self.left);
            self.out[self.wordpos..self.wordpos + 2].copy_from_slice(&w.to_le_bytes());
        }
        if self.left == 0 {
            self.wordpos = self.out.len();
            self.out.extend([0, 0]);
            self.left = 16;
        }
    }
    fn bits(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            self.bit((v >> i) & 1);
        }
    }
    fn byte(&mut self, b: u8) {
        self.out.push(b);
    }
    fn lit(&mut self, b: u8) {
        self.bit(1);
        self.byte(b);
    }
    fn end(mut self) -> Vec<u8> {
        self.bits(0b011_0000, 7); // 0 11 00 0 0
        self.bits(15, 7);
        self.out
    }
}

#[test]
fn megalz_codes() {
    let mut m = Mlz::new(b'A');
    m.lit(b'B');
    m.lit(b'C');
    // 000 abc: one byte from 8 - abc = 3 back ('A').
    m.bits(0b000, 3);
    m.bits(5, 3);
    // 001 <b>: two bytes from 256 - 254 = 2 back ("CA").
    m.bits(0b001, 3);
    m.byte(254);
    // 010 0 <b>: three bytes from 256 - 251 = 5 back ("BCA").
    m.bits(0b010, 3);
    m.bit(0);
    m.byte(251);
    // 011 1 <bit> 0 <b>: 2 + 2 + 1 = 5 bytes from 1 back.
    m.bits(0b011, 3);
    m.bit(1);
    m.bit(1);
    m.bit(0);
    m.byte(255);
    // 011 0000001 <7 bits 114> 0 <b>: 2 + 128 + 114 = 244 bytes from 1 back.
    m.bits(0b011, 3);
    m.bits(1, 7);
    m.bits(114, 7);
    m.bit(0);
    m.byte(255);
    // 011 01 <bits 01> 1 abcd <b>: 2 + 4 + 1 = 7 bytes from 0x1100 - 15*256 - 0xFF = 257 back.
    m.bits(0b011, 3);
    m.bits(0b01, 2);
    m.bits(0b01, 2);
    m.bit(1);
    m.bits(15, 4);
    m.byte(0xFF);
    let data = m.end();
    let got = depack::megalz(&data, 1000).unwrap();
    let mut want = b"ABCACABCAAAAAA".to_vec();
    want.extend([b'A'; 244]);
    want.extend(b"BCACABC");
    assert_eq!(got, want);
    // Padding after the end mark is fine; a stream cut before it is not.
    let mut padded = data.clone();
    padded.resize(512, 0);
    assert_eq!(depack::megalz(&padded, 1000).unwrap(), got);
    assert_eq!(depack::megalz(&data[..data.len() - 1], 1000), Err(DepackError::Truncated));
    // The room runs out.
    assert_eq!(depack::megalz(&data, 100), Err(DepackError::TooLong));
    // A copy before the start.
    let mut m = Mlz::new(1);
    m.bits(0b001, 3);
    m.byte(0);
    assert_eq!(depack::megalz(&m.end(), 100), Err(DepackError::BadOffset));
}

#[test]
fn hrust_codes() {
    let mut h = Hst::new(b'a');
    h.lit(b'b');
    h.lit(b'c');
    // 000 abc: one byte from 8 - 6 = 2 back ('b').
    h.bit(0);
    h.bits(0b00, 2);
    h.bits(6, 3);
    // 001 11 abcde: two bytes from 32 - 29 = 3 back ("bc").
    h.bit(0);
    h.bits(0b01, 2);
    h.bits(0b11, 2);
    h.bits(29, 5);
    // 010 10 abcde: three bytes from 32 - 30 = 2 back ("cb" then 'c').
    h.bit(0);
    h.bits(0b10, 2);
    h.bits(0b10, 2);
    h.bits(30, 5);
    // 011 00 1 abcd <mid>: an insertion from 16 - 15 = 1 back.
    h.bit(0);
    h.bits(0b11, 2);
    h.bits(0b00, 2);
    h.bit(1);
    h.bits(15, 4);
    h.byte(b'x');
    // 011 00 01 abcd: 2 * (0 + 6) = 12 literal bytes.
    h.bit(0);
    h.bits(0b11, 2);
    h.bits(0b00, 2);
    h.bit(0);
    h.bit(1);
    h.bits(0, 4);
    for b in b"0123456789AB" {
        h.byte(*b);
    }
    // 011 11 00: length 6, common 10 abcde: from 32 - 20 = 12 back ("012345").
    h.bit(0);
    h.bits(0b11, 2);
    h.bits(0b11, 2);
    h.bits(0b00, 2);
    h.bits(0b10, 2);
    h.bits(20, 5);
    // 001 10 #FE: a wider window (3 bits), then 011 10 (5) 11 <3 bits 111> <b>:
    // high (8 - 7) * 256 - 0xFF = 1 back.
    h.bit(0);
    h.bits(0b01, 2);
    h.bits(0b10, 2);
    h.byte(0xFE);
    h.bit(0);
    h.bits(0b11, 2);
    h.bits(0b10, 2);
    h.bits(0b11, 2);
    h.bits(0b111, 3);
    h.byte(0xFF);
    let data = h.end();
    let got = depack::hrust(&data, 1000).unwrap();
    assert_eq!(got, b"abcbbcbcbbxx0123456789AB01234555555");
    let mut padded = data.clone();
    padded.resize(512, 0);
    assert_eq!(depack::hrust(&padded, 1000).unwrap(), got);
    assert!(depack::hrust(&data[..data.len() / 2], 1000).is_err());
    assert_eq!(depack::hrust(&data, 20), Err(DepackError::TooLong));
}

#[test]
fn depackers_do_not_panic_on_any_bytes() {
    let mut seed = 777u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 8) as u8
    };
    for n in 0..3000 {
        let len = n % 700;
        let data: Vec<u8> = (0..len).map(|_| rnd()).collect();
        let _ = depack::megalz(&data, 16384);
        let _ = depack::hrust(&data, 16384);
    }
}

/// A V1.0 file: blocks of (offset / 512 in the page, page, packing, stored bytes).
fn v1(blocks: &[(u8, u8, u8, Vec<u8>)], count: Option<u16>, extra: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 1024];
    b[..9].copy_from_slice(b"Test prog");
    b[0x20..0x2C].copy_from_slice(spg::SIGNATURE);
    b[0x2C] = 0x10;
    b[0x2D..0x30].copy_from_slice(&[13, 6, 19]);
    b[0x30..0x32].copy_from_slice(&0x6000u16.to_le_bytes());
    b[0x32..0x34].copy_from_slice(&0x5FFFu16.to_le_bytes());
    b[0x34] = 0x10;
    b[0x35] = 6;
    b[0x38..0x3A].copy_from_slice(&0x5B00u16.to_le_bytes());
    b[0x3A..0x3C].copy_from_slice(&count.unwrap_or(blocks.len() as u16).to_le_bytes());
    b[0x3C..0x3F].copy_from_slice(&[34, 42, 9]);
    b[0x50..0x50 + 30].copy_from_slice(b"Created by SPG Builder ver.1.0");
    let mut data = Vec::new();
    for (i, (offs, page, pack, stored)) in blocks.iter().enumerate() {
        let size = stored.len().div_ceil(512).max(1);
        let d = &mut b[0x100 + i * 3..0x103 + i * 3];
        d[0] = offs | if i + 1 == blocks.len() { 0x80 } else { 0 };
        d[1] = (size - 1) as u8 | (pack << 6);
        d[2] = *page;
        let mut s = stored.clone();
        s.resize(size * 512, 0);
        data.extend(s);
    }
    b.extend(data);
    b.extend_from_slice(extra);
    b
}

fn sample() -> Vec<u8> {
    let mut m = Mlz::new(7);
    m.bits(0b011, 3);
    m.bits(0b0000001, 7); // 7 length bits: 2 + 128 + bits
    m.bits(126, 7); // 256 bytes
    m.bit(0);
    m.byte(255);
    let mlz = m.end();
    let mut h = Hst::new(9);
    h.bit(0);
    h.bits(0b11, 2);
    h.bits(0b00, 2);
    h.bit(0);
    h.bit(0);
    h.bits(2, 7);
    h.byte(0); // 512 bytes
    h.bits(0b10, 2);
    h.bits(31, 5);
    let hst = h.end();
    v1(&[(0x0D, 5, 0, vec![0xAA; 1024]), (0, 0, 1, mlz), (2, 2, 2, hst), (0x1F, 3, 3, vec![1, 2, 3])], None, &[])
}

#[test]
fn v1_header_and_blocks() {
    let s = Spg::parse(sample()).unwrap();
    assert_eq!(s.notes, ["block 3: unknown packing 3, shown as it is"]);
    let h = &s.header;
    assert!(h.is_v1());
    assert_eq!((h.version_text().as_str(), h.pc, h.sp, h.page3), ("1.0", 0x6000, 0x5FFF, 0x10));
    assert_eq!((h.name.as_str(), h.blocks, h.resident, h.clock()), ("Test prog", 4, 0x5B00, "14 MHz"));
    let names: Vec<String> = s.rows.iter().map(|r| r.kind.name()).collect();
    assert_eq!(names, ["header", "block 0", "block 1", "block 2", "block 3"]);
    let r = &s.rows[1];
    assert_eq!((r.page, r.addr, r.pack, r.offset, r.len), (Some(5), Some(0x5A00), Pack::None, 1024, 1024));
    assert_eq!(s.data(1).unwrap(), &[0xAA; 1024][..]);
    // MegaLZ: page 0 at #C000, 257 bytes.
    assert_eq!((s.rows[2].addr, s.rows[2].pack), (Some(0xC000), Pack::MegaLz));
    assert_eq!(s.data(2).unwrap(), &[7u8; 257][..]);
    assert_eq!(s.raw(2).unwrap().len(), 512);
    // Hrust: page 2 at #8400, 513 bytes.
    assert_eq!(s.rows[3].addr, Some(0x8400));
    assert_eq!(s.data(3).unwrap(), &[9u8; 513][..]);
    // Packing 3: shown packed and noted.
    let s = Spg::parse(sample()).unwrap();
    assert_eq!(s.rows[4].pack, Pack::Unknown);
    assert_eq!(s.rows[4].addr, Some(0xFE00));
    assert!(s.rows[4].last);
    assert_eq!(s.data(4).unwrap().len(), 512);
    let text = s.header_lines().join("\n");
    for want in [
        "TS-Config program (SPG 1.0)",
        "Name:          Test prog",
        "Creator:       Created by SPG Builder ver.1.0",
        "Date:          13.06.2019 09:42:34",
        "PC #6000, SP #5FFF, page #10 at #C000",
        "14 MHz, interrupts on",
        "Resident:      at #5B00",
        "Blocks:        4 of 4 (- 1, MLZ 1, hrust 1, type 3 1), 2,306 bytes of data",
    ] {
        assert!(text.contains(want), "{want} in\n{text}");
    }
    let row = s.row_lines(2).unwrap().join("\n");
    assert!(row.contains("Packing:       MegaLZ, 257 bytes unpacked"), "{row}");
    assert!(row.contains("Page:          #00 (0), at #C000"), "{row}");
}

#[test]
fn notes_on_odd_files() {
    // A block that does not unpack: its bytes packed, `MLZ!`, a note.
    let bad = v1(&[(0, 0, 1, vec![1, 0])], None, b"tail");
    let s = Spg::parse(bad).unwrap();
    assert!(s.rows[1].error.is_some());
    assert_eq!(s.rows[1].pack_label(), "MLZ!");
    assert_eq!(s.data(1).unwrap().len(), 512);
    assert!(s.notes.iter().any(|n| n.contains("block 0: MLZ data do not unpack")), "{:?}", s.notes);
    // Bytes after the last block.
    assert_eq!(s.rows.last().unwrap().kind, RowKind::Extra);
    assert_eq!(s.data(2).unwrap(), b"tail");
    // A cut file.
    let mut b = v1(&[(0, 0, 0, vec![1; 1024]), (0, 1, 0, vec![2; 1024])], None, &[]);
    b.truncate(1024 + 1024 + 100);
    let s = Spg::parse(b).unwrap();
    assert_eq!(s.rows.len(), 3);
    assert!(s.rows[2].is_short());
    assert!(s.notes.iter().any(|n| n == "block 1 is cut: 100 of 1,024 bytes"), "{:?}", s.notes);
    // The count says more than the last mark.
    let b = v1(&[(0, 0, 0, vec![1; 512])], Some(3), &[]);
    let s = Spg::parse(b).unwrap();
    assert!(s.notes.iter().any(|n| n.contains("block 0 is marked the last")), "{:?}", s.notes);
    // A header cut short is not an SPG.
    let b = sample();
    assert!(Spg::parse(b[..1000].to_vec()).is_err());
    assert!(Spg::parse(b"nothing".to_vec()).is_err());
}

/// A 0.x file (as the Wild Commander plugins): variables, then one block.
fn v0(version: u8) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[0x20..0x2C].copy_from_slice(spg::SIGNATURE);
    b[0x2C] = version;
    b[0x40..0x42].copy_from_slice(&0xA000u16.to_le_bytes());
    b[0x42] = 0x10;
    b[0x46..0x4A].copy_from_slice(&[5, 4, 9, 1]);
    b[0x4A..0x4C].copy_from_slice(&0x5FFFu16.to_le_bytes());
    b[0x4E..0x50].copy_from_slice(&96u16.to_le_bytes());
    b[0x80..0x84].copy_from_slice(&[0x00, 0xA0, 1, 3]);
    b[0x88..0x8C].copy_from_slice(&[0x00, 0x00, 0, 0xFF]);
    b[0xC0..0xC0 + 96].fill(b'v');
    b.extend(vec![0x11; 2048 + 1536]);
    b
}

#[test]
fn v0_header_and_blocks() {
    let s = Spg::parse(v0(0)).unwrap();
    assert!(!s.header.is_v1());
    assert_eq!(s.notes, Vec::<String>::new());
    let names: Vec<String> = s.rows.iter().map(|r| r.kind.name()).collect();
    assert_eq!(names, ["header", "vars", "block 0"]);
    assert_eq!((s.rows[1].page, s.rows[1].addr, s.rows[1].len), (Some(5), Some(0x5B00), 96));
    assert_eq!((s.rows[2].page, s.rows[2].addr, s.rows[2].len, s.rows[2].offset), (Some(3), Some(0xA000), 3584, 512));
    let text = s.header_lines().join("\n");
    for want in ["(SPG 0.0)", "Date:          05.04.2009", "PC #A000, SP #5FFF, page #00 at #C000", "Page manager:  none"] {
        assert!(text.contains(want), "{want} in\n{text}");
    }
    let row = s.row_lines(2).unwrap().join("\n");
    assert!(row.contains("#02 from #A000, then #03 at #C000"), "{row}");
    // The file ends early: the block has what there is, with a note.
    let mut b = v0(0);
    b.truncate(3000);
    let s = Spg::parse(b).unwrap();
    assert_eq!(s.rows[2].len, 2488);
    assert!(s.notes[0].contains("the file ends after 2,488 of 3,584 bytes"), "{:?}", s.notes);
    // 0.2: descriptors 4 bytes apart (the second one is read).
    let mut b = v0(2);
    b[0x84..0x88].copy_from_slice(&[0x00, 0xC0, 1, 7]);
    b.extend(vec![0x22; 10]);
    let s = Spg::parse(b).unwrap();
    assert_eq!(s.rows.len(), 4);
    assert_eq!((s.rows[3].addr, s.rows[3].page, s.rows[3].len), (Some(0xC000), Some(7), 10));
}

#[test]
fn no_panic_on_any_bytes() {
    let mut seed = 4242u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        seed >> 8
    };
    let bases = [sample(), v0(0), v0(2)];
    for k in 0..900 {
        let mut b = bases[k % 3].clone();
        for _ in 0..40 {
            let i = 0x2C + rnd() as usize % (b.len() - 0x2C);
            b[i] = rnd() as u8;
        }
        let len = rnd() as usize % (b.len() + 1);
        b.truncate(len.max(0x2D));
        if let Ok(s) = Spg::parse(b.clone()) {
            let _ = s.header_lines();
            let _ = s.label();
            for i in 0..s.rows.len() + 1 {
                let _ = s.data(i);
                let _ = s.raw(i);
                let _ = s.row_lines(i);
                if let Some(p) = s.part(i) {
                    let _ = p.to_zx(0x6000);
                }
            }
        }
        let _ = Image::from_bytes(b.clone(), "spg");
        let _ = catalog::catalog(&b, "spg");
    }
}

#[test]
fn opens_as_read_only_image() {
    let b = sample();
    // By signature, whatever the extension.
    let mut img = Image::from_bytes(b.clone(), "bin").unwrap();
    assert!(matches!(img, Image::Spg(_)));
    let e = img.entries();
    let rows: Vec<&str> = e.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(rows, ["header", "block 0", "block 1", "block 2", "block 3"]);
    assert_eq!((e[2].length, e[2].cols.clone()), (257, ["00".to_string(), "#C000".to_string(), "MLZ".to_string()]));
    assert_eq!(e[0].cols, [String::new(), String::new(), String::new()]);
    assert_eq!(img.to_bytes(), b);
    let cfg = CopyCfg::default();
    assert!(matches!(img.delete(&[1], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(1, b"x", None), Err(Error::ReadOnly)));
    let f = zxsn_core::ZxFile { name: b"x".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(img.accept(Transfer::Zx(f), &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[]), Err(Error::ReadOnly)));
    // To the PC: the data, unpacked, under a name with the page and address.
    for raw in [false, true] {
        let t = img.load_transfer(2, &cfg).unwrap();
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap(), ("block001_p00_c000.bin".to_string(), vec![7u8; 257]));
        let t = img.load_transfer(0, &cfg).unwrap();
        assert_eq!(export_bytes(&t, raw, &cfg).unwrap().unwrap(), ("header.bin".to_string(), b[..1024].to_vec()));
    }
}

#[test]
fn copies_into_spectrum_images_as_code() {
    let img = Image::from_bytes(sample(), "spg").unwrap();
    let cfg = CopyCfg::default();
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    for (idx, start, name, len) in
        [(1, 0x5A00u16, b"block000", 1024u16), (2, 0xC000, b"block001", 257), (3, 0x8400, b"block002", 513)]
    {
        let t = img.load_transfer_to(idx, &scl, &cfg).unwrap();
        let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
        assert_eq!((f.typ, f.start, f.name8(), f.length), (b'C', start, *name, len));
    }
    let t = img.load_transfer_to(0, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.start, f.length, f.name8()), (cfg.hobeta_start_addr, 1024, *b"header  "));
}

#[test]
fn catalog_of_an_spg_file() {
    let b = sample();
    let (lines, header) = catalog::catalog_parts(&b, "spg").unwrap();
    let text = lines.join("\n");
    assert!(text.starts_with("TS-Config program (SPG 1.0)"), "{text}");
    assert!(lines[header - 1].contains("Pack"), "{text}");
    assert!(lines[header..].iter().any(|l| l.starts_with("block 1   00 #C000       257 MLZ")), "{text}");
    assert!(catalog::may_be_image(&b, "bin"));
    assert!(spg::is_spg(&b));
    assert!(!spg::is_spg(b"SpectrumProg"));
}

/// Real files: `ZXSN_SOFT` = the zxart folder (holding `TS-Config`). Every
/// `.spg` (also inside `.zip`; copied to a temporary folder first) is parsed
/// and every row read; prints how many parsed, with notes, failed, the
/// versions, packings and blocks that did not unpack.
#[test]
#[ignore]
fn sample_zxart_spg() {
    let Some(root) = std::env::var_os("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    let dir = std::path::Path::new(&root).join("TS-Config");
    let mut files = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if p.is_dir() {
                stack.push(p);
            } else if ext == "spg" || ext == "zip" {
                files.push(p);
            }
        }
    }
    files.sort();
    let tmp = tempfile::tempdir().unwrap();
    let mut items: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{i}.bin"));
        std::fs::copy(p, &copy).unwrap();
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
            let Ok(z) = zxsn_core::zip::ZipArchive::open(&copy) else { continue };
            for k in 0..z.entries.len() {
                let name = z.entries[k].name.clone();
                if name.to_ascii_lowercase().ends_with(".spg") {
                    if let Ok(d) = z.read_entry(k) {
                        items.push((format!("{}::{name}", p.display()), d));
                    }
                }
            }
        } else {
            items.push((p.display().to_string(), std::fs::read(&copy).unwrap()));
        }
    }
    let mut versions = std::collections::BTreeMap::<String, usize>::new();
    let mut packs = std::collections::BTreeMap::<&str, usize>::new();
    let (mut ok, mut noted, mut failed, mut blocks, mut bad, mut extra, mut over) = (0, 0, 0, 0, 0, 0, 0);
    let mut to_end = 0;
    let mut odd = Vec::new();
    for (name, bytes) in &items {
        match Spg::parse(bytes.clone()) {
            Ok(s) => {
                ok += 1;
                *versions.entry(s.header.version_text()).or_default() += 1;
                for (k, r) in s.rows.iter().enumerate() {
                    let d = s.data(k).unwrap();
                    assert_eq!(s.raw(k).unwrap().len(), r.len);
                    if let RowKind::Block(_) = r.kind {
                        blocks += 1;
                        *packs.entry(r.pack.label()).or_default() += 1;
                        if r.error.is_some() {
                            bad += 1;
                        }
                        if r.pack != Pack::None && r.is_unpacked() && d.len() > 16384 {
                            over += 1;
                        }
                        if r.is_unpacked() && usize::from(r.addr.unwrap() & 0x3FFF) + d.len() == 16384 {
                            to_end += 1;
                        }
                    }
                    if r.kind == RowKind::Extra {
                        extra += 1;
                    }
                    let _ = s.row_lines(k);
                    let _ = s.part(k).unwrap();
                }
                let _ = s.header_lines();
                if !s.notes.is_empty() {
                    noted += 1;
                    odd.push(format!("{name}: {}", s.notes.join("; ")));
                }
                assert!(matches!(Image::from_bytes(bytes.clone(), "spg"), Ok(Image::Spg(_))));
                assert!(catalog::catalog(bytes, "spg").is_some());
            }
            Err(e) => {
                failed += 1;
                odd.push(format!("FAILED {name}: {e}"));
            }
        }
    }
    for o in &odd {
        eprintln!("{o}");
    }
    eprintln!("spg files: {}, parsed {ok} (with notes {noted}), failed {failed}", items.len());
    eprintln!("versions: {versions:?}");
    eprintln!("blocks: {blocks}, packing {packs:?}, not unpacked {bad}, past 16K {over}, extra data in {extra}");
    eprintln!("unpacked blocks that end at the end of their page: {to_end}");
}

#[test]
fn odd_blocks_go_out_safely() {
    let cfg = CopyCfg::default();
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    // An unpacked block at #FE00 of 1024 bytes runs past its page and past
    // #FFFF: noted, and its CODE goes at the usual start.
    let b = v1(&[(0x1F, 3, 0, vec![1; 1024])], None, &[]);
    let s = Spg::parse(b.clone()).unwrap();
    assert!(s.notes.iter().any(|n| n == "block 0 runs past the end of page #03 by 512 bytes"), "{:?}", s.notes);
    let img = Image::from_bytes(b, "spg").unwrap();
    let t = img.load_transfer_to(1, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.start, f.length), (cfg.hobeta_start_addr, 1024));
    // A block that does not unpack (or packing 3) is not code at its address.
    for pack in [1, 3] {
        let img = Image::from_bytes(v1(&[(0, 0, pack, vec![1, 0])], None, &[]), "spg").unwrap();
        let t = img.load_transfer_to(1, &scl, &cfg).unwrap();
        let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
        assert_eq!((f.start, f.length), (cfg.hobeta_start_addr, 512), "packing {pack}");
    }
    // SPG 1.1 with a picture: a note.
    let mut b = sample();
    b[0x2C] = 0x11;
    b[0x3F] = 1;
    let s = Spg::parse(b).unwrap();
    assert!(s.notes.iter().any(|n| n.starts_with("SPG 1.1 with a picture")), "{:?}", s.notes);
    assert!(s.header_lines().iter().any(|l| l.starts_with("Picture:       on")));
}
