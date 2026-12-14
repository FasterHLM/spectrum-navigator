//! TD0 image (TeleDisk): `TD` plain, `td` with LZHUF "advanced compression"
//! after the 12-byte header; optional comment; tracks with sectors whose
//! data are stored raw, as a repeated 2-byte pattern, or run-length coded.

use super::lzhuf;
use super::sec::{Sec, SecDisk};
use crate::{Error, Result};

/// Bound on the unpacked size (a 2 x 255 track disk of 8 KiB sectors is less).
const MAX_UNPACKED: usize = 32 * 1024 * 1024;

fn bad(msg: &str) -> Error {
    Error::Format(format!("TD0: {msg}"))
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }

    fn u16(&mut self) -> Option<usize> {
        self.take(2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize)
    }
}

/// Expands one sector's data block (`len` bytes after the length field, the
/// first being the encoding) to `size` bytes.
fn expand(blk: &[u8], size: usize) -> Option<Vec<u8>> {
    let (&enc, body) = blk.split_first()?;
    let mut out = Vec::with_capacity(size);
    match enc {
        0 => out.extend_from_slice(body.get(..size)?),
        1 => {
            let count = u16::from_le_bytes([*body.first()?, *body.get(1)?]) as usize;
            let pat = body.get(2..4)?;
            for _ in 0..count {
                if out.len() >= size {
                    break;
                }
                out.extend_from_slice(pat);
            }
        }
        2 => {
            let mut r = Rd { b: body, p: 0 };
            while out.len() < size {
                let k = r.u8()?;
                let n = r.u8()? as usize;
                if k == 0 {
                    out.extend_from_slice(r.take(n)?);
                } else {
                    // A pattern of 2 × k bytes repeated n times (MAME
                    // `td0_dsk.cpp`, Dunfield's notes), not 2^k.
                    let pat = r.take(2 * k as usize)?.to_vec();
                    for _ in 0..n {
                        if out.len() >= size {
                            break;
                        }
                        out.extend_from_slice(&pat);
                    }
                }
            }
        }
        _ => return None,
    }
    out.resize(size, 0);
    Some(out)
}

/// TeleDisk CRC-16: polynomial 0xA097, initial value 0, most significant bit first.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0xA097 } else { crc << 1 };
        }
    }
    crc
}

/// True if the header CRC (bytes 10-11, over bytes 0-9) is right.
pub fn crc_ok(data: &[u8]) -> bool {
    data.len() >= 12 && crc16(&data[..10]) == u16::from_le_bytes([data[10], data[11]])
}

pub fn tracks(data: &[u8]) -> Result<Vec<Vec<Sec>>> {
    tracks_checked(data).map(|(t, _)| t)
}

/// The tracks and whether every CRC held: the header, the comment, each track
/// header (low byte of the CRC-16 of its first 3 bytes) and each sector (low
/// byte of the CRC-16 of its data).
pub fn tracks_checked(data: &[u8]) -> Result<(Vec<Vec<Sec>>, bool)> {
    if data.len() < 12 || !(data.starts_with(b"TD") || data.starts_with(b"td")) {
        return Err(bad("missing TD signature"));
    }
    let packed = data[0] == b't';
    let has_comment = data[7] & 0x80 != 0;
    let unpacked;
    let body: &[u8] = if packed {
        unpacked = lzhuf::decompress(&data[12..], MAX_UNPACKED);
        &unpacked
    } else {
        &data[12..]
    };
    let mut ok = crc_ok(data);
    let mut r = Rd { b: body, p: 0 };
    if has_comment {
        let crc = r.u16().ok_or_else(|| bad("cut short"))?;
        let len = r.u16().ok_or_else(|| bad("cut short"))?;
        let c = r.take(6 + len).ok_or_else(|| bad("comment beyond the end of the file"))?;
        // The CRC covers the length, the date and the text.
        let mut covered = (len as u16).to_le_bytes().to_vec();
        covered.extend_from_slice(c);
        ok &= usize::from(crc16(&covered)) == crc;
    }
    let mut tracks: Vec<Vec<Sec>> = Vec::new();
    // A cut-short image keeps the tracks read so far (the catalogue decides).
    'tracks: while let Some(&[nsec, cyl, head, tcrc]) = r.take(4).map(|s| <&[u8; 4]>::try_from(s).unwrap()) {
        if nsec == 0xFF {
            break;
        }
        ok &= crc16(&[nsec, cyl, head]) as u8 == tcrc;
        let side = (head & 1) as usize;
        let lin = cyl as usize * 2 + side;
        if lin >= 512 {
            return Err(bad("too many tracks"));
        }
        let mut list = Vec::new();
        for _ in 0..nsec {
            let Some(&[c, h, rr, n, flags, scrc]) = r.take(6).map(|s| <&[u8; 6]>::try_from(s).unwrap()) else {
                break 'tracks;
            };
            let size = if n <= 6 { 128usize << n } else { 0 };
            if flags & 0x30 != 0 || size == 0 {
                continue;
            }
            let Some(len) = r.u16() else { break 'tracks };
            let Some(blk) = r.take(len) else { break 'tracks };
            if let Some(data) = expand(blk, size) {
                ok &= flags & 2 != 0 || crc16(&data) as u8 == scrc;
                list.push(Sec { c, h, r: rr, n, data });
            }
        }
        if tracks.len() <= lin {
            tracks.resize(lin + 1, Vec::new());
        }
        tracks[lin] = list;
    }
    if tracks.is_empty() {
        return Err(bad("no tracks"));
    }
    if tracks.len() % 2 == 1 {
        tracks.push(Vec::new());
    }
    Ok((tracks, ok))
}

/// A TeleDisk header (`TD` or `td`, see [`open`]) with a plausible version, data
/// rate and side count, or extension `td0` (a TRD may start with a file named `TD`).
pub fn is_td0(data: &[u8], ext_hint: &str) -> bool {
    let sig = data.len() >= 12 && (data.starts_with(b"TD") || data.starts_with(b"td"));
    sig && (ext_hint.eq_ignore_ascii_case("td0") || ((10..=21).contains(&data[4]) && data[5] & 0x7F <= 2 && data[9] <= 2))
}

pub fn open(data: &[u8]) -> Result<SecDisk> {
    let (t, ok) = tracks_checked(data)?;
    let mut d = SecDisk::new("TD0", t)?;
    d.set_crc_ok(ok);
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::expand;

    #[test]
    fn rle_pattern_is_two_times_k_bytes() {
        // k = 3: a 6-byte pattern twice, then 4 literal bytes, k = 1: a 2-byte pattern once.
        let mut blk = vec![2, 3, 2];
        blk.extend(*b"ABCDEF");
        blk.extend([0, 4]);
        blk.extend(*b"wxyz");
        blk.extend([1, 1]);
        blk.extend(*b"!?");
        assert_eq!(expand(&blk, 18).unwrap(), b"ABCDEFABCDEFwxyz!?".to_vec());
        // A short pattern run past the sector stops at its size.
        assert_eq!(expand(&[2, 2, 9, 1, 2, 3, 4], 8).unwrap(), vec![1, 2, 3, 4, 1, 2, 3, 4]);
        // A pattern cut short by the block is an error.
        assert!(expand(&[2, 3, 1, 1, 2], 6).is_none());
    }
}
