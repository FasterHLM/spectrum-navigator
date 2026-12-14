//! BS-DOS files as TR-DOS/tape, MDOS and +3DOS files and back. A BS-DOS
//! file carries a tape header (type 0–3, name, two parameters), so a
//! program stays a program (autostart line, length without variables) and
//! code stays code (start) every way round.

use super::{bad, Bsdos, BsdosFile, Loc};
use crate::mdos::MdosFile;
use crate::plus3::{Plus3File, Plus3Header};
use crate::tap::basic_line;
use crate::zxfile::catalog_fields;
use crate::{Error, Result, ZxFile};

/// Largest body (with the BASIC tail) a TR-DOS file can hold (255 sectors).
const MAX_ZX_BODY: usize = 65280;
/// Second parameter of code saved by tape (`SAVE ... CODE`).
const CODE_PARAM2: u16 = 32768;
/// Attributes of an MDOS file made from a BS-DOS one (R, W, E, D).
const MDOS_ATTR: u8 = 0x0F;

fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

impl Bsdos {
    /// Item `idx` of `list(loc)` with its data; the name without padding.
    /// Errors on a folder, a deleted or damaged entry, a broken chain.
    pub fn load(&self, loc: Loc, idx: usize) -> Result<BsdosFile> {
        let es = self.list(loc)?;
        let e = es.get(idx).ok_or_else(|| bad("no such file"))?;
        let data = self.read(loc, idx)?;
        Ok(BsdosFile {
            typ: e.typ,
            name: trim(&e.name).to_vec(),
            param1: e.param1,
            param2: e.param2,
            has_header: e.has_header,
            data,
        })
    }
}

impl BsdosFile {
    /// The name, or `noname` for a headerless block (whose name is empty).
    fn shown_name(&self) -> Vec<u8> {
        let n = trim(&self.name);
        if n.is_empty() {
            b"noname".to_vec()
        } else {
            n.to_vec()
        }
    }

    /// As a TR-DOS/tape file: a program → `B` (start = the data length;
    /// length = param 2, the length without variables; line = param 1, the
    /// `0x80 0xAA line` tail), arrays
    /// → `D` (start = param 1), code → `C` (start = param 1), a headerless
    /// block → `C` at `hobeta_start_addr`. The name is the 10-byte name
    /// padded with spaces (TR-DOS keeps 8). `TooLarge` past 65280 bytes.
    pub fn to_zx(&self, hobeta_start_addr: u16) -> Result<ZxFile> {
        let (typ, start, line) = match (self.has_header, self.typ) {
            (false, _) => (b'C', hobeta_start_addr, None),
            (true, 0) => (b'B', self.param2, Some(self.param1)),
            (true, 1 | 2) => (b'D', self.param1, None),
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
        let mut name: Vec<u8> = self.shown_name().into_iter().take(10).collect();
        name.resize(10, b' ');
        let (start, length) = catalog_fields(typ, start, self.data.len());
        Ok(ZxFile { name, typ, start, length, sectors: sectors as u8, line, body })
    }

    /// From a TR-DOS/tape file, with the header `tap::file_blocks` writes:
    /// `B` → a program (param 1 = autostart line, 32768 for none; param 2 =
    /// length, the length without variables), anything else → code (param 1
    /// = start, param 2 = 32768). Data is the first `data_len` bytes.
    pub fn from_zx(f: &ZxFile) -> BsdosFile {
        let len = f.data().len();
        let (typ, param1, param2) =
            if f.typ == b'B' { (0, basic_line(f), f.prog_len() as u16) } else { (3, f.start, CODE_PARAM2) };
        BsdosFile { typ, name: trim(&f.name).to_vec(), param1, param2, has_header: true, data: f.body[..len].to_vec() }
    }

    /// As an MDOS file, whole (no size limit but MDOS's own): program →
    /// `P`, number array → `N`, character array → `C`, code → `B`, with both
    /// parameters as they are (they mean the same on MDOS); a headerless
    /// block → `B` at `hobeta_start_addr`.
    pub fn to_mdos(&self, hobeta_start_addr: u16) -> MdosFile {
        let (typ, param1, param2) = match (self.has_header, self.typ) {
            (false, _) => (b'B', hobeta_start_addr, CODE_PARAM2),
            (true, 0) => (b'P', self.param1, self.param2),
            (true, 1) => (b'N', self.param1, self.param2),
            (true, 2) => (b'C', self.param1, self.param2),
            _ => (b'B', self.param1, self.param2),
        };
        MdosFile { name: self.shown_name(), typ, param1, param2, attr: MDOS_ATTR, data: self.data.clone() }
    }

    /// From an MDOS file: `P` → program, `N` → number array, `C` →
    /// character array, any other type → code; parameters and data as they are.
    pub fn from_mdos(m: &MdosFile) -> BsdosFile {
        let typ = match m.typ {
            b'P' => 0,
            b'N' => 1,
            b'C' => 2,
            _ => 3,
        };
        BsdosFile {
            typ,
            name: trim(&m.name).to_vec(),
            param1: m.param1,
            param2: m.param2,
            has_header: true,
            data: m.data.clone(),
        }
    }

    /// As a +3 file, whole: the `PLUS3DOS` header takes the tape header as
    /// it is (a headerless block gets none). A name `NAME.EXT` (an extension
    /// of 1–3 characters) is split there; any other name gives its first 8
    /// characters and the TR-DOS type letter as the extension.
    pub fn to_plus3(&self) -> Plus3File {
        let shown = self.shown_name();
        let split = shown.iter().rposition(|&c| c == b'.').filter(|&i| i > 0 && (2..=4).contains(&(shown.len() - i)));
        let (base, ext): (&[u8], Vec<u8>) = match split {
            Some(i) => (&shown[..i], shown[i + 1..].to_vec()),
            None => {
                let letter = match (self.has_header, self.typ) {
                    (true, 0) => b'B',
                    (true, 1 | 2) => b'D',
                    _ => b'C',
                };
                (&shown[..], vec![letter])
            }
        };
        let mut name = [b' '; 8];
        for (d, &c) in name.iter_mut().zip(base) {
            *d = c;
        }
        let mut e = [b' '; 3];
        for (d, &c) in e.iter_mut().zip(&ext) {
            *d = c;
        }
        let header = self.has_header.then(|| Plus3Header {
            typ: self.typ.min(3),
            length: self.data.len().min(u16::MAX as usize) as u16,
            param1: self.param1,
            param2: self.param2,
        });
        Plus3File { name, ext: e, user: 0, header, data: self.data.clone() }
    }

    /// From a +3 file: the header as the tape header; a file without one
    /// becomes code at `hobeta_start_addr`. The name is `NAME.EXT` (no dot
    /// without an extension), cut to 10 characters when saved.
    pub fn from_plus3(p: &Plus3File, hobeta_start_addr: u16) -> BsdosFile {
        let mut name = trim(&p.name).to_vec();
        let ext = trim(&p.ext);
        if !ext.is_empty() {
            name.push(b'.');
            name.extend_from_slice(ext);
        }
        let (typ, param1, param2) = match p.header {
            Some(h) => (h.typ.min(3), h.param1, h.param2),
            None => (3, hobeta_start_addr, CODE_PARAM2),
        };
        BsdosFile { typ, name, param1, param2, has_header: true, data: p.data.clone() }
    }
}
