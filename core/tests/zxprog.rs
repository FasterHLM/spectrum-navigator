//! ZX81 `.p` and ZX80 `.o` programs as read-only images: rows, listings,
//! summary, copies, damaged files.

use zxsn_core::copy::{export_bytes, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::transfer::Transfer;
use zxsn_core::zxprog::Machine;
use zxsn_core::{zx80, zx81, Error};

fn names(img: &Image) -> Vec<String> {
    img.entries().iter().map(|e| e.name.clone()).collect()
}

/// A ZX81 `.p`: `10 PRINT "A"`, `20 GOTO 10` (NXTLIN at line 20), a display
/// with `HI` on its first line, one variable.
fn p81() -> Vec<u8> {
    let line10 = [0x00, 0x0A, 0x05, 0x00, 0xF5, 0x0B, 0x26, 0x0B, 0x76];
    let line20 = [0x00, 0x14, 0x0A, 0x00, 0xEC, 0x1D, 0x1C, 0x7E, 0x84, 0x20, 0, 0, 0, 0x76];
    let mut prog = line10.to_vec();
    let l20 = 0x407D + prog.len() as u16;
    prog.extend(line20);
    let d_file = 0x407D + prog.len() as u16;
    let mut display = vec![0x76, 0x2D, 0x2E, 0x76];
    display.extend([0x76; 23]);
    let vars = d_file + display.len() as u16;
    let variables = [0x80u8];
    let e_line = vars + variables.len() as u16;
    let mut sys = vec![0u8; 116];
    sys[3..5].copy_from_slice(&d_file.to_le_bytes());
    sys[7..9].copy_from_slice(&vars.to_le_bytes());
    sys[11..13].copy_from_slice(&e_line.to_le_bytes());
    sys[32..34].copy_from_slice(&l20.to_le_bytes());
    [sys, prog, display, variables.to_vec()].concat()
}

/// A ZX80 `.o`: `10 PRINT "A"`, `20 GO TO 10`.
fn o80() -> Vec<u8> {
    let prog = [0x00, 0x0A, 0xF4, 0x01, 0x26, 0x01, 0x76, 0x00, 0x14, 0xEC, 0x1D, 0x1C, 0x76];
    let vars = 0x4028 + prog.len() as u16;
    let e_line = vars + 1;
    let mut sys = vec![0u8; 40];
    sys[8..10].copy_from_slice(&vars.to_le_bytes());
    sys[10..12].copy_from_slice(&e_line.to_le_bytes());
    [sys, prog.to_vec(), vec![0x80]].concat()
}

#[test]
fn zx81_rows_listing_and_summary() {
    let b = p81();
    let img = Image::from_bytes(b.clone(), "p").unwrap();
    assert_eq!(names(&img), ["system variables", "program", "display", "variables"]);
    let Image::Prog(p) = &img else { panic!() };
    let prog_len = 9 + 14;
    let lens: Vec<usize> = p.rows.iter().map(|r| r.len).collect();
    assert_eq!(lens, [116, prog_len, 27, 1]);
    assert_eq!(p.label(), format!("ZX81 program, {} bytes: BASIC 23, display 27, variables 1, autostart line 20", b.len()));
    assert_eq!(p.header_lines()[0], format!("{}, read-only", p.label()));
    let (lines, _) = zx81::Program::parse(&b).unwrap().view_lines();
    assert!(lines.contains(&"  10 PRINT \"A\"".to_string()) && lines.contains(&"  20 GOTO 10".to_string()), "{lines:?}");
    assert_eq!(p.row_lines(2).unwrap()[0], "HI");
    let sv = p.row_lines(0).unwrap().join("\n");
    assert!(sv.contains("D_FILE") && sv.contains("16396") && sv.contains("E_LINE") && sv.contains("NXTLIN"), "{sv}");
    assert!(p.row_lines(1).is_none());
    // The same through the catalog.
    let (cat, _) = zxsn_core::catalog::catalog_parts(&b, "p").unwrap();
    assert!(cat.join("\n").contains("autostart line 20, read-only"), "{cat:?}");
    assert!(zxsn_core::catalog::may_be_image(&b, "p"));
}

#[test]
fn zx81_copies() {
    let b = p81();
    let mut img = Image::from_bytes(b.clone(), "p").unwrap();
    let cfg = CopyCfg::default();
    for (idx, want) in [(0, "sysvars.bin"), (1, "program.bin"), (2, "display.bin"), (3, "variables.bin")] {
        let t = img.load_transfer(idx, &cfg).unwrap();
        assert_eq!(export_bytes(&t, false, &cfg).unwrap().unwrap().0, want);
    }
    let t = img.load_transfer(1, &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap().unwrap().1, b[116..139]);
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    let t = img.load_transfer_to(1, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.typ, f.start, f.length), (b'C', 16393, b.len() as u16));
    assert_eq!(&f.body[..b.len()], &b[..]);
    let t = img.load_transfer_to(2, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.start, f.length), (0x407D + 23, 27));
    // Read only.
    assert!(matches!(img.delete(&[1], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(1, b"x", None), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[]), Err(Error::ReadOnly)));
}

#[test]
fn zx80_rows_listing_and_summary() {
    let b = o80();
    let img = Image::from_bytes(b.clone(), "o").unwrap();
    assert_eq!(names(&img), ["system variables", "program", "variables"]);
    let Image::Prog(p) = &img else { panic!() };
    assert_eq!(p.rows.iter().map(|r| r.len).collect::<Vec<_>>(), [40, 13, 1]);
    assert_eq!(p.label(), format!("ZX80 program, {} bytes: BASIC 13, variables 1", b.len()));
    assert_eq!(zx80::listing(p.prog()), ["  10 PRINT \"A\"", "  20 GO TO 10"]);
    let (lines, n) = zx80::Program::parse(&b).unwrap().view_lines();
    assert_eq!(&lines[n..], ["  10 PRINT \"A\"", "  20 GO TO 10"]);
    let sv = p.row_lines(0).unwrap().join("\n");
    assert!(sv.contains("VARS") && sv.contains("CH_ADD") && sv.contains("S_POSN"), "{sv}");
    // The ZX80 whole file goes as CODE at 16384.
    let cfg = CopyCfg::default();
    let scl = Image::Scl(zxsn_core::scl::Scl::new());
    let t = img.load_transfer_to(1, &scl, &cfg).unwrap();
    let Some(Transfer::Zx(f)) = scl.accept(t, &cfg).unwrap() else { panic!() };
    assert_eq!((f.start, f.length), (16384, b.len() as u16));
    let t = img.load_transfer(1, &cfg).unwrap();
    assert_eq!(export_bytes(&t, true, &cfg).unwrap().unwrap().1, b[40..53]);
}

#[test]
fn zx80_keywords_and_characters() {
    // 1 LET A=B+1 AND NOT C THEN REM, then graphics and an inverse letter
    let line = [0, 1, 0xF0, 0x26, 0x16, 0x27, 0x13, 0x1D, 0xE0, 0xDB, 0x28, 0xD5, 0xFE, 0x02, 0x80, 0xA6, 0x76];
    assert_eq!(zx80::listing(&line), ["   1 LET A=B+1 AND NOT C THEN REM ▌█A"]);
    // a line without its NEWLINE ends the listing
    assert_eq!(zx80::listing(&[0, 1, 0xFE, 0x26]), [zx80::END_MARKER]);
}

#[test]
fn z81_snapshot_and_other_extensions() {
    let b = p81();
    let mut z = String::from("[MEMORY]\nMEMRANGE 4009 BFFF\n");
    for c in &b {
        z.push_str(&format!("{c:02X} "));
    }
    z.push('\n');
    let img = Image::from_bytes(z.into_bytes(), "z81").unwrap();
    let Image::Prog(p) = &img else { panic!() };
    assert_eq!(p.rows.len(), 4);
    assert!(p.header_lines().iter().any(|l| l.contains(".z81")));
    // ZX80 under .80, a ZX81 file under .o still opens as a ZX81 program.
    assert!(matches!(Image::from_bytes(o80(), "80").unwrap(), Image::Prog(p) if p.machine == Machine::Zx80));
    assert!(matches!(Image::from_bytes(p81(), "o").unwrap(), Image::Prog(p) if p.machine == Machine::Zx81));
}

#[test]
fn damaged_files_are_errors() {
    for ext in ["p", "o", "z81", "80", "81"] {
        for b in [vec![], vec![0; 10], vec![0; 200], vec![0xFF; 300]] {
            assert!(Image::from_bytes(b, ext).is_err());
        }
    }
    let mut seed = 0x1234_5678u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for (b, ext) in [(p81(), "p"), (o80(), "o")] {
        for cut in 0..b.len() {
            let _ = Image::from_bytes(b[..cut].to_vec(), ext);
        }
        for _ in 0..500 {
            let mut x = b.clone();
            for _ in 0..3 {
                let i = rnd() as usize % x.len();
                x[i] = rnd() as u8;
            }
            if let Ok(Image::Prog(p)) = Image::from_bytes(x, ext) {
                for i in 0..p.rows.len() {
                    let _ = p.part(i);
                    let _ = p.row_lines(i);
                }
                let _ = p.label();
                let _ = zx80::listing(p.prog());
            }
        }
    }
}

#[test]
fn zx81_code_in_the_variables_opens_as_memory() {
    let mut b = p81();
    b[3] = 0x14;
    b[4] = 0xEC; // D_FILE overwritten by a 1K game's code
    let img = Image::from_bytes(b.clone(), "p").unwrap();
    assert_eq!(names(&img), ["system variables", "memory"]);
    let Image::Prog(p) = &img else { panic!() };
    assert_eq!(p.label(), format!("ZX81 program, {} bytes: non-standard system variables", b.len()));
    assert_eq!(p.data(1).unwrap(), b[116..]);
    // E_LINE not at the end: no program
    b.push(0);
    assert!(Image::from_bytes(b, "p").is_err());
}

#[test]
fn zx80_listing_codes_without_glyph_are_not_question_marks() {
    // line 10: REM, then machine code 0x40, 0xC0, 0xD2, a real `?` (0x0F), a keyword
    let prog = [0, 10, 0xFE, 0x40, 0xC0, 0xD2, 0x0F, 0xF4, 0x76];
    let l = zxsn_core::zx80::listing(&prog);
    assert_eq!(l, vec!["  10 REM ···?PRINT".to_string()], "{l:?}");
}
