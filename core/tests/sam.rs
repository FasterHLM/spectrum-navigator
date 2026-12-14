//! SAM Coupé disks: an 819200-byte `.dsk` by content, `.sad` (plain and
//! gzip), Extended DSK holding an MGT-layout disk, SAM file types and
//! lengths, zip archives by content, and a sample run over real files.

use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;
use zxsn_core::catalog::{catalog, may_be_image};
use zxsn_core::copy::CopyCfg;
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::image::Image;
use zxsn_core::mgt::sam::{is_sad, Form, SAD_SIGNATURE};
use zxsn_core::mgt::{Mgt, MgtFile, IMAGE_LEN, TAIL_LEN};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::new_trd;
use zxsn_core::zip::is_zip_head;
use zxsn_core::Error;

const SAM_CODE: u8 = 19;
const SAM_BASIC: u8 = 16;

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u32).wrapping_mul(13).wrapping_add(seed as u32 ^ (i as u32 >> 7)) as u8).collect()
}

/// A SAM file as `Mgt::load` gives it: the 9-byte SAM header, then `body`;
/// directory bytes 236–241 (start page, offset, pages, length mod 16384) as
/// SAMDOS writes them, 242 no execution address.
fn sam_file(name: &[u8], typ: u8, body: Vec<u8>) -> MgtFile {
    let mut tail = [0u8; TAIL_LEN];
    let len = body.len();
    let m = ((len % 16384) as u16).to_le_bytes();
    let mut data = vec![typ, m[0], m[1], 0x00, 0x80, 0x00, 0x00, (len / 16384) as u8, 0x63];
    data.extend(body);
    tail[236 - 210] = 0x63;
    tail[237 - 210..239 - 210].copy_from_slice(&0x8000u16.to_le_bytes());
    tail[239 - 210] = (len / 16384) as u8;
    tail[240 - 210..242 - 210].copy_from_slice(&((len % 16384) as u16).to_le_bytes());
    tail[242 - 210] = 0xFF;
    MgtFile { name: name.to_vec(), typ, tail, data }
}

/// A SAM disk: `auto` (SAM BASIC, 300 bytes), `code` (SAM CODE, 20000
/// bytes: two pages' worth crosses a page), a +D CODE file.
fn sam_mgt() -> Mgt {
    let mut m = Mgt::blank();
    m.save(&sam_file(b"auto", SAM_BASIC, pattern(300, 1))).unwrap();
    m.save(&sam_file(b"code", SAM_CODE, pattern(20000, 2))).unwrap();
    m.save(&MgtFile::code(b"spec", 30000, pattern(1000, 3))).unwrap();
    m
}

/// MGT order (track-interleaved sides) → SAD (side 0 tracks 0–79, then side 1).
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

fn gzip(b: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

/// An Extended DSK of `cyls`×2 tracks of 10 512-byte sectors (IDs 1–10)
/// holding the MGT image `mgt` (tracks past 80 empty).
fn to_edsk(mgt: &[u8], cyls: u8) -> Vec<u8> {
    to_edsk_sides(mgt, cyls, 2)
}

fn to_edsk_sides(mgt: &[u8], cyls: u8, heads: u8) -> Vec<u8> {
    let mut raw = vec![0u8; 0x100];
    raw[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    raw[0x30] = cyls;
    raw[0x31] = heads;
    let mut body = Vec::new();
    for c in 0..cyls as usize {
        for h in 0..heads as usize {
            let mut t = vec![0u8; 0x100];
            t[..12].copy_from_slice(b"Track-Info\r\n");
            t[0x10] = c as u8;
            t[0x11] = h as u8;
            t[0x14] = 2;
            t[0x15] = 10;
            t[0x16] = 0x2A;
            t[0x17] = 0xE5;
            for s in 0..10usize {
                let e = 0x18 + s * 8;
                t[e] = c as u8;
                t[e + 1] = h as u8;
                t[e + 2] = s as u8 + 1;
                t[e + 3] = 2;
                t[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
            }
            let o = (c * 2 + h) * 5120;
            t.extend_from_slice(mgt.get(o..o + 5120).unwrap_or(&[0xE5; 5120]));
            raw[0x34 + c * heads as usize + h] = (t.len() / 256) as u8;
            body.extend(t);
        }
    }
    raw.extend(body);
    raw
}

fn as_mgt(img: Image) -> Mgt {
    match img {
        Image::Mgt(m) => m,
        _ => panic!("not MGT"),
    }
}

fn names(m: &Mgt) -> Vec<String> {
    m.entries().iter().map(|e| String::from_utf8_lossy(&e.name).trim_end().to_string()).collect()
}

#[test]
fn raw_819200_dsk_opens_as_mgt_by_content_and_by_extension() {
    let b = sam_mgt().to_bytes();
    assert!(may_be_image(&b, "dsk"));
    let m = as_mgt(Image::from_bytes(b.clone(), "dsk").unwrap());
    assert_eq!(m.form(), Form::Mgt);
    assert_eq!(names(&m), ["auto", "code", "spec"]);
    // Any name: still MGT by content.
    assert!(matches!(Image::from_bytes(b.clone(), "img").unwrap(), Image::Mgt(_)));
    // A damaged entry fails the strict content check, but a .dsk of this size
    // without a CPC signature is still MGT.
    let mut odd = b.clone();
    odd[0x100] = 0x0E; // slot 1: type 14, written by no DOS
    assert!(matches!(Image::from_bytes(odd, "dsk").unwrap(), Image::Mgt(_)));
    // Saved back as it was: plain MGT bytes.
    assert_eq!(Image::from_bytes(b.clone(), "dsk").unwrap().to_bytes(), b);
}

#[test]
fn sad_reads_side_major_writes_back_and_keeps_its_form() {
    let src = sam_mgt();
    let sad = to_sad(&src.to_bytes());
    assert_eq!(sad.len(), 819222);
    assert!(is_sad(&sad));
    assert!(may_be_image(&sad, "sad"));
    assert!(may_be_image(&sad, ""), "by signature, any name");
    let mut img = Image::from_bytes(sad.clone(), "sad").unwrap();
    assert_eq!(img.to_bytes(), sad, "unchanged image saves byte for byte");
    let Image::Mgt(m) = &img else { panic!("not MGT") };
    assert_eq!(m.form(), Form::Sad);
    assert_eq!(names(m), ["auto", "code", "spec"]);
    // `code` takes 40 sectors: side 1 is reached only by later files, so read all.
    for i in 0..3 {
        assert_eq!(m.read(i).unwrap(), src.read(i).unwrap());
    }
    // A change: still SAD, same size, and the new file is there.
    let f = Transfer::Mgt(MgtFile::code(b"new", 32768, pattern(5000, 9)));
    img.save_transfer(&f).unwrap();
    let out = img.to_bytes();
    assert_eq!(out.len(), 819222);
    assert!(out.starts_with(SAD_SIGNATURE));
    let back = as_mgt(Image::from_bytes(out, "sad").unwrap());
    assert_eq!(back.form(), Form::Sad);
    assert_eq!(names(&back), ["auto", "code", "spec", "new"]);
    assert_eq!(back.read(3).unwrap(), pattern(5000, 9));
}

#[test]
fn sad_side_1_data_comes_from_the_second_half() {
    // Fill side 0 so a file lands on side 1, then check where its bytes sit in the SAD.
    let mut m = Mgt::blank();
    m.save(&MgtFile::code(b"big", 0, pattern(60000, 4))).unwrap();
    m.save(&MgtFile::code(b"big2", 0, pattern(60000, 5))).unwrap();
    m.save(&MgtFile::code(b"big3", 0, pattern(60000, 6))).unwrap();
    m.save(&MgtFile::code(b"big4", 0, pattern(60000, 7))).unwrap();
    m.save(&MgtFile::code(b"big5", 0, pattern(60000, 8))).unwrap();
    m.save(&MgtFile::code(b"b6", 0, pattern(60000, 10))).unwrap();
    // 6 × 118 sectors, then 52 more: side 0 (760 data sectors) is full.
    m.save(&MgtFile::code(b"fill", 0, pattern(52 * 510 - 9, 12))).unwrap();
    m.save(&MgtFile::code(b"b7", 0, pattern(30000, 11))).unwrap();
    let e = m.entries()[7].clone();
    assert!(e.first_track & 0x80 != 0, "b7 starts on side 1");
    let sad = to_sad(&m.to_bytes());
    let cyl = (e.first_track & 0x7F) as usize;
    let off = 22 + (80 + cyl) * 5120 + (e.first_sector as usize - 1) * 512;
    assert_eq!(sad[off], 3, "header of b7 (tape type code) at side 1 track {cyl}");
    let back = as_mgt(Image::from_bytes(sad, "sad").unwrap());
    assert_eq!(back.read(7).unwrap(), pattern(30000, 11));
}

#[test]
fn gzip_sad_and_gzip_mgt_open_and_save_uncompressed() {
    let src = sam_mgt().to_bytes();
    let sad = to_sad(&src);
    let gz = gzip(&sad);
    assert!(may_be_image(&gz, "sad"));
    let img = Image::from_bytes(gz.clone(), "sad").unwrap();
    assert!(matches!(&img, Image::Mgt(m) if m.form() == Form::Sad));
    assert_eq!(img.to_bytes(), sad, "written back uncompressed");
    // A gzip-compressed raw MGT named .dsk (as zxart has them).
    let img = Image::from_bytes(gzip(&src), "dsk").unwrap();
    assert!(matches!(&img, Image::Mgt(m) if m.form() == Form::Mgt));
    assert_eq!(img.to_bytes(), src);
    // Broken gzip: an error, no panic.
    let mut bad = gz.clone();
    bad.truncate(100);
    assert!(Image::from_bytes(bad, "sad").is_err());
}

#[test]
fn sad_with_other_geometry_or_size_is_refused() {
    let mut sad = to_sad(&Mgt::blank().to_bytes());
    sad[19] = 40; // 40 tracks
    assert!(Image::from_bytes(sad, "sad").is_err());
    let mut short = to_sad(&Mgt::blank().to_bytes());
    short.truncate(819222 - 512);
    assert!(Image::from_bytes(short, "sad").is_err());
    assert!(Image::from_bytes(SAD_SIGNATURE.to_vec(), "sad").is_err());
}

#[test]
fn short_sam_edsk_opens_but_a_protected_plus3_game_does_not() {
    // A SAM copy keeping only its 20 used tracks, one side (as "Boxes"):
    // the directory reads well, so it is SAM.
    let src = sam_mgt();
    let short = to_edsk_sides(&src.to_bytes(), 20, 1);
    assert!(matches!(Image::from_bytes(short, "dsk").unwrap(), Image::Mgt(_)));
    // A copy-protected +3 game laid out 10 x 512 on 45 one-sided tracks (as
    // "Final Fight"): code where the directory would be, not a SAM disk.
    let mut code = vec![0u8; 819200];
    for (i, b) in code.iter_mut().enumerate().take(512) {
        *b = [0xF3, 0x31, 0x00, 0x5C, 0x01, 0xFD, 0x7F, 0x3E, 0xD3, 0xED, 0x79, 0xA4][i % 12];
    }
    let game = to_edsk_sides(&code, 45, 1);
    assert!(!matches!(Image::from_bytes(game, "dsk"), Ok(Image::Mgt(_))));
}

#[test]
fn edsk_with_sam_layout_opens_as_mgt_and_writes_back_into_the_edsk() {
    let src = sam_mgt();
    let edsk = to_edsk(&src.to_bytes(), 80);
    assert!(DskImage::from_bytes(&edsk).is_ok());
    let mut img = Image::from_bytes(edsk.clone(), "dsk").unwrap();
    let Image::Mgt(m) = &img else { panic!("not MGT") };
    assert_eq!(m.form(), Form::Edsk);
    assert!(!m.read_only());
    assert_eq!(names(m), ["auto", "code", "spec"]);
    assert_eq!(m.read(1).unwrap(), pattern(20000, 2));
    assert_eq!(img.to_bytes(), edsk, "unchanged image saves byte for byte");
    img.save_transfer(&Transfer::Mgt(MgtFile::code(b"new", 32768, pattern(700, 5)))).unwrap();
    let out = img.to_bytes();
    assert_eq!(out.len(), edsk.len(), "same container, sectors replaced in place");
    assert!(out.starts_with(b"EXTENDED CPC DSK File"));
    let back = as_mgt(Image::from_bytes(out, "dsk").unwrap());
    assert_eq!(back.form(), Form::Edsk);
    assert_eq!(back.read(3).unwrap(), pattern(700, 5));
    // The catalog says what it is.
    let cat = catalog(&edsk, "dsk").unwrap();
    assert!(cat[0].contains("Extended DSK") && cat[0].contains("SAM"), "{}", cat[0]);
}

#[test]
fn edsk_with_missing_tracks_is_read_only_and_extra_tracks_are_kept() {
    let src = sam_mgt().to_bytes();
    // 40 cylinders: the files (all on side 0 tracks 4–8) are readable.
    let mut img = Image::from_bytes(to_edsk(&src, 40), "dsk").unwrap();
    let Image::Mgt(m) = &img else { panic!("not MGT") };
    assert!(m.read_only());
    assert_eq!(m.read(1).unwrap(), pattern(20000, 2));
    let f = Transfer::Mgt(MgtFile::code(b"new", 0, vec![1]));
    assert!(matches!(img.save_transfer(&f), Err(Error::ReadOnly)));
    // 82 cylinders (copy protection tracks): writable, the extra tracks kept.
    let edsk = to_edsk(&src, 82);
    let mut img = Image::from_bytes(edsk.clone(), "dsk").unwrap();
    img.save_transfer(&f).unwrap();
    let out = img.to_bytes();
    assert_eq!(out.len(), edsk.len());
    assert_eq!(out[out.len() - 5120..], edsk[edsk.len() - 5120..]);
}

#[test]
fn plus3_edsk_stays_plus3() {
    let b = DskImage::blank_plus3().to_bytes();
    assert!(matches!(Image::from_bytes(b, "dsk").unwrap(), Image::Dsk(_)));
}

#[test]
fn sam_files_lose_header_and_sector_tail_and_copy_back_identically() {
    let m = sam_mgt();
    let es = m.entries();
    assert_eq!(es[0].length, 300);
    assert_eq!(es[1].length, 20000);
    assert_eq!(m.read(0).unwrap(), pattern(300, 1));
    assert_eq!(m.read(1).unwrap(), pattern(20000, 2));
    // The 9-byte SAM header starts the first sector, as SAMDOS writes it.
    let raw = m.to_bytes();
    let e = &es[1];
    let o = ((e.first_track as usize & 0x7F) * 2 + (e.first_track as usize >> 7)) * 5120
        + (e.first_sector as usize - 1) * 512;
    assert_eq!(raw[o..o + 9], [SAM_CODE, 0x20, 0x0E, 0x00, 0x80, 0x00, 0x00, 1, 0x63]);
    // To another MGT disk: the same stored bytes and directory tail.
    let f = m.load(1).unwrap();
    assert_eq!(f.data.len(), 20009, "with its SAM header");
    assert_eq!(f.body(), pattern(20000, 2));
    let mut other = Mgt::blank();
    other.save(&f).unwrap();
    let ob = other.to_bytes();
    let oe = &other.entries()[0];
    assert_eq!(oe.tail, e.tail);
    let oo = (oe.first_track as usize * 2) * 5120 + (oe.first_sector as usize - 1) * 512;
    assert_eq!(ob[oo..oo + 510], raw[o..o + 510]);
}

#[test]
fn sam_file_whose_length_does_not_fit_gives_the_whole_chain() {
    let f = sam_file(b"odd", SAM_CODE, pattern(1000, 1));
    let mut m = Mgt::blank();
    m.save(&f).unwrap();
    // Directory length now says 5 pages: more than 2 sectors hold.
    let mut b = m.to_bytes();
    b[239] = 5;
    let m = Mgt::parse(&b).unwrap();
    assert_eq!(m.entries()[0].length, 2 * 510);
    let whole = m.read(0).unwrap();
    assert_eq!(whole.len(), 1020);
    assert_eq!(whole[0], SAM_CODE, "the header stays in");
    // Copied as it is (the length no longer matches, so no header is added).
    let g = m.load(0).unwrap();
    let mut other = Mgt::blank();
    other.save(&g).unwrap();
    assert_eq!(other.read(0).unwrap(), whole);
}

#[test]
fn sam_rows_name_their_type_and_skip_spectrum_images() {
    let img = Image::from_bytes(sam_mgt().to_bytes(), "dsk").unwrap();
    let rows = img.entries();
    assert_eq!(rows[0].cols[0], "SAM BAS");
    assert_eq!(rows[1].cols[0], "SAM CODE");
    assert_eq!(rows[1].length, 20000);
    assert_eq!(rows[1].cols[1], "20,000");
    assert_eq!(rows[2].ext, "B");
    let cfg = CopyCfg::default();
    let trd = Image::from_bytes(new_trd(80, b"t").unwrap().to_bytes(), "trd").unwrap();
    let t = img.load_transfer(1, &cfg).unwrap();
    assert!(trd.accept(t, &cfg).unwrap().is_none(), "SAM file skipped on a TR-DOS disk");
    let cat = catalog(&sam_mgt().to_bytes(), "dsk").unwrap();
    assert!(cat[0].contains("SAM"), "{}", cat[0]);
}

#[test]
fn zip_is_known_by_its_head() {
    assert!(is_zip_head(b"PK\x03\x04rest"));
    assert!(is_zip_head(b"PK\x05\x06"));
    assert!(!is_zip_head(b"PK"));
    assert!(!is_zip_head(&[0u8; 30]));
}

#[test]
fn no_panic_on_cut_or_garbled_containers() {
    let src = sam_mgt().to_bytes();
    let sad = to_sad(&src);
    let edsk = to_edsk(&src, 80);
    for b in [&sad, &edsk, &gzip(&sad)] {
        for cut in [0, 1, 21, 22, 23, 0x100, 5000, b.len() / 2, b.len() - 1] {
            let _ = Image::from_bytes(b[..cut.min(b.len())].to_vec(), "sad");
            let _ = Image::from_bytes(b[..cut.min(b.len())].to_vec(), "dsk");
        }
    }
    let mut g = sad.clone();
    for i in (0..g.len()).step_by(4099) {
        g[i] ^= 0x5A;
    }
    if let Ok(img) = Image::from_bytes(g, "sad") {
        for i in 0..img.entries().len() {
            let _ = img.load_transfer(i, &CopyCfg::default());
        }
    }
    assert_eq!(IMAGE_LEN, 819200);
}

/// Real files: `ZXSN_SOFT` = the zxart folder (holding `Sam Coupe`). Every
/// `.dsk`/`.sad`/`.mgt` of the SAM folder (copied to a temporary folder
/// first) is opened by its bytes and every file read; prints counts by kind.
#[test]
#[ignore]
fn sample_zxart_sam() {
    let Some(root) = std::env::var_os("ZXSN_SOFT") else {
        eprintln!("ZXSN_SOFT not set, skipped");
        return;
    };
    let dir = std::path::Path::new(&root).join("Sam Coupe");
    let mut files = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .is_some_and(|x| ["dsk", "sad", "mgt"].iter().any(|k| x.eq_ignore_ascii_case(k)))
            {
                files.push(p);
            }
        }
    }
    files.sort();
    let tmp = tempfile::tempdir().unwrap();
    // kind -> (opened, failed, files read, file read errors, SAM header kept / changed by load+save on a blank disk)
    let mut stats: std::collections::BTreeMap<String, [usize; 6]> = Default::default();
    let mut failures = Vec::new();
    for (n, p) in files.iter().enumerate() {
        let copy = tmp.path().join(format!("{n}.{}", p.extension().unwrap().to_string_lossy()));
        std::fs::copy(p, &copy).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        let ext = p.extension().unwrap().to_string_lossy().to_ascii_lowercase();
        let kind = if bytes.starts_with(b"PK") {
            "zip".to_string()
        } else if bytes.starts_with(&[0x1F, 0x8B]) {
            format!("gzip .{ext}")
        } else if bytes.starts_with(SAD_SIGNATURE) {
            "sad".to_string()
        } else if bytes.starts_with(b"EXTENDED CPC DSK") {
            "edsk".to_string()
        } else if bytes.len() == IMAGE_LEN {
            format!("raw .{ext}")
        } else {
            format!("other .{ext} ({} bytes)", bytes.len())
        };
        let st = stats.entry(kind.clone()).or_default();
        let opened: Result<Vec<Image>, String> = if kind == "zip" {
            zxsn_core::zip::ZipArchive::open(&copy).map_err(|e| e.to_string()).and_then(|z| {
                let mut v = Vec::new();
                for i in 0..z.entries.len() {
                    if z.entries[i].is_dir {
                        continue;
                    }
                    let name = z.entries[i].name.clone();
                    let x = std::path::Path::new(&name).extension().map(|e| e.to_string_lossy().into_owned());
                    let data = z.read_entry(i).map_err(|e| e.to_string())?;
                    if let Ok(img) = Image::from_bytes(data, &x.unwrap_or_default()) {
                        v.push(img);
                    }
                }
                if v.is_empty() {
                    Err("no image in zip".into())
                } else {
                    Ok(v)
                }
            })
        } else {
            Image::open(&copy).map(|i| vec![i]).map_err(|e| e.to_string())
        };
        match opened {
            Ok(imgs) => {
                st[0] += 1;
                for img in imgs {
                    if !matches!(img, Image::Mgt(_)) {
                        failures.push(format!("{kind}: {} opened as another format", p.display()));
                    }
                    for i in 0..img.entries().len() {
                        match img.load_transfer(i, &CopyCfg::default()) {
                            Ok(_) => st[2] += 1,
                            Err(_) => st[3] += 1,
                        }
                    }
                    if let Image::Mgt(m) = &img {
                        let raw = m.to_bytes();
                        for (i, e) in m.entries().iter().enumerate() {
                            if !(16..=20).contains(&e.typ) || e.odd {
                                continue;
                            }
                            let Ok(f) = m.load(i) else { continue };
                            let mut one = Mgt::blank();
                            if one.save(&f).is_err() {
                                continue;
                            }
                            let first = |b: &[u8], t: u8, s: u8| {
                                let o = ((t as usize & 0x7F) * 2 + (t as usize >> 7)) * 5120 + (s as usize - 1) * 512;
                                b.get(o..o + 9).map(|x| x.to_vec())
                            };
                            let oe = &one.entries()[0];
                            let a = first(&raw, e.first_track, e.first_sector);
                            let b = first(&one.to_bytes(), oe.first_track, oe.first_sector);
                            if a == b {
                                st[4] += 1;
                            } else {
                                st[5] += 1;
                            }
                        }
                    }
                }
            }
            Err(e) => {
                st[1] += 1;
                failures.push(format!("{kind}: {}: {e}", p.display()));
            }
        }
    }
    for (k, s) in &stats {
        eprintln!(
            "{k}: opened {}, failed {}; files read {}, read errors {}; SAM headers kept by an MGT copy {}, changed {}",
            s[0], s[1], s[2], s[3], s[4], s[5]
        );
    }
    for f in &failures {
        eprintln!("  {f}");
    }
    for k in ["raw .dsk", "raw .mgt", "sad"] {
        assert_eq!(stats.get(k).map_or(0, |s| s[1]), 0, "{k}: every one opens");
    }
}

#[test]
fn sam_file_to_the_pc_has_no_header_and_no_sector_tail() {
    let img = Image::from_bytes(sam_mgt().to_bytes(), "dsk").unwrap();
    let cfg = CopyCfg::default();
    for raw in [false, true] {
        let t = img.load_transfer(1, &cfg).unwrap();
        let (name, data) = zxsn_core::copy::export_bytes(&t, raw, &cfg).unwrap().unwrap();
        assert_eq!(name, "code.samcode");
        assert_eq!(data, pattern(20000, 2));
    }
}

#[test]
fn one_sided_sam_edsk_opens_read_only() {
    let src = sam_mgt().to_bytes();
    let img = Image::from_bytes(to_edsk_sides(&src, 20, 1), "dsk").unwrap();
    let Image::Mgt(m) = &img else { panic!("not MGT") };
    assert!(m.read_only());
    assert_eq!(names(m), ["auto", "code", "spec"]);
    assert_eq!(m.read(2).unwrap(), pattern(1000, 3));
}

#[test]
fn gzip_image_saved_stays_gzip() {
    use zxsn_core::zxfile::ZxFile;
    let tmp = tempfile::tempdir().unwrap();
    let src = sam_mgt().to_bytes();
    for (name, raw) in [("game.sad.gz", to_sad(&src)), ("game.dsk.gz", src.clone())] {
        let path = tmp.path().join(name);
        std::fs::write(&path, gzip(&raw)).unwrap();
        let mut img = Image::open(&path).unwrap();
        let f = ZxFile { name: b"added".to_vec(), typ: b'C', start: 32768, length: 256, sectors: 1, line: None, body: vec![9; 256] };
        img.save(&f).unwrap();
        img.commit(&path).unwrap();
        let disk = std::fs::read(&path).unwrap();
        assert_eq!(&disk[..2], &[0x1F, 0x8B], "{name} stays gzip");
        let back = Image::open(&path).unwrap();
        assert!(back.entries().iter().any(|e| e.name.trim() == "added"), "{name}: {:?}", back.entries());
        assert_eq!(back.to_bytes(), img.to_bytes());
    }
}

#[test]
fn gzip_bomb_is_too_large() {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    let zeros = vec![0u8; 1 << 20];
    for _ in 0..40 {
        e.write_all(&zeros).unwrap();
    }
    let bomb = e.finish().unwrap();
    assert!(matches!(Image::from_bytes(bomb, "sad"), Err(Error::TooLarge)));
}
