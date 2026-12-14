//! TS-Config programs `.spg` ("SpectrumProg"), read only.
//!
//! Version 1.x (byte 0x2C = 0x10, 0x11): a 1024-byte header — 32 bytes of
//! name, `SpectrumProg` at 0x20, the version (high nibble major, low minor),
//! day, month, year − 2000, PC, SP, the page at #C000, flags (bits 0–1 the
//! CPU clock, bit 2 interrupts on), the pager and resident addresses, the
//! block count, second, minute, hour (0x3C), V1.1 picture fields (0x3F–0x47),
//! the creator string (0x50) and 256 three-byte block descriptors (0x100:
//! address in the page / 512 in bits 0–4, bit 7 the last block; size / 512 − 1
//! in bits 0–4, packing in bits 6–7: 0 none, 1 MegaLZ, 2 Hrust; the page),
//! then the blocks, each the size its descriptor gives (packed blocks padded).
//!
//! Version 0.x (byte 0x2C = 0, 1, 2; Wild Commander plugins): a 512-byte
//! header — PC at 0x40, the page at #C000, a flag, the page manager address,
//! the date, SP (0x4A), the variables' address and length (0x4C, 0x4E), block
//! descriptors at 0x80 (address, size in 2K, page; 8 bytes apart in 0.0/0.1,
//! 4 in 0.2; an address below #9A00 ends the list), the variables at 0xC0
//! (up to 320 bytes, into page 5), then the blocks from 0x200 (the first one
//! 1536 bytes longer).
//!
//! Sources: TS-Labs `pentevo/docs/Formats/SPGv1_0.txt`, `SPGv1_1.txt` and
//! SPG Builder `tools/spgbld` (github.com/tslabs/zx-evo); the loaders of
//! Unreal Speccy (TS-Labs, `snapshot.cpp` `readSPG`, `snapshot.h` for 0.x),
//! ZEsarUX (`snap_spg.c`), Xpeccy (`filetypes/spg.c`), unreal-ng
//! (`loaderspg.cpp`).

use crate::depack;
use crate::tap::num;
use crate::{Error, Result, ZxFile};

pub const SIGNATURE: &[u8; 12] = b"SpectrumProg";
/// The header of version 1.x.
pub const V1_HEADER_LEN: usize = 1024;
/// The header of version 0.x.
pub const V0_HEADER_LEN: usize = 512;
/// A TS-Config RAM page.
pub const PAGE_LEN: usize = 16384;
/// Descriptors a V1 header holds.
pub const MAX_BLOCKS: usize = 256;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

/// `SpectrumProg` at 0x20.
pub fn is_spg(head: &[u8]) -> bool {
    head.get(0x20..0x2C) == Some(&SIGNATURE[..])
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

/// Bytes up to the first NUL as text: printable ASCII as it is, the rest `?`.
fn text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let s: String = b[..end].iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '?' }).collect();
    s.trim_end().to_string()
}

/// How a block is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    None,
    MegaLz,
    Hrust,
    /// Packing 3: no loader knows it.
    Unknown,
}

impl Pack {
    fn from_bits(b: u8) -> Pack {
        match b & 3 {
            0 => Pack::None,
            1 => Pack::MegaLz,
            2 => Pack::Hrust,
            _ => Pack::Unknown,
        }
    }

    /// For the panel: `-`, `MLZ`, `hrust`, `type 3`.
    pub fn label(self) -> &'static str {
        match self {
            Pack::None => "-",
            Pack::MegaLz => "MLZ",
            Pack::Hrust => "hrust",
            Pack::Unknown => "type 3",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Pack::None => "none",
            Pack::MegaLz => "MegaLZ",
            Pack::Hrust => "Hrust 1",
            Pack::Unknown => "type 3 (unknown)",
        }
    }
}

/// What a row of the file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Header,
    /// 0.x: the variables loaded into page 5.
    Vars,
    /// A block, by its number in the file (0 …).
    Block(u16),
    /// Bytes after the last block.
    Extra,
}

impl RowKind {
    /// The panel name: `header`, `vars`, `block 12`, `extra`.
    pub fn name(self) -> String {
        match self {
            RowKind::Header => "header".into(),
            RowKind::Vars => "vars".into(),
            RowKind::Block(n) => format!("block {n}"),
            RowKind::Extra => "extra".into(),
        }
    }

    /// The 8-character Spectrum name: `header`, `block012`.
    fn zx_name(self) -> Vec<u8> {
        let s = match self {
            RowKind::Block(n) => format!("block{n:03}"),
            k => k.name(),
        };
        let mut n: Vec<u8> = s.bytes().take(8).collect();
        n.resize(8, b' ');
        n
    }
}

/// A row of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    /// Where its bytes start in the file.
    pub offset: usize,
    /// Bytes present in the file.
    pub len: usize,
    /// Bytes the header gives it (`len` is less when the file is cut).
    pub expected: usize,
    /// The RAM page it goes to.
    pub page: Option<u8>,
    /// Where it lands with the start-up mapping (page 5 at #4000, page 2 at
    /// #8000, any other at #C000); a 0.x block: its address.
    pub addr: Option<u16>,
    pub pack: Pack,
    /// V1: the descriptor marks it the last block.
    pub last: bool,
    /// A packed block's bytes unpacked.
    unpacked: Option<Vec<u8>>,
    /// Why a packed block did not unpack (its bytes are shown packed).
    pub error: Option<String>,
}

impl Row {
    /// The file ends inside it.
    pub fn is_short(&self) -> bool {
        self.len < self.expected
    }

    /// The length of its data (see [`Spg::data`]).
    pub fn len_of_data(&self) -> usize {
        self.unpacked.as_ref().map_or(self.len, Vec::len)
    }

    /// Its bytes unpacked (packed ones that did unpack).
    pub fn is_unpacked(&self) -> bool {
        self.unpacked.is_some()
    }

    /// The panel column: `-`, `MLZ`, `hrust`; `MLZ!` when it did not unpack.
    pub fn pack_label(&self) -> String {
        match (self.kind, &self.error) {
            (RowKind::Block(_), Some(_)) => format!("{}!", self.pack.label()),
            (RowKind::Block(_), None) => self.pack.label().to_string(),
            _ => String::new(),
        }
    }

    /// The PC file name: `header.bin`, `block012_p05_c000.bin`, `vars.bin`.
    pub fn file_name(&self) -> String {
        match (self.kind, self.page, self.addr) {
            (RowKind::Block(n), Some(p), Some(a)) => format!("block{n:03}_p{p:02x}_{a:04x}.bin"),
            (k, _, _) => format!("{}.bin", k.name()),
        }
    }
}

/// A row on its way out of an SPG file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpgPart {
    pub kind: RowKind,
    /// The PC file name (see [`Row::file_name`]).
    pub file_name: String,
    /// Its address (see [`Row::addr`]).
    pub addr: Option<u16>,
    /// Unpacked when it could be.
    pub data: Vec<u8>,
}

impl SpgPart {
    pub fn display_name(&self) -> String {
        self.kind.name()
    }

    /// A Spectrum CODE file of the row at its address (else, or when it
    /// would run past #FFFF, at `default_start`); `TooLarge` past 65280 bytes.
    pub fn to_zx(&self, default_start: u16) -> Result<ZxFile> {
        if self.data.len() > 255 * 256 {
            return Err(Error::TooLarge);
        }
        let sectors = self.data.len().div_ceil(256);
        let mut body = self.data.clone();
        body.resize(sectors * 256, 0);
        Ok(ZxFile {
            name: self.kind.zx_name(),
            typ: b'C',
            start: self.addr.filter(|&a| usize::from(a) + self.data.len() <= 0x10000).unwrap_or(default_start),
            length: self.data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

/// The header fields (both layouts; the ones of the other layout are 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Byte 0x2C: 0x10 is 1.0, 0x11 1.1, 0–2 are 0.0–0.2.
    pub version: u8,
    /// The name (V1; bytes 0–31).
    pub name: String,
    pub pc: u16,
    pub sp: u16,
    /// The page at #C000.
    pub page3: u8,
    pub day: u8,
    pub month: u8,
    /// Less 2000.
    pub year: u8,
    // V1
    /// Bits 0–1 the CPU clock, bit 2 interrupts on.
    pub flags: u8,
    pub pager: u16,
    pub resident: u16,
    pub blocks: u16,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub creator: String,
    /// V1.1: bytes 0x3F–0x47 (picture flags, its page and size, RO/RW sizes).
    pub v11: [u8; 9],
    // V0
    pub crc: u16,
    pub crc_inv: u16,
    pub port_xi_addr: u16,
    pub port_xi_val: u8,
    pub flag0: u8,
    pub pgmgr: u16,
    pub build: u8,
    pub vars_addr: u16,
    pub vars_len: u16,
}

impl Header {
    /// The 1.x layout (any version byte from 0x10 on).
    pub fn is_v1(&self) -> bool {
        self.version >= 0x10
    }

    /// `1.0`, `0.2`.
    pub fn version_text(&self) -> String {
        format!("{}.{}", self.version >> 4, self.version & 0x0F)
    }

    fn parse(b: &[u8]) -> Header {
        let version = b[0x2C];
        let mut h = Header {
            version,
            name: String::new(),
            pc: 0,
            sp: 0,
            page3: 0,
            day: 0,
            month: 0,
            year: 0,
            flags: 0,
            pager: 0,
            resident: 0,
            blocks: 0,
            hour: 0,
            minute: 0,
            second: 0,
            creator: String::new(),
            v11: [0; 9],
            crc: 0,
            crc_inv: 0,
            port_xi_addr: 0,
            port_xi_val: 0,
            flag0: 0,
            pgmgr: 0,
            build: 0,
            vars_addr: 0,
            vars_len: 0,
        };
        if version >= 0x10 {
            h.name = text(&b[..32]);
            h.day = b[0x2D];
            h.month = b[0x2E];
            h.year = b[0x2F];
            h.pc = u16_at(b, 0x30);
            h.sp = u16_at(b, 0x32);
            h.page3 = b[0x34];
            h.flags = b[0x35];
            h.pager = u16_at(b, 0x36);
            h.resident = u16_at(b, 0x38);
            h.blocks = u16_at(b, 0x3A);
            h.second = b[0x3C];
            h.minute = b[0x3D];
            h.hour = b[0x3E];
            h.v11.copy_from_slice(&b[0x3F..0x48]);
            h.creator = text(&b[0x50..0x70]);
        } else {
            h.name = text(&b[..32]);
            h.crc = u16_at(b, 0x2D);
            h.crc_inv = u16_at(b, 0x2F);
            h.port_xi_addr = u16_at(b, 0x31);
            h.port_xi_val = b[0x33];
            h.pc = u16_at(b, 0x40);
            h.page3 = b[0x42] & if version == 2 { 15 } else { 7 };
            h.flag0 = b[0x43];
            h.pgmgr = u16_at(b, 0x44);
            h.day = b[0x46];
            h.month = b[0x47];
            h.year = b[0x48];
            h.build = b[0x49];
            h.sp = u16_at(b, 0x4A);
            h.vars_addr = u16_at(b, 0x4C);
            h.vars_len = u16_at(b, 0x4E);
        }
        h
    }

    /// `14 MHz` for the clock bits.
    pub fn clock(&self) -> &'static str {
        match self.flags & 3 {
            0 => "3.5 MHz",
            1 => "7 MHz",
            2 => "14 MHz",
            _ => "14+ MHz (3)",
        }
    }

    pub fn header_len(&self) -> usize {
        if self.is_v1() {
            V1_HEADER_LEN
        } else {
            V0_HEADER_LEN
        }
    }
}

/// A parsed SPG file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spg {
    bytes: Vec<u8>,
    pub header: Header,
    /// The header, (0.x) the variables, the blocks, the extra data.
    pub rows: Vec<Row>,
    /// What does not add up (a cut file, a block that does not unpack …).
    pub notes: Vec<String>,
}

/// Where a V1 block lands: page 5 at #4000, page 2 at #8000, others at #C000.
fn window(page: u8, offs: usize) -> u16 {
    let base: u16 = match page {
        5 => 0x4000,
        2 => 0x8000,
        _ => 0xC000,
    };
    base + offs as u16
}

impl Spg {
    /// Needs `SpectrumProg` and the whole header (1024 bytes for 1.x, 512 for
    /// 0.x); a file cut later gives the blocks it has and a note.
    pub fn parse(bytes: Vec<u8>) -> Result<Spg> {
        if !is_spg(&bytes) {
            return Err(fmt("not an SPG file"));
        }
        let v1 = bytes[0x2C] >= 0x10;
        let need = if v1 { V1_HEADER_LEN } else { V0_HEADER_LEN };
        if bytes.len() < need {
            return Err(fmt("SPG header is truncated"));
        }
        let header = Header::parse(&bytes);
        let mut notes = Vec::new();
        if !matches!(header.version, 0 | 1 | 2 | 0x10 | 0x11) {
            notes.push(format!("unknown version {} (#{:02X})", header.version_text(), header.version));
        }
        if header.is_v1() && header.version & 0x0F >= 1 && header.v11[0] & 1 != 0 {
            notes.push("SPG 1.1 with a picture: where its data are is not described, the blocks are read as in 1.0".into());
        }
        let mut rows = vec![Row {
            kind: RowKind::Header,
            offset: 0,
            len: need,
            expected: need,
            page: None,
            addr: None,
            pack: Pack::None,
            last: false,
            unpacked: None,
            error: None,
        }];
        let whole = if v1 {
            Self::v1_blocks(&bytes, &header, &mut rows, &mut notes)
        } else {
            Self::v0_blocks(&bytes, &header, &mut rows, &mut notes)
        };
        let end = rows.last().map_or(need, |r| r.offset + r.len).max(need);
        if whole && end < bytes.len() {
            let len = bytes.len() - end;
            rows.push(Row {
                kind: RowKind::Extra,
                offset: end,
                len,
                expected: len,
                page: None,
                addr: None,
                pack: Pack::None,
                last: false,
                unpacked: None,
                error: None,
            });
        }
        Ok(Spg { bytes, header, rows, notes })
    }

    /// Adds the V1 blocks; false when the file ends before the last one.
    fn v1_blocks(bytes: &[u8], h: &Header, rows: &mut Vec<Row>, notes: &mut Vec<String>) -> bool {
        let count = (h.blocks as usize).min(MAX_BLOCKS);
        if h.blocks as usize > MAX_BLOCKS {
            notes.push(format!("block count says {}, the header holds {MAX_BLOCKS}", h.blocks));
        }
        let mut pos = V1_HEADER_LEN;
        let mut marked = None;
        for i in 0..count {
            let d = &bytes[0x100 + i * 3..0x103 + i * 3];
            let offs = usize::from(d[0] & 0x1F) * 512;
            let want = (usize::from(d[1] & 0x1F) + 1) * 512;
            let page = d[2];
            let pack = Pack::from_bits(d[1] >> 6);
            let last = d[0] & 0x80 != 0;
            let name = RowKind::Block(i as u16).name();
            let have = want.min(bytes.len().saturating_sub(pos));
            if have == 0 {
                notes.push(format!("file ends before {name} (of {count})"));
                return false;
            }
            let mut row = Row {
                kind: RowKind::Block(i as u16),
                offset: pos,
                len: have,
                expected: want,
                page: Some(page),
                addr: Some(window(page, offs)),
                pack,
                last,
                unpacked: None,
                error: None,
            };
            unpack(&mut row, &bytes[pos..pos + have], PAGE_LEN - offs, notes);
            if pack == Pack::None && offs + want > PAGE_LEN {
                notes.push(format!("{name} runs past the end of page #{page:02X} by {} bytes", num((offs + want - PAGE_LEN) as u32)));
            }
            rows.push(row);
            pos += have;
            if have < want {
                notes.push(format!("{name} is cut: {} of {} bytes", num(have as u32), num(want as u32)));
                return false;
            }
            if last {
                marked = Some(i);
                break;
            }
        }
        match marked {
            Some(i) if i + 1 < count => {
                notes.push(format!("block count says {}, block {i} is marked the last", h.blocks))
            }
            None if count > 0 => notes.push("no block is marked the last".into()),
            None => notes.push("no blocks".into()),
            _ => {}
        }
        true
    }

    /// Adds the 0.x variables and blocks (as Unreal Speccy loads them);
    /// false when the file ends before the last block.
    fn v0_blocks(bytes: &[u8], h: &Header, rows: &mut Vec<Row>, notes: &mut Vec<String>) -> bool {
        if h.vars_len > 0 {
            let len = usize::from(h.vars_len).min(320);
            if usize::from(h.vars_len) > 320 {
                notes.push(format!("variables length says {}, the header holds 320", h.vars_len));
            }
            let addr = if h.vars_addr == 0 { 0x5B00 } else { h.vars_addr };
            rows.push(Row {
                kind: RowKind::Vars,
                offset: 0xC0,
                len,
                expected: len,
                page: Some(5),
                addr: Some(addr),
                pack: Pack::None,
                last: false,
                unpacked: None,
                error: None,
            });
        }
        let (step, mask) = if h.version == 2 { (1, 15) } else { (2, 7) };
        let mut pos = V0_HEADER_LEN;
        let mut n = 0u16;
        let mut i = 0;
        while i < 15 {
            let d = &bytes[0x80 + i * 4..0x84 + i * 4];
            let addr = u16_at(d, 0);
            if addr < 0x9A00 {
                break;
            }
            let want = usize::from(d[2]) * 2048 + if i == 0 { 1536 } else { 0 };
            let name = RowKind::Block(n).name();
            let have = want.min(bytes.len().saturating_sub(pos));
            if have == 0 && want > 0 {
                notes.push(format!("file ends before {name}"));
                return false;
            }
            rows.push(Row {
                kind: RowKind::Block(n),
                offset: pos,
                len: have,
                expected: want,
                page: Some(d[3] & mask),
                addr: Some(addr),
                pack: Pack::None,
                last: false,
                unpacked: None,
                error: None,
            });
            pos += have;
            if have < want {
                notes.push(format!("{name}: the file ends after {} of {} bytes", num(have as u32), num(want as u32)));
                return false;
            }
            n += 1;
            i += step;
        }
        true
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of row `idx` as they are in the file.
    pub fn raw(&self, idx: usize) -> Option<&[u8]> {
        let r = self.rows.get(idx)?;
        self.bytes.get(r.offset..r.offset + r.len)
    }

    /// The data of row `idx`: unpacked when it is packed and unpacks, else
    /// the bytes in the file.
    pub fn data(&self, idx: usize) -> Option<&[u8]> {
        match &self.rows.get(idx)?.unpacked {
            Some(u) => Some(u),
            None => self.raw(idx),
        }
    }

    pub fn part(&self, idx: usize) -> Option<SpgPart> {
        let r = self.rows.get(idx)?;
        // Packed bytes (not unpacked) are not code at the block's address.
        let addr = if r.pack != Pack::None && !r.is_unpacked() { None } else { r.addr };
        Some(SpgPart { kind: r.kind, file_name: r.file_name(), addr, data: self.data(idx)?.to_vec() })
    }

    /// The blocks.
    pub fn blocks(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|r| matches!(r.kind, RowKind::Block(_)))
    }

    /// The short panel status: `SPG 1.0, 12 blocks`.
    pub fn label(&self) -> String {
        let n = self.blocks().count();
        format!("SPG {}, {n} block{}", self.header.version_text(), if n == 1 { "" } else { "s" })
    }

    /// The header as text (F3), with the notes.
    pub fn header_lines(&self) -> Vec<String> {
        let h = &self.header;
        let hex = |v: u16| format!("#{v:04X}");
        let mut out =
            vec![format!("TS-Config program (SPG {}), {} bytes", h.version_text(), num(self.bytes.len() as u32))];
        out.push(String::new());
        if !h.name.is_empty() {
            out.push(format!("Name:          {}", h.name));
        }
        if !h.creator.is_empty() {
            out.push(format!("Creator:       {}", h.creator));
        }
        let mut date = format!("{:02}.{:02}.{}", h.day, h.month, 2000 + u32::from(h.year));
        if h.is_v1() {
            date += &format!(" {:02}:{:02}:{:02}", h.hour, h.minute, h.second);
        }
        out.push(format!("Date:          {date}"));
        out.push(format!("Start:         PC {}, SP {}, page #{:02X} at #C000", hex(h.pc), hex(h.sp), h.page3));
        if h.is_v1() {
            let ints = if h.flags & 4 != 0 { "on" } else { "off" };
            out.push(format!("CPU:           {}, interrupts {ints}", h.clock()));
            let pager = if h.pager == 0 { "none".to_string() } else { format!("at {} (32 bytes)", hex(h.pager)) };
            out.push(format!("Pager:         {pager}"));
            out.push(format!("Resident:      at {} (16 bytes)", hex(h.resident)));
            if h.version & 0x0F >= 1 {
                let f = h.v11[0];
                let pic = if f & 1 != 0 {
                    format!(
                        "on, packing {}, video page #{:02X}, {} bytes, graphics mode {}{}",
                        Pack::from_bits(f >> 1).text(),
                        h.v11[1],
                        num((u32::from(h.v11[2]) + 1) * 512),
                        (f >> 4) & 3,
                        if f & 8 != 0 { ", waits for a key" } else { "" }
                    )
                } else {
                    "off".to_string()
                };
                out.push(format!("Picture:       {pic}"));
                let s24 = |i: usize| u32::from_le_bytes([h.v11[i], h.v11[i + 1], h.v11[i + 2], 0]);
                out.push(format!("Sections:      RO {} sectors, RW {} sectors", num(s24(3)), num(s24(6))));
            }
        } else {
            let mgr = if h.pgmgr == 0 { "none".to_string() } else { format!("at {}", hex(h.pgmgr)) };
            out.push(format!("Page manager:  {mgr}"));
            out.push(format!("Flag:          #{:02X}, build {}", h.flag0, h.build));
            if h.crc != 0 || h.crc_inv != 0 {
                out.push(format!("CRC:           #{:04X} / #{:04X}", h.crc, h.crc_inv));
            }
            if h.port_xi_addr != 0 || h.port_xi_val != 0 {
                out.push(format!("Port XI:       {} = #{:02X}", hex(h.port_xi_addr), h.port_xi_val));
            }
        }
        let blocks: Vec<&Row> = self.blocks().collect();
        let mut packs = Vec::new();
        for p in [Pack::None, Pack::MegaLz, Pack::Hrust, Pack::Unknown] {
            let n = blocks.iter().filter(|r| r.pack == p).count();
            if n > 0 {
                packs.push(format!("{} {n}", p.label()));
            }
        }
        let total: usize = (0..self.rows.len())
            .filter(|&i| matches!(self.rows[i].kind, RowKind::Block(_)))
            .filter_map(|i| self.data(i).map(<[u8]>::len))
            .sum();
        let packs = if packs.is_empty() { String::new() } else { format!(" ({})", packs.join(", ")) };
        let count = if h.is_v1() { format!(" of {}", h.blocks) } else { String::new() };
        out.push(format!("Blocks:        {}{count}{packs}, {} bytes of data", blocks.len(), num(total as u32)));
        for n in &self.notes {
            out.push(format!("Note: {n}"));
        }
        out
    }

    /// Row `idx` as text (F3 on a row other than the header).
    pub fn row_lines(&self, idx: usize) -> Option<Vec<String>> {
        let r = self.rows.get(idx)?;
        let mut out = Vec::new();
        let what = match r.kind {
            RowKind::Header => return Some(self.header_lines()),
            RowKind::Vars => "Variables".to_string(),
            RowKind::Block(n) => format!("Block {n} of {}{}", self.blocks().count(), if r.last { ", the last" } else { "" }),
            RowKind::Extra => "Bytes after the last block".to_string(),
        };
        out.push(what);
        out.push(String::new());
        if let (Some(p), Some(a)) = (r.page, r.addr) {
            let mut s = format!("Page:          #{p:02X} ({p}), at #{a:04X}");
            if !self.header.is_v1() && a < 0xC000 {
                s = format!("Page:          #02 from #{a:04X}, then #{p:02X} at #C000");
            } else if self.header.is_v1() {
                s += &format!(" (offset #{:04X} in the page)", usize::from(a) & 0x3FFF);
            }
            out.push(s);
        }
        let short = if r.is_short() { format!(" (of {}: the file is cut)", num(r.expected as u32)) } else { String::new() };
        out.push(format!("In the file:   offset {}, {} bytes{short}", num(r.offset as u32), num(r.len as u32)));
        if let RowKind::Block(_) = r.kind {
            let line = match (r.pack, &r.unpacked, &r.error) {
                (Pack::None, _, _) => "Packing:       none".to_string(),
                (p, Some(u), _) => format!("Packing:       {}, {} bytes unpacked", p.text(), num(u.len() as u32)),
                (p, None, Some(e)) => format!("Packing:       {}, does not unpack ({e}); the data shown are packed", p.text()),
                (p, None, None) => format!("Packing:       {}; the data shown are packed", p.text()),
            };
            out.push(line);
        }
        Some(out)
    }
}

/// Unpacks a V1 block into `cap` bytes (to the end of its page).
fn unpack(row: &mut Row, data: &[u8], cap: usize, notes: &mut Vec<String>) {
    let r = match row.pack {
        Pack::None => return,
        Pack::MegaLz => depack::megalz(data, cap),
        Pack::Hrust => depack::hrust(data, cap),
        Pack::Unknown => {
            notes.push(format!("{}: unknown packing 3, shown as it is", row.kind.name()));
            return;
        }
    };
    match r {
        Ok(u) => row.unpacked = Some(u),
        Err(e) => {
            notes.push(format!("{}: {} data do not unpack: {e}", row.kind.name(), row.pack.label()));
            row.error = Some(e.to_string());
        }
    }
}
