//! TZX tape container: `"ZXTape!" 0x1A major minor` followed by blocks, each an
//! ID byte and a body whose length is given by the ID.
//!
//! Every block is one entry. Standard speed blocks (`0x10`) behave as TAP blocks;
//! the others are shown by label and kept byte for byte.

use crate::tap::{file_blocks, load_block, num, tap_entry, TapBlock, TapEntry};
use crate::pulses::Recording;
use crate::{Error, Result, ZxFile};

pub(crate) const SIGNATURE: &[u8; 8] = b"ZXTape!\x1A";
const SAVE_PAUSE_MS: u16 = 1000;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TzxBlock {
    pub id: u8,
    /// Everything after the ID.
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tzx {
    pub major: u8,
    pub minor: u8,
    pub blocks: Vec<TzxBlock>,
    /// The recording (CSW, WAV) the blocks were found in ([`crate::pulses`]): such a tape is never written.
    pub rec: Option<Recording>,
}

impl Default for Tzx {
    fn default() -> Tzx {
        Tzx::new()
    }
}

pub fn block_label(id: u8) -> &'static str {
    match id {
        0x10 => "Standard",
        0x11 => "Turbo",
        0x12 => "Pure tone",
        0x13 => "Pulses",
        0x14 => "Pure data",
        0x15 => "Direct rec",
        0x16 => "C64 ROM",
        0x17 => "C64 turbo",
        0x18 => "CSW",
        0x19 => "Generalized",
        0x20 => "Pause",
        0x21 => "Group start",
        0x22 => "Group end",
        0x23 => "Jump",
        0x24 => "Loop start",
        0x25 => "Loop end",
        0x26 => "Call seq",
        0x27 => "Return",
        0x28 => "Select",
        0x2A => "Stop 48K",
        0x2B => "Signal",
        0x30 => "Text",
        0x31 => "Message",
        0x32 => "Archive",
        0x33 => "Hardware",
        0x34 => "Emulation",
        0x35 => "Custom",
        0x40 => "Snapshot",
        0x5A => "Glue",
        _ => "Unknown",
    }
}

/// Group, jump, loop, call/return and select blocks.
pub fn is_flow_control(id: u8) -> bool {
    (0x21..=0x28).contains(&id)
}

fn get_u8(d: &[u8], i: usize) -> Option<usize> {
    d.get(i).map(|&b| b as usize)
}

fn get_u16(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize)
}

fn get_u24(d: &[u8], i: usize) -> Option<usize> {
    Some(get_u16(d, i)? | get_u8(d, i + 2)? << 16)
}

fn get_u32(d: &[u8], i: usize) -> Option<usize> {
    let v = u32::from_le_bytes([*d.get(i)?, *d.get(i + 1)?, *d.get(i + 2)?, *d.get(i + 3)?]);
    usize::try_from(v).ok()
}

/// Body length of block `id` whose body starts at `rest[0]`; `None` when the
/// length fields themselves run past the end.
fn body_len(id: u8, rest: &[u8]) -> Option<usize> {
    let (fixed, var): (usize, usize) = match id {
        0x10 => (4, get_u16(rest, 2)?),
        0x11 => (0x12, get_u24(rest, 0x0F)?),
        0x12 => (4, 0),
        0x13 => (1, 2 * get_u8(rest, 0)?),
        0x14 => (0x0A, get_u24(rest, 7)?),
        0x15 => (8, get_u24(rest, 5)?),
        0x20 | 0x23 | 0x24 => (2, 0),
        0x21 | 0x30 => (1, get_u8(rest, 0)?),
        0x22 | 0x25 | 0x27 => (0, 0),
        0x26 => (2, 2 * get_u16(rest, 0)?),
        0x28 | 0x32 => (2, get_u16(rest, 0)?),
        0x31 => (2, get_u8(rest, 1)?),
        0x33 => (1, 3 * get_u8(rest, 0)?),
        0x34 => (8, 0),
        0x35 => (0x14, get_u32(rest, 0x10)?),
        // Spec: type byte, 3-byte length, data (header is 4 bytes).
        0x40 => (4, get_u24(rest, 1)?),
        0x5A => (9, 0),
        // Fixed by the spec (length field 0 and 1), whatever the field says:
        // some tapes put 4 in #2A's (Fuse and Xpeccy+ do the same).
        0x2A => (4, 0),
        0x2B => (5, 0),
        // 0x16..0x19 and unknown IDs.
        _ => (4, get_u32(rest, 0)?),
    };
    fixed.checked_add(var)
}

/// Offsets of the relative block references (`i16`) inside a body.
fn ref_offsets(b: &TzxBlock) -> Vec<usize> {
    let d = &b.body;
    let offs = match b.id {
        0x23 => vec![0],
        0x26 => {
            let n = get_u16(d, 0).unwrap_or(0);
            (0..n).map(|k| 2 + 2 * k).collect()
        }
        0x28 => {
            let mut out = Vec::new();
            let n = get_u8(d, 2).unwrap_or(0);
            let mut p = 3;
            for _ in 0..n {
                let Some(len) = get_u8(d, p + 2) else { break };
                out.push(p);
                p += 3 + len;
            }
            out
        }
        _ => Vec::new(),
    };
    offs.into_iter().filter(|&p| p + 2 <= d.len()).collect()
}

impl TzxBlock {
    /// The TAP block of a standard speed block.
    fn tap_block(&self) -> Option<TapBlock> {
        if self.id != 0x10 {
            return None;
        }
        TapBlock::from_raw(self.body.get(4..)?).ok()
    }

    /// The block in a turbo speed block, when all of its last byte is used.
    fn turbo_block(&self) -> Option<TapBlock> {
        if self.id != 0x11 || self.body.get(0x0C) != Some(&8) {
            return None;
        }
        TapBlock::from_raw(self.body.get(0x12..)?).ok().filter(|b| !b.bad_checksum())
    }

    fn standard(b: &TapBlock, pause: u16) -> TzxBlock {
        let raw = b.to_raw();
        let mut body = Vec::with_capacity(raw.len() + 4);
        body.extend_from_slice(&pause.to_le_bytes());
        body.extend_from_slice(&(raw.len() as u16).to_le_bytes());
        body.extend_from_slice(&raw);
        TzxBlock { id: 0x10, body }
    }
}

impl Tzx {
    /// Empty tape, version 1.20.
    pub fn new() -> Tzx {
        Tzx { major: 1, minor: 20, blocks: Vec::new(), rec: None }
    }

    pub fn parse(bytes: &[u8]) -> Result<Tzx> {
        if bytes.len() < 10 || &bytes[..8] != SIGNATURE {
            return Err(fmt("not a TZX file"));
        }
        let mut blocks = Vec::new();
        let mut pos = 10;
        while pos < bytes.len() {
            let id = bytes[pos];
            let rest = &bytes[pos + 1..];
            let len = body_len(id, rest)
                .filter(|&n| n <= rest.len())
                .ok_or_else(|| fmt("TZX block is truncated"))?;
            if id == 0x10 && len < 6 {
                return Err(fmt("TZX standard block is too short"));
            }
            blocks.push(TzxBlock { id, body: rest[..len].to_vec() });
            pos += 1 + len;
        }
        Ok(Tzx { major: bytes[8], minor: bytes[9], blocks, rec: None })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        out.push(self.major);
        out.push(self.minor);
        for b in &self.blocks {
            out.push(b.id);
            out.extend_from_slice(&b.body);
        }
        out
    }

    /// The blocks that are parts of files: the standard ones, and a turbo header or the
    /// data of the length it gives, right after it. `None`: any other.
    fn tap_blocks(&self) -> Vec<Option<TapBlock>> {
        let mut out: Vec<Option<TapBlock>> = Vec::with_capacity(self.blocks.len());
        for (i, b) in self.blocks.iter().enumerate() {
            let t = b.tap_block().or_else(|| {
                b.turbo_block().filter(|t| {
                    let len = |h: &Option<TapBlock>| h.as_ref().and_then(TapBlock::header).map(|h| usize::from(h.data_len));
                    let header = t.header().is_some_and(|h| h.typ < 4);
                    header || (t.flag != 0 && i > 0 && len(&out[i - 1]) == Some(t.data.len()))
                })
            });
            out.push(t);
        }
        out
    }

    /// True if block `idx` is a part of a file (see [`Tzx::entries`]): it is copied as one.
    pub fn is_file_block(&self, idx: usize) -> bool {
        match self.blocks.get(idx).map(|b| b.id) {
            Some(0x10) => true,
            Some(0x11) => self.tap_blocks()[idx].is_some(),
            _ => false,
        }
    }

    /// Bytes in the blocks whose checksum is right and in those where it is wrong.
    pub(crate) fn data_score(&self) -> (usize, usize) {
        let blocks = self.blocks.iter().filter_map(|b| b.tap_block().or_else(|| b.turbo_block()));
        blocks.fold((0, 0), |(good, bad), b| if b.bad_checksum() { (good, bad + b.data.len() + 1) } else { (good + b.data.len() + 1, bad) })
    }

    /// The rows: files as in a TAP (the data of a turbo one is `Turbo data`), other blocks by their kind.
    pub fn entries(&self) -> Vec<TapEntry> {
        self.blocks
            .iter()
            .zip(self.tap_blocks())
            .map(|(b, t)| match t {
                Some(t) => {
                    let mut e = tap_entry(&t);
                    if b.id == 0x11 && !e.is_header {
                        e.name = "Turbo data".into();
                    }
                    e
                }
                None => TapEntry {
                    name: block_label(b.id).to_string(),
                    is_header: false,
                    kind: ' ',
                    flag: 0,
                    length: b.body.len().min(u16::MAX as usize) as u16,
                    bad_checksum: false,
                    cols: [format!("#{:02X}", b.id), num(b.body.len() as u32), String::new()],
                },
            })
            .collect()
    }

    /// Loads a file block (see [`Tzx::entries`]) as [`crate::tap::Tap::load`]; any other
    /// block before it counts as "not a header".
    pub fn load(&self, idx: usize, hobeta_start_addr: u16) -> Result<ZxFile> {
        let b = self.blocks.get(idx).ok_or_else(|| fmt("no such block"))?;
        let std = self.tap_blocks();
        if b.tap_block().is_none() && std[idx].is_none() {
            return Err(fmt("not a standard block"));
        }
        let refs: Vec<Option<&TapBlock>> = std.iter().map(Option::as_ref).collect();
        load_block(&refs, idx, hobeta_start_addr)
    }

    /// Read from a recording (CSW, WAV): never written.
    pub fn read_only(&self) -> bool {
        self.rec.is_some()
    }

    fn writable(&self) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// Appends a header block and a data block, each with a 1000 ms pause.
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        self.writable()?;
        let pair = file_blocks(f)?;
        self.blocks.extend(pair.iter().map(|b| TzxBlock::standard(b, SAVE_PAUSE_MS)));
        Ok(())
    }

    pub fn push_raw(&mut self, b: TzxBlock) {
        self.blocks.push(b);
    }

    /// Renames a header block, standard or turbo, keeping its pause and speed.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.writable()?;
        let b = self.blocks.get_mut(idx).ok_or_else(|| fmt("no such block"))?;
        let mut t = b.tap_block().or_else(|| b.turbo_block()).ok_or_else(|| fmt("not a header block"))?;
        t.rename_header(name)?;
        if b.id == 0x11 {
            b.body.truncate(0x12);
            b.body.extend_from_slice(&t.to_raw());
            return Ok(());
        }
        let pause = u16::from_le_bytes([b.body[0], b.body[1]]);
        *b = TzxBlock::standard(&t, pause);
        Ok(())
    }

    /// Removes the blocks. Relative references of the surviving jump, call
    /// sequence and select blocks are recomputed to point to the same blocks;
    /// references outside the tape are kept. Deleting a referenced block is
    /// refused. Nothing changes on error.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        let n = self.blocks.len();
        if idxs.iter().any(|&i| i >= n) {
            return Err(fmt("no such block"));
        }
        let mut keep = vec![true; n];
        for &i in idxs {
            keep[i] = false;
        }
        // Index of each block after the deletion (for a kept block).
        let new_idx: Vec<i64> = keep
            .iter()
            .scan(0i64, |k, &kept| {
                let i = *k;
                *k += kept as i64;
                Some(i)
            })
            .collect();
        let mut patches = Vec::new();
        for (i, b) in self.blocks.iter().enumerate().filter(|&(i, _)| keep[i]) {
            for p in ref_offsets(b) {
                let off = i16::from_le_bytes([b.body[p], b.body[p + 1]]);
                let t = i as i64 + off as i64;
                if !(0..n as i64).contains(&t) {
                    continue;
                }
                if !keep[t as usize] {
                    return Err(fmt("block is a jump target"));
                }
                let new_off = (new_idx[t as usize] - new_idx[i]) as i16;
                patches.push((i, p, new_off));
            }
        }
        for (i, p, off) in patches {
            self.blocks[i].body[p..p + 2].copy_from_slice(&off.to_le_bytes());
        }
        let mut k = keep.iter();
        self.blocks.retain(|_| *k.next().unwrap());
        Ok(())
    }
}
