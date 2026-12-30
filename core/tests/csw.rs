//! CSW tapes: the ROM's blocks found in the pulses, the rest kept as CSW blocks, read only.
//! Synthetic signals built here from the ROM's timings.

use std::io::Write;

use zxsn_core::catalog::{image_info, may_be_image};
use zxsn_core::copy::{import_bytes_transfer, import_bytes_unpacking, unpacks_into, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::tap::Tap;
use zxsn_core::transfer::Transfer;
use zxsn_core::tzx::Tzx;
use zxsn_core::{Error, ZxFile};

/// A tape signal: pulses in T cycles at speed 1.
#[derive(Default)]
struct Signal(Vec<f64>);

impl Signal {
    fn block(&mut self, raw: &[u8], pilot: usize, (zero, one): (f64, f64)) -> &mut Signal {
        self.0.extend(std::iter::repeat_n(2168.0, pilot));
        self.0.extend([667.0, 735.0]);
        for b in raw {
            for i in (0..8).rev() {
                let t = if b >> i & 1 == 1 { one } else { zero };
                self.0.extend([t, t]);
            }
        }
        self
    }

    fn rom(&mut self, raw: &[u8]) -> &mut Signal {
        self.block(raw, if raw[0] < 128 { 8063 } else { 3223 }, (855.0, 1710.0))
    }

    fn silence(&mut self, ms: f64) -> &mut Signal {
        self.0.push(ms * 3500.0);
        self
    }

    /// Lengths in samples, the edges rounded to them; the halves of a wave uneven by `skew` T.
    fn samples(&self, rate: u32, speed: f64, skew: f64) -> Vec<u32> {
        let (mut at, mut last) = (0.0, 0u64);
        let mut out = Vec::new();
        for (i, t) in self.0.iter().enumerate() {
            at += t / speed;
            let edge = at + if i % 2 == 0 { skew } else { 0.0 };
            let n = (edge * f64::from(rate) / 3_500_000.0).round() as u64;
            out.push((n - last) as u32);
            last = n;
        }
        out
    }
}

fn rle(p: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    for &n in p {
        match n {
            1..=255 => out.push(n as u8),
            _ => {
                out.push(0);
                out.extend_from_slice(&n.to_le_bytes());
            }
        }
    }
    out
}

fn v1(p: &[u32], rate: u16) -> Vec<u8> {
    let mut out = b"Compressed Square Wave\x1A\x01\x01".to_vec();
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&[1, 0, 0, 0, 0]);
    out.extend(rle(p));
    out
}

fn v2(p: &[u32], rate: u32, packed: bool, ext: &[u8]) -> Vec<u8> {
    let mut out = b"Compressed Square Wave\x1A\x02\x00".to_vec();
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(p.len() as u32).to_le_bytes());
    out.extend_from_slice(&[if packed { 2 } else { 1 }, 0, ext.len() as u8]);
    out.extend_from_slice(b"test\0\0\0\0\0\0\0\0\0\0\0\0");
    out.extend_from_slice(ext);
    if packed {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&rle(p)).unwrap();
        out.extend(z.finish().unwrap());
    } else {
        out.extend(rle(p));
    }
    out
}

fn file(len: usize) -> ZxFile {
    let mut body: Vec<u8> = (0..len).map(|i| (i as u8).wrapping_mul(7).wrapping_add(3)).collect();
    body.resize(len.div_ceil(256) * 256, 0);
    ZxFile { name: b"screen    ".to_vec(), typ: b'C', start: 32768, length: len as u16, sectors: len.div_ceil(256) as u8, line: None, body }
}

/// The header and data of a file, as raw blocks.
fn blocks(len: usize) -> Vec<Vec<u8>> {
    let mut tap = Tap::default();
    tap.save(&file(len)).unwrap();
    let bytes = tap.to_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let n = usize::from(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
        out.push(bytes[i + 2..i + 2 + n].to_vec());
        i += 2 + n;
    }
    out
}

fn tape(len: usize) -> Signal {
    let b = blocks(len);
    let mut s = Signal::default();
    s.silence(500.0).rom(&b[0]).silence(1000.0).rom(&b[1]).silence(2000.0);
    s
}

fn open(bytes: &[u8]) -> Tzx {
    match Image::from_bytes(bytes.to_vec(), "").unwrap() {
        Image::Tzx(t) => t,
        _ => panic!("not a tape"),
    }
}

fn raws(t: &Tzx) -> Vec<Vec<u8>> {
    t.blocks.iter().filter(|b| b.id == 0x10).map(|b| b.body[4..].to_vec()).collect()
}

#[test]
fn rom_blocks_are_found_at_any_rate_speed_and_skew() {
    let s = tape(700);
    for (rate, speed, skew) in [(44100, 1.0, 0.0), (22050, 1.0, 0.0), (32000, 1.1, 150.0), (48000, 0.88, -200.0), (96000, 1.0, 300.0)] {
        let t = open(&v2(&s.samples(rate, speed, skew), rate, true, b""));
        assert_eq!(raws(&t), blocks(700), "{rate} {speed} {skew}");
        assert_eq!(t.blocks.len(), 2, "silence is no block: {rate}");
        let pause = u16::from_le_bytes([t.blocks[0].body[0], t.blocks[0].body[1]]);
        assert!((850..1200).contains(&pause), "{pause}");
    }
}

#[test]
fn both_versions_and_packings_open() {
    let p = tape(300).samples(44100, 1.0, 0.0);
    for bytes in [v1(&p, 44100), v2(&p, 44100, false, b""), v2(&p, 44100, true, b""), v2(&p, 44100, true, b"extension")] {
        assert!(may_be_image(&bytes[..64], ""));
        let t = open(&bytes);
        assert_eq!(raws(&t), blocks(300));
        let c = t.rec.unwrap();
        assert_eq!((c.rate, c.pulses, c.cut), (44100, p.len(), false));
    }
}

#[test]
fn a_block_that_ends_without_a_last_edge_is_whole() {
    let b = blocks(300);
    // The last half of the last bit goes on as the silence.
    let mut s = Signal::default();
    s.rom(&b[0]);
    *s.0.last_mut().unwrap() += 3_500_000.0;
    s.rom(&b[1]);
    let last = s.0.len() - 1;
    s.0.truncate(last);
    assert_eq!(raws(&open(&v2(&s.samples(44100, 1.0, 0.0), 44100, true, b""))), b);
}

#[test]
fn noise_read_after_the_data_is_cut_by_the_header() {
    let b = blocks(300);
    let mut s = Signal::default();
    s.rom(&b[0]).silence(1000.0).rom(&b[1]);
    // Two bytes' worth of hum that passes for bits.
    s.0.extend(std::iter::repeat_n(1500.0, 34));
    s.silence(1000.0);
    assert_eq!(raws(&open(&v2(&s.samples(44100, 1.0, 0.0), 44100, true, b""))), b);
}

#[test]
fn a_turbo_block_stays_as_its_pulses() {
    let b = blocks(300);
    let turbo: Vec<u8> = (0..400).map(|i| (i * 31 % 251) as u8).collect();
    let mut s = Signal::default();
    s.rom(&b[0]).silence(1000.0).rom(&b[1]).silence(500.0).block(&turbo, 3000, (450.0, 900.0)).silence(300.0).rom(&b[0]);
    let p = s.samples(44100, 1.0, 0.0);
    let t = open(&v2(&p, 44100, true, b""));
    assert_eq!(t.blocks.iter().map(|b| b.id).collect::<Vec<_>>(), [0x10, 0x10, 0x18, 0x10]);
    // The block's own pulses are those of the file; the TZX with it reads back.
    let raw = &t.blocks[2].body;
    let len = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    assert_eq!(len + 4, raw.len());
    assert_eq!(&raw[6..10], &[0x44, 0xAC, 0, 1], "44100 Hz, RLE");
    let pulses = u32::from_le_bytes(raw[10..14].try_into().unwrap()) as usize;
    let all = rle(&p);
    assert!(pulses > 3000 + 6400 && all.windows(raw.len() - 14).any(|w| w == &raw[14..]));
    let again = Tzx::parse(&t.to_bytes()).unwrap();
    assert_eq!(again.blocks, t.blocks);
}

#[test]
fn a_signal_with_no_rom_block_is_one_row() {
    // Its checksum is wrong: nothing says the bits were read right.
    let turbo: Vec<u8> = (0..101).collect();
    let mut s = Signal::default();
    s.block(&turbo, 3000, (450.0, 900.0));
    let t = open(&v2(&s.samples(44100, 1.0, 0.0), 44100, true, b""));
    assert_eq!(t.blocks.iter().map(|b| b.id).collect::<Vec<_>>(), [0x18]);
    // Even one of a few pulses.
    let t = open(&v2(&[10, 20, 30], 44100, false, b""));
    assert_eq!(t.blocks.len(), 1);
}

#[test]
fn files_are_copied_out_and_nothing_is_written() {
    let bytes = v2(&tape(700).samples(44100, 1.0, 0.0), 44100, true, b"");
    let mut img = Image::from_bytes(bytes.clone(), "csw").unwrap();
    let e = img.entries();
    assert_eq!((e[0].name.trim_end(), e[0].ext.as_str(), e[0].cols[0].as_str()), ("screen", "B", "32,768"));
    let cfg = CopyCfg::default();
    // The file into a TAP: header and data.
    assert!(unpacks_into("a.csw", &bytes, &Image::Tap(Tap::default())));
    let mut tap = Image::Tap(Tap::default());
    for t in import_bytes_unpacking("a.csw", &bytes, &tap, 255, &cfg, true).unwrap() {
        let t = tap.accept(t, &cfg).unwrap().unwrap();
        tap.save_transfer(&t).unwrap();
    }
    let mut want = Tap::default();
    want.save(&file(700)).unwrap();
    assert_eq!(tap.to_bytes(), want.to_bytes());
    // Into a TZX block by block, headers too.
    let ts = import_bytes_transfer("a.csw", &bytes, &Image::Tzx(Tzx::new()), 255, &cfg).unwrap();
    assert!(ts.len() == 2 && ts.iter().all(|t| matches!(t, Transfer::Raw(b) if b.id == 0x10)));
    // Nothing is written over a CSW.
    assert!(matches!(img.check_room(&ts), Err(Error::ReadOnly)));
    assert!(matches!(img.save_transfer(&ts[0]), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.csw");
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(img.commit(&path), Err(Error::ReadOnly)));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let i = image_info(&img);
    assert_eq!(i.format, "CSW 2.00");
}

#[test]
fn damaged_files() {
    let p = tape(300).samples(44100, 1.0, 0.0);
    let whole = v2(&p, 44100, true, b"");
    // Cut in the packed data: what came before it, noted.
    let t = open(&whole[..whole.len() - whole.len() / 8]);
    assert!(t.rec.as_ref().unwrap().cut);
    assert_eq!(raws(&t)[0], blocks(300)[0]);
    // Every shorter file is read or refused, never a panic.
    for n in 0..0x40 {
        let _ = Image::from_bytes(whole[..n].to_vec(), "csw");
    }
    let bad = |at: usize, v: u8| {
        let mut b = whole.clone();
        b[at] = v;
        Image::from_bytes(b, "csw").err().map(|e| e.to_string()).unwrap_or_default()
    };
    assert!(bad(0x17, 3).contains("version 3"), "{}", bad(0x17, 3));
    assert!(bad(0x21, 7).contains("compression 7"), "{}", bad(0x21, 7));
    // Zero and huge pulses.
    for p in [vec![0u32; 5000], vec![u32::MAX; 5000]] {
        assert_eq!(open(&v2(&p, 44100, false, b"")).blocks.len(), 1);
    }
}

#[test]
fn turbo_files_are_files() {
    let b = blocks(700);
    let speed = (470.0, 800.0);
    let mut s = Signal::default();
    s.block(&b[0], 4835, speed).silence(1000.0).block(&b[1], 2415, speed).silence(1000.0);
    // Data that no header names is a turbo row.
    s.block(&b[1], 2415, speed).silence(1000.0);
    for (rate, faster) in [(32000, 1.0), (44100, 0.97), (44100, 1.03)] {
        let bytes = v2(&s.samples(rate, faster, 100.0), rate, true, b"");
        let t = open(&bytes);
        assert_eq!(t.blocks.iter().map(|b| b.id).collect::<Vec<_>>(), [0x11, 0x11, 0x11], "{rate} {faster}");
        assert_eq!(&t.blocks[0].body[0x12..], b[0]);
        assert_eq!(&t.blocks[1].body[0x12..], b[1]);
        let word = |i: usize| f64::from(u16::from_le_bytes([t.blocks[1].body[i], t.blocks[1].body[i + 1]]));
        assert!((word(0) - 2168.0).abs() < 3.0 && (word(6) - 470.0).abs() < 15.0 && (word(8) - 800.0).abs() < 20.0, "{} {} {}", word(0), word(6), word(8));
        assert!((word(10) - 2415.0).abs() < 4.0, "{}", word(10));
        let e = t.entries();
        assert_eq!((e[0].name.as_str(), e[0].kind, e[1].name.as_str(), e[2].name.as_str()), ("screen", 'B', "Turbo data", "Turbo"));
        // As a file into a TAP, from the header or the data.
        let tap = Image::Tap(Tap::default());
        let files = import_bytes_unpacking("a.csw", &bytes, &tap, 255, &CopyCfg::default(), true).unwrap();
        assert!(matches!(&files[0], Transfer::Zx(f) if f.name.starts_with(b"screen") && f.start == 32768 && f.length == 700), "{files:?}");
    }
}

/// Real tapes: `CSW_DIR=<folder> cargo test --test csw -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_tapes() {
    let dir = std::env::var("CSW_DIR").unwrap();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let bytes = std::fs::read(e.path()).unwrap();
        let start = std::time::Instant::now();
        let img = Image::from_bytes(bytes, "csw").unwrap();
        println!("{:?} {:?} {:?}", e.file_name(), zxsn_core::catalog::image_summary(&img), start.elapsed());
        for e in img.entries() {
            println!("   {:12} {} {:?}", e.name, e.ext, e.cols);
        }
        let Image::Tzx(t) = img else { panic!() };
        let bad = raws(&t).iter().filter(|r| r.iter().fold(0, |a, b| a ^ b) != 0).count();
        println!("   wrong checksums: {bad}");
    }
}
