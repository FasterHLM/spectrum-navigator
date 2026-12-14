//! PZX (Perfect ZX Tape, Patrik Rak, version 1.0): a sequence of blocks, each a four-letter tag,
//! a 32-bit size and the data (little-endian). `PZXT` (header, first), `PULS` (pulses), `DATA`
//! (bits as pulse sequences), `PAUS` (pause), `BRWS` (browse point), `STOP` (stop the tape).
//!
//! The panel shows rows. A standard speed file of the ROM, as the ROM saves it and as TZX
//! `0x10` holds it, is a pilot `PULS` (a repeated 2168-T pulse, then 667 and 735), a `DATA` of
//! whole bytes with the ROM bit pulses (855+855 for 0, 1710+1710 for 1) and a tail, and a
//! `PAUS`: together one row that behaves as a TAP block (header rows give names, F5 copies the
//! file out). Any other block is a row of its own, kept byte for byte.
//!
//! Writing: a file saved into a PZX is a header and a data block in this standard form (pilot
//! of 8063 pulses for the header, 3223 for data, a tail of 945 T, a pause of one second after
//! each). Delete and rename work as in TZX (a rename of the header of a standard block).

use std::ops::Range;

use crate::tap::{file_blocks, load_block, num, tap_entry, TapBlock, TapEntry};
use crate::{Error, Result, ZxFile};

pub(crate) const SIGNATURE: &[u8; 4] = b"PZXT";

/// T cycles of the ROM pulses.
const PILOT: u16 = 2168;
const SYNC1: u16 = 667;
const SYNC2: u16 = 735;
const BIT0: u16 = 855;
const BIT1: u16 = 1710;
const TAIL: u16 = 945;
const HEADER_PILOT: u16 = 8063;
const DATA_PILOT: u16 = 3223;
/// One second at 3.5 MHz, the pause the ROM leaves after a block.
const PAUSE_T: u32 = 3_500_000;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PzxBlock {
    pub tag: [u8; 4],
    /// Everything after the size.
    pub body: Vec<u8>,
}

/// The blocks of one row, copied as they are (into another PZX, or out as a `.pzx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PzxGroup {
    pub blocks: Vec<PzxBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pzx {
    pub blocks: Vec<PzxBlock>,
}

impl Default for Pzx {
    fn default() -> Pzx {
        Pzx::new()
    }
}

/// A row: the blocks it takes and, for a standard speed block, its TAP form.
#[derive(Debug, Clone)]
struct Row {
    range: Range<usize>,
    std: Option<TapBlock>,
}

/// The fields of a `DATA` block.
struct DataInfo<'a> {
    bits: u32,
    s0: Vec<u16>,
    s1: Vec<u16>,
    data: &'a [u8],
}

fn u16_at(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}

fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

impl DataInfo<'_> {
    /// The fields; `None` when the block is shorter than its own counts say.
    fn parse(body: &[u8]) -> Option<DataInfo<'_>> {
        if body.len() < 8 {
            return None;
        }
        let bits = u32_at(body, 0) & 0x7FFF_FFFF;
        let (p0, p1) = (usize::from(body[6]), usize::from(body[7]));
        let seq = 8 + 2 * (p0 + p1);
        let bytes = (bits as usize).div_ceil(8);
        if body.len() < seq + bytes {
            return None;
        }
        let s = |from: usize, n: usize| (0..n).map(|k| u16_at(body, from + 2 * k)).collect::<Vec<_>>();
        Some(DataInfo { bits, s0: s(8, p0), s1: s(8 + 2 * p0, p1), data: &body[seq..seq + bytes] })
    }
}

/// `x` within 5 % of `want` (the ROM's own pulses vary by a few T cycles).
fn near(x: u16, want: u16) -> bool {
    u32::from(x).abs_diff(u32::from(want)) * 20 <= u32::from(want)
}

fn pulses_near(s: &[u16], want: &[u16]) -> bool {
    s.len() == want.len() && s.iter().zip(want).all(|(&a, &b)| near(a, b))
}

/// A `DATA` block of whole bytes with the ROM's bit pulses, as the TAP block it holds.
fn standard_data(b: &PzxBlock) -> Option<TapBlock> {
    if &b.tag != b"DATA" {
        return None;
    }
    let d = DataInfo::parse(&b.body)?;
    let exact = 8 + 2 * (d.s0.len() + d.s1.len()) + d.data.len() == b.body.len();
    if !exact || d.bits % 8 != 0 || d.bits < 16 || !pulses_near(&d.s0, &[BIT0, BIT0]) || !pulses_near(&d.s1, &[BIT1, BIT1]) {
        return None;
    }
    TapBlock::from_raw(d.data).ok()
}

/// True for a `PULS` that is the ROM's pilot and sync: `count*2168, 667, 735`.
fn is_pilot(b: &PzxBlock) -> bool {
    if &b.tag != b"PULS" || b.body.len() != 8 {
        return false;
    }
    let count = u16_at(&b.body, 0);
    count & 0x8000 != 0 && count & 0x7FFF >= 100 && near(u16_at(&b.body, 2), PILOT) && near(u16_at(&b.body, 4), SYNC1) && near(u16_at(&b.body, 6), SYNC2)
}

fn is_pause(b: &PzxBlock) -> bool {
    &b.tag == b"PAUS" && b.body.len() >= 4
}

fn pilot(count: u16) -> PzxBlock {
    let mut body = Vec::with_capacity(8);
    for v in [0x8000 | count, PILOT, SYNC1, SYNC2] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    PzxBlock { tag: *b"PULS", body }
}

fn data_block(t: &TapBlock) -> PzxBlock {
    let raw = t.to_raw();
    let mut body = Vec::with_capacity(raw.len() + 16);
    body.extend_from_slice(&((raw.len() as u32 * 8) | 0x8000_0000).to_le_bytes());
    body.extend_from_slice(&TAIL.to_le_bytes());
    body.extend_from_slice(&[2, 2]);
    for v in [BIT0, BIT0, BIT1, BIT1] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend_from_slice(&raw);
    PzxBlock { tag: *b"DATA", body }
}

fn pause_block() -> PzxBlock {
    PzxBlock { tag: *b"PAUS", body: PAUSE_T.to_le_bytes().to_vec() }
}

/// Pilot, data and pause of a TAP block as the ROM saves it.
fn standard_group(t: &TapBlock) -> Vec<PzxBlock> {
    vec![pilot(if t.flag < 128 { HEADER_PILOT } else { DATA_PILOT }), data_block(t), pause_block()]
}

/// The strings of a `PZXT` body after the two version bytes.
fn info_strings(body: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = body
        .get(2..)
        .unwrap_or_default()
        .split(|&b| b == 0)
        .map(|s| s.iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else if c >= 0x80 { '?' } else { ' ' }).collect())
        .collect();
    // A terminator at the end leaves one empty string too many.
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// The label a block has when it is not a standard block (a TZX block label's counterpart).
pub fn block_label(tag: &[u8; 4]) -> &'static str {
    match tag {
        b"PZXT" => "Header",
        b"PULS" => "Pulses",
        b"DATA" => "Data",
        b"PAUS" => "Pause",
        b"BRWS" => "Browse",
        b"STOP" => "Stop",
        _ => "Unknown",
    }
}

impl PzxBlock {
    fn new(tag: &[u8; 4], body: Vec<u8>) -> PzxBlock {
        PzxBlock { tag: *tag, body }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.tag);
        out.extend_from_slice(&(self.body.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.body);
    }

    /// The one-line row for a block that is not a standard one.
    fn entry(&self) -> TapEntry {
        let name = match &self.tag {
            b"PZXT" => info_strings(&self.body).first().filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| "Tape start".to_string()),
            b"BRWS" => String::from_utf8_lossy(&self.body).trim().to_string(),
            b"PAUS" if self.body.len() >= 4 => {
                let t = u32_at(&self.body, 0) & 0x7FFF_FFFF;
                format!("Pause {} ms", u64::from(t) * 1000 / 3_500_000)
            }
            b"STOP" => "Stop the tape".to_string(),
            t => block_label(t).to_string(),
        };
        TapEntry {
            name,
            is_header: false,
            kind: ' ',
            flag: 0,
            length: self.body.len().min(usize::from(u16::MAX)) as u16,
            bad_checksum: false,
            cols: [String::from_utf8_lossy(&self.tag).into_owned(), num(self.body.len().min(u32::MAX as usize) as u32), String::new()],
        }
    }
}

impl PzxGroup {
    /// The bytes of a PZX file holding just these blocks (after a `PZXT` header).
    pub fn to_file_bytes(&self) -> Vec<u8> {
        let mut p = Pzx::new();
        p.blocks.extend(self.blocks.iter().filter(|b| &b.tag != SIGNATURE).cloned());
        p.to_bytes()
    }

    /// Label for names: the tag of its main block.
    pub fn label(&self) -> String {
        match self.blocks.iter().find(|b| &b.tag == b"DATA").or_else(|| self.blocks.first()) {
            Some(b) => block_label(&b.tag).to_string(),
            None => "Unknown".to_string(),
        }
    }
}

impl Pzx {
    /// An empty tape: the header block, version 1.0, no title.
    pub fn new() -> Pzx {
        Pzx { blocks: vec![PzxBlock::new(SIGNATURE, vec![1, 0])] }
    }

    pub fn parse(bytes: &[u8]) -> Result<Pzx> {
        if !bytes.starts_with(SIGNATURE) {
            return Err(fmt("not a PZX file"));
        }
        let mut blocks = Vec::new();
        let mut pos = 0usize;
        while pos < bytes.len() {
            let head = bytes.get(pos..pos + 8).ok_or_else(|| fmt("PZX block is truncated"))?;
            let size = u32_at(head, 4) as usize;
            let body = bytes.get(pos + 8..pos + 8 + size).ok_or_else(|| fmt("PZX block is truncated"))?;
            let tag = [head[0], head[1], head[2], head[3]];
            if &tag == SIGNATURE {
                if body.len() < 2 {
                    return Err(fmt("PZX header block is too short"));
                }
                if body[0] != 1 {
                    return Err(Error::Format(format!("PZX version {}.{} is not supported", body[0], body[1])));
                }
            }
            blocks.push(PzxBlock { tag, body: body.to_vec() });
            pos += 8 + size;
        }
        Ok(Pzx { blocks })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for b in &self.blocks {
            b.write(&mut out);
        }
        out
    }

    /// `(major, minor)` of the first header block.
    pub fn version(&self) -> (u8, u8) {
        self.blocks.first().filter(|b| &b.tag == SIGNATURE).map_or((1, 0), |b| (b.body[0], b.body[1]))
    }

    /// The title and the `key: value` pairs of the first header block.
    pub fn info(&self) -> Vec<String> {
        let Some(h) = self.blocks.first() else { return Vec::new() };
        let s = info_strings(&h.body);
        let mut out = Vec::new();
        if let Some(t) = s.first().filter(|t| !t.is_empty()) {
            out.push(format!("Title: {t}"));
        }
        for kv in s.get(1..).unwrap_or_default().chunks(2) {
            out.push(format!("{}: {}", kv[0], kv.get(1).map_or("", String::as_str)));
        }
        out
    }

    pub fn title(&self) -> String {
        self.info().into_iter().find_map(|l| l.strip_prefix("Title: ").map(str::to_string)).unwrap_or_default()
    }

    fn rows(&self) -> Vec<Row> {
        let b = &self.blocks;
        let mut rows = Vec::new();
        let mut i = 0;
        while i < b.len() {
            let data_at = if is_pilot(&b[i]) && i + 1 < b.len() && standard_data(&b[i + 1]).is_some() {
                Some(i + 1)
            } else if standard_data(&b[i]).is_some() {
                Some(i)
            } else {
                None
            };
            match data_at {
                Some(d) => {
                    let end = if b.get(d + 1).is_some_and(is_pause) { d + 2 } else { d + 1 };
                    rows.push(Row { range: i..end, std: standard_data(&b[d]) });
                    i = end;
                }
                None => {
                    rows.push(Row { range: i..i + 1, std: None });
                    i += 1;
                }
            }
        }
        rows
    }

    /// Number of rows.
    pub fn row_count(&self) -> usize {
        self.rows().len()
    }

    pub fn entries(&self) -> Vec<TapEntry> {
        self.rows()
            .iter()
            .map(|r| match &r.std {
                Some(t) => tap_entry(t),
                None => self.blocks[r.range.start].entry(),
            })
            .collect()
    }

    /// The blocks of row `idx`.
    pub fn group(&self, idx: usize) -> Result<PzxGroup> {
        let rows = self.rows();
        let r = rows.get(idx).ok_or_else(|| fmt("no such block"))?;
        Ok(PzxGroup { blocks: self.blocks[r.range.clone()].to_vec() })
    }

    /// The rows as groups of blocks, without the header blocks.
    pub fn groups(&self) -> Vec<PzxGroup> {
        self.rows()
            .iter()
            .filter(|r| &self.blocks[r.range.start].tag != SIGNATURE)
            .map(|r| PzxGroup { blocks: self.blocks[r.range.clone()].to_vec() })
            .collect()
    }

    /// True if row `idx` is a standard speed block (a TAP block).
    pub fn is_standard(&self, idx: usize) -> bool {
        self.rows().get(idx).is_some_and(|r| r.std.is_some())
    }

    /// Loads a standard row as [`crate::tap::Tap::load`]; a row that is not standard before it
    /// counts as "not a header".
    pub fn load(&self, idx: usize, hobeta_start_addr: u16) -> Result<ZxFile> {
        let rows = self.rows();
        let refs: Vec<Option<&TapBlock>> = rows.iter().map(|r| r.std.as_ref()).collect();
        if refs.get(idx).is_none_or(Option::is_none) {
            return Err(fmt("not a standard block"));
        }
        load_block(&refs, idx, hobeta_start_addr)
    }

    /// Appends a header block and a data block, each with its pilot and a one-second pause.
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        let pair = file_blocks(f)?;
        for t in &pair {
            self.blocks.extend(standard_group(t));
        }
        Ok(())
    }

    /// Appends the blocks of a row of another PZX.
    pub fn push_group(&mut self, g: &PzxGroup) {
        self.blocks.extend(g.blocks.iter().filter(|b| &b.tag != SIGNATURE).cloned());
    }

    /// Renames the header of a standard row, keeping its pilot and pause.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let rows = self.rows();
        let r = rows.get(idx).ok_or_else(|| fmt("no such block"))?;
        let mut t = r.std.clone().ok_or_else(|| fmt("not a header block"))?;
        t.rename_header(name)?;
        let at = r.range.clone().find(|&k| &self.blocks[k].tag == b"DATA").ok_or_else(|| fmt("not a header block"))?;
        self.blocks[at] = data_block(&t);
        Ok(())
    }

    /// Removes the rows (all their blocks). The leading header block stays.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        let rows = self.rows();
        if idxs.iter().any(|&i| i >= rows.len()) {
            return Err(fmt("no such block"));
        }
        if idxs.iter().any(|&i| rows[i].range.start == 0) {
            return Err(fmt("the PZX header block cannot be deleted"));
        }
        let mut keep = vec![true; self.blocks.len()];
        for &i in idxs {
            for k in rows[i].range.clone() {
                keep[k] = false;
            }
        }
        let mut k = keep.iter();
        self.blocks.retain(|_| *k.next().unwrap());
        Ok(())
    }
}
