//! A large zip on a server that gives parts of a file: its list of files from the end of
//! it, and one file from the bytes where it lies.

use std::io::Read;

use flate2::read::DeflateDecoder;

use super::read::decode_name;
use crate::{Error, Result};

const END: usize = 22;
const CENTRAL: usize = 46;
const LOCAL: usize = 30;

/// A file of the zip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    /// Its path, `/` between folders.
    pub path: String,
    /// Where its local header is in the zip.
    pub offset: u64,
    /// Bytes from there that surely hold the header and the data.
    pub span: u64,
    pub packed: u32,
    pub size: u32,
    pub crc: u32,
    pub method: u16,
}

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

fn u16_at(b: &[u8], i: usize) -> usize {
    b.get(i..i + 2).map_or(0, |b| usize::from(u16::from_le_bytes([b[0], b[1]])))
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The files of a zip whose last bytes are `tail` (folders and encrypted files are left out).
/// `Err(n)` in the `Ok`: the list needs the last `n` bytes. No zip64.
pub fn list_tail(tail: &[u8]) -> Result<std::result::Result<Vec<RemoteEntry>, u64>> {
    let end = (0..tail.len().saturating_sub(END - 1))
        .rev()
        .take(END + usize::from(u16::MAX))
        .find(|&i| tail[i..].starts_with(b"PK\x05\x06") && i + END + u16_at(tail, i + 20) == tail.len())
        .ok_or_else(|| fmt("no list of files at the end of the ZIP"))?;
    let (count, len, at) = (u16_at(tail, end + 10), u32_at(tail, end + 12), u32_at(tail, end + 16));
    if count == 0xFFFF || at == u32::MAX {
        return Err(fmt("ZIP64 is not supported here"));
    }
    let Some(from) = end.checked_sub(len as usize) else {
        return Ok(Err(u64::from(len) + (tail.len() - end) as u64));
    };
    let list = &tail[from..end];
    let mut out: Vec<RemoteEntry> = Vec::with_capacity(count);
    let mut p = 0;
    for _ in 0..count {
        let h = list.get(p..p + CENTRAL).filter(|h| h.starts_with(b"PK\x01\x02")).ok_or_else(|| fmt("damaged list of files in the ZIP"))?;
        let name_len = u16_at(h, 28);
        let name = list.get(p + CENTRAL..p + CENTRAL + name_len).ok_or_else(|| fmt("damaged list of files in the ZIP"))?;
        p += CENTRAL + name_len + u16_at(h, 30) + u16_at(h, 32);
        let flags = u16_at(h, 8) as u16;
        let e = RemoteEntry {
            path: decode_name(name, flags),
            offset: u32_at(h, 42).into(),
            // The extra field of the local header may be longer than the one here.
            span: LOCAL as u64 + name_len as u64 + u64::from(u32_at(h, 20)) + 1024,
            packed: u32_at(h, 20),
            size: u32_at(h, 24),
            crc: u32_at(h, 16),
            method: u16_at(h, 10) as u16,
        };
        if flags & 1 == 0 && !e.path.ends_with('/') {
            out.push(e);
        }
    }
    // Nothing is asked past the last file.
    for e in &mut out {
        e.span = e.span.min(u64::from(at).saturating_sub(e.offset));
    }
    Ok(Ok(out))
}

/// The file `e` from `bytes` of the zip that start at its offset.
pub fn take(bytes: &[u8], e: &RemoteEntry) -> Result<Vec<u8>> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err(fmt("not where the ZIP's list says"));
    }
    let from = LOCAL + u16_at(bytes, 26) + u16_at(bytes, 28);
    let data = bytes.get(from..from + e.packed as usize).ok_or_else(|| fmt("the file in the ZIP is cut short"))?;
    let out = match e.method {
        0 => data.to_vec(),
        8 => {
            let mut out = Vec::new();
            DeflateDecoder::new(data).take(u64::from(e.size) + 1).read_to_end(&mut out)?;
            out
        }
        m => return Err(Error::Format(format!("ZIP method {m} is not supported"))),
    };
    if out.len() != e.size as usize || crc32fast::hash(&out) != e.crc {
        return Err(fmt("damaged file in the ZIP (CRC)"));
    }
    Ok(out)
}
