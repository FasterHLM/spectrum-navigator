//! MDOS files as TR-DOS/tape files and back.

use super::write::trim;
use super::{bad, Mdos, MdosFile};
use crate::tap::basic_line;
use crate::zxfile::catalog_fields;
use crate::{Error, Result, ZxFile};

/// Largest body (with the BASIC tail) a TR-DOS file can hold (255 sectors).
const MAX_ZX_BODY: usize = 65280;

impl Mdos {
    /// Entry `idx` with its data; the name without its zero padding.
    pub fn load(&self, idx: usize) -> Result<MdosFile> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        let data = self.read(idx)?;
        Ok(MdosFile {
            name: trim(&e.name).to_vec(),
            typ: e.typ,
            param1: e.param1,
            param2: e.param2,
            attr: e.attr,
            data,
        })
    }
}

impl MdosFile {
    /// As a TR-DOS/tape file: `P` → `B` (start = the data length, length =
    /// param2, line = param1, `0x80 0xAA line` tail), `N`/`C` arrays → `D`
    /// (start = param1), the rest → `C` (start = param1). The name is the
    /// 10-byte name padded with spaces (TR-DOS keeps the first 8). `TooLarge`
    /// past 65280 bytes.
    pub fn to_zx(&self) -> Result<ZxFile> {
        let (typ, start, line) = match self.typ {
            b'P' => (b'B', self.param2, Some(self.param1)),
            b'N' | b'C' => (b'D', self.param1, None),
            _ => (b'C', self.param1, None),
        };
        let mut body = self.data.clone();
        if let Some(l) = line {
            body.extend_from_slice(&[0x80, 0xAA]);
            body.extend_from_slice(&l.to_le_bytes());
        }
        if body.len() > MAX_ZX_BODY {
            return Err(Error::TooLarge);
        }
        let sectors = body.len().div_ceil(256);
        body.resize(sectors * 256, 0);
        let mut name: Vec<u8> = trim(&self.name).iter().take(10).map(|&c| if c == 0 { b' ' } else { c }).collect();
        name.resize(10, b' ');
        let (start, length) = catalog_fields(typ, start, self.data.len());
        Ok(ZxFile { name, typ, start, length, sectors: sectors as u8, line, body })
    }

    /// From a TR-DOS/tape file: `B` → `P` (param1 = autostart line, 32768
    /// for none; param2 = length, the program length without variables),
    /// others → `B` (param1 = start, param2 = 32768). Data is the first
    /// `data_len` bytes of the body; the name loses its space padding.
    pub fn from_zx(f: &ZxFile) -> MdosFile {
        let len = f.data().len();
        let (typ, param1, param2) =
            if f.typ == b'B' { (b'P', basic_line(f), f.prog_len() as u16) } else { (b'B', f.start, 0x8000) };
        MdosFile {
            name: trim(&f.name).to_vec(),
            typ,
            param1,
            param2,
            attr: super::write::DEFAULT_ATTR,
            data: f.body[..len].to_vec(),
        }
    }
}
