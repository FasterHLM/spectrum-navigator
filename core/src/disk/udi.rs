//! UDI image (Ultra Disk Image, Unreal Speccy): raw MFM tracks with their
//! address marks; the sectors are found by their ID fields.

use super::sec::{Sec, SecDisk};
use crate::{Error, Result};

fn bad(msg: &str) -> Error {
    Error::Format(format!("UDI: {msg}"))
}

/// Sectors of one raw MFM track: `A1 FE C H R N crc crc`, then within a
/// gap the data mark `A1 FB|F8 data`.
fn scan_track(t: &[u8]) -> Vec<Sec> {
    let mut out = Vec::new();
    let mut i = 1;
    while i + 7 <= t.len() {
        if t[i] != 0xFE || t[i - 1] != 0xA1 {
            i += 1;
            continue;
        }
        let (c, h, r, n) = (t[i + 1], t[i + 2], t[i + 3], t[i + 4]);
        let id_end = i + 7;
        i = id_end;
        if n > 5 {
            continue;
        }
        // The data mark follows within the gap (22 + 12 + 3 bytes nominal);
        // another ID field first means this sector has no data.
        let limit = (id_end + 80).min(t.len());
        let mut j = id_end;
        let mut found = None;
        while j + 1 < limit {
            if t[j] == 0xFE && t[j - 1] == 0xA1 {
                break;
            }
            if matches!(t[j], 0xF8..=0xFB) && t[j - 1] == 0xA1 {
                found = Some(j + 1);
                break;
            }
            j += 1;
        }
        let Some(start) = found else { continue };
        let len = 128usize << n;
        let Some(data) = t.get(start..start + len) else { continue };
        out.push(Sec { c, h, r, n, data: data.to_vec() });
        i = start + len;
    }
    out
}

pub fn tracks(data: &[u8]) -> Result<Vec<Vec<Sec>>> {
    if data.len() < 16 || &data[..4] != b"UDI!" {
        return Err(bad(if data.starts_with(b"udi!") { "compressed image (not supported)" } else { "missing UDI signature" }));
    }
    let size = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
    let cyls = data[9] as usize + 1;
    let sides = data[10] as usize + 1;
    if sides > 2 {
        return Err(bad("more than 2 sides"));
    }
    let ext = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    // The size field excludes the trailing CRC; trust the file when it is shorter.
    let end = size.min(data.len());
    let mut pos = 16usize.checked_add(ext).ok_or_else(|| bad("bad header"))?;
    let mut tracks: Vec<Vec<Sec>> = Vec::new();
    for _ in 0..cyls {
        for _ in 0..sides {
            let Some(h) = data.get(pos..pos + 3).filter(|_| pos < end) else {
                return Err(bad("tracks beyond the end of the file"));
            };
            let ty = h[0];
            let len = u16::from_le_bytes([h[1], h[2]]) as usize;
            let body = pos + 3;
            let table = len.div_ceil(8);
            let Some(raw) = data.get(body..body + len) else {
                return Err(bad("track beyond the end of the file"));
            };
            tracks.push(if ty == 0 { scan_track(raw) } else { Vec::new() });
            pos = body + len + table;
        }
    }
    if sides == 1 {
        // Single-sided: the linear numbering still has two sides per cylinder.
        let mut two = Vec::with_capacity(tracks.len() * 2);
        for t in tracks {
            two.push(t);
            two.push(Vec::new());
        }
        tracks = two;
    }
    Ok(tracks)
}

/// True if the trailing CRC-32 (over everything before it) is right: Unreal
/// Speccy's `udi_buggy_crc` (what the UDI writers use: the register inverted
/// around every byte and shifted as a signed int, so ones come in from the
/// left; 41 of the 48 samples), the standard CRC-32, or the standard one
/// started from 0.
pub fn crc_ok(data: &[u8]) -> bool {
    let Some(n) = data.len().checked_sub(4) else { return false };
    let stored = u32::from_le_bytes(data[n..].try_into().unwrap());
    let raw = |init: u32| data[..n].iter().fold(init, |c, &b| (0..8).fold(c ^ u32::from(b), |c, _| if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }));
    buggy_crc(&data[..n]) == stored || !raw(0xFFFF_FFFF) == stored || !raw(0) == stored
}

/// Unreal Speccy's `udi_buggy_crc` from -1: per byte `crc ^= -1 ^ b`, eight
/// steps of `crc = (crc >> 1) ^ (0xEDB88320 & -(crc & 1))` with an arithmetic
/// shift, then `crc ^= -1`.
fn buggy_crc(data: &[u8]) -> u32 {
    let mut crc: i32 = -1;
    for &b in data {
        crc ^= !i32::from(b);
        for _ in 0..8 {
            let mask = -(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320_u32 as i32 & mask);
        }
        crc = !crc;
    }
    crc as u32
}

/// `UDI!`, or `udi!` (the same with a compressed body).
pub fn is_udi(data: &[u8]) -> bool {
    data.len() >= 16 && (data.starts_with(b"UDI!") || data.starts_with(b"udi!"))
}

pub fn open(data: &[u8]) -> Result<SecDisk> {
    let mut d = SecDisk::new("UDI", tracks(data)?)?;
    d.set_crc_ok(crc_ok(data));
    Ok(d)
}

#[cfg(test)]
mod tests {
    /// Values of the JavaScript port that matches 41 of the 48 sample UDIs.
    #[test]
    fn buggy_crc_as_unreal_speccy() {
        assert_eq!(super::buggy_crc(b"123456789"), 0x1628_D64D);
        assert_eq!(super::buggy_crc(&[0xFF, 0, 0x80, 0x7F]), 0xF960_7BC2);
    }
}
