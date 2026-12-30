//! WAV: a sound recording of a tape. Read only; only a recording with at least one tape block
//! in it is a tape, any other sound stays a file. The blocks are found by [`crate::pulses`].
//!
//! The level of the signal is compared with the middle between the highest and the lowest
//! sample around it, so that hum, a shifted zero and a changing volume do not matter; a change
//! counts when it goes past the middle by a part of the swing. The moment is taken between
//! two samples: pulses are given in parts of a sample.

use crate::tzx::Tzx;
use crate::{Error, Result};

/// The largest file read: about 24 minutes of 16-bit mono at 44100 Hz.
pub const MAX_WAV: u64 = 128 * 1024 * 1024;
/// The rate the pulses are given at, at least about (a whole number of times the sound's).
const PULSE_RATE: u32 = 176_400;
/// How far past the middle a change goes, as parts of half the swing: each is tried.
const PAST: [f32; 3] = [0.25, 0.1, 0.5];

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

pub fn is_wav(head: &[u8]) -> bool {
    head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE")
}

struct Sound<'a> {
    rate: u32,
    channels: usize,
    /// Bytes of a sample of one channel.
    width: usize,
    float: bool,
    data: &'a [u8],
    cut: bool,
}

fn parse_chunks(bytes: &[u8]) -> Result<Sound<'_>> {
    if !is_wav(bytes) {
        return Err(fmt("not a WAV file"));
    }
    let u16_at = |i: usize| bytes.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut format = None;
    let mut at = 12usize;
    while let (Some(id), Some(len)) = (bytes.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        let len = len as usize;
        if id == b"fmt " {
            let short = || fmt("WAV format chunk is truncated");
            let mut tag = u16_at(body).ok_or_else(short)?;
            let channels = usize::from(u16_at(body + 2).ok_or_else(short)?);
            let rate = u32_at(body + 4).ok_or_else(short)?;
            let bits = u16_at(body + 14).ok_or_else(short)?;
            // Extensible: the kind of samples is in the first bytes of the GUID.
            if tag == 0xFFFE && len >= 26 {
                tag = u16_at(body + 24).ok_or_else(short)?;
            }
            let float = tag == 3 && bits == 32;
            if !float && !(tag == 1 && matches!(bits, 8 | 16 | 24 | 32)) {
                return Err(Error::Format(format!("WAV sound of kind {tag}, {bits} bits is not supported")));
            }
            if !(8000..=1_000_000).contains(&rate) || !(1..=8).contains(&channels) {
                return Err(fmt("WAV with an unusual rate or number of channels"));
            }
            format = Some((rate, channels, usize::from(bits / 8), float));
        } else if id == b"data" {
            let (rate, channels, width, float) = format.ok_or_else(|| fmt("WAV without a format chunk"))?;
            let have = bytes.len() - body;
            // A recorder that was stopped leaves the length 0 or too large.
            let cut = len > have;
            let len = if len == 0 || cut { have } else { len };
            return Ok(Sound { rate, channels, width, float, data: &bytes[body..body + len], cut });
        }
        at = match body.checked_add(len).and_then(|n| n.checked_add(len & 1)) {
            Some(n) => n,
            None => break,
        };
    }
    Err(fmt("WAV without sound"))
}

impl Sound<'_> {
    /// The samples of channel `c`, -1 to 1.
    fn channel(&self, c: usize) -> Vec<f32> {
        let w = self.width;
        self.data
            .chunks_exact(w * self.channels)
            .map(|f| {
                let s = &f[c * w..(c + 1) * w];
                match (w, self.float) {
                    (1, _) => (f32::from(s[0]) - 128.0) / 128.0,
                    (2, _) => f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0,
                    (3, _) => i32::from_le_bytes([0, s[0], s[1], s[2]]) as f32 / 2_147_483_648.0,
                    (_, true) => Some(f32::from_le_bytes([s[0], s[1], s[2], s[3]])).filter(|v| v.is_finite()).unwrap_or(0.0),
                    _ => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
                }
            })
            .collect()
    }
}

/// The middle of the signal and half its swing for every `step` samples.
fn levels(x: &[f32], step: usize) -> Vec<(f32, f32)> {
    let ends: Vec<(f32, f32)> =
        x.chunks(step).map(|c| c.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)))).collect();
    (0..ends.len())
        .map(|i| {
            let near = &ends[i.saturating_sub(3)..(i + 4).min(ends.len())];
            let (lo, hi) = near.iter().fold((f32::MAX, f32::MIN), |(lo, hi), e| (lo.min(e.0), hi.max(e.1)));
            ((lo + hi) / 2.0, (hi - lo) / 2.0)
        })
        .collect()
}

/// Pulse lengths of `x`, `parts` to a sample; `past` as in [`PAST`].
fn pulses(x: &[f32], levels: &[(f32, f32)], step: usize, parts: u32, past: f32) -> Vec<u32> {
    let loudest = levels.iter().fold(0.0f32, |a, l| a.max(l.1));
    // Quieter than this is silence.
    let floor = (loudest * 0.2).max(0.004);
    let mut out = Vec::new();
    let mut high = false;
    // Where the signal last crossed the middle, and the last change, in parts of a sample.
    let mut cross = 0u64;
    let mut last = 0u64;
    let mut prev = 0.0f32;
    for (i, &v) in x.iter().enumerate() {
        let (mid, swing) = levels[i / step];
        let v = v - mid;
        if i > 0 && (prev < 0.0) != (v < 0.0) {
            let part = f64::from(prev / (prev - v));
            cross = (((i - 1) as f64 + part) * f64::from(parts)).round() as u64;
        }
        prev = v;
        let over = if high { -v } else { v };
        if swing >= floor && over > swing * past {
            high = !high;
            // Two changes at one place (a jump of the middle): the later one is not real.
            let at = cross.max(last + 1);
            out.push(u32::try_from(at - last).unwrap_or(u32::MAX));
            last = at;
        }
    }
    let end = x.len() as u64 * u64::from(parts);
    if end > last {
        out.push(u32::try_from(end - last).unwrap_or(u32::MAX));
    }
    out
}

/// A WAV file as a tape that is never written; an error when there is no tape block in it.
pub fn parse(bytes: &[u8]) -> Result<Tzx> {
    let s = parse_chunks(bytes)?;
    let parts = PULSE_RATE.div_ceil(s.rate);
    let rate = s.rate * parts;
    // Half a millisecond.
    let step = (s.rate as usize / 2000).max(1);
    let mut best: Option<((usize, usize), Tzx)> = None;
    for c in 0..s.channels.min(2) {
        let x = s.channel(c);
        let levels = levels(&x, step);
        for past in PAST {
            let p = pulses(&x, &levels, step, parts, past);
            let t = crate::pulses::tape(&p, rate, "WAV".into(), s.cut);
            let score = t.data_score();
            // No tape heard at all: a sound, not worth another try.
            if score.0 + score.1 == 0 {
                break;
            }
            let whole = score.1 == 0 && t.blocks.iter().all(|b| b.id != 0x18);
            if best.as_ref().is_none_or(|(b, _)| (score.0, b.1) > (b.0, score.1)) {
                best = Some((score, t));
            }
            if whole {
                break;
            }
        }
    }
    best.map(|b| b.1).ok_or_else(|| fmt("a sound with no tape blocks in it"))
}
