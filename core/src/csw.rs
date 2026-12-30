//! CSW (Compressed Square Wave, Ramsoft, versions 1.01 and 2.0): a tape as the lengths of its
//! pulses, in samples. Read only.
//!
//! The tape opens as a [`Tzx`] whose blocks are found in the pulses: a block the ROM saved
//! (pilot, sync, bits) is a standard speed block (`0x10`), so it has a name and is copied as
//! a file; any other signal (turbo loaders, protections, a damaged stretch) is a `0x18` block
//! (CSW) with its pulses as they are, which goes into another TZX without loss. Silence and
//! hum between blocks become the pause of the block before.
//!
//! The ROM's pulses are taken in pairs (a recorded square wave has uneven halves), and
//! measured against the pilot in front of the block (the speed of a cassette player varies).

use std::io::Read;

use crate::tzx::{Tzx, TzxBlock};
use crate::{Error, Result};

pub(crate) const SIGNATURE: &[u8; 23] = b"Compressed Square Wave\x1A";

/// T cycles in a second of a 48K Spectrum.
const CLOCK: f64 = 3_500_000.0;
/// Two pilot pulses of the ROM.
const PILOT_PAIR: f64 = 2.0 * 2168.0;
/// A pilot pulse pair at a speed of 80 to 125 %.
const PILOT_RANGE: (f64, f64) = (0.8 * PILOT_PAIR, 1.25 * PILOT_PAIR);
/// Fewest pilot pulses (the ROM loads after 256).
const MIN_PILOT: usize = 256;
/// Sync and bits (two pulses each) as parts of a pilot pair.
const SYNC: f64 = (667.0 + 735.0) / PILOT_PAIR;
const BIT0: f64 = 2.0 * 855.0 / PILOT_PAIR;
const BIT1: f64 = 2.0 * 1710.0 / PILOT_PAIR;
/// Shorter is a 0, longer a 1.
const BIT_EDGE: f64 = (BIT0 + BIT1) / 2.0;
/// A run of this many pulses, none longer than [`SIGNAL_T`], is a signal and not silence.
const SIGNAL_PULSES: usize = 256;
const SIGNAL_T: f64 = 3500.0;
/// Most unpacked bytes read.
const MAX_RLE: u64 = 32 * 1024 * 1024;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

/// The CSW a tape was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CswInfo {
    pub major: u8,
    pub minor: u8,
    /// Samples in a second.
    pub rate: u32,
    pub pulses: usize,
    pub seconds: u32,
    /// The file ends before its data does: only what is there was read.
    pub cut: bool,
}

pub fn is_csw(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

fn u32_at(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

/// The pulses of `bytes` in samples, and what the header says.
fn pulses(bytes: &[u8]) -> Result<(Vec<u32>, CswInfo)> {
    let short = || fmt("CSW header is truncated");
    if !is_csw(bytes) {
        return Err(fmt("not a CSW file"));
    }
    let (major, minor) = (*bytes.get(0x17).ok_or_else(short)?, *bytes.get(0x18).ok_or_else(short)?);
    let (rate, packing, at) = match major {
        1 => {
            let h = bytes.get(..0x20).ok_or_else(short)?;
            (u32::from(u16::from_le_bytes([h[0x19], h[0x1A]])), h[0x1B], 0x20)
        }
        2 => {
            let h = bytes.get(..0x34).ok_or_else(short)?;
            (u32_at(h, 0x19).ok_or_else(short)?, h[0x21], 0x34 + usize::from(h[0x23]))
        }
        _ => return Err(Error::Format(format!("CSW version {major}.{minor:02} is not supported"))),
    };
    // A TZX block keeps the rate in three bytes.
    if !(1000..=0xFF_FFFF).contains(&rate) {
        return Err(Error::Format(format!("CSW sample rate {rate} is not supported")));
    }
    let data = bytes.get(at..).ok_or_else(short)?;
    let mut cut = false;
    let unpacked;
    let rle = match (major, packing) {
        (_, 1) => data,
        (2, 2) => {
            let mut out = Vec::new();
            // A stream that breaks off gives what came before.
            cut = flate2::read::ZlibDecoder::new(data).take(MAX_RLE + 1).read_to_end(&mut out).is_err();
            if out.len() as u64 > MAX_RLE {
                return Err(Error::TooLarge);
            }
            unpacked = out;
            &unpacked[..]
        }
        _ => return Err(Error::Format(format!("CSW compression {packing} is not supported"))),
    };
    let mut p = Vec::with_capacity(rle.len());
    let mut i = 0;
    while i < rle.len() {
        let n = match rle[i] {
            0 => {
                let Some(n) = u32_at(rle, i + 1) else {
                    cut = true;
                    break;
                };
                i += 4;
                n
            }
            n => u32::from(n),
        };
        i += 1;
        p.push(n);
    }
    if p.is_empty() {
        return Err(fmt("CSW holds no pulses"));
    }
    let samples: u64 = p.iter().map(|&n| u64::from(n)).sum();
    let seconds = u32::try_from(samples / u64::from(rate)).unwrap_or(u32::MAX);
    let info = CswInfo { major, minor, rate, pulses: p.len(), seconds, cut };
    Ok((p, info))
}

/// A block of the ROM found in the pulses.
struct Found {
    /// Its first pilot pulse and the pulse after its last bit.
    from: usize,
    to: usize,
    /// Flag, data, checksum.
    raw: Vec<u8>,
}

/// Pulses `k` and `k + 1` together.
fn pair(p: &[u32], k: usize) -> Option<f64> {
    Some(f64::from(*p.get(k)?) + f64::from(*p.get(k + 1)?))
}

/// The bytes at pulse `at`, a pilot pair being `pilot` samples: `None` when they are not at
/// the ROM's speed. `expect`: the length the header before gives.
fn rom_bytes(p: &[u32], at: usize, pilot: f64, expect: Option<usize>) -> Option<(Vec<u8>, usize)> {
    let mut raw = Vec::new();
    let (mut byte, mut bits) = (0u8, 0);
    let (mut sum, mut count) = ([0f64; 2], [0usize; 2]);
    let mut k = at;
    let known = |q: f64| (BIT0 * 0.5..BIT1 * 1.45).contains(&q);
    let mut last = false;
    while !last {
        let q = match pair(p, k).map(|s| s / pilot) {
            Some(q) if known(q) => q,
            // The last half of the last bit runs into the silence after the block.
            _ if bits == 7 => match p.get(k).map(|&a| 2.0 * f64::from(a) / pilot) {
                Some(q) if known(q) => {
                    last = true;
                    q
                }
                _ => break,
            },
            _ => break,
        };
        let one = q > BIT_EDGE;
        sum[usize::from(one)] += q;
        count[usize::from(one)] += 1;
        byte = byte << 1 | u8::from(one);
        bits += 1;
        k += 2;
        if bits == 8 {
            raw.push(byte);
            (byte, bits) = (0, 0);
        }
    }
    let speed = |i: usize, want: f64| count[i] < 8 || (sum[i] / count[i] as f64 / want - 1.0).abs() < 0.2;
    if raw.len() < 2 || !speed(0, BIT0) || !speed(1, BIT1) {
        return None;
    }
    let sound = |r: &[u8]| r.iter().fold(0, |a, b| a ^ b) == 0;
    // Noise after the block read as more of it.
    if let Some(n) = expect.filter(|&n| n >= 2 && n < raw.len()) {
        if !sound(&raw) || sound(&raw[..n]) {
            raw.truncate(n);
        }
    }
    // A few bytes with a wrong sum, or all zeros (the start of a turbo block), are no block;
    // the ROM saves none longer than 64K.
    if raw.len() > usize::from(u16::MAX) || (raw.len() < 16 && (!sound(&raw) || raw.iter().all(|&b| b == 0))) {
        return None;
    }
    let end = (at + raw.len() * 16).min(p.len());
    Some((raw, end))
}

/// The ROM blocks in `p`, `t` T cycles in a sample.
fn rom_blocks(p: &[u32], t: f64) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let is_pilot = |k: usize| pair(p, k).is_some_and(|s| (PILOT_RANGE.0..PILOT_RANGE.1).contains(&(s * t)));
    let mut i = 0;
    while i < p.len() {
        let mut j = i;
        while is_pilot(j) {
            j += 1;
        }
        if j - i < MIN_PILOT {
            i = j + 1;
            continue;
        }
        let pilot = 2.0 * p[i..j].iter().map(|&n| f64::from(n)).sum::<f64>() / (j - i) as f64;
        // The sync pair, at the end of the run or a pulse or two on.
        let sync = (j..j + 3).find(|&k| pair(p, k).is_some_and(|s| (SYNC * 0.6..SYNC * 1.45).contains(&(s / pilot))));
        // After a header its data: the length is known.
        let expect = match out.last() {
            Some(h) if h.raw.len() == 19 && h.raw[0] == 0 => Some(usize::from(u16::from_le_bytes([h.raw[12], h.raw[13]])) + 2),
            _ => None,
        };
        let found = sync.and_then(|s| rom_bytes(p, s + 2, pilot, None).map(|r| (s, r))).and_then(|(s, (raw, to))| match raw[0] {
            0 => rom_bytes(p, s + 2, pilot, Some(19)),
            _ if expect.is_some() => rom_bytes(p, s + 2, pilot, expect),
            _ => Some((raw, to)),
        });
        match found {
            Some((raw, to)) => {
                out.push(Found { from: i, to, raw });
                i = to;
            }
            None => i = j + 1,
        }
    }
    out
}

/// True if the pulses hold a signal, not only silence and hum.
fn is_signal(p: &[u32], t: f64) -> bool {
    let mut run = 0;
    p.iter().any(|&n| {
        run = if f64::from(n) * t <= SIGNAL_T { run + 1 } else { 0 };
        run >= SIGNAL_PULSES
    })
}

/// The pulses as a TZX block `0x18`, RLE.
fn raw_block(p: &[u32], rate: u32) -> TzxBlock {
    let mut rle = Vec::with_capacity(p.len());
    for &n in p {
        match u8::try_from(n) {
            Ok(b) if b > 0 => rle.push(b),
            _ => {
                rle.push(0);
                rle.extend_from_slice(&n.to_le_bytes());
            }
        }
    }
    let mut body = Vec::with_capacity(rle.len() + 14);
    body.extend_from_slice(&(rle.len() as u32 + 10).to_le_bytes());
    body.extend_from_slice(&[0, 0]);
    body.extend_from_slice(&rate.to_le_bytes()[..3]);
    body.push(1);
    body.extend_from_slice(&(p.len() as u32).to_le_bytes());
    body.extend_from_slice(&rle);
    TzxBlock { id: 0x18, body }
}

/// A CSW file as a tape that is never written (see the module).
pub fn parse(bytes: &[u8]) -> Result<Tzx> {
    let (p, info) = pulses(bytes)?;
    let t = CLOCK / f64::from(info.rate);
    let mut tape = Tzx::new();
    let found = rom_blocks(&p, t);
    let rest = |tape: &mut Tzx, gap: &[u32]| {
        if is_signal(gap, t) {
            tape.blocks.push(raw_block(gap, info.rate));
            return 0;
        }
        let samples: u64 = gap.iter().map(|&n| u64::from(n)).sum();
        (samples * 1000 / u64::from(info.rate)).min(u64::from(u16::MAX)) as u16
    };
    rest(&mut tape, &p[..found.first().map_or(p.len(), |f| f.from)]);
    for (i, f) in found.iter().enumerate() {
        let at = tape.blocks.len();
        tape.blocks.push(TzxBlock { id: 0x10, body: Vec::new() });
        let next = found.get(i + 1).map_or(p.len(), |n| n.from);
        let pause = rest(&mut tape, &p[f.to..next]);
        let body = &mut tape.blocks[at].body;
        body.extend_from_slice(&pause.to_le_bytes());
        body.extend_from_slice(&(f.raw.len() as u16).to_le_bytes());
        body.extend_from_slice(&f.raw);
    }
    if tape.blocks.is_empty() {
        tape.blocks.push(raw_block(&p, info.rate));
    }
    tape.csw = Some(info);
    Ok(tape)
}
