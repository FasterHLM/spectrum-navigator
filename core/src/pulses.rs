//! A tape recorded as a signal: the blocks found in the lengths of its pulses. Used by CSW
//! ([`crate::csw`]) and WAV ([`crate::wav`]) files; both open as a [`Tzx`] that is never written.
//!
//! - A block the ROM saved (pilot, sync, bits) is a standard speed block (`0x10`).
//! - The same with faster or slower bits (the pilot is the ROM's) is a turbo block (`0x11`),
//!   only when its checksum is right: the pulses themselves are not kept.
//! - Any other signal (protections, other encodings, a damaged stretch) is a `0x18` block (CSW)
//!   with its pulses as they are, which goes into another TZX without loss.
//! - Silence and hum between blocks become the pause of the block before.
//!
//! Pulses are taken in pairs (a recorded square wave has uneven halves), and measured
//! against the pilot in front of the block (the speed of a cassette player varies).

use crate::tzx::{Tzx, TzxBlock};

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
/// Shorter is a 0, longer a 1 (ROM blocks).
const BIT_EDGE: f64 = (BIT0 + BIT1) / 2.0;
/// Pulse pairs that can be bits of a ROM block, of any block.
const ROM_BITS: (f64, f64) = (BIT0 * 0.5, BIT1 * 1.45);
const ANY_BITS: (f64, f64) = (0.08, BIT1 * 1.45);
/// A run of this many pulses, none longer than [`SIGNAL_T`], is a signal and not silence.
const SIGNAL_PULSES: usize = 256;
const SIGNAL_T: f64 = 3500.0;
/// The raw length of a header block: flag, 17 bytes, checksum.
const HEADER_RAW: usize = 19;

/// The recording a tape was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    /// `CSW 2.00`, `WAV`.
    pub format: String,
    /// Samples in a second.
    pub rate: u32,
    pub pulses: usize,
    pub seconds: u32,
    /// The file ends before its data does: only what is there was read.
    pub cut: bool,
}

/// The speed of a turbo block, in T cycles.
struct Turbo {
    pilot: u16,
    sync: (u16, u16),
    zero: u16,
    one: u16,
}

/// A block found in the pulses.
struct Found {
    /// Its first pilot pulse, how many there are, and the pulse after its last bit.
    from: usize,
    pilots: usize,
    to: usize,
    /// Flag, data, checksum.
    raw: Vec<u8>,
    /// `None`: the ROM's speed.
    turbo: Option<Turbo>,
}

fn sound(raw: &[u8]) -> bool {
    raw.iter().fold(0, |a, b| a ^ b) == 0
}

/// Pulses `k` and `k + 1` together.
fn pair(p: &[u32], k: usize) -> Option<f64> {
    Some(f64::from(*p.get(k)?) + f64::from(*p.get(k + 1)?))
}

/// Pulse pairs from `at` on, as parts of the pilot pair `pilot`, while they are within `range`.
fn pairs(p: &[u32], at: usize, pilot: f64, range: (f64, f64)) -> Vec<f64> {
    let known = |q: &f64| (range.0..range.1).contains(q);
    let mut out = Vec::new();
    let mut k = at;
    while let Some(q) = pair(p, k).map(|s| s / pilot).filter(known) {
        out.push(q);
        k += 2;
    }
    // The last half of the last bit runs into the silence after the block.
    if out.len() % 8 == 7 {
        out.extend(p.get(k).map(|&a| 2.0 * f64::from(a) / pilot).filter(known));
    }
    out
}

fn bytes_of(bits: &[f64], edge: f64) -> Vec<u8> {
    bits.as_chunks::<8>().0.iter().map(|c| c.iter().fold(0, |b, &q| b << 1 | u8::from(q > edge))).collect()
}

/// The bytes at pulse `at`, a pilot pair being `pilot` samples: `None` when they are not at
/// the ROM's speed. `expect`: the length the header before gives.
fn rom_bytes(p: &[u32], at: usize, pilot: f64, expect: Option<usize>) -> Option<Vec<u8>> {
    let bits = pairs(p, at, pilot, ROM_BITS);
    let speed = |one: bool, want: f64| {
        let (n, sum) = bits.iter().filter(|&&q| (q > BIT_EDGE) == one).fold((0, 0.0), |(n, s), q| (n + 1, s + q));
        n < 8 || (sum / f64::from(n) / want - 1.0).abs() < 0.2
    };
    let mut raw = bytes_of(&bits, BIT_EDGE);
    if raw.len() < 2 || !speed(false, BIT0) || !speed(true, BIT1) {
        return None;
    }
    // Noise after the block read as more of it.
    let expect = if raw[0] == 0 { Some(HEADER_RAW) } else { expect };
    if let Some(n) = expect.filter(|&n| n >= 2 && n < raw.len()) {
        if !sound(&raw) || sound(&raw[..n]) {
            raw.truncate(n);
        }
    }
    // A few bytes with a wrong sum, or all zeros (the start of a turbo block), are no block;
    // the ROM saves none longer than 64K.
    let doubtful = raw.len() < 16 && (!sound(&raw) || raw.iter().all(|&b| b == 0));
    (raw.len() <= usize::from(u16::MAX) && !doubtful).then_some(raw)
}

/// The bytes at pulse `at` with bits of two other lengths, and those lengths (pairs, as
/// parts of a pilot pair). Only a block whose checksum is right.
fn turbo_bytes(p: &[u32], at: usize, pilot: f64, expect: Option<usize>) -> Option<(Vec<u8>, f64, f64)> {
    let mut bits = pairs(p, at, pilot, ANY_BITS);
    if bits.len() < 16 {
        return None;
    }
    let mut sorted = bits.clone();
    sorted.sort_by(f64::total_cmp);
    let (mut zero, mut one) = (sorted[bits.len() / 20], sorted[bits.len() * 19 / 20]);
    for _ in 0..12 {
        let edge = (zero + one) / 2.0;
        let k = sorted.partition_point(|&q| q <= edge);
        if k == 0 || k == sorted.len() {
            return None;
        }
        zero = sorted[..k].iter().sum::<f64>() / k as f64;
        one = sorted[k..].iter().sum::<f64>() / (sorted.len() - k) as f64;
    }
    // The first pair that is neither ends the block.
    let end = bits.iter().position(|&q| q < 0.5 * zero || q > 1.45 * one).unwrap_or(bits.len());
    bits.truncate(end);
    let edge = (zero + one) / 2.0;
    let unsure = bits.iter().filter(|&&q| (q - edge).abs() < 0.15 * (one - zero)).count();
    if one < 1.3 * zero || unsure * 20 > bits.len() {
        return None;
    }
    let mut raw = bytes_of(&bits, edge);
    let header = (raw.first() == Some(&0)).then_some(HEADER_RAW);
    let len = [Some(raw.len()), expect, header].into_iter().flatten().find(|&n| (4..=raw.len()).contains(&n) && sound(&raw[..n]))?;
    raw.truncate(len);
    raw.iter().any(|&b| b != 0).then_some((raw, zero, one))
}

/// The blocks in `p`, `t` T cycles in a sample.
fn find(p: &[u32], t: f64) -> Vec<Found> {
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
        let Some(s) = sync else {
            i = j + 1;
            continue;
        };
        // After a header its data: the length is known.
        let expect = out.last().filter(|h| h.raw.len() == HEADER_RAW && h.raw[0] == 0).map(|h| usize::from(u16::from_le_bytes([h.raw[12], h.raw[13]])) + 2);
        let rom = rom_bytes(p, s + 2, pilot, expect).map(|raw| (raw, None));
        // A ROM block with a wrong sum, or of zeros only, may be a turbo one close to it.
        let found = match rom {
            Some((raw, _)) if sound(&raw) && raw.iter().any(|&b| b != 0) => Some((raw, None)),
            rom => turbo_bytes(p, s + 2, pilot, expect)
                .map(|(raw, zero, one)| {
                    // A speed a little off is the player's: the lengths are given at the ROM's pilot.
                    let real = pilot * t;
                    let unit = if (real / PILOT_PAIR - 1.0).abs() < 0.08 { PILOT_PAIR } else { real };
                    let half = |q: f64| (q * unit / 2.0).round() as u16;
                    let part = |ms: f64| (ms / PILOT_PAIR * unit).round() as u16;
                    (raw, Some(Turbo { pilot: half(1.0), sync: (part(667.0), part(735.0)), zero: half(zero), one: half(one) }))
                })
                .or(rom),
        };
        match found {
            Some((raw, turbo)) => {
                let to = (s + 2 + raw.len() * 16).min(p.len());
                out.push(Found { from: i, pilots: s - i, to, raw, turbo });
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

fn block(f: &Found, pause: u16) -> TzxBlock {
    let mut body = Vec::with_capacity(f.raw.len() + 18);
    let Some(t) = &f.turbo else {
        body.extend_from_slice(&pause.to_le_bytes());
        body.extend_from_slice(&(f.raw.len() as u16).to_le_bytes());
        body.extend_from_slice(&f.raw);
        return TzxBlock { id: 0x10, body };
    };
    let pilots = f.pilots.min(usize::from(u16::MAX)) as u16;
    for v in [t.pilot, t.sync.0, t.sync.1, t.zero, t.one, pilots] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.push(8);
    body.extend_from_slice(&pause.to_le_bytes());
    body.extend_from_slice(&(f.raw.len() as u32).to_le_bytes()[..3]);
    body.extend_from_slice(&f.raw);
    TzxBlock { id: 0x11, body }
}

/// The blocks in the pulses `p` (samples, `rate` in a second).
pub(crate) fn blocks(p: &[u32], rate: u32) -> Vec<TzxBlock> {
    let t = CLOCK / f64::from(rate);
    let found = find(p, t);
    let mut out = Vec::new();
    // What is between blocks: a block of its own, or a pause in ms.
    let rest = |out: &mut Vec<TzxBlock>, gap: &[u32]| {
        if is_signal(gap, t) {
            out.push(raw_block(gap, rate));
            return 0;
        }
        let samples: u64 = gap.iter().map(|&n| u64::from(n)).sum();
        (samples * 1000 / u64::from(rate)).min(u64::from(u16::MAX)) as u16
    };
    rest(&mut out, &p[..found.first().map_or(p.len(), |f| f.from)]);
    for (i, f) in found.iter().enumerate() {
        let at = out.len();
        let next = found.get(i + 1).map_or(p.len(), |n| n.from);
        let pause = rest(&mut out, &p[f.to..next]);
        out.insert(at, block(f, pause));
    }
    if out.is_empty() {
        out.push(raw_block(p, rate));
    }
    out
}

/// The tape with the blocks found in `p`.
pub(crate) fn tape(p: &[u32], rate: u32, format: String, cut: bool) -> Tzx {
    let samples: u64 = p.iter().map(|&n| u64::from(n)).sum();
    let seconds = u32::try_from(samples / u64::from(rate)).unwrap_or(u32::MAX);
    Tzx { blocks: blocks(p, rate), rec: Some(Recording { format, rate, pulses: p.len(), seconds, cut }), ..Tzx::new() }
}
