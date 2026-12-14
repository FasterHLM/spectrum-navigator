//! TAP container: a sequence of `u16 len, flag, data, xor` blocks.
//!
//! Entry `i` of [`Tap::entries`] is block `i`. Field mapping follows SN's
//! `tapMDF`/`tapLoad`/`tapSave` but for BASIC, which follows TR-DOS: for a
//! Program header the data length (program and variables) becomes the TR-DOS
//! start, `param2` (program length) the TR-DOS length and `param1` (autostart
//! line) the line; for other headers `param1` is the start address.

use crate::zxfile::catalog_fields;
use crate::{zx_name_display, Error, Result, ZxFile};

const MAX_DATA: usize = 65533;
const HEADER_LEN: usize = 17;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapBlock {
    pub flag: u8,
    /// Without flag and xor.
    pub data: Vec<u8>,
    /// Stored xor byte when it did not match (kept so a bad block round-trips).
    bad_xor: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapHeader {
    /// 0 Program, 1 Number array, 2 Character array, 3 Bytes.
    pub typ: u8,
    pub name: [u8; 10],
    pub data_len: u16,
    pub param1: u16,
    pub param2: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapEntry {
    pub name: String,
    pub is_header: bool,
    /// `P`, `N`, `C`, `B` for headers, a space otherwise.
    pub kind: char,
    pub flag: u8,
    /// Data length of the block.
    pub length: u16,
    pub bad_checksum: bool,
    /// Header: `[param2 or param1, data_len, "(line)"]`; data block: `[flag, length, ""]`.
    pub cols: [String; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tap {
    pub blocks: Vec<TapBlock>,
    /// Why the tape is read-only: it ends in zeros, a block cut short or a
    /// block of length 0 or 1, and only the blocks before it are listed.
    /// Writing would drop the rest, so it is never written.
    pub flaw: Option<&'static str>,
}

fn xor(flag: u8, data: &[u8]) -> u8 {
    data.iter().fold(flag, |a, &b| a ^ b)
}

fn u16_at(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}

/// Decimal with thousands separated by commas, as `extnum` + `ChangeChar` in SN.
pub(crate) fn num(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl TapBlock {
    pub fn new(flag: u8, data: Vec<u8>) -> TapBlock {
        TapBlock { flag, data, bad_xor: None }
    }

    pub fn header(&self) -> Option<TapHeader> {
        if self.flag != 0 || self.data.len() != HEADER_LEN {
            return None;
        }
        let d = &self.data;
        Some(TapHeader {
            typ: d[0],
            name: d[1..11].try_into().unwrap(),
            data_len: u16_at(d, 11),
            param1: u16_at(d, 13),
            param2: u16_at(d, 15),
        })
    }

    pub fn bad_checksum(&self) -> bool {
        self.bad_xor.is_some()
    }

    /// Block from its `flag, data, xor` bytes (at least 2).
    pub(crate) fn from_raw(raw: &[u8]) -> Result<TapBlock> {
        let n = raw.len();
        if n < 2 {
            return Err(fmt("TAP block is too short"));
        }
        let flag = raw[0];
        let data = raw[1..n - 1].to_vec();
        let stored = raw[n - 1];
        let bad_xor = (xor(flag, &data) != stored).then_some(stored);
        Ok(TapBlock { flag, data, bad_xor })
    }

    /// `flag, data, xor` bytes; a mismatched stored xor is written back as is.
    pub(crate) fn to_raw(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + 2);
        out.push(self.flag);
        out.extend_from_slice(&self.data);
        out.push(self.bad_xor.unwrap_or_else(|| xor(self.flag, &self.data)));
        out
    }

    /// Renames a header block; the name is padded or truncated to 10 bytes.
    pub(crate) fn rename_header(&mut self, name: &[u8]) -> Result<()> {
        if self.header().is_none() {
            return Err(fmt("not a header block"));
        }
        let mut n = [b' '; 10];
        let k = name.len().min(10);
        n[..k].copy_from_slice(&name[..k]);
        self.data[1..11].copy_from_slice(&n);
        self.bad_xor = None;
        Ok(())
    }
}

fn header_block(typ: u8, name: &[u8], data_len: u16, p1: u16, p2: u16) -> TapBlock {
    let mut d = Vec::with_capacity(HEADER_LEN);
    d.push(typ);
    let mut n = [b' '; 10];
    let k = name.len().min(10);
    n[..k].copy_from_slice(&name[..k]);
    d.extend_from_slice(&n);
    d.extend_from_slice(&data_len.to_le_bytes());
    d.extend_from_slice(&p1.to_le_bytes());
    d.extend_from_slice(&p2.to_le_bytes());
    TapBlock::new(0, d)
}

/// Entry for a block, as `tapMDF`.
pub(crate) fn tap_entry(b: &TapBlock) -> TapEntry {
    let length = b.data.len().min(u16::MAX as usize) as u16;
    match b.header() {
        Some(h) => {
            let name = zx_name_display(&h.name).trim().to_string();
            let first = if h.typ == 0 { h.param2 } else { h.param1 };
            let line = if h.typ == 0 {
                let l = if h.param1 > 9999 { "none".to_string() } else { h.param1.to_string() };
                format!("({l:>4})")
            } else {
                String::new()
            };
            TapEntry {
                name,
                is_header: true,
                kind: ['P', 'N', 'C', 'B'].get(h.typ as usize).copied().unwrap_or(' '),
                flag: 0,
                length,
                bad_checksum: b.bad_checksum(),
                cols: [num(first.into()), num(h.data_len.into()), line],
            }
        }
        None => TapEntry {
            name: "Data".to_string(),
            is_header: false,
            kind: ' ',
            flag: b.flag,
            length,
            bad_checksum: b.bad_checksum(),
            cols: [b.flag.to_string(), num(length.into()), String::new()],
        },
    }
}

/// Loads block `idx` of `blocks`, where `None` is a non-standard (TZX) block
/// that counts as "not a header". A non-header block right after a header takes
/// its name, type, start and line (as `tapLoad`); any other block is `less{idx}`,
/// type C at `hobeta_start_addr` (so a header block itself loads as its 17 bytes).
pub(crate) fn load_block(blocks: &[Option<&TapBlock>], idx: usize, hobeta_start_addr: u16) -> Result<ZxFile> {
    let b = blocks.get(idx).copied().flatten().ok_or_else(|| fmt("no such block"))?;
    if b.data.len() > MAX_DATA {
        return Err(Error::TooLarge);
    }
    let prev = if idx > 0 && b.header().is_none() { blocks[idx - 1].and_then(TapBlock::header) } else { None };
    let (name, typ, start, line) = match prev {
        Some(h) if h.typ == 0 => (h.name.to_vec(), b'B', h.param2, Some(h.param1)),
        Some(h) => (h.name.to_vec(), b'C', h.param1, None),
        None => {
            let mut n = format!("less{idx}").into_bytes();
            n.resize(8, b' ');
            (n, b'C', hobeta_start_addr, None)
        }
    };
    let len = b.data.len();
    let total = len + if typ == b'B' { 4 } else { 0 };
    let sectors = total.div_ceil(256);
    if sectors > 255 {
        return Err(Error::TooLarge);
    }
    let mut body = b.data.clone();
    if typ == b'B' {
        let l = line.unwrap_or(0).to_le_bytes();
        body.extend_from_slice(&[0x80, 0xAA, l[0], l[1]]);
    }
    body.resize(sectors * 256, 0);
    let (start, length) = catalog_fields(typ, start, len);
    Ok(ZxFile { name, typ, start, length, sectors: sectors as u8, line, body })
}

/// Autostart line of a BASIC file: the `0x80 0xAA line` tail after the
/// data (program and variables), else `f.line`, else `0x8000` (no autostart).
pub fn basic_line(f: &ZxFile) -> u16 {
    let len = f.data_len();
    let tail = f.body.get(len..len + 4).filter(|t| t[0] == 0x80 && t[1] == 0xAA);
    tail.map(|t| u16::from_le_bytes([t[2], t[3]])).or(f.line).unwrap_or(0x8000)
}

/// Header block and data block for a file: its data as the body holds it
/// (a length past the sectors is cut to them, as +3, MDOS and BS-DOS do).
pub(crate) fn file_blocks(f: &ZxFile) -> Result<[TapBlock; 2]> {
    let data = f.data();
    let len = data.len();
    if len > MAX_DATA {
        return Err(Error::TooLarge);
    }
    let hdr = if f.typ == b'B' {
        header_block(0, &f.name, len as u16, basic_line(f), f.prog_len() as u16)
    } else {
        header_block(3, &f.name, len as u16, f.start, 32768)
    };
    Ok([hdr, TapBlock::new(0xFF, data.to_vec())])
}

impl Tap {
    pub fn new() -> Tap {
        Tap::default()
    }

    pub fn parse(bytes: &[u8]) -> Result<Tap> {
        let mut blocks = Vec::new();
        let mut pos = 0;
        let mut flaw = None;
        while pos < bytes.len() {
            // What follows the last sound block: with blocks before it the tape
            // opens read-only (as emulators load such tapes); else it is no TAP.
            let bad = if bytes[pos..].iter().all(|&b| b == 0) {
                Some(("zeros at the end", "TAP block is too short"))
            } else if pos + 2 > bytes.len() {
                Some(("cut short", "TAP block is truncated"))
            } else {
                let w = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
                if w < 2 {
                    Some(("a broken block", "TAP block is too short"))
                } else if pos + 2 + w > bytes.len() {
                    Some(("cut short", "TAP block is truncated"))
                } else {
                    None
                }
            };
            if let Some((why, err)) = bad {
                if blocks.is_empty() {
                    return Err(fmt(err));
                }
                flaw = Some(why);
                break;
            }
            let end = pos + 2 + u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
            blocks.push(TapBlock::from_raw(&bytes[pos + 2..end])?);
            pos = end;
        }
        Ok(Tap { blocks, flaw })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for b in &self.blocks {
            out.extend_from_slice(&((b.data.len() + 2) as u16).to_le_bytes());
            out.extend_from_slice(&b.to_raw());
        }
        out
    }

    pub fn entries(&self) -> Vec<TapEntry> {
        self.blocks.iter().map(tap_entry).collect()
    }

    /// Loads block `idx`; see [`load_block`].
    pub fn load(&self, idx: usize, hobeta_start_addr: u16) -> Result<ZxFile> {
        let blocks: Vec<Option<&TapBlock>> = self.blocks.iter().map(Some).collect();
        load_block(&blocks, idx, hobeta_start_addr)
    }

    /// Never written (see [`Tap::flaw`]).
    pub fn read_only(&self) -> bool {
        self.flaw.is_some()
    }

    fn writable(&self) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// Appends a header block and a data block.
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        self.writable()?;
        self.blocks.extend(file_blocks(f)?);
        Ok(())
    }

    /// Removes the blocks; all indices are validated before any change.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        if idxs.iter().any(|&i| i >= self.blocks.len()) {
            return Err(fmt("no such block"));
        }
        let mut keep = vec![true; self.blocks.len()];
        for &i in idxs {
            keep[i] = false;
        }
        let mut k = keep.iter();
        self.blocks.retain(|_| *k.next().unwrap());
        Ok(())
    }

    /// Renames a header block; the name is padded or truncated to 10 bytes.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.writable()?;
        self.blocks.get_mut(idx).ok_or_else(|| fmt("no such block"))?.rename_header(name)
    }
}
