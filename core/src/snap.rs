//! ZX Spectrum memory snapshots `.z80` (with SLT levels), `.sna`, `.szx` and `.sp`, read only.
//!
//! Rows: `registers` (the CPU state as text), `screen` (the 6912 bytes shown:
//! bank 5, or bank 7 when the 7FFD port says the shadow screen is shown) and
//! the RAM pages (48K: `page 5 (#4000)`, `page 2 (#8000)`, `page 0 (#C000)`;
//! 128K and up: every page the file holds, 16384 bytes each).
//!
//! Formats (World of Spectrum "Z80 format" and "SNA format", Spectaculator
//! "ZX-State (SZX) format"):
//! - SNA: 27-byte header + 49152 bytes (PC on the stack at SP); the 128K
//!   layout adds PC, 7FFD, the TR-DOS flag and the banks 0 … 7 not stored yet
//!   (5, 2 and the one paged at #C000 are in the 48K part).
//! - Z80: v1 (30-byte header, optionally RLE `ED ED n b`, end marker
//!   `00 ED ED 00`), v2 and v3 (extra header of 23, 54 or 55 bytes, pages as
//!   `length(2) page(1) data`, length #FFFF = 16384 bytes as they are).
//! - SP (VGASpec, Spanish emulator; libspectrum `sp.c`): `SP`, length (2), start address (2), then
//!   BC DE HL F A IX IY BC' DE' HL' F' A' R I SP PC (a word each, F then A), 2 unused, border (byte),
//!   1 unused, flags (word: bit 0 IFF1, bit 1/3 interrupt mode, bit 2 IFF2): 38 bytes, then the
//!   RAM from the start address (a 16K machine when it ends at or below #8000).
//! - SLT (Super Level Loader): a v2/v3 Z80 whose last block is `00 00 00 "SLT"`, then a table of
//!   `type(2) level(2) length(4)` ending with type 0, then the data of each entry one after
//!   another (levels packed with the Z80 RLE, a screen of 6912 bytes raw or packed). Rows `level N`.
//! - SZX: `ZXST`, blocks `id(4) size(4) data`; `Z80R`, `SPCR` and `RAMP`
//!   (zlib packed when bit 0 of its flags is set) are used, `CRTR` only to tell
//!   libspectrum's early files (A and F swapped), the rest skipped.
//!
//! Nothing here panics on a damaged file: every length is checked, and a page
//! never grows past 16384 bytes.

use crate::{Error, Result};
use flate2::read::DeflateDecoder;
use std::io::Read;

/// A RAM page.
pub const PAGE_LEN: usize = 16384;
/// The screen: bitmap and attributes.
pub const SCREEN_LEN: usize = 6912;
const SNA48: usize = 27 + 3 * PAGE_LEN;
const SNA128: usize = SNA48 + 4 + 5 * PAGE_LEN;
const SNA128_FULL: usize = SNA48 + 4 + 6 * PAGE_LEN;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

/// The bytes of `head` (the whole file, or its start) may be a snapshot:
/// `ZXST`, or extension `z80` / `slt` (a Z80 with levels) / `sna` / `snx` (an SNX is an SNA) / `sp`.
pub fn is_snap(head: &[u8], ext_hint: &str) -> bool {
    head.starts_with(b"ZXST") || ["z80", "slt"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) || ["sna", "snx", "sp"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e))
}

/// Which file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Z80,
    Sna,
    Szx,
    Sp,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Z80 => "Z80",
            Format::Sna => "SNA",
            Format::Szx => "SZX",
            Format::Sp => "SP",
        }
    }
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Registers,
    Screen,
    /// A RAM bank, 0 … 7.
    Page(u8),
    /// An SLT entry (index into the snapshot's SLT data): a level, the loading screen …
    Slt(usize),
}

/// An entry of the SLT data after a Z80: its type (1 level, 2 instructions, 3 screen, 4 picture,
/// 5 poke), level number and unpacked bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SltItem {
    pub typ: u16,
    pub level: u16,
    pub data: Vec<u8>,
}

impl SltItem {
    fn name(&self) -> String {
        match self.typ {
            1 => format!("level {}", self.level),
            2 => "slt instructions".into(),
            3 => "slt screen".into(),
            4 => "slt picture".into(),
            _ => "slt pokes".into(),
        }
    }

    fn file_name(&self) -> String {
        match self.typ {
            1 => format!("level{}.bin", self.level),
            3 => "slt_screen.scr".into(),
            2 => "slt_instructions.bin".into(),
            4 => "slt_picture.bin".into(),
            _ => "slt_pokes.bin".into(),
        }
    }
}

/// A row: what it is, the panel name, its address (when it has one) and length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub name: String,
    pub addr: Option<u16>,
    pub len: usize,
}

impl Row {
    /// The PC file name: `registers.txt`, `screen.scr`, `page5_4000.bin`, `page1.bin`.
    pub fn file_name(&self) -> String {
        match (self.kind, self.addr) {
            (RowKind::Registers, _) => "registers.txt".into(),
            (RowKind::Screen, _) => "screen.scr".into(),
            (RowKind::Page(n), Some(a)) => format!("page{n}_{a:04x}.bin"),
            (RowKind::Page(n), None) => format!("page{n}.bin"),
            (RowKind::Slt(_), _) => self.name.replace(' ', "_") + ".bin",
        }
    }

    /// The 8-character Spectrum name: `regs`, `screen`, `page5`.
    fn zx_name(&self) -> Vec<u8> {
        let s = match self.kind {
            RowKind::Registers => "regs".to_string(),
            RowKind::Screen => "screen".to_string(),
            RowKind::Page(n) => format!("page{n}"),
            RowKind::Slt(i) => format!("slt{i}"),
        };
        let mut n: Vec<u8> = s.bytes().collect();
        n.resize(8, b' ');
        n
    }
}

/// A row on its way out of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPart {
    pub kind: RowKind,
    pub name: String,
    pub file_name: String,
    /// Where it belongs in memory (a page not at #4000 / #8000: #C000).
    pub addr: Option<u16>,
    pub data: Vec<u8>,
}

impl SnapPart {
    pub fn display_name(&self) -> String {
        self.name.clone()
    }

    /// A Spectrum CODE file at the row's address (pages: #C000 when they
    /// have none; the registers text: `default_start`).
    pub fn to_zx(&self, default_start: u16) -> Result<crate::ZxFile> {
        if self.data.len() > 255 * 256 {
            return Err(Error::TooLarge);
        }
        let start = match self.kind {
            RowKind::Registers | RowKind::Slt(_) => default_start,
            _ => self.addr.unwrap_or(0xC000),
        };
        let sectors = self.data.len().div_ceil(256);
        let mut body = self.data.clone();
        body.resize(sectors * 256, 0);
        Ok(crate::ZxFile {
            name: Row { kind: self.kind, name: String::new(), addr: None, len: 0 }.zx_name(),
            typ: b'C',
            start,
            length: self.data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

/// The CPU registers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Regs {
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub af2: u16,
    pub bc2: u16,
    pub de2: u16,
    pub hl2: u16,
    pub ix: u16,
    pub iy: u16,
    pub sp: u16,
    /// `None` when an SNA's stack is not in RAM.
    pub pc: Option<u16>,
    pub i: u8,
    pub r: u8,
    pub im: u8,
    pub iff1: bool,
    pub iff2: bool,
}

/// A parsed snapshot.
#[derive(Debug, Clone)]
pub struct Snap {
    pub format: Format,
    /// `v3`, `v1.5`, empty for SNA.
    pub version: String,
    /// `48K`, `128K`, `+3` …
    pub machine: String,
    /// 128K paging (pages 0 … 7), else the 48K layout (5, 2, 0).
    pub is128: bool,
    pub regs: Regs,
    pub border: u8,
    pub p7ffd: Option<u8>,
    pub p1ffd: Option<u8>,
    /// Pentagon 1024's `EFF7` (SZX).
    pub peff7: Option<u8>,
    pub rows: Vec<Row>,
    /// Other things worth a line in the info (SZX blocks, flags).
    pub notes: Vec<String>,
    pages: Vec<Option<Vec<u8>>>,
    slt: Vec<SltItem>,
    bytes: Vec<u8>,
}

/// What the format gives before the pages are put together.
struct Raw {
    format: Format,
    version: String,
    machine: String,
    is128: Option<bool>,
    regs: Regs,
    border: u8,
    p7ffd: Option<u8>,
    p1ffd: Option<u8>,
    peff7: Option<u8>,
    notes: Vec<String>,
    pages: Vec<Option<Vec<u8>>>,
    slt: Vec<SltItem>,
}

impl Snap {
    /// Reads a snapshot; `ext_hint` (`z80`, `sna`, `snx`, `szx`) tells the formats
    /// that have no signature apart.
    pub fn parse(bytes: Vec<u8>, ext_hint: &str) -> Result<Snap> {
        let raw = if bytes.starts_with(b"ZXST") {
            parse_szx(&bytes)?
        } else if ext_hint.eq_ignore_ascii_case("sp") {
            parse_sp(&bytes)?
        } else if ["sna", "snx"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) {
            parse_sna(&bytes)?
        } else if ["z80", "slt"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) {
            parse_z80(&bytes)?
        } else {
            return Err(fmt("not a snapshot"));
        };
        Snap::build(raw, bytes)
    }

    fn build(raw: Raw, bytes: Vec<u8>) -> Result<Snap> {
        if raw.pages.iter().all(|p| p.is_none()) {
            return Err(fmt("snapshot holds no RAM"));
        }
        // An unknown machine (a Z80 hardware code): 128K when it holds more than the 48K pages.
        let is128 = raw.is128.unwrap_or_else(|| (0..8).any(|b| ![5, 2, 0].contains(&b) && raw.pages[b].is_some()));
        let mut s = Snap {
            format: raw.format,
            version: raw.version,
            machine: raw.machine,
            is128,
            regs: raw.regs,
            border: raw.border,
            p7ffd: raw.p7ffd,
            p1ffd: raw.p1ffd,
            peff7: raw.peff7,
            rows: Vec::new(),
            notes: raw.notes,
            pages: raw.pages,
            slt: raw.slt,
            bytes,
        };
        s.rows.push(Row { kind: RowKind::Registers, name: "registers".into(), addr: None, len: s.reg_text().len() });
        if s.pages[s.screen_bank() as usize].is_some() {
            s.rows.push(Row { kind: RowKind::Screen, name: "screen".into(), addr: Some(0x4000), len: SCREEN_LEN });
        }
        let paged = s.paged();
        let order: &[u8] = if is128 { &[0, 1, 2, 3, 4, 5, 6, 7] } else { &[5, 2, 0] };
        for &b in order {
            let Some(p) = &s.pages[b as usize] else { continue };
            let addr = match b {
                5 => Some(0x4000),
                2 => Some(0x8000),
                _ if b == paged => Some(0xC000),
                _ => None,
            };
            let name = if is128 {
                if b == paged { format!("page {b} (#C000)") } else { format!("page {b}") }
            } else {
                format!("page {b} (#{:04X})", addr.unwrap_or(0xC000))
            };
            s.rows.push(Row { kind: RowKind::Page(b), name, addr, len: p.len() });
        }
        for (i, it) in s.slt.iter().enumerate() {
            let addr = (it.typ == 3).then_some(0x4000);
            s.rows.push(Row { kind: RowKind::Slt(i), name: it.name(), addr, len: it.data.len() });
        }
        Ok(s)
    }

    /// The bank at #C000.
    pub fn paged(&self) -> u8 {
        if self.is128 {
            self.p7ffd.unwrap_or(0) & 7
        } else {
            0
        }
    }

    /// The bank the ULA shows: 5, or 7 with the shadow screen.
    pub fn screen_bank(&self) -> u8 {
        if self.is128 && self.p7ffd.unwrap_or(0) & 8 != 0 {
            7
        } else {
            5
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of RAM bank `n`, when the file has it.
    pub fn page(&self, n: u8) -> Option<&[u8]> {
        self.pages.get(usize::from(n))?.as_deref()
    }

    /// The data of row `idx`.
    pub fn data(&self, idx: usize) -> Option<Vec<u8>> {
        match self.rows.get(idx)?.kind {
            RowKind::Registers => Some(self.reg_text()),
            RowKind::Screen => Some(self.page(self.screen_bank())?.get(..SCREEN_LEN)?.to_vec()),
            RowKind::Page(n) => Some(self.page(n)?.to_vec()),
            RowKind::Slt(i) => Some(self.slt.get(i)?.data.clone()),
        }
    }

    pub fn part(&self, idx: usize) -> Option<SnapPart> {
        let r = self.rows.get(idx)?;
        Some(SnapPart { kind: r.kind, name: r.name.clone(), file_name: match r.kind { RowKind::Slt(i) => self.slt.get(i)?.file_name(), _ => r.file_name() }, addr: r.addr, data: self.data(idx)? })
    }

    /// The registers as text, lines ending CRLF (what `registers.txt` holds).
    pub fn reg_text(&self) -> Vec<u8> {
        let mut s = String::new();
        for l in self.reg_lines() {
            s += &l;
            s += "\r\n";
        }
        s.into_bytes()
    }

    /// The registers as lines of text (F3 on the `registers` row).
    pub fn reg_lines(&self) -> Vec<String> {
        let r = &self.regs;
        let w = |v: u16| format!("#{v:04X}");
        let pc = r.pc.map_or("?".to_string(), w);
        let mut out = vec![
            self.title(),
            String::new(),
            format!("PC  {pc}   SP  {}", w(r.sp)),
            format!("AF  {}   AF' {}", w(r.af), w(r.af2)),
            format!("BC  {}   BC' {}", w(r.bc), w(r.bc2)),
            format!("DE  {}   DE' {}", w(r.de), w(r.de2)),
            format!("HL  {}   HL' {}", w(r.hl), w(r.hl2)),
            format!("IX  {}   IY  {}", w(r.ix), w(r.iy)),
            format!("I   #{:02X}     R   #{:02X}", r.i, r.r),
            format!("IM  {}       IFF1 {}  IFF2 {}", r.im, u8::from(r.iff1), u8::from(r.iff2)),
            format!("Border {}", self.border),
        ];
        if let Some(p) = self.p7ffd {
            out.push(format!(
                "7FFD  #{p:02X}  (page {} at #C000, ROM {}, screen {}{})",
                p & 7,
                (p >> 4) & 1,
                if p & 8 != 0 { 7 } else { 5 },
                if p & 0x20 != 0 { ", locked" } else { "" }
            ));
        }
        if let Some(p) = self.p1ffd {
            out.push(format!("1FFD  #{p:02X}"));
        }
        if let Some(p) = self.peff7 {
            out.push(format!("EFF7  #{p:02X}"));
        }
        out
    }

    fn title(&self) -> String {
        let v = if self.version.is_empty() { String::new() } else { format!(" {}", self.version) };
        format!("{} snapshot{v}, {}", self.format.name(), self.machine)
    }

    /// The summary, without `read-only`: `Z80 snapshot v3, 128K, PC #8000,
    /// SP #5FFF, border 1, page 0 at #C000`.
    pub fn label(&self) -> String {
        let mut s = self.title();
        if let Some(pc) = self.regs.pc {
            s += &format!(", PC #{pc:04X}");
        }
        s += &format!(", SP #{:04X}, border {}", self.regs.sp, self.border);
        if self.is128 {
            s += &format!(", page {} at #C000", self.paged());
        }
        s
    }

    /// The info page: the summary, the size, the notes.
    pub fn header_lines(&self) -> Vec<String> {
        let mut out = vec![format!("{}, read-only", self.label()), format!("{} bytes", crate::tap::num(self.bytes.len() as u32))];
        out.extend(self.notes.iter().cloned());
        out
    }

    /// The registers text as the catalog page of the `registers` row.
    pub fn row_lines(&self, idx: usize) -> Option<Vec<String>> {
        (self.rows.get(idx)?.kind == RowKind::Registers).then(|| self.reg_lines())
    }
}

/// `data` unpacked from the Z80 RLE (`ED ED n b`) to at most `limit` bytes;
/// with `marker`, the v1 end marker `00 ED ED 00` stops it.
fn z80_rle(src: &[u8], limit: usize, marker: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(limit.min(src.len().saturating_mul(2)));
    let mut i = 0;
    while i < src.len() && out.len() < limit {
        if marker && src[i..].starts_with(&[0, 0xED, 0xED, 0]) {
            break;
        }
        if src[i] == 0xED && src.get(i + 1) == Some(&0xED) {
            let (Some(&n), Some(&b)) = (src.get(i + 2), src.get(i + 3)) else { break };
            let n = usize::from(n).min(limit - out.len());
            out.resize(out.len() + n, b);
            i += 4;
        } else {
            out.push(src[i]);
            i += 1;
        }
    }
    out
}

fn blank_pages() -> Vec<Option<Vec<u8>>> {
    vec![None; 8]
}

fn parse_sna(b: &[u8]) -> Result<Raw> {
    let is128 = match b.len() {
        SNA48 => false,
        SNA128 | SNA128_FULL => true,
        _ => return Err(fmt("SNA of an unknown size")),
    };
    let mut r = Regs {
        i: b[0],
        hl2: u16_at(b, 1),
        de2: u16_at(b, 3),
        bc2: u16_at(b, 5),
        af2: u16_at(b, 7),
        hl: u16_at(b, 9),
        de: u16_at(b, 11),
        bc: u16_at(b, 13),
        iy: u16_at(b, 15),
        ix: u16_at(b, 17),
        iff1: b[19] & 4 != 0,
        iff2: b[19] & 4 != 0,
        r: b[20],
        af: u16_at(b, 21),
        sp: u16_at(b, 23),
        im: b[25] & 3,
        ..Regs::default()
    };
    let border = b[26] & 7;
    let mut pages = blank_pages();
    let ram = &b[27..SNA48];
    pages[5] = Some(ram[..PAGE_LEN].to_vec());
    pages[2] = Some(ram[PAGE_LEN..2 * PAGE_LEN].to_vec());
    let mut p7ffd = None;
    if is128 {
        r.pc = Some(u16_at(b, SNA48));
        let p = b[SNA48 + 2];
        p7ffd = Some(p);
        let paged = usize::from(p & 7);
        pages[paged] = Some(ram[2 * PAGE_LEN..].to_vec());
        let mut pos = SNA48 + 4;
        for n in [0usize, 1, 3, 4, 6, 7] {
            if n == paged {
                continue;
            }
            pages[n] = Some(b[pos..pos + PAGE_LEN].to_vec());
            pos += PAGE_LEN;
        }
    } else {
        pages[0] = Some(ram[2 * PAGE_LEN..].to_vec());
        // The PC is on the stack (a RETN takes it off); SP is shown as the
        // header has it, pointing at the PC.
        let sp = usize::from(r.sp);
        if (0x4000..0xFFFF).contains(&sp) {
            r.pc = Some(u16_at(ram, sp - 0x4000));
        }
    }
    let mut notes = Vec::new();
    if is128 && b[SNA48 + 3] != 0 {
        notes.push("TR-DOS ROM paged".to_string());
    }
    Ok(Raw {
        format: Format::Sna,
        version: String::new(),
        machine: if is128 { "128K" } else { "48K" }.into(),
        is128: Some(is128),
        regs: r,
        border,
        p7ffd,
        p1ffd: None,
        peff7: None,
        notes,
        pages,
        slt: Vec::new(),
    })
}

fn z80_machine(version: u8, hw: u8, modified: bool) -> (String, Option<bool>) {
    let (name, is128): (String, Option<bool>) = if version == 2 {
        match hw {
            0 => ("48K".into(), Some(false)),
            1 => ("48K + Interface 1".into(), Some(false)),
            2 => ("SamRam".into(), Some(false)),
            3 => ("128K".into(), Some(true)),
            4 => ("128K + Interface 1".into(), Some(true)),
            n => (format!("hardware {n}"), None),
        }
    } else {
        match hw {
            0 => ("48K".into(), Some(false)),
            1 => ("48K + Interface 1".into(), Some(false)),
            2 => ("SamRam".into(), Some(false)),
            3 => ("48K + MGT".into(), Some(false)),
            4 => ("128K".into(), Some(true)),
            5 => ("128K + Interface 1".into(), Some(true)),
            6 => ("128K + MGT".into(), Some(true)),
            7 | 8 => ("+3".into(), Some(true)),
            9 => ("Pentagon 128K".into(), Some(true)),
            10 => ("Scorpion 256K".into(), Some(true)),
            11 => ("Didaktik Kompakt".into(), Some(false)),
            12 => ("+2".into(), Some(true)),
            13 => ("+2A".into(), Some(true)),
            14 => ("TC2048".into(), Some(false)),
            15 => ("TC2068".into(), Some(false)),
            128 => ("TS2068".into(), Some(false)),
            n => (format!("hardware {n}"), None),
        }
    };
    // The "modify hardware" bit: 48K is a 16K, 128K a +2, +3 a +2A.
    let name = match (modified, name.as_str(), version) {
        (true, "48K" | "48K + Interface 1", _) => "16K".to_string(),
        (true, "128K" | "128K + Interface 1", _) => "+2".to_string(),
        (true, "+3", 3) => "+2A".to_string(),
        _ => name,
    };
    (name, is128)
}

fn parse_z80(b: &[u8]) -> Result<Raw> {
    if b.len() < 30 {
        return Err(fmt("Z80 file is cut"));
    }
    let mut b12 = b[12];
    if b12 == 255 {
        b12 = 1;
    }
    let mut r = Regs {
        af: u16::from(b[0]) << 8 | u16::from(b[1]),
        bc: u16_at(b, 2),
        hl: u16_at(b, 4),
        sp: u16_at(b, 8),
        i: b[10],
        r: (b[11] & 0x7F) | (b12 & 1) << 7,
        de: u16_at(b, 13),
        bc2: u16_at(b, 15),
        de2: u16_at(b, 17),
        hl2: u16_at(b, 19),
        af2: u16::from(b[21]) << 8 | u16::from(b[22]),
        iy: u16_at(b, 23),
        ix: u16_at(b, 25),
        iff1: b[27] != 0,
        iff2: b[28] != 0,
        im: b[29] & 3,
        ..Regs::default()
    };
    let border = (b12 >> 1) & 7;
    let mut pages = blank_pages();
    let pc = u16_at(b, 6);
    if pc != 0 {
        // Version 1: 48K, packed or not.
        r.pc = Some(pc);
        let body = &b[30..];
        let mem = if b12 & 0x20 != 0 { z80_rle(body, 3 * PAGE_LEN, true) } else { body.get(..3 * PAGE_LEN).unwrap_or(&[]).to_vec() };
        if mem.len() != 3 * PAGE_LEN {
            return Err(fmt("Z80 memory is cut"));
        }
        pages[5] = Some(mem[..PAGE_LEN].to_vec());
        pages[2] = Some(mem[PAGE_LEN..2 * PAGE_LEN].to_vec());
        pages[0] = Some(mem[2 * PAGE_LEN..].to_vec());
        return Ok(Raw {
            format: Format::Z80,
            version: "v1".into(),
            machine: "48K".into(),
            is128: Some(false),
            regs: r,
            border,
            p7ffd: None,
            p1ffd: None,
            peff7: None,
            notes: vec![],
            pages,
            slt: Vec::new(),
        });
    }
    if b.len() < 34 {
        return Err(fmt("Z80 file is cut"));
    }
    let ext = usize::from(u16_at(b, 30));
    let version = match ext {
        23 => 2,
        54 | 55 => 3,
        _ => return Err(fmt("Z80 header of an unknown length")),
    };
    let start = 32 + ext;
    if b.len() < start {
        return Err(fmt("Z80 header is cut"));
    }
    r.pc = Some(u16_at(b, 32));
    let hw = b[34];
    let (machine, is128) = z80_machine(version, hw, b[37] & 0x80 != 0);
    let p7ffd = (is128 != Some(false)).then_some(b[35]);
    let p1ffd = (ext >= 55 && matches!(machine.as_str(), "+3" | "+2A")).then(|| b[86]);
    let mut pos = start;
    let mut slt = Vec::new();
    let mut notes = Vec::new();
    while pos + 3 <= b.len() {
        if b[pos..].starts_with(SLT_SIGNATURE) {
            let (items, extra) = parse_slt(&b[pos + SLT_SIGNATURE.len()..])?;
            slt = items;
            if extra > 0 {
                notes.push(format!("{extra} bytes after the SLT data"));
            }
            break;
        }
        let len = usize::from(u16_at(b, pos));
        let page = b[pos + 2];
        pos += 3;
        let raw_len = if len == 0xFFFF { PAGE_LEN } else { len };
        let Some(src) = b.get(pos..pos + raw_len) else { return Err(fmt("Z80 page is cut")) };
        pos += raw_len;
        let bank = match (is128, page) {
            (Some(false), 8) => Some(5),
            (Some(false), 4) => Some(2),
            (Some(false), 5) => Some(0),
            (Some(true), 3..=10) => Some(page - 3),
            // Unknown hardware: the 128K numbering holds for 3 … 10 except what is also 48K.
            (None, 3..=10) => Some(page - 3),
            _ => None,
        };
        let Some(bank) = bank else { continue };
        let data = if len == 0xFFFF { src.to_vec() } else { z80_rle(src, PAGE_LEN, false) };
        if data.len() != PAGE_LEN {
            return Err(fmt("Z80 page is short"));
        }
        pages[usize::from(bank)] = Some(data);
    }
    if !slt.is_empty() {
        notes.push(format!("SLT: {} entries", slt.len()));
    }
    if b[36] == 0xFF {
        notes.push("Interface 1 ROM paged".to_string());
    }
    Ok(Raw {
        format: Format::Z80,
        version: if slt.is_empty() { format!("v{version}") } else { format!("v{version} SLT") },
        machine,
        is128,
        regs: r,
        border,
        p7ffd,
        p1ffd,
        peff7: None,
        notes,
        pages,
        slt,
    })
}

/// The marker of the SLT data after the last page of a Z80.
const SLT_SIGNATURE: &[u8] = b"\0\0\0SLT";
/// Entries of an SLT table read at most, and bytes one entry unpacks to at most.
const SLT_MAX_ENTRIES: usize = 1024;
const SLT_MAX_BYTES: usize = 16 << 20;

/// The SLT table and data after the signature: the entries and the bytes left over after them.
fn parse_slt(b: &[u8]) -> Result<(Vec<SltItem>, usize)> {
    let mut table = Vec::new();
    let mut pos = 0;
    loop {
        let e = b.get(pos..pos + 8).ok_or_else(|| fmt("SLT table is cut"))?;
        pos += 8;
        let (typ, level, len) = (u16_at(e, 0), u16_at(e, 2), u32::from_le_bytes([e[4], e[5], e[6], e[7]]) as usize);
        if typ == 0 {
            break;
        }
        if !(1..=5).contains(&typ) {
            return Err(Error::Format(format!("SLT data of an unknown type {typ}")));
        }
        if table.len() >= SLT_MAX_ENTRIES {
            return Err(fmt("SLT table is too long"));
        }
        table.push((typ, level, len));
    }
    let mut items = Vec::new();
    for (typ, level, len) in table {
        let src = b.get(pos..pos.checked_add(len).ok_or_else(|| fmt("SLT data is cut"))?).ok_or_else(|| fmt("SLT data is cut"))?;
        pos += len;
        let data = match typ {
            1 => z80_rle(src, SLT_MAX_BYTES, false),
            3 if len == SCREEN_LEN => src.to_vec(),
            3 => {
                let d = z80_rle(src, SCREEN_LEN + 1, false);
                if d.len() != SCREEN_LEN {
                    return Err(fmt("SLT screen is not 6912 bytes"));
                }
                d
            }
            _ => src.to_vec(),
        };
        items.push(SltItem { typ, level, data });
    }
    Ok((items, b.len() - pos))
}

/// An SP snapshot (see the module notes).
fn parse_sp(b: &[u8]) -> Result<Raw> {
    if b.len() < 38 || &b[..2] != b"SP" {
        return Err(fmt("not an SP snapshot"));
    }
    let (len, start) = (usize::from(u16_at(b, 2)), usize::from(u16_at(b, 4)));
    if start + len > 0x10000 {
        return Err(fmt("SP memory dump extends beyond #FFFF"));
    }
    let body = b.get(38..38 + len).ok_or_else(|| fmt("SP memory is cut"))?;
    let w = |i: usize| u16_at(b, i);
    let af = |f: usize| u16::from(b[f + 1]) << 8 | u16::from(b[f]);
    let flags = w(36);
    let regs = Regs {
        bc: w(6),
        de: w(8),
        hl: w(10),
        af: af(12),
        ix: w(14),
        iy: w(16),
        bc2: w(18),
        de2: w(20),
        hl2: w(22),
        af2: af(24),
        r: b[26],
        i: b[27],
        sp: w(28),
        pc: Some(w(30)),
        im: if flags & 8 != 0 { 0 } else if flags & 2 != 0 { 2 } else { 1 },
        iff1: flags & 1 != 0,
        iff2: flags & 4 != 0,
    };
    // The RAM from #4000; what lies below it (the ROM) is not kept.
    let mut mem = vec![0u8; 3 * PAGE_LEN];
    for (k, &v) in body.iter().enumerate() {
        if let Some(d) = (start + k).checked_sub(0x4000) {
            mem[d] = v;
        }
    }
    let mut pages = blank_pages();
    pages[5] = Some(mem[..PAGE_LEN].to_vec());
    pages[2] = Some(mem[PAGE_LEN..2 * PAGE_LEN].to_vec());
    pages[0] = Some(mem[2 * PAGE_LEN..].to_vec());
    // A dump ending at #8000 is a 16K machine's whole RAM (libspectrum tests `<` here, which would
    // make every 16K dump a 48K one).
    let small = start + len <= 0x8000;
    Ok(Raw {
        format: Format::Sp,
        version: String::new(),
        machine: if small { "16K" } else { "48K" }.into(),
        is128: Some(false),
        regs,
        border: b[34] & 7,
        p7ffd: None,
        p1ffd: None,
        peff7: None,
        notes: vec![format!("RAM from #{start:04X}, {len} bytes")],
        pages,
        slt: Vec::new(),
    })
}

/// A zlib stream (2-byte header, deflate, Adler-32) unpacked to at most
/// `limit` bytes; a stream that would give more is an error.
fn unzlib(src: &[u8], limit: usize) -> Result<Vec<u8>> {
    if src.len() < 2 || src[0] & 0x0F != 8 || (u16::from(src[0]) << 8 | u16::from(src[1])) % 31 != 0 {
        return Err(fmt("SZX page is not zlib data"));
    }
    let mut out = Vec::new();
    DeflateDecoder::new(&src[2..]).take(limit as u64 + 1).read_to_end(&mut out).map_err(|_| fmt("SZX page does not unpack"))?;
    if out.len() > limit {
        return Err(fmt("SZX page is too long"));
    }
    Ok(out)
}

fn szx_machine(id: u8) -> (String, bool) {
    const NAMES: [&str; 17] = [
        "16K",
        "48K",
        "128K",
        "+2",
        "+2A",
        "+3",
        "+3e",
        "Pentagon 128K",
        "TC2048",
        "TC2068",
        "Scorpion 256K",
        "SE",
        "TS2068",
        "Pentagon 512K",
        "Pentagon 1024K",
        "48K NTSC",
        "128Ke",
    ];
    let name = NAMES.get(usize::from(id)).map_or(format!("machine {id}"), |s| s.to_string());
    (name, !matches!(id, 0 | 1 | 8 | 9 | 12 | 15))
}

/// libspectrum up to 0.5.0 wrote A before F in an SZX's `Z80R`; it signs the
/// custom data of `CRTR` with `libspectrum: x.y.z` (Fuse and Xpeccy+ swap them back).
fn old_libspectrum(custom: &[u8]) -> bool {
    const SIG: &[u8] = b"libspectrum: ";
    let Some(at) = custom.windows(SIG.len()).position(|w| w == SIG) else { return false };
    let rest = &custom[at + SIG.len()..];
    let end = rest.iter().position(|&c| !(c.is_ascii_digit() || c == b'.')).unwrap_or(rest.len());
    let ver: Vec<u32> = String::from_utf8_lossy(&rest[..end]).split('.').map_while(|s| s.parse().ok()).collect();
    match ver[..] {
        [0, minor, patch, ..] => minor < 5 || (minor == 5 && patch == 0),
        _ => false,
    }
}

fn parse_szx(b: &[u8]) -> Result<Raw> {
    if b.len() < 8 {
        return Err(fmt("SZX file is cut"));
    }
    let (machine, is128) = szx_machine(b[6]);
    let mut regs = None;
    let mut border = 0;
    let (mut p7ffd, mut p1ffd) = (None, None);
    let mut swap_af = false;
    let mut pages = blank_pages();
    let mut ids: Vec<String> = Vec::new();
    let mut pos = 8;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let size = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        pos += 8;
        let Some(d) = b.get(pos..pos.saturating_add(size)) else { break };
        pos += size;
        if id == b"CRTR" {
            swap_af = old_libspectrum(d.get(36..).unwrap_or_default());
        }
        match id {
            b"Z80R" => {
                if d.len() < 29 {
                    return Err(fmt("SZX Z80R block is cut"));
                }
                let w = |i: usize| u16_at(d, i);
                regs = Some(Regs {
                    af: w(0),
                    bc: w(2),
                    de: w(4),
                    hl: w(6),
                    af2: w(8),
                    bc2: w(10),
                    de2: w(12),
                    hl2: w(14),
                    ix: w(16),
                    iy: w(18),
                    sp: w(20),
                    pc: Some(w(22)),
                    i: d[24],
                    r: d[25],
                    iff1: d[26] != 0,
                    iff2: d[27] != 0,
                    im: d[28] & 3,
                });
            }
            b"SPCR" if d.len() >= 3 => {
                border = d[0] & 7;
                p7ffd = Some(d[1]);
                p1ffd = Some(d[2]);
            }
            b"RAMP" if d.len() >= 3 => {
                let flags = u16_at(d, 0);
                let page = usize::from(d[2]);
                if page >= 8 {
                    continue;
                }
                let data = if flags & 1 != 0 { unzlib(&d[3..], PAGE_LEN)? } else { d[3..].to_vec() };
                if data.len() != PAGE_LEN {
                    return Err(fmt("SZX page is short"));
                }
                pages[page] = Some(data);
            }
            _ => ids.push(String::from_utf8_lossy(id).trim_end().to_string()),
        }
    }
    let mut regs: Regs = regs.ok_or_else(|| fmt("SZX has no Z80R block"))?;
    if swap_af {
        regs.af = regs.af.swap_bytes();
        regs.af2 = regs.af2.swap_bytes();
    }
    let mut notes = Vec::new();
    if !ids.is_empty() {
        notes.push(format!("Other blocks: {}", ids.join(", ")));
    }
    // SPCR's byte 2: 1FFD on the +2A, +3, +3e and Scorpion, EFF7 on the
    // Pentagon 1024 (as Fuse and Xpeccy+ read it); 48K machines have no 7FFD.
    let mut peff7 = None;
    if !is128 {
        p7ffd = None;
        p1ffd = None;
    } else if b[6] == 14 {
        peff7 = p1ffd.take();
    } else if !matches!(b[6], 4..=6 | 10) {
        p1ffd = None;
    }
    Ok(Raw {
        format: Format::Szx,
        version: format!("v{}.{}", b[4], b[5]),
        machine,
        is128: Some(is128),
        regs,
        border,
        p7ffd,
        p1ffd,
        peff7,
        notes,
        pages,
        slt: Vec::new(),
    })
}
