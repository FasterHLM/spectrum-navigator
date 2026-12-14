//! Builder of test zip archives, byte by byte, with knobs for the odd cases readers meet.
//!
//! ```ignore
//! let bytes = ZipGen::new()
//!     .add(ZEntry::stored(b"a.trd", data))
//!     .add(ZEntry::deflate(b"games/b.scl", other).descriptor())
//!     .comment(b"hi")
//!     .build();
//! ```
#![allow(dead_code)]

use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::Compression;

/// Raw deflate (no zlib header) of `data`.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = DeflateEncoder::new(Vec::new(), Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

pub fn crc(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}

#[derive(Clone, Debug)]
pub struct ZEntry {
    /// Name bytes exactly as stored.
    pub name: Vec<u8>,
    /// Uncompressed content (used for CRC and declared size unless overridden).
    pub data: Vec<u8>,
    pub method: u16,
    pub flags: u16,
    /// Write sizes/CRC in a data descriptor after the data (sets flag bit 3).
    pub descriptor: bool,
    /// Extra field bytes for both headers (after the zip64 block, if any).
    pub extra: Vec<u8>,
    /// Stored bytes instead of the ones derived from `data` and `method`.
    pub raw: Option<Vec<u8>>,
    pub crc: Option<u32>,
    /// Declared uncompressed size instead of `data.len()`.
    pub size: Option<u64>,
    pub time: u16,
    pub date: u16,
}

impl ZEntry {
    pub fn stored(name: &[u8], data: &[u8]) -> Self {
        ZEntry {
            name: name.to_vec(),
            data: data.to_vec(),
            method: 0,
            flags: 0,
            descriptor: false,
            extra: Vec::new(),
            raw: None,
            crc: None,
            size: None,
            time: 0x6000,
            date: 0x5A21,
        }
    }

    pub fn deflate(name: &[u8], data: &[u8]) -> Self {
        ZEntry { method: 8, ..Self::stored(name, data) }
    }

    /// Directory entry (`name` should end with `/`).
    pub fn dir(name: &[u8]) -> Self {
        Self::stored(name, b"")
    }

    pub fn flags(mut self, flags: u16) -> Self {
        self.flags = flags;
        self
    }

    /// Set flag bit 11 (UTF-8 name).
    pub fn utf8(mut self) -> Self {
        self.flags |= 0x0800;
        self
    }

    pub fn descriptor(mut self) -> Self {
        self.descriptor = true;
        self
    }

    pub fn extra(mut self, extra: &[u8]) -> Self {
        self.extra = extra.to_vec();
        self
    }

    /// Store these bytes under `method` as-is (no compression by the builder).
    pub fn raw(mut self, method: u16, bytes: &[u8]) -> Self {
        self.method = method;
        self.raw = Some(bytes.to_vec());
        self
    }

    pub fn crc(mut self, crc: u32) -> Self {
        self.crc = Some(crc);
        self
    }

    pub fn size(mut self, size: u64) -> Self {
        self.size = Some(size);
        self
    }

    pub fn time(mut self, time: u16, date: u16) -> Self {
        self.time = time;
        self.date = date;
        self
    }

    fn stored_bytes(&self) -> Vec<u8> {
        match (&self.raw, self.method) {
            (Some(r), _) => r.clone(),
            (None, 8) => deflate(&self.data),
            (None, _) => self.data.clone(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ZipGen {
    pub entries: Vec<ZEntry>,
    pub comment: Vec<u8>,
    /// Bytes before the archive (offsets in the archive do not count them, as with `cat sfx a.zip`).
    pub prefix: Vec<u8>,
    /// The stored offsets count `prefix` (as after `zip -A` or with a WinZip self-extractor).
    pub prefix_counted: bool,
    /// Write zip64 extras, the zip64 end record and locator, and 0xFFFF.. markers.
    pub zip64: bool,
}

impl ZipGen {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(mut self, e: ZEntry) -> Self {
        self.entries.push(e);
        self
    }

    pub fn comment(mut self, c: &[u8]) -> Self {
        self.comment = c.to_vec();
        self
    }

    pub fn prefix(mut self, p: &[u8]) -> Self {
        self.prefix = p.to_vec();
        self
    }

    /// Bytes before the archive that its stored offsets count.
    pub fn adjusted_prefix(mut self, p: &[u8]) -> Self {
        self.prefix = p.to_vec();
        self.prefix_counted = true;
        self
    }

    pub fn zip64(mut self) -> Self {
        self.zip64 = true;
        self
    }

    pub fn build(&self) -> Vec<u8> {
        let z64 = self.zip64;
        // Added to every stored offset.
        let base = if self.prefix_counted { self.prefix.len() as u64 } else { 0 };
        let mut out = Vec::new(); // archive without prefix
        let mut cd = Vec::new();
        for e in &self.entries {
            let body = e.stored_bytes();
            let crc = e.crc.unwrap_or_else(|| crc(&e.data));
            let size = e.size.unwrap_or(e.data.len() as u64);
            let comp = body.len() as u64;
            let flags = e.flags | if e.descriptor { 0x0008 } else { 0 };
            let need: u16 = if z64 { 45 } else { 20 };
            let offset = base + out.len() as u64;

            // Local header.
            let mut lextra = Vec::new();
            if z64 {
                lextra.extend_from_slice(&1u16.to_le_bytes());
                lextra.extend_from_slice(&16u16.to_le_bytes());
                let (s, c) = if e.descriptor { (0, 0) } else { (size, comp) };
                lextra.extend_from_slice(&s.to_le_bytes());
                lextra.extend_from_slice(&c.to_le_bytes());
            }
            lextra.extend_from_slice(&e.extra);
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&need.to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&e.method.to_le_bytes());
            out.extend_from_slice(&e.time.to_le_bytes());
            out.extend_from_slice(&e.date.to_le_bytes());
            let (lcrc, lc, ls) = if e.descriptor {
                (0, 0, 0)
            } else if z64 {
                (crc, 0xFFFF_FFFF, 0xFFFF_FFFF)
            } else {
                (crc, comp as u32, size as u32)
            };
            out.extend_from_slice(&lcrc.to_le_bytes());
            out.extend_from_slice(&lc.to_le_bytes());
            out.extend_from_slice(&ls.to_le_bytes());
            out.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&(lextra.len() as u16).to_le_bytes());
            out.extend_from_slice(&e.name);
            out.extend_from_slice(&lextra);
            out.extend_from_slice(&body);
            if e.descriptor {
                out.extend_from_slice(b"PK\x07\x08");
                out.extend_from_slice(&crc.to_le_bytes());
                if z64 {
                    out.extend_from_slice(&comp.to_le_bytes());
                    out.extend_from_slice(&size.to_le_bytes());
                } else {
                    out.extend_from_slice(&(comp as u32).to_le_bytes());
                    out.extend_from_slice(&(size as u32).to_le_bytes());
                }
            }

            // Central record.
            let mut cextra = Vec::new();
            if z64 {
                cextra.extend_from_slice(&1u16.to_le_bytes());
                cextra.extend_from_slice(&24u16.to_le_bytes());
                cextra.extend_from_slice(&size.to_le_bytes());
                cextra.extend_from_slice(&comp.to_le_bytes());
                cextra.extend_from_slice(&offset.to_le_bytes());
            }
            cextra.extend_from_slice(&e.extra);
            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&need.to_le_bytes()); // made by: MS-DOS
            cd.extend_from_slice(&need.to_le_bytes());
            cd.extend_from_slice(&flags.to_le_bytes());
            cd.extend_from_slice(&e.method.to_le_bytes());
            cd.extend_from_slice(&e.time.to_le_bytes());
            cd.extend_from_slice(&e.date.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            let (cc, cs, co) = if z64 {
                (0xFFFF_FFFFu32, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32)
            } else {
                (comp as u32, size as u32, offset as u32)
            };
            cd.extend_from_slice(&cc.to_le_bytes());
            cd.extend_from_slice(&cs.to_le_bytes());
            cd.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&(cextra.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes()); // comment
            cd.extend_from_slice(&0u16.to_le_bytes()); // disk
            cd.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            let ext: u32 = if e.name.ends_with(b"/") { 0x10 } else { 0x20 };
            cd.extend_from_slice(&ext.to_le_bytes());
            cd.extend_from_slice(&co.to_le_bytes());
            cd.extend_from_slice(&e.name);
            cd.extend_from_slice(&cextra);
        }

        let cd_offset = base + out.len() as u64;
        let cd_size = cd.len() as u64;
        let n = self.entries.len() as u64;
        out.extend_from_slice(&cd);
        if z64 {
            let rec = base + out.len() as u64;
            out.extend_from_slice(b"PK\x06\x06");
            out.extend_from_slice(&44u64.to_le_bytes());
            out.extend_from_slice(&45u16.to_le_bytes());
            out.extend_from_slice(&45u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&cd_size.to_le_bytes());
            out.extend_from_slice(&cd_offset.to_le_bytes());
            out.extend_from_slice(b"PK\x06\x07");
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&rec.to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes());
        }
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        let (n16, cs32, co32) = if z64 {
            (0xFFFFu16, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32)
        } else {
            (n as u16, cd_size as u32, cd_offset as u32)
        };
        out.extend_from_slice(&n16.to_le_bytes());
        out.extend_from_slice(&n16.to_le_bytes());
        out.extend_from_slice(&cs32.to_le_bytes());
        out.extend_from_slice(&co32.to_le_bytes());
        out.extend_from_slice(&(self.comment.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.comment);

        let mut all = self.prefix.clone();
        all.extend_from_slice(&out);
        all
    }

    /// Build and write to `path`.
    pub fn write(&self, path: &std::path::Path) {
        std::fs::write(path, self.build()).unwrap();
    }
}
