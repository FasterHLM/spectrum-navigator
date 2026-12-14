//! ZX Spectrum Next `.nex` programs (V1.0–V1.3), read only.
//!
//! A 512-byte header (`Next`, the version `V1.x`, RAM required, bank count,
//! loading screen flags, border, SP, PC, the 112-byte table of banks in the
//! file, loading bar, core version, entry bank, file handle; V1.3 adds the
//! expansion bus, CRC-32C, banks offset, CLI buffer, a second screen type,
//! copper and tilemap registers), then the palette (512 bytes, when a Layer 2,
//! LoRes or V1.3 screen needs it and the "no palette" flag is clear), the
//! loading screens (Layer 2 49152, ULA 6912, LoRes 12288, HiRes 12288, HiCol
//! 12288, then V1.3 Layer 2 320x256 / 640x256 81920), V1.3 copper code (2048),
//! the 16K banks in the order 5, 2, 0, 1, 3, 4, 6, 7, 8 … 111, and anything
//! after them. Sources: wiki.specnext.dev "NEX file format"; sjasmplus
//! `sjasm/io_nex.cpp` (V1.3 fields, CRC range).

use crate::tap::num;
use crate::{Error, Result, ZxFile};

pub const HEADER_LEN: usize = 512;
pub const BANK_LEN: usize = 16384;
pub const PALETTE_LEN: usize = 512;
pub const COPPER_LEN: usize = 2048;
/// Banks a NEX file can hold (0–111).
pub const BANKS: usize = 112;

/// The order banks are stored in.
pub const BANK_ORDER: [u8; BANKS] = {
    let mut o = [0u8; BANKS];
    let first = [5, 2, 0, 1, 3, 4, 6, 7];
    let mut i = 0;
    while i < BANKS {
        o[i] = if i < 8 { first[i] } else { i as u8 };
        i += 1;
    }
    o
};

/// Loading screen flags (header byte 10).
pub const SCR_LAYER2: u8 = 0x01;
pub const SCR_ULA: u8 = 0x02;
pub const SCR_LORES: u8 = 0x04;
pub const SCR_HIRES: u8 = 0x08;
pub const SCR_HICOL: u8 = 0x10;
/// V1.3: the screen type is in byte 152.
pub const SCR_EXT2: u8 = 0x40;
pub const SCR_NO_PALETTE: u8 = 0x80;

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

/// `Next` and a version (`V1.`), or `Next` and extension `nex`.
pub fn is_nex(head: &[u8], ext_hint: &str) -> bool {
    head.starts_with(b"Next") && (head.get(4..7) == Some(b"V1.") || ext_hint.eq_ignore_ascii_case("nex"))
}

/// Whether `name` ends in `.nex`.
pub fn has_ext(name: &str) -> bool {
    std::path::Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("nex"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    Layer2,
    Ula,
    LoRes,
    HiRes,
    HiCol,
    Layer2_320,
    Layer2_640,
}

impl ScreenKind {
    pub fn block_len(self) -> usize {
        match self {
            ScreenKind::Layer2 => 49152,
            ScreenKind::Ula => 6912,
            ScreenKind::LoRes | ScreenKind::HiRes | ScreenKind::HiCol => 12288,
            ScreenKind::Layer2_320 | ScreenKind::Layer2_640 => 81920,
        }
    }

    fn label(self) -> &'static str {
        match self {
            ScreenKind::Layer2 => "L2",
            ScreenKind::Ula => "ULA",
            ScreenKind::LoRes => "LoRes",
            ScreenKind::HiRes => "HiRes",
            ScreenKind::HiCol => "HiCol",
            ScreenKind::Layer2_320 => "L2 320",
            ScreenKind::Layer2_640 => "L2 640",
        }
    }

    fn text(self) -> &'static str {
        match self {
            ScreenKind::Layer2 => "Layer 2 256x192",
            ScreenKind::Ula => "ULA",
            ScreenKind::LoRes => "LoRes 128x96",
            ScreenKind::HiRes => "Timex HiRes 512x192",
            ScreenKind::HiCol => "Timex HiColour",
            ScreenKind::Layer2_320 => "Layer 2 320x256",
            ScreenKind::Layer2_640 => "Layer 2 640x256x4",
        }
    }
}

/// What a row of the file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Header,
    Palette,
    Screen(ScreenKind),
    Copper,
    Bank(u8),
    /// Bytes after the last bank.
    Extra,
}

impl PartKind {
    /// The panel name: `header`, `screen L2`, `bank 5`.
    pub fn name(self) -> String {
        match self {
            PartKind::Header => "header".into(),
            PartKind::Palette => "palette".into(),
            PartKind::Screen(s) => format!("screen {}", s.label()),
            PartKind::Copper => "copper".into(),
            PartKind::Bank(b) => format!("bank {b}"),
            PartKind::Extra => "extra".into(),
        }
    }

    /// The PC file name: `bank05.bin`, `screen_l2.bin`, `screen_ula.scr`.
    pub fn file_name(self) -> String {
        match self {
            PartKind::Screen(ScreenKind::Ula) => "screen_ula.scr".into(),
            PartKind::Screen(s) => format!("screen_{}.bin", s.label().to_ascii_lowercase().replace(' ', "_")),
            PartKind::Bank(b) => format!("bank{b:02}.bin"),
            k => format!("{}.bin", k.name()),
        }
    }

    /// The 8-character Spectrum name: `bank05`, `scr_ula`.
    fn zx_name(self) -> Vec<u8> {
        let s = match self {
            PartKind::Screen(s) => format!("scr_{}", s.label().to_ascii_lowercase().replace(' ', "")),
            PartKind::Bank(b) => format!("bank{b:02}"),
            k => k.name(),
        };
        let mut n: Vec<u8> = s.bytes().take(8).collect();
        n.resize(8, b' ');
        n
    }

    /// Where a Spectrum CODE file of the row starts: bank 5 at 16384, bank 2
    /// at 32768, the other banks at 49152 (slot 3), the ULA screen at 16384;
    /// `None` for the rest (the usual start).
    pub fn code_start(self) -> Option<u16> {
        match self {
            PartKind::Bank(5) | PartKind::Screen(ScreenKind::Ula) => Some(0x4000),
            PartKind::Bank(2) => Some(0x8000),
            PartKind::Bank(_) => Some(0xC000),
            _ => None,
        }
    }
}

/// A block of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub kind: PartKind,
    pub offset: usize,
    /// Bytes present.
    pub len: usize,
    /// Bytes the format gives it (`len` is less when the file is cut).
    pub expected: usize,
}

impl Part {
    /// The file ends inside this block.
    pub fn is_short(&self) -> bool {
        self.len < self.expected
    }
}

/// A row on its way out of a NEX file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NexPart {
    pub kind: PartKind,
    pub data: Vec<u8>,
}

impl NexPart {
    pub fn display_name(&self) -> String {
        self.kind.name()
    }

    /// A Spectrum CODE file of the row (see [`PartKind::code_start`]; else
    /// `default_start`); `TooLarge` past 65280 bytes.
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
            start: self.kind.code_start().unwrap_or(default_start),
            length: self.data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

/// The header fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// `V1.2` (printable ASCII; anything else as `?`).
    pub version: String,
    /// 0 768K, 1 1792K.
    pub ram: u8,
    pub num_banks: u8,
    pub screens: u8,
    pub border: u8,
    pub sp: u16,
    pub pc: u16,
    /// Banks 0–111 in the file.
    pub banks: [bool; BANKS],
    pub loadbar: u8,
    pub loadbar_colour: u8,
    pub bank_delay: u8,
    pub start_delay: u8,
    pub preserve_regs: u8,
    pub core: [u8; 3],
    /// Timex HiRes colour (port 255 bits 5–3); Layer 2 palette offset for 320/640.
    pub hires_colour: u8,
    pub entry_bank: u8,
    pub file_handle: u16,
    // V1.3
    pub exp_bus_disable: u8,
    pub has_crc: u8,
    pub banks_offset: u32,
    pub cli_buffer: u16,
    pub cli_size: u16,
    pub screen2: u8,
    pub has_copper: u8,
    pub tiles: [u8; 4],
    pub bar_y: u8,
    pub crc: u32,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

impl Header {
    fn parse(h: &[u8; HEADER_LEN]) -> Header {
        let mut banks = [false; BANKS];
        for (i, b) in banks.iter_mut().enumerate() {
            *b = h[18 + i] != 0;
        }
        let version = h[4..8].iter().map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '?' }).collect();
        Header {
            version,
            ram: h[8],
            num_banks: h[9],
            screens: h[10],
            border: h[11],
            sp: u16_at(h, 12),
            pc: u16_at(h, 14),
            banks,
            loadbar: h[130],
            loadbar_colour: h[131],
            bank_delay: h[132],
            start_delay: h[133],
            preserve_regs: h[134],
            core: [h[135], h[136], h[137]],
            hires_colour: h[138],
            entry_bank: h[139],
            file_handle: u16_at(h, 140),
            exp_bus_disable: h[142],
            has_crc: h[143],
            banks_offset: u32::from_le_bytes([h[144], h[145], h[146], h[147]]),
            cli_buffer: u16_at(h, 148),
            cli_size: u16_at(h, 150),
            screen2: h[152],
            has_copper: h[153],
            tiles: [h[154], h[155], h[156], h[157]],
            bar_y: h[158],
            crc: u32::from_le_bytes([h[508], h[509], h[510], h[511]]),
        }
    }

    /// V1.3 or later: the fields from byte 142 on mean something.
    pub fn is_v13(&self) -> bool {
        let v = self.version.as_bytes();
        v.len() == 4 && v[..3] == *b"V1." && v[3].is_ascii_digit() && v[3] >= b'3'
    }

    /// The V1.3 screen type (byte 152, with flag 0x40): 1 320x256, 2 640x256, 3 tilemap.
    fn screen2(&self) -> u8 {
        if self.is_v13() && self.screens & SCR_EXT2 != 0 {
            self.screen2
        } else {
            0
        }
    }

    /// The loading screens in the file, in their order.
    pub fn screen_blocks(&self) -> Vec<ScreenKind> {
        let mut out = Vec::new();
        for (bit, k) in [
            (SCR_LAYER2, ScreenKind::Layer2),
            (SCR_ULA, ScreenKind::Ula),
            (SCR_LORES, ScreenKind::LoRes),
            (SCR_HIRES, ScreenKind::HiRes),
            (SCR_HICOL, ScreenKind::HiCol),
        ] {
            if self.screens & bit != 0 {
                out.push(k);
            }
        }
        match self.screen2() {
            1 => out.push(ScreenKind::Layer2_320),
            2 => out.push(ScreenKind::Layer2_640),
            _ => {}
        }
        out
    }

    /// A palette block comes first: a Layer 2, LoRes or V1.3 screen (tilemap
    /// too) without the "no palette" flag.
    pub fn has_palette(&self) -> bool {
        self.screens & SCR_NO_PALETTE == 0
            && (self.screens & (SCR_LAYER2 | SCR_LORES) != 0 || (1..=3).contains(&self.screen2()))
    }

    pub fn has_copper(&self) -> bool {
        self.is_v13() && self.has_copper != 0
    }

    /// Banks in the file, in their order.
    pub fn bank_list(&self) -> Vec<u8> {
        BANK_ORDER.iter().copied().filter(|&b| self.banks[b as usize]).collect()
    }
}

/// CRC-32C (Castagnoli, reflected, as the NEX V1.3 checksum).
pub fn crc32c(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0x82F6_3B78 } else { c >> 1 };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    !data.iter().fold(!0u32, |c, &b| TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8))
}

/// A parsed NEX file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nex {
    bytes: Vec<u8>,
    pub header: Header,
    /// The rows: the header, the blocks present, the extra data.
    pub parts: Vec<Part>,
    /// What does not add up (a cut file, a bank count that disagrees …).
    pub notes: Vec<String>,
}

impl Nex {
    /// Needs the whole 512-byte header with `Next`; a file cut later gives
    /// the blocks it has (the last one maybe short) and a note.
    pub fn parse(bytes: Vec<u8>) -> Result<Nex> {
        if !bytes.starts_with(b"Next") {
            return Err(fmt("not a NEX file"));
        }
        let Some(h) = bytes.get(..HEADER_LEN).and_then(|h| <&[u8; HEADER_LEN]>::try_from(h).ok()) else {
            return Err(fmt("NEX header is truncated"));
        };
        let header = Header::parse(h);
        let mut notes = Vec::new();
        let v = header.version.as_bytes();
        if !(v.len() == 4 && v[..3] == *b"V1." && (b'0'..=b'3').contains(&v[3])) {
            notes.push(format!("unknown version {}", header.version));
        }
        let mut parts = vec![Part { kind: PartKind::Header, offset: 0, len: HEADER_LEN, expected: HEADER_LEN }];
        let total = bytes.len();
        let mut pos = HEADER_LEN;
        // Adds a block of `want` bytes at `pos`; false when the file ends in it.
        let add = |parts: &mut Vec<Part>, notes: &mut Vec<String>, pos: &mut usize, kind: PartKind, want: usize| {
            let have = want.min(total.saturating_sub(*pos));
            if have == 0 {
                notes.push(format!("file ends before {}", kind.name()));
                return false;
            }
            parts.push(Part { kind, offset: *pos, len: have, expected: want });
            *pos += have;
            if have < want {
                notes.push(format!("{} is cut: {} of {} bytes", kind.name(), num(have as u32), num(want as u32)));
                return false;
            }
            true
        };
        let mut blocks: Vec<(PartKind, usize)> = Vec::new();
        if header.has_palette() {
            blocks.push((PartKind::Palette, PALETTE_LEN));
        }
        blocks.extend(header.screen_blocks().into_iter().map(|s| (PartKind::Screen(s), s.block_len())));
        if header.has_copper() {
            blocks.push((PartKind::Copper, COPPER_LEN));
        }
        let mut whole = blocks.into_iter().all(|(k, n)| add(&mut parts, &mut notes, &mut pos, k, n));
        if whole && header.is_v13() && header.banks_offset != 0 && header.banks_offset as usize != pos {
            let off = header.banks_offset as usize;
            notes.push(format!("banks offset says {}, the blocks before end at {}", num(off as u32), num(pos as u32)));
            if (HEADER_LEN..=total).contains(&off) {
                pos = off;
            }
        }
        let banks = header.bank_list();
        if banks.len() != header.num_banks as usize {
            notes.push(format!("bank count says {}, the bank table has {}", header.num_banks, banks.len()));
        }
        let mut missing = Vec::new();
        for &b in &banks {
            if whole && pos < total {
                whole = add(&mut parts, &mut notes, &mut pos, PartKind::Bank(b), BANK_LEN);
            } else {
                whole = false;
                missing.push(b);
            }
        }
        if !missing.is_empty() {
            let list: Vec<String> = missing.iter().map(u8::to_string).collect();
            notes.push(format!("missing banks: {}", list.join(" ")));
        }
        if whole && pos < total {
            parts.push(Part { kind: PartKind::Extra, offset: pos, len: total - pos, expected: total - pos });
        }
        Ok(Nex { bytes, header, parts, notes })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of row `idx`.
    pub fn data(&self, idx: usize) -> Option<&[u8]> {
        let p = self.parts.get(idx)?;
        self.bytes.get(p.offset..p.offset + p.len)
    }

    pub fn part(&self, idx: usize) -> Option<NexPart> {
        Some(NexPart { kind: self.parts.get(idx)?.kind, data: self.data(idx)?.to_vec() })
    }

    /// V1.3 with a checksum: whether the CRC-32C of the bytes after the
    /// header and then the first 508 header bytes matches; `None` otherwise.
    pub fn crc_ok(&self) -> Option<bool> {
        if !self.header.is_v13() || self.header.has_crc == 0 {
            return None;
        }
        let mut d = self.bytes[HEADER_LEN..].to_vec();
        d.extend_from_slice(&self.bytes[..508]);
        Some(crc32c(&d) == self.header.crc)
    }

    /// The header as text (F3), with the notes.
    pub fn header_lines(&self) -> Vec<String> {
        let h = &self.header;
        let hex = |v: u16| format!("#{v:04X} ({v})");
        let banks = h.bank_list();
        let list: Vec<String> = banks.iter().map(u8::to_string).collect();
        let mut out = vec![format!("ZX Spectrum Next program (NEX {}), {} bytes", h.version, num(self.bytes.len() as u32))];
        out.push(String::new());
        out.push(format!(
            "RAM required:   {}",
            match h.ram {
                0 => "768K".to_string(),
                1 => "1792K".to_string(),
                r => format!("{r} (?)"),
            }
        ));
        out.push(format!("Banks:          {} ({})", banks.len(), if list.is_empty() { "none".into() } else { list.join(" ") }));
        let pc = if h.pc == 0 { "0 (load only)".to_string() } else { hex(h.pc) };
        out.push(format!("Start:          PC {pc}, SP {}, entry bank {} at #C000", hex(h.sp), h.entry_bank));
        out.push(format!("Border colour:  {}", h.border));
        let core = match h.core {
            [0, 0, 0] => "any".to_string(),
            [a, b, c] => format!("{a}.{b}.{c}"),
        };
        out.push(format!("Core required:  {core}"));
        let mut screens: Vec<String> = h.screen_blocks().iter().map(|s| s.text().to_string()).collect();
        if h.screen2() == 3 {
            screens.push("Tilemap (in bank 5)".into());
        }
        let screens = if screens.is_empty() { "none".to_string() } else { screens.join(", ") };
        let pal = match (h.has_palette(), h.screens & SCR_NO_PALETTE != 0) {
            (true, _) => ", palette",
            (false, true) => ", no palette",
            _ => "",
        };
        out.push(format!("Loading screen: {screens}{pal} (flags #{:02X})", h.screens));
        if h.screens & SCR_HIRES != 0 {
            out.push(format!("HiRes colour:   {} (port 255 #{:02X})", (h.hires_colour >> 3) & 7, h.hires_colour));
        }
        if matches!(h.screen2(), 1 | 2) {
            out.push(format!("L2 palette offset: {}", h.hires_colour & 0x0F));
        }
        let bar = if h.loadbar != 0 { format!("on, colour {}", h.loadbar_colour) } else { "off".to_string() };
        out.push(format!("Loading bar:    {bar}"));
        out.push(format!("Delays:         {} frames a bank, {} frames at start", h.bank_delay, h.start_delay));
        out.push(format!("Next registers: {}", if h.preserve_regs != 0 { "preserved" } else { "reset" }));
        let handle = match h.file_handle {
            0 => "closed".to_string(),
            1..=0x3FFF => "kept open, in BC".to_string(),
            a => format!("kept open, stored at #{a:04X}"),
        };
        out.push(format!("File handle:    {handle}"));
        if h.is_v13() {
            out.push(format!("Expansion bus:  {}", if h.exp_bus_disable != 0 { "disabled" } else { "kept" }));
            out.push(format!(
                "CRC-32C:        {}",
                match self.crc_ok() {
                    Some(true) => "ok".to_string(),
                    Some(false) => format!("bad (stored #{:08X})", h.crc),
                    None => "none".to_string(),
                }
            ));
            if h.banks_offset != 0 {
                out.push(format!("Banks offset:   {}", num(h.banks_offset)));
            }
            if h.cli_buffer != 0 || h.cli_size != 0 {
                out.push(format!("CLI buffer:     #{:04X}, {} bytes", h.cli_buffer, h.cli_size));
            }
            out.push(format!("Copper:         {}", if h.has_copper() { "2048 bytes" } else { "none" }));
            if h.screen2() == 3 {
                let [a, b, c, d] = h.tiles;
                out.push(format!("Tilemap:        NextReg 6B={a:02X} 6C={b:02X} 6E={c:02X} 6F={d:02X}"));
            }
            if matches!(h.screen2(), 1 | 2) {
                out.push(format!("Loading bar Y:  {}", h.bar_y));
            }
        }
        for n in &self.notes {
            out.push(format!("Note: {n}"));
        }
        out
    }
}
