//! WAV recordings of tapes: the blocks found in the sound; sounds that are no tapes.
//! Synthetic recordings built here from the ROM's timings, with the faults of real ones.

use zxsn_core::catalog::{image_info, may_be_image};
use zxsn_core::copy::{image_in_file, import_bytes_transfer, unpacks_into, CopyCfg};
use zxsn_core::image::Image;
use zxsn_core::tap::Tap;
use zxsn_core::tzx::Tzx;
use zxsn_core::ZxFile;

/// What the recording does to the signal.
#[derive(Clone, Copy)]
struct Fault {
    speed: f64,
    volume: f32,
    /// Hum of 50 Hz, noise, a shifted zero.
    hum: f32,
    noise: f32,
    zero: f32,
    /// Rounded edges: a part of the last sample stays.
    smooth: f32,
}

const CLEAN: Fault = Fault { speed: 1.0, volume: 0.6, hum: 0.0, noise: 0.0, zero: 0.0, smooth: 0.0 };

/// Pulses in T cycles.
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

    fn silence(&mut self, ms: f64) -> &mut Signal {
        self.0.push(-ms * 3500.0);
        self
    }

    fn sound(&self, rate: u32, f: Fault) -> Vec<f32> {
        let mut out = Vec::new();
        let (mut at, mut level, mut held, mut seed) = (0.0, 1.0f32, 0.0f32, 1u32);
        for t in &self.0 {
            at += t.abs() / f.speed * f64::from(rate) / 3_500_000.0;
            while (out.len() as f64) < at {
                let v = if *t < 0.0 { 0.0 } else { level * f.volume };
                held = held * f.smooth + v * (1.0 - f.smooth);
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let noise = ((seed >> 16 & 0x7FFF) as f32 / 16384.0 - 1.0) * f.noise;
                let hum = (out.len() as f32 / rate as f32 * 50.0 * std::f32::consts::TAU).sin() * f.hum;
                out.push((held + noise + hum + f.zero).clamp(-1.0, 1.0));
            }
            level = -level;
        }
        out
    }
}

/// `channels` of 8, 16, 24 or 32 bits, 32 as float; the tape in the last channel, the others silent.
fn wav(x: &[f32], rate: u32, bits: u16, channels: u16) -> Vec<u8> {
    let mut data = Vec::new();
    for &v in x {
        for c in 1..=channels {
            let v = if c == channels { v } else { 0.0 };
            match bits {
                8 => data.push((v * 127.0 + 128.0) as u8),
                16 => data.extend(((v * 32767.0) as i16).to_le_bytes()),
                24 => data.extend(&((v * 8_388_607.0) as i32).to_le_bytes()[..3]),
                _ => data.extend(v.to_le_bytes()),
            }
        }
    }
    let mut out = b"RIFF\0\0\0\0WAVE".to_vec();
    // A chunk before the format, of an odd length.
    out.extend(b"JUNK\x03\0\0\0abc\0fmt \x10\0\0\0");
    let frame = channels * bits / 8;
    out.extend(if bits == 32 { 3u16 } else { 1 }.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(frame)).to_le_bytes());
    out.extend(frame.to_le_bytes());
    out.extend(bits.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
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

const ROM: (f64, f64) = (855.0, 1710.0);

fn tape(len: usize) -> Signal {
    let b = blocks(len);
    let mut s = Signal::default();
    s.silence(300.0).block(&b[0], 3000, ROM).silence(700.0).block(&b[1], 3000, ROM).silence(300.0);
    s
}

fn raws(bytes: &[u8]) -> Vec<Vec<u8>> {
    match Image::from_bytes(bytes.to_vec(), "wav") {
        Ok(Image::Tzx(t)) => t.blocks.iter().map(|b| if b.id == 0x10 { b.body[4..].to_vec() } else { vec![b.id] }).collect(),
        Ok(_) => panic!("not a tape"),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn every_kind_of_samples() {
    let s = tape(200);
    for (rate, bits, channels) in [(44100, 8, 1), (44100, 16, 1), (48000, 24, 2), (22050, 16, 2), (44100, 32, 1), (96000, 16, 1), (11025, 8, 1)] {
        let bytes = wav(&s.sound(rate, CLEAN), rate, bits, channels);
        assert!(may_be_image(&bytes[..64], "wav"));
        assert_eq!(raws(&bytes), blocks(200), "{rate} Hz {bits} bits x{channels}");
    }
}

#[test]
fn faults_of_real_recordings() {
    let s = tape(200);
    let faults = [
        ("slow", Fault { speed: 0.88, ..CLEAN }),
        ("fast", Fault { speed: 1.12, ..CLEAN }),
        ("quiet", Fault { volume: 0.03, ..CLEAN }),
        ("clipped", Fault { volume: 3.0, ..CLEAN }),
        ("hum", Fault { hum: 0.25, volume: 0.5, ..CLEAN }),
        ("noise", Fault { noise: 0.08, volume: 0.5, ..CLEAN }),
        ("shifted", Fault { zero: 0.35, volume: 0.4, ..CLEAN }),
        ("smooth", Fault { smooth: 0.8, ..CLEAN }),
        ("all", Fault { speed: 1.05, volume: 0.4, hum: 0.1, noise: 0.03, zero: 0.1, smooth: 0.6 }),
    ];
    for (name, f) in faults {
        assert_eq!(raws(&wav(&s.sound(44100, f), 44100, 16, 1)), blocks(200), "{name}");
    }
}

#[test]
fn a_turbo_file() {
    let b = blocks(300);
    let mut s = Signal::default();
    s.block(&b[0], 3000, (470.0, 940.0)).silence(500.0).block(&b[1], 3000, (470.0, 940.0)).silence(100.0);
    let bytes = wav(&s.sound(44100, CLEAN), 44100, 8, 1);
    let img = Image::from_bytes(bytes, "wav").unwrap();
    let e = img.entries();
    assert_eq!((e[0].name.trim_end(), e[1].name.trim_end()), ("screen", "Turbo data"));
    assert_eq!(image_info(&img).format, "WAV");
}

#[test]
fn copied_like_a_tape() {
    let bytes = wav(&tape(300).sound(44100, CLEAN), 44100, 8, 1);
    assert!(unpacks_into("a.wav", &bytes, &Image::Tap(Tap::default())));
    let ts = import_bytes_transfer("a.wav", &bytes, &Image::Tzx(Tzx::new()), 255, &CopyCfg::default()).unwrap();
    assert_eq!(ts.len(), 2, "block by block into a TZX");
}

#[test]
fn other_sounds_stay_files() {
    let tone: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.06).sin() * 0.7).collect();
    // The pitch of the pilot, but no block after it.
    let pilot: Vec<f32> = (0..44100).map(|i| if i / 27 % 2 == 0 { 0.5 } else { -0.5 }).collect();
    let mut seed = 7u32;
    let noise: Vec<f32> = (0..88200)
        .map(|_| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16 & 0x7FFF) as f32 / 16384.0 - 1.0
        })
        .collect();
    for x in [tone, pilot, noise, vec![0.0; 5000], vec![]] {
        let bytes = wav(&x, 44100, 16, 1);
        assert!(Image::from_bytes(bytes.clone(), "wav").is_err());
        assert!(image_in_file("a.wav", &bytes).is_none());
        // It goes into a TZX as a file, as before.
        assert!(import_bytes_transfer("a.wav", &bytes, &Image::Tzx(Tzx::new()), 255, &CopyCfg::default()).is_ok());
    }
}

#[test]
fn damaged_files() {
    let whole = wav(&tape(100).sound(22050, CLEAN), 22050, 8, 1);
    for n in 0..70 {
        assert!(Image::from_bytes(whole[..n].to_vec(), "wav").is_err());
    }
    // Cut in the second block: the first is there.
    let first = raws(&whole[..whole.len() * 6 / 10]);
    assert_eq!(first[0], blocks(100)[0]);
    // A recorder that was stopped: no length.
    let mut open_end = whole.clone();
    let at = whole.windows(4).position(|w| w == b"data").unwrap() + 4;
    open_end[at..at + 4].fill(0);
    assert_eq!(raws(&open_end), blocks(100));
    for (i, v) in [(20 + 12, 7u8), (22 + 12, 0), (22 + 12, 99), (34 + 12, 13)] {
        let mut bad = whole.clone();
        bad[i] = v;
        let _ = Image::from_bytes(bad, "wav");
    }
}

/// Real recordings: `TAPES=<text file with paths> cargo test --release --test wav -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_recordings() {
    let list = std::fs::read_to_string(std::env::var("TAPES").unwrap()).unwrap();
    let jobs: Vec<_> = list
        .lines()
        .map(|l| {
            let l = l.to_string();
            std::thread::spawn(move || {
                let start = std::time::Instant::now();
                let img = Image::open(std::path::Path::new(&l));
                let took = start.elapsed();
                let mut out = format!("== {} {took:?}\n", l.rsplit('/').take(2).collect::<Vec<_>>().join(" < "));
                match img {
                    Err(e) => out += &format!("   {e}\n"),
                    Ok(Image::Tzx(t)) => {
                        for (b, e) in t.blocks.iter().zip(t.entries()) {
                            out += &format!("   #{:02X} {:12}{} {:?}{}\n", b.id, e.name, e.kind, e.cols, if e.bad_checksum { " BAD" } else { "" });
                        }
                    }
                    Ok(_) => out += "   not a tape\n",
                }
                out
            })
        })
        .collect();
    for j in jobs {
        print!("{}", j.join().unwrap());
    }
}
