//! ROM cartridges, read only: Sinclair Interface 2 (`.rom`, 16384 bytes,
//! mapped at #0000 in place of the Spectrum ROM) and Timex TC 2068 / TS 2068
//! dock cartridges (`.dck`, Warajevo; FUSE libspectrum `dck.c`).
//!
//! A DCK file is a run of blocks: a 9-byte header (byte 0 the bank: 0 DOCK,
//! 254 EXROM, 255 HOME; bytes 1–8 the type of each 8K chunk #0000, #2000 …
//! #E000: 0 absent, 1 RAM without data, 2 ROM with data, 3 RAM with data),
//! then 8192 bytes for each chunk of type 2 or 3, in chunk order.

use crate::tap::num;
use crate::{Error, Result, ZxFile};

/// An Interface 2 cartridge.
pub const ROM_LEN: usize = 16384;
/// A DCK chunk.
pub const CHUNK_LEN: usize = 8192;
/// A DCK block header.
pub const DCK_HEADER_LEN: usize = 9;

fn ext_is(ext_hint: &str, e: &str) -> bool {
    ext_hint.eq_ignore_ascii_case(e)
}

fn fmt(msg: String) -> Error {
    Error::Format(msg)
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// An Interface 2 cartridge: extension `rom` and exactly 16384 bytes.
pub fn is_if2(len: usize, ext_hint: &str) -> bool {
    len == ROM_LEN && ext_is(ext_hint, "rom")
}

/// A Timex cartridge: extension `dck` and the whole file whole blocks (see [`parse_dck`]).
pub fn is_dck(bytes: &[u8], ext_hint: &str) -> bool {
    ext_is(ext_hint, "dck") && parse_dck(bytes).is_ok()
}

/// A cartridge [`Cart::parse`] takes.
pub fn is_cart(bytes: &[u8], ext_hint: &str) -> bool {
    is_if2(bytes.len(), ext_hint) || is_dck(bytes, ext_hint)
}

/// A memory bank of the TC 2068 a DCK block fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bank {
    /// 0: the cartridge in the dock.
    Dock,
    /// 254: the extension ROM.
    Exrom,
    /// 255: the home bank (the ROM and the 48K RAM).
    Home,
}

impl Bank {
    pub fn from_id(id: u8) -> Option<Bank> {
        match id {
            0 => Some(Bank::Dock),
            254 => Some(Bank::Exrom),
            255 => Some(Bank::Home),
            _ => None,
        }
    }

    pub fn id(self) -> u8 {
        match self {
            Bank::Dock => 0,
            Bank::Exrom => 254,
            Bank::Home => 255,
        }
    }

    /// `dock`, `exrom`, `home`.
    pub fn name(self) -> &'static str {
        match self {
            Bank::Dock => "dock",
            Bank::Exrom => "exrom",
            Bank::Home => "home",
        }
    }

    /// `DOCK`, `EXROM`, `HOME`.
    pub fn title(self) -> &'static str {
        match self {
            Bank::Dock => "DOCK",
            Bank::Exrom => "EXROM",
            Bank::Home => "HOME",
        }
    }
}

/// One 8K chunk of a DCK block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk {
    /// 0: not in the cartridge.
    Absent,
    /// 1: RAM, no data in the file.
    Ram,
    /// 2: ROM, 8192 bytes in the file.
    Rom,
    /// 3: RAM, 8192 bytes in the file.
    RamData,
}

impl Chunk {
    pub fn from_type(t: u8) -> Option<Chunk> {
        match t {
            0 => Some(Chunk::Absent),
            1 => Some(Chunk::Ram),
            2 => Some(Chunk::Rom),
            3 => Some(Chunk::RamData),
            _ => None,
        }
    }

    /// 8192 bytes of it in the file.
    pub fn has_data(self) -> bool {
        matches!(self, Chunk::Rom | Chunk::RamData)
    }

    /// For the block map: `-`, `ram`, `ROM`, `RAM+data`.
    pub fn text(self) -> &'static str {
        match self {
            Chunk::Absent => "-",
            Chunk::Ram => "ram",
            Chunk::Rom => "ROM",
            Chunk::RamData => "RAM+data",
        }
    }
}

/// A DCK block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub bank: Bank,
    pub chunks: [Chunk; 8],
    /// Where its header is in the file.
    pub offset: usize,
}

impl Block {
    /// Bytes of data after the header.
    pub fn data_len(&self) -> usize {
        self.chunks.iter().filter(|c| c.has_data()).count() * CHUNK_LEN
    }
}

/// The blocks of a DCK file: at least one, every bank and type known, the
/// last block ending at the last byte.
pub fn parse_dck(bytes: &[u8]) -> Result<Vec<Block>> {
    if bytes.is_empty() {
        return Err(fmt("empty DCK file".into()));
    }
    let mut blocks = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let at = num(pos as u32);
        let Some(h) = bytes.get(pos..pos + DCK_HEADER_LEN) else {
            return Err(fmt(format!("DCK block header at {at} is cut")));
        };
        let bank = Bank::from_id(h[0]).ok_or_else(|| fmt(format!("unknown DCK bank {} at {at}", h[0])))?;
        let mut chunks = [Chunk::Absent; 8];
        for (c, &t) in chunks.iter_mut().zip(&h[1..]) {
            *c = Chunk::from_type(t).ok_or_else(|| fmt(format!("unknown DCK chunk type {t} at {at}")))?;
        }
        let block = Block { bank, chunks, offset: pos };
        let end = pos + DCK_HEADER_LEN + block.data_len();
        if end > bytes.len() {
            return Err(fmt(format!("DCK block at {at} is cut")));
        }
        blocks.push(block);
        pos = end;
    }
    Ok(blocks)
}

/// What a row of a cartridge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// The whole Interface 2 ROM.
    Rom,
    /// An 8K chunk with data of a DCK block: chunk `index` (0–7) of `bank`;
    /// `nth` is 0 when the file has one block of that bank, else which one (1, 2 …).
    Chunk { bank: Bank, index: u8, rom: bool, nth: u8 },
}

impl RowKind {
    /// The panel name: `rom`, `dock 0`, `exrom 3`, `home 1`; a repeated bank `dock 0/2`.
    pub fn name(self) -> String {
        match self {
            RowKind::Rom => "rom".into(),
            RowKind::Chunk { bank, index, nth: 0, .. } => format!("{} {index}", bank.name()),
            RowKind::Chunk { bank, index, nth, .. } => format!("{} {index}/{nth}", bank.name()),
        }
    }

    /// Where the row is mapped.
    pub fn addr(self) -> u16 {
        match self {
            RowKind::Rom => 0,
            RowKind::Chunk { index, .. } => u16::from(index & 7) * 0x2000,
        }
    }

    /// ROM (`true`) or RAM.
    pub fn is_rom(self) -> bool {
        match self {
            RowKind::Rom => true,
            RowKind::Chunk { rom, .. } => rom,
        }
    }

    /// The PC file name: `cart.rom` (opens as a cartridge again), `dock0.bin`;
    /// a repeated bank `dock0b2.bin`.
    pub fn file_name(self) -> String {
        match self {
            RowKind::Rom => "cart.rom".into(),
            RowKind::Chunk { bank, index, nth: 0, .. } => format!("{}{index}.bin", bank.name()),
            RowKind::Chunk { bank, index, nth, .. } => format!("{}{index}b{nth}.bin", bank.name()),
        }
    }

    /// The 8-character Spectrum name: `rom`, `dock0`, `dock0b2`.
    fn zx_name(self) -> Vec<u8> {
        let s = match self {
            RowKind::Rom => "rom".to_string(),
            RowKind::Chunk { .. } => self.file_name().trim_end_matches(".bin").to_string(),
        };
        let mut n: Vec<u8> = s.bytes().take(8).collect();
        n.resize(8, b' ');
        n
    }
}

/// A row: where its bytes are in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub offset: usize,
    pub len: usize,
}

/// A row on its way out of a cartridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartPart {
    pub kind: RowKind,
    pub data: Vec<u8>,
}

impl CartPart {
    pub fn display_name(&self) -> String {
        self.kind.name()
    }

    /// The PC file name (see [`RowKind::file_name`]).
    pub fn file_name(&self) -> String {
        self.kind.file_name()
    }

    /// A Spectrum CODE file of the row at its address; `TooLarge` past 65280 bytes.
    pub fn to_zx(&self) -> Result<ZxFile> {
        if self.data.len() > 255 * 256 {
            return Err(Error::TooLarge);
        }
        let sectors = self.data.len().div_ceil(256);
        let mut body = self.data.clone();
        body.resize(sectors * 256, 0);
        Ok(ZxFile {
            name: self.kind.zx_name(),
            typ: b'C',
            start: self.kind.addr(),
            length: self.data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

/// The kind of cartridge file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Interface 2 `.rom`.
    If2,
    /// Timex `.dck`.
    Dck,
}

/// A parsed cartridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cart {
    bytes: Vec<u8>,
    pub format: Format,
    /// DCK: its blocks (none for Interface 2).
    pub blocks: Vec<Block>,
    pub rows: Vec<Row>,
}

impl Cart {
    /// `ext_hint` picks the kind: `rom` (exactly 16384 bytes) or `dck` (see [`parse_dck`]).
    pub fn parse(bytes: Vec<u8>, ext_hint: &str) -> Result<Cart> {
        if ext_is(ext_hint, "rom") {
            if bytes.len() != ROM_LEN {
                return Err(fmt(format!("an Interface 2 cartridge is {} bytes", num(ROM_LEN as u32))));
            }
            let rows = vec![Row { kind: RowKind::Rom, offset: 0, len: ROM_LEN }];
            return Ok(Cart { bytes, format: Format::If2, blocks: Vec::new(), rows });
        }
        if ext_is(ext_hint, "dck") {
            let blocks = parse_dck(&bytes)?;
            let mut rows = Vec::new();
            for (k, b) in blocks.iter().enumerate() {
                // A bank in more than one block: which of them this is (1, 2 …).
                let same = |o: &&Block| o.bank == b.bank;
                let nth = match blocks.iter().filter(same).count() {
                    1 => 0,
                    _ => blocks[..=k].iter().filter(same).count().min(255) as u8,
                };
                let mut pos = b.offset + DCK_HEADER_LEN;
                for (i, c) in b.chunks.iter().enumerate() {
                    if c.has_data() {
                        let kind = RowKind::Chunk { bank: b.bank, index: i as u8, rom: *c == Chunk::Rom, nth };
                        rows.push(Row { kind, offset: pos, len: CHUNK_LEN });
                        pos += CHUNK_LEN;
                    }
                }
            }
            return Ok(Cart { bytes, format: Format::Dck, blocks, rows });
        }
        Err(fmt("not a cartridge".into()))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of row `idx`.
    pub fn data(&self, idx: usize) -> Option<&[u8]> {
        let r = self.rows.get(idx)?;
        self.bytes.get(r.offset..r.offset + r.len)
    }

    pub fn part(&self, idx: usize) -> Option<CartPart> {
        Some(CartPart { kind: self.rows.get(idx)?.kind, data: self.data(idx)?.to_vec() })
    }

    /// The short panel status: `IF2 cartridge`, `DCK, 3 banks`.
    pub fn label(&self) -> String {
        match self.format {
            Format::If2 => "IF2 cartridge".into(),
            Format::Dck => format!("DCK, {}", self.banks_text()),
        }
    }

    /// `3 banks`, or with a bank in more than one block `2 banks in 3 blocks`.
    fn banks_text(&self) -> String {
        let mut banks: Vec<u8> = self.blocks.iter().map(|b| b.bank.id()).collect();
        banks.sort_unstable();
        banks.dedup();
        let (n, blocks) = (banks.len(), self.blocks.len());
        match n == blocks {
            true => format!("{n} bank{}", plural(n)),
            false => format!("{n} bank{} in {blocks} blocks", plural(n)),
        }
    }

    /// The file as text (F3): what it is; a DCK also the map of its blocks.
    pub fn info_lines(&self) -> Vec<String> {
        let size = num(self.bytes.len() as u32);
        match self.format {
            Format::If2 => vec![
                format!("Interface 2 cartridge, {size} bytes, mapped at #0000"),
                "In place of the Spectrum ROM (#0000-#3FFF)".to_string(),
            ],
            Format::Dck => {
                let rows = self.rows.len();
                let mut out = vec![
                    format!(
                        "Timex cartridge (DCK), {size} bytes, {}, {rows} chunk{} with data",
                        self.banks_text(),
                        plural(rows)
                    ),
                    String::new(),
                ];
                let mut head = format!("{:<7}", "Bank");
                for i in 0..8u16 {
                    head += &format!("{:<9}", format!("#{:04X}", i * 0x2000));
                }
                out.push(head.trim_end().to_string());
                for b in &self.blocks {
                    let mut line = format!("{:<7}", b.bank.title());
                    for c in b.chunks {
                        line += &format!("{:<9}", c.text());
                    }
                    out.push(line.trim_end().to_string());
                }
                out.push(String::new());
                out.push("-: none, ram: RAM without data, ROM: ROM, RAM+data: RAM with data".to_string());
                out
            }
        }
    }

    /// Row `idx` as text (F3 on the row); `None` past the rows.
    pub fn row_lines(&self, idx: usize) -> Option<Vec<String>> {
        let r = self.rows.get(idx)?;
        Some(match r.kind {
            RowKind::Rom => self.info_lines(),
            RowKind::Chunk { bank, index, rom, nth } => {
                let a = r.kind.addr();
                let which = if nth == 0 { String::new() } else { format!(", block {nth} of this bank") };
                vec![
                    format!("Timex cartridge (DCK): {} bank (id {}){which}, chunk {index}", bank.title(), bank.id()),
                    format!(
                        "#{a:04X}-#{:04X}, {}, {} bytes at offset {}",
                        a as u32 + CHUNK_LEN as u32 - 1,
                        if rom { "ROM" } else { "RAM with data" },
                        num(r.len as u32),
                        num(r.offset as u32)
                    ),
                ]
            }
        })
    }
}
