//! CSW (Compressed Square Wave, Ramsoft, versions 1.01 and 2.0): a tape as the lengths of its
//! pulses, in samples. Read only; the blocks are found by [`crate::pulses`].

use std::io::Read;

use crate::tzx::Tzx;
use crate::{Error, Result};

pub(crate) const SIGNATURE: &[u8; 23] = b"Compressed Square Wave\x1A";
/// Most unpacked bytes read.
const MAX_RLE: u64 = 32 * 1024 * 1024;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

pub fn is_csw(bytes: &[u8]) -> bool {
    bytes.starts_with(SIGNATURE)
}

fn u32_at(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

/// A CSW file as a tape that is never written (see [`crate::pulses`]).
pub fn parse(bytes: &[u8]) -> Result<Tzx> {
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
    Ok(crate::pulses::tape(&p, rate, format!("CSW {major}.{minor:02}"), cut))
}
