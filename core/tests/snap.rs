//! Memory snapshots `.z80`, `.sna`, `.szx`: pages, screen, registers, the
//! summary, the read-only image and its copies. Synthetic files of each kind.

use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::Write;
use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::snap::{Format, Snap};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

/// A RAM bank filled with `fill`, its second byte marked.
fn bank(fill: u8) -> Vec<u8> {
    let mut v = vec![fill; 16384];
    v[1] = 0xAA;
    v
}

fn names(img: &Image) -> Vec<String> {
    img.entries().iter().map(|e| e.name.clone()).collect()
}

/// A 27-byte SNA header: I=#3F, HL'=#1111, HL=#9999, border 1, IM 1, interrupts on.
fn sna_header(sp: u16) -> Vec<u8> {
    let mut h = vec![0u8; 27];
    h[0] = 0x3F;
    h[1..3].copy_from_slice(&0x1111u16.to_le_bytes());
    h[9..11].copy_from_slice(&0x9999u16.to_le_bytes());
    h[19] = 4;
    h[20] = 0x55;
    h[21..23].copy_from_slice(&0x0144u16.to_le_bytes());
    h[23..25].copy_from_slice(&sp.to_le_bytes());
    h[25] = 1;
    h[26] = 1;
    h
}

fn sna48() -> Vec<u8> {
    let mut b = sna_header(0x5FFD);
    let mut ram = Vec::new();
    for f in [5u8, 2, 0] {
        ram.extend(bank(f));
    }
    // The stack at #5FFD: PC #8000.
    ram[0x5FFD - 0x4000..0x5FFF - 0x4000].copy_from_slice(&0x8000u16.to_le_bytes());
    b.extend(ram);
    b
}

fn sna128(paged: u8) -> Vec<u8> {
    let mut b = sna_header(0x5FFF);
    for f in [5u8, 2, paged] {
        b.extend(bank(f));
    }
    b.extend(0x8000u16.to_le_bytes());
    b.push(paged | 0x10);
    b.push(0);
    for n in [0u8, 1, 3, 4, 6, 7] {
        if n != paged {
            b.extend(bank(n));
        }
    }
    b
}

/// Z80 RLE of `data`: runs of 5 or more (and of ED) as `ED ED n b`.
fn rle(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        let mut n = 1;
        while i + n < data.len() && data[i + n] == b && n < 255 {
            n += 1;
        }
        if n >= 5 || (b == 0xED && n >= 2) {
            out.extend([0xED, 0xED, n as u8, b]);
            i += n;
        } else {
            out.push(b);
            i += 1;
            // A single ED is followed by its next byte as it is.
            if b == 0xED && i < data.len() {
                out.push(data[i]);
                i += 1;
            }
        }
    }
    out
}

fn z80_header(pc: u16, border: u8, compressed: bool) -> Vec<u8> {
    let mut h = vec![0u8; 30];
    h[0] = 0x12;
    h[1] = 0x44;
    h[2..4].copy_from_slice(&0x2233u16.to_le_bytes());
    h[6..8].copy_from_slice(&pc.to_le_bytes());
    h[8..10].copy_from_slice(&0x5FFFu16.to_le_bytes());
    h[10] = 0x3F;
    h[11] = 0x25;
    h[12] = (border << 1) | 1 | if compressed { 0x20 } else { 0 };
    h[27] = 1;
    h[28] = 1;
    h[29] = 1;
    h
}

fn z80_v1() -> Vec<u8> {
    let mut b = z80_header(0x8000, 1, true);
    let mut mem = Vec::new();
    for f in [5u8, 2, 0] {
        mem.extend(bank(f));
    }
    b.extend(rle(&mem));
    b.extend([0, 0xED, 0xED, 0]);
    b
}

fn z80_v3_128() -> Vec<u8> {
    let mut b = z80_header(0, 1, false);
    b.extend(54u16.to_le_bytes());
    let mut ext = vec![0u8; 54];
    ext[0..2].copy_from_slice(&0x8000u16.to_le_bytes());
    ext[2] = 4; // 128K (v3)
    ext[3] = 0x13; // 7FFD: page 3, ROM 1
    b.extend(ext);
    for n in 0u8..8 {
        let data = bank(n + 1);
        if n % 2 == 0 {
            let r = rle(&data);
            b.extend((r.len() as u16).to_le_bytes());
            b.push(n + 3);
            b.extend(r);
        } else {
            b.extend(0xFFFFu16.to_le_bytes());
            b.push(n + 3);
            b.extend(data);
        }
    }
    b
}

fn szx(compressed: bool) -> Vec<u8> {
    let mut b = b"ZXST".to_vec();
    b.extend([1, 5, 2, 0]); // 128K
    let mut z = vec![0u8; 37];
    z[0..2].copy_from_slice(&0x0044u16.to_le_bytes());
    z[20..22].copy_from_slice(&0x5FFFu16.to_le_bytes());
    z[22..24].copy_from_slice(&0x8000u16.to_le_bytes());
    z[26] = 1;
    z[27] = 1;
    z[28] = 2;
    b.extend(b"Z80R");
    b.extend(37u32.to_le_bytes());
    b.extend(z);
    b.extend(b"SPCR");
    b.extend(8u32.to_le_bytes());
    b.extend([2, 0x12, 0, 0, 0, 0, 0, 0]);
    b.extend(b"KEYB");
    b.extend(5u32.to_le_bytes());
    b.extend([0; 5]);
    for n in [5u8, 2, 0] {
        let data = bank(n + 10);
        let (flags, body) = if compressed {
            let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
            e.write_all(&data).unwrap();
            (1u16, e.finish().unwrap())
        } else {
            (0, data)
        };
        b.extend(b"RAMP");
        b.extend((body.len() as u32 + 3).to_le_bytes());
        b.extend(flags.to_le_bytes());
        b.push(n);
        b.extend(body);
    }
    b
}

#[test]
fn sna48_rows_screen_registers() {
    let b = sna48();
    let img = Image::from_bytes(b.clone(), "sna").unwrap();
    assert!(matches!(img, Image::Snap(_)));
    assert_eq!(names(&img), ["registers", "screen", "page 5 (#4000)", "page 2 (#8000)", "page 0 (#C000)"]);
    let Image::Snap(s) = &img else { unreachable!() };
    assert_eq!((s.format, s.regs.pc, s.regs.sp, s.border), (Format::Sna, Some(0x8000), 0x5FFD, 1), "SP as the header has it");
    assert_eq!(s.data(1).unwrap(), bank(5)[..6912]);
    assert_eq!(s.data(2).unwrap().len(), 16384);
    assert_eq!(s.data(3).unwrap()[5], 2);
    let e = img.entries();
    assert_eq!((e[1].length, e[1].cols[0].as_str()), (6912, "#4000"));
    assert_eq!(e[4].cols[0], "#C000");
    assert_eq!(s.label(), "SNA snapshot, 48K, PC #8000, SP #5FFD, border 1");
    let text = String::from_utf8(s.data(0).unwrap()).unwrap();
    for want in ["PC  #8000", "AF  #0144", "HL' #1111", "HL  #9999", "IM  1", "IFF1 1", "Border 1"] {
        assert!(text.contains(want), "{want} in\n{text}");
    }
    assert_eq!(img.to_bytes(), b);
}

#[test]
fn sna128_keeps_the_paged_bank() {
    for paged in [0u8, 3, 5] {
        let img = Image::from_bytes(sna128(paged), "sna").unwrap();
        let Image::Snap(s) = &img else { panic!() };
        assert_eq!(s.paged(), paged);
        assert_eq!(s.rows.len(), 2 + 8);
        for n in 0..8u8 {
            assert_eq!(s.page(n).unwrap()[5], n, "bank {n} with {paged} paged");
        }
        assert!(s.label().ends_with(&format!("128K, PC #8000, SP #5FFF, border 1, page {paged} at #C000")), "{}", s.label());
    }
    let img = Image::from_bytes(sna128(3), "sna").unwrap();
    assert!(names(&img).contains(&"page 3 (#C000)".to_string()));
    assert!(names(&img).contains(&"page 1".to_string()));
    // The 131103-byte layout (paged bank 0) and the 147487-byte one (paged bank 5).
    assert_eq!(sna128(0).len(), 131103);
    assert_eq!(sna128(5).len(), 147487);
}

#[test]
fn shadow_screen_is_bank_7() {
    let mut b = sna128(0);
    let at = 27 + 3 * 16384 + 2;
    b[at] |= 8;
    let img = Image::from_bytes(b, "sna").unwrap();
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!(s.data(1).unwrap(), bank(7)[..6912]);
}

#[test]
fn z80_v1_compressed() {
    let img = Image::from_bytes(z80_v1(), "z80").unwrap();
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!(names(&img), ["registers", "screen", "page 5 (#4000)", "page 2 (#8000)", "page 0 (#C000)"]);
    assert_eq!(s.page(5).unwrap(), bank(5));
    assert_eq!(s.page(2).unwrap(), bank(2));
    assert_eq!(s.page(0).unwrap(), bank(0));
    assert_eq!((s.regs.af, s.regs.bc, s.regs.r, s.regs.im, s.border), (0x1244, 0x2233, 0xA5, 1, 1));
    assert_eq!(s.label(), "Z80 snapshot v1, 48K, PC #8000, SP #5FFF, border 1");
}

#[test]
fn z80_v1_uncompressed_and_cut() {
    let mut b = z80_header(0x8000, 2, false);
    for f in [5u8, 2, 0] {
        b.extend(bank(f));
    }
    assert!(matches!(Image::from_bytes(b.clone(), "z80"), Ok(Image::Snap(_))));
    b.truncate(b.len() - 1);
    assert!(Image::from_bytes(b, "z80").is_err());
}

#[test]
fn z80_v3_128k() {
    let img = Image::from_bytes(z80_v3_128(), "z80").unwrap();
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!((s.version.as_str(), s.machine.as_str(), s.paged()), ("v3", "128K", 3));
    for n in 0..8u8 {
        assert_eq!(s.page(n).unwrap(), bank(n + 1), "bank {n}");
    }
    assert_eq!(s.regs.pc, Some(0x8000));
    assert_eq!(s.label(), "Z80 snapshot v3, 128K, PC #8000, SP #5FFF, border 1, page 3 at #C000");
    assert_eq!(names(&img)[5], "page 3 (#C000)");
}

#[test]
fn z80_v3_modified_hardware() {
    let mut b = z80_header(0, 0, false);
    b.extend(55u16.to_le_bytes());
    let mut ext = vec![0u8; 55];
    ext[0..2].copy_from_slice(&0x6000u16.to_le_bytes());
    ext[5] = 0x80; // modify hardware: a 48K is a 16K
    b.extend(ext);
    let r = rle(&bank(9));
    b.extend((r.len() as u16).to_le_bytes());
    b.push(8);
    b.extend(r);
    let img = Image::from_bytes(b, "z80").unwrap();
    assert_eq!(names(&img), ["registers", "screen", "page 5 (#4000)"]);
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!(s.machine, "16K");
    assert_eq!(s.page(5).unwrap(), bank(9));
}

#[test]
fn szx_with_compressed_pages() {
    for compressed in [true, false] {
        let img = Image::from_bytes(szx(compressed), "bin").unwrap();
        let Image::Snap(s) = &img else { panic!() };
        assert_eq!((s.format, s.machine.as_str(), s.version.as_str()), (Format::Szx, "128K", "v1.5"));
        assert_eq!((s.regs.pc, s.regs.sp, s.border, s.paged()), (Some(0x8000), 0x5FFF, 2, 2));
        assert_eq!(s.regs.im, 2);
        assert_eq!(names(&img), ["registers", "screen", "page 0", "page 2 (#C000)", "page 5"]);
        assert_eq!(s.page(0).unwrap(), bank(10));
        assert_eq!(s.page(5).unwrap(), bank(15));
        assert!(s.notes.iter().any(|n| n.contains("KEYB")));
        assert_eq!(s.label(), "SZX snapshot v1.5, 128K, PC #8000, SP #5FFF, border 2, page 2 at #C000");
    }
}

/// `szx(false)` as machine `id` with SPCR byte 2 = 0x15 and a CRTR whose custom data
/// is `custom` (none when empty).
fn szx_as(id: u8, custom: &[u8]) -> Vec<u8> {
    let mut b = szx(false);
    b[6] = id;
    let spcr = 8 + 8 + 37;
    assert_eq!(&b[spcr..spcr + 4], b"SPCR");
    b[spcr + 8 + 2] = 0x15;
    if !custom.is_empty() {
        let mut c = b"CRTR".to_vec();
        c.extend((36 + custom.len() as u32).to_le_bytes());
        c.extend([b'x'; 32]);
        c.extend([1, 0, 2, 0]);
        c.extend(custom);
        b.splice(8..8, c);
    }
    b
}

fn reg_text(b: Vec<u8>) -> (zxsn_core::snap::Snap, String) {
    let Image::Snap(s) = Image::from_bytes(b, "szx").unwrap() else { panic!() };
    let t = String::from_utf8_lossy(&s.reg_text()).into_owned();
    (s, t)
}

#[test]
fn szx_old_libspectrum_swaps_a_and_f() {
    // Z80R holds AF = 0x0044 (F = 0x44, A = 0).
    for (custom, af) in [
        (&b"libspectrum: 0.5.0\0"[..], 0x4400),
        (b"fuse 0.10 libspectrum: 0.4.2", 0x4400),
        // Fuse reads three numbers only, so 0.5.0.1 counts as 0.5.0.
        (b"libspectrum: 0.5.0.1", 0x4400),
        (b"libspectrum: 0.5.1", 0x0044),
        (b"libspectrum: 1.4.4", 0x0044),
        (b"libspectrum: x", 0x0044),
        (b"", 0x0044),
    ] {
        let (s, _) = reg_text(szx_as(2, custom));
        assert_eq!(s.regs.af, af, "{}", String::from_utf8_lossy(custom));
    }
}

#[test]
fn szx_spcr_byte_2_by_machine() {
    for (id, p1ffd, peff7) in [(2, None, None), (5, Some(0x15), None), (10, Some(0x15), None), (14, None, Some(0x15)), (1, None, None)] {
        let (s, t) = reg_text(szx_as(id, b""));
        assert_eq!((s.p1ffd, s.peff7), (p1ffd, peff7), "machine {id}");
        assert_eq!(t.contains("1FFD  #15"), p1ffd.is_some(), "machine {id}");
        assert_eq!(t.contains("EFF7  #15"), peff7.is_some(), "machine {id}");
    }
}

#[test]
fn szx_page_that_unpacks_too_long_is_refused() {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
    e.write_all(&vec![7u8; 20000]).unwrap();
    let body = e.finish().unwrap();
    let mut b = szx(false);
    b.extend(b"RAMP");
    b.extend((body.len() as u32 + 3).to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.push(1);
    b.extend(body);
    assert!(Image::from_bytes(b, "szx").is_err());
}

#[test]
fn read_only_and_copies() {
    let mut img = Image::from_bytes(sna48(), "sna").unwrap();
    let cfg = CopyCfg::default();
    assert!(matches!(img.delete(&[1], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(1, b"x", None), Err(Error::ReadOnly)));
    let f = zxsn_core::ZxFile { name: b"x".to_vec(), typ: b'C', start: 0, length: 1, sectors: 1, line: None, body: vec![0; 256] };
    assert!(matches!(img.save(&f), Err(Error::ReadOnly)));
    assert!(matches!(img.accept(Transfer::Zx(f), &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[]), Err(Error::ReadOnly)));
    assert!(img.set_label(*b"label      ").is_err());
    for (idx, want) in
        [(0, "registers.txt"), (1, "screen.scr"), (2, "page5_4000.bin"), (3, "page2_8000.bin"), (4, "page0_c000.bin")]
    {
        let t = img.load_transfer(idx, &cfg).unwrap();
        let (name, _) = export_bytes(&t, false, &cfg).unwrap().unwrap();
        assert_eq!(name, want);
    }
    let t = img.load_transfer(1, &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap().unwrap().1, bank(5)[..6912]);
    // Into Spectrum images: CODE at the address (the screen 6912 bytes, a page 16384).
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    for (idx, start, name, len) in
        [(1, 0x4000u16, b"screen  ", 6912u16), (3, 0x8000, b"page2   ", 16384), (4, 0xC000, b"page0   ", 16384)]
    {
        let t = img.load_transfer_to(idx, &scl, &cfg).unwrap();
        let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
        assert_eq!((f.typ, f.start, f.name8(), f.length), (b'C', start, *name, len));
    }
    // A 128K page that is not at #C000 goes there anyway.
    let img = Image::from_bytes(sna128(3), "sna").unwrap();
    let idx = names(&img).iter().position(|n| n == "page 1").unwrap();
    let t = img.load_transfer_to(idx, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!(f.start, 0xC000);
    assert_eq!(f.name8(), *b"page1   ");
}

#[test]
fn catalog_info_and_summary() {
    let b = z80_v3_128();
    let (lines, header) = zxsn_core::catalog::catalog_parts(&b, "z80").unwrap();
    let all = lines.join("\n");
    assert!(all.contains("Z80 snapshot v3, 128K, PC #8000, SP #5FFF, border 1, page 3 at #C000, read-only"), "{all}");
    assert!(all.contains("registers") && all.contains("page 7"), "{all}");
    assert!(header < lines.len());
    assert!(zxsn_core::catalog::may_be_image(&b[..64], "z80"));
    assert!(zxsn_core::catalog::may_be_image(b"ZXST", "bin"));
}

#[test]
fn damaged_files_never_panic() {
    let files: Vec<(Vec<u8>, &str)> =
        vec![(sna48(), "sna"), (sna128(3), "sna"), (z80_v1(), "z80"), (z80_v3_128(), "z80"), (szx(true), "szx")];
    let mut seed = 0x1234_5678u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for (b, ext) in files {
        for cut in (0..b.len()).step_by(997).chain([b.len() - 1, 1, 29, 30, 33, 34, 86]) {
            let _ = Image::from_bytes(b[..cut].to_vec(), ext);
        }
        for _ in 0..300 {
            let mut x = b.clone();
            for _ in 0..4 {
                let i = rnd() as usize % x.len().min(200);
                x[i] = rnd() as u8;
            }
            if let Ok(Image::Snap(s)) = Image::from_bytes(x, ext) {
                for i in 0..s.rows.len() {
                    let _ = s.part(i);
                }
                let _ = s.label();
            }
        }
    }
    assert!(Snap::parse(vec![0; 10], "z80").is_err());
    assert!(Snap::parse(vec![0; 100], "sna").is_err());
    assert!(Snap::parse(b"ZXST".to_vec(), "szx").is_err());
}

/// An SP file: 48K from #4000 (or `start`/`len` as asked), flags `flags`.
fn sp(start: u16, len: usize, flags: u16) -> Vec<u8> {
    let mut h = vec![0u8; 38];
    h[..2].copy_from_slice(b"SP");
    h[2..4].copy_from_slice(&(len as u16).to_le_bytes());
    h[4..6].copy_from_slice(&start.to_le_bytes());
    h[6..8].copy_from_slice(&0x1122u16.to_le_bytes()); // BC
    h[8..10].copy_from_slice(&0x3344u16.to_le_bytes()); // DE
    h[10..12].copy_from_slice(&0x5566u16.to_le_bytes()); // HL
    h[12] = 0x41; // F
    h[13] = 0x99; // A
    h[14..16].copy_from_slice(&0xAAAAu16.to_le_bytes()); // IX
    h[16..18].copy_from_slice(&0xBBBBu16.to_le_bytes()); // IY
    h[26] = 0x55; // R
    h[27] = 0x3F; // I
    h[28..30].copy_from_slice(&0x5FFFu16.to_le_bytes());
    h[30..32].copy_from_slice(&0x8000u16.to_le_bytes());
    h[34] = 5;
    h[36..38].copy_from_slice(&flags.to_le_bytes());
    h.extend((0..len).map(|i| (i % 251) as u8));
    h
}

#[test]
fn sp_registers_rows_and_copies() {
    let img = Image::from_bytes(sp(0x4000, 0xC000, 0x01 | 0x04 | 0x02), "sp").unwrap();
    assert_eq!(names(&img), ["registers", "screen", "page 5 (#4000)", "page 2 (#8000)", "page 0 (#C000)"]);
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!((s.format.name(), s.machine.as_str(), s.border), ("SP", "48K", 5));
    let r = &s.regs;
    assert_eq!((r.af, r.bc, r.de, r.hl, r.ix, r.iy), (0x9941, 0x1122, 0x3344, 0x5566, 0xAAAA, 0xBBBB));
    assert_eq!((r.sp, r.pc, r.i, r.r), (0x5FFF, Some(0x8000), 0x3F, 0x55));
    assert_eq!((r.iff1, r.iff2, r.im), (true, true, 2));
    // The memory goes where the start address says.
    assert_eq!(s.page(5).unwrap()[..3], [0, 1, 2]);
    assert_eq!(s.page(2).unwrap()[0], (0x4000 % 251) as u8);
    assert!(s.label().starts_with("SP snapshot, 48K, PC #8000"));
    // F5: the screen and a page, read only.
    let cfg = CopyCfg::default();
    let t = img.load_transfer(1, &cfg).unwrap();
    let (name, data) = export_bytes(&t, false, &cfg).unwrap().unwrap();
    assert_eq!((name.as_str(), data.len()), ("screen.scr", 6912));
    let mut img = img;
    assert!(matches!(img.delete(&[1], &cfg), Err(Error::ReadOnly)));
}

#[test]
fn sp_interrupt_modes_and_a_16k_dump() {
    for (flags, im) in [(0u16, 1u8), (0x02, 2), (0x08, 0), (0x0A, 0)] {
        let img = Image::from_bytes(sp(0x4000, 0x4000, flags), "sp").unwrap();
        let Image::Snap(s) = &img else { panic!() };
        assert_eq!((s.regs.im, s.machine.as_str()), (im, "16K"), "flags {flags}");
        assert!(!s.regs.iff1);
    }
    // A dump that starts higher leaves the rest zero.
    let img = Image::from_bytes(sp(0x8000, 0x4000, 0), "sp").unwrap();
    let Image::Snap(s) = &img else { panic!() };
    assert!(s.page(5).unwrap().iter().all(|&b| b == 0));
    assert_eq!(s.page(2).unwrap()[1], 1);
}

#[test]
fn sp_damaged_is_refused() {
    let good = sp(0x4000, 0xC000, 0);
    assert!(Snap::parse(good[..37].to_vec(), "sp").is_err());
    assert!(Snap::parse(good[..good.len() - 1].to_vec(), "sp").is_err());
    let mut over = good.clone();
    over[4..6].copy_from_slice(&0x8000u16.to_le_bytes());
    assert!(Snap::parse(over, "sp").is_err());
    let mut sig = good.clone();
    sig[0] = b'X';
    assert!(Snap::parse(sig, "sp").is_err());
    for cut in (0..good.len()).step_by(4099) {
        let _ = Snap::parse(good[..cut].to_vec(), "sp");
    }
}

/// A v3 48K Z80 followed by SLT data: levels 1 and 2 (packed), the loading screen, a poke entry.
fn slt() -> Vec<u8> {
    let mut b = z80_header(0, 2, false);
    b.extend(54u16.to_le_bytes());
    let mut ext = vec![0u8; 54];
    ext[0..2].copy_from_slice(&0x8000u16.to_le_bytes());
    ext[2] = 0; // 48K (v3)
    b.extend(ext);
    for (n, page) in [(8u8, 1u8), (4, 2), (5, 3)] {
        let r = rle(&bank(page));
        b.extend((r.len() as u16).to_le_bytes());
        b.push(n);
        b.extend(r);
    }
    let level1 = rle(&[7u8; 1000]);
    let level2: Vec<u8> = (0..300u32).map(|i| (i * 3) as u8).collect();
    let level2p = rle(&level2);
    let screen: Vec<u8> = (0..6912u32).map(|i| (i % 7) as u8).collect();
    let poke = vec![9u8, 8, 7];
    b.extend(b"\0\0\0SLT");
    let entries: [(u16, u16, &Vec<u8>); 4] = [(1, 0, &level1), (1, 1, &level2p), (3, 0, &screen), (5, 0, &poke)];
    for (t, l, d) in entries {
        b.extend(t.to_le_bytes());
        b.extend(l.to_le_bytes());
        b.extend((d.len() as u32).to_le_bytes());
    }
    b.extend([0u8; 8]);
    for (_, _, d) in entries {
        b.extend(d.iter());
    }
    b
}

#[test]
fn slt_levels_are_rows_and_copy_out() {
    let img = Image::from_bytes(slt(), "slt").unwrap();
    assert_eq!(
        names(&img),
        ["registers", "screen", "page 5 (#4000)", "page 2 (#8000)", "page 0 (#C000)", "level 0", "level 1", "slt screen", "slt pokes"]
    );
    let Image::Snap(s) = &img else { panic!() };
    assert_eq!(s.version, "v3 SLT");
    assert_eq!(s.data(5).unwrap(), vec![7u8; 1000]);
    assert_eq!(s.data(6).unwrap(), (0..300u32).map(|i| (i * 3) as u8).collect::<Vec<_>>());
    assert_eq!(s.data(7).unwrap().len(), 6912);
    // The ordinary pages are intact.
    assert_eq!(s.page(5).unwrap(), bank(1));
    let cfg = CopyCfg::default();
    let t = img.load_transfer(6, &cfg).unwrap();
    let (name, data) = export_bytes(&t, false, &cfg).unwrap().unwrap();
    assert_eq!((name.as_str(), data.len()), ("level1.bin", 300));
    let t = img.load_transfer(7, &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap().unwrap().0, "slt_screen.scr");
    // Also under the .z80 name; a Z80 without SLT data has none.
    assert!(matches!(Image::from_bytes(slt(), "z80"), Ok(Image::Snap(_))));
    assert_eq!(names(&Image::from_bytes(z80_v3_128(), "z80").unwrap()).len(), 10);
    let mut img = img;
    assert!(matches!(img.rename(5, b"x", None), Err(Error::ReadOnly)));
}

#[test]
fn slt_damaged_is_refused() {
    let good = slt();
    let at = good.windows(6).position(|w| w == b"\0\0\0SLT").unwrap();
    // The table cut, the data cut, an unknown type, a screen that is not 6912 bytes.
    assert!(Snap::parse(good[..at + 6 + 12].to_vec(), "slt").is_err());
    assert!(Snap::parse(good[..good.len() - 2].to_vec(), "slt").is_err());
    let mut unk = good.clone();
    unk[at + 6..at + 8].copy_from_slice(&9u16.to_le_bytes());
    assert!(Snap::parse(unk, "slt").is_err());
    let mut scr = good.clone();
    // Entry 3 (index 2): shrink its length to a packed stream that unpacks wrongly.
    let e = at + 6 + 16;
    scr[e + 4..e + 8].copy_from_slice(&100u32.to_le_bytes());
    assert!(Snap::parse(scr, "slt").is_err());
    for cut in (0..good.len()).step_by(997) {
        let _ = Snap::parse(good[..cut].to_vec(), "slt");
    }
}
