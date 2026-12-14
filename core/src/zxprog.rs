//! ZX81 `.p` (and `.z81`) and ZX80 `.o` programs as read-only images.
//!
//! Rows: `system variables`, `program` (the BASIC), for the ZX81 also
//! `display` (the saved screen), then `variables`. A row copies to the PC
//! (`sysvars.bin`, `program.bin`, `display.bin`, `variables.bin`); into a
//! Spectrum image the `program` row goes as the whole program, a CODE file at
//! 16393 (ZX81) or 16384 (ZX80), the others as CODE at their own address.
//! Formats: see [`crate::zx81`] and [`crate::zx80`].

use crate::{zx80, zx81, Error, Result};

/// A ZX81 sysvars table: name, offset from 16393, length (ZX81 manual, chapter 27).
const SYSVARS81: [(&str, usize, usize); 31] = [
    ("VERSN", 0, 1),
    ("E_PPC", 1, 2),
    ("D_FILE", 3, 2),
    ("DF_CC", 5, 2),
    ("VARS", 7, 2),
    ("DEST", 9, 2),
    ("E_LINE", 11, 2),
    ("CH_ADD", 13, 2),
    ("X_PTR", 15, 2),
    ("STKBOT", 17, 2),
    ("STKEND", 19, 2),
    ("BERG", 21, 1),
    ("MEM", 22, 2),
    ("DF_SZ", 25, 1),
    ("S_TOP", 26, 2),
    ("LAST_K", 28, 2),
    ("DB_ST", 30, 1),
    ("MARGIN", 31, 1),
    ("NXTLIN", 32, 2),
    ("OLDPPC", 34, 2),
    ("FLAGX", 36, 1),
    ("STRLEN", 37, 2),
    ("T_ADDR", 39, 2),
    ("SEED", 41, 2),
    ("FRAMES", 43, 2),
    ("COORDS", 45, 2),
    ("PR_CC", 47, 1),
    ("S_POSN", 48, 2),
    ("CDFLAG", 50, 1),
    ("PRBUFF", 51, 33),
    ("MEMBOT", 84, 30),
];

/// Bytes of ZX81 system variables saved (16393 … 16508).
pub const SYS_LEN81: usize = (zx81::PROG - zx81::ORIGIN) as usize;

/// Extensions of the files [`Prog::parse`] reads.
pub fn is_prog(_head: &[u8], ext_hint: &str) -> bool {
    ["p", "81", "z81", "o", "80"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e))
}

/// Which computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    Zx80,
    Zx81,
}

impl Machine {
    pub fn name(self) -> &'static str {
        match self {
            Machine::Zx80 => "ZX80",
            Machine::Zx81 => "ZX81",
        }
    }

    /// Where the saved memory starts.
    pub fn origin(self) -> u16 {
        match self {
            Machine::Zx80 => zx80::ORIGIN,
            Machine::Zx81 => zx81::ORIGIN,
        }
    }
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Sysvars,
    Program,
    Display,
    Variables,
    /// A ZX81 file whose system variables are not the usual ones (a 1K game keeping code there): all after them.
    Memory,
}

impl RowKind {
    pub fn file_name(self) -> &'static str {
        match self {
            RowKind::Sysvars => "sysvars.bin",
            RowKind::Program => "program.bin",
            RowKind::Display => "display.bin",
            RowKind::Variables => "variables.bin",
            RowKind::Memory => "memory.bin",
        }
    }

    fn zx_name(self) -> Vec<u8> {
        match self {
            RowKind::Sysvars => b"sysvars ".to_vec(),
            RowKind::Program => b"program ".to_vec(),
            RowKind::Display => b"display ".to_vec(),
            RowKind::Variables => b"variable".to_vec(),
            RowKind::Memory => b"memory  ".to_vec(),
        }
    }
}

/// A row: what it is, the panel name, its address and length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub name: String,
    pub addr: u16,
    pub len: usize,
}

/// A row on its way out of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgPart {
    pub kind: RowKind,
    pub name: String,
    pub file_name: String,
    /// The bytes of the row.
    pub data: Vec<u8>,
    /// Where a Spectrum CODE file made of it starts, and its bytes (the
    /// `program` row: the whole program).
    pub zx_start: u16,
    pub zx_data: Vec<u8>,
}

impl ProgPart {
    pub fn display_name(&self) -> String {
        self.name.clone()
    }

    /// A Spectrum CODE file (`TooLarge` past 65280 bytes).
    pub fn to_zx(&self) -> Result<crate::ZxFile> {
        if self.zx_data.len() > 255 * 256 {
            return Err(Error::TooLarge);
        }
        let sectors = self.zx_data.len().div_ceil(256);
        let mut body = self.zx_data.clone();
        body.resize(sectors * 256, 0);
        Ok(crate::ZxFile {
            name: self.kind.zx_name(),
            typ: b'C',
            start: self.zx_start,
            length: self.zx_data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Inner {
    P80(zx80::Program),
    P81(zx81::Program),
    /// A ZX81 file with E_LINE at its end and other system variables out of the ordinary.
    Raw81(Vec<u8>),
}

/// A ZX80 or ZX81 program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prog {
    pub machine: Machine,
    pub rows: Vec<Row>,
    inner: Inner,
    file_len: usize,
    bytes: Vec<u8>,
}

/// A ZX81 file that is no program by its system variables but has E_LINE (offset 11) at its end,
/// as a program saved by the ROM does: code kept in the variables (1K games).
fn raw81(b: &[u8]) -> Option<Inner> {
    let e_line = u16::from_le_bytes([*b.get(11)?, *b.get(12)?]);
    (b.len() > SYS_LEN81 && e_line >= zx81::PROG && usize::from(e_line - zx81::ORIGIN) == b.len()).then(|| Inner::Raw81(b.to_vec()))
}

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

impl Prog {
    /// The program in `bytes`, by the extension first (`o`, `80`: ZX80; `p`,
    /// `81`, `z81`: ZX81), the other computer's form when that does not fit.
    pub fn parse(bytes: Vec<u8>, ext_hint: &str) -> Result<Prog> {
        let p80 = || zx80::Program::parse(&bytes).map(Inner::P80);
        let p81 = || zx81::Program::parse(&bytes).map(Inner::P81);
        let zx80_first = ["o", "80"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e));
        let inner = match zx80_first {
            true => p80().or_else(p81),
            false => p81().or_else(p80),
        }
        .or_else(|| raw81(&bytes))
        .ok_or_else(|| fmt("not a ZX81 .p or ZX80 .o program (the system variables do not fit)"))?;
        let file_len = bytes.len();
        let (machine, rows) = match &inner {
            Inner::Raw81(m) => {
                let row = |kind, name: &str, addr: u16, len: usize| Row { kind, name: name.into(), addr, len };
                (
                    Machine::Zx81,
                    vec![
                        row(RowKind::Sysvars, "system variables", zx81::ORIGIN, SYS_LEN81),
                        row(RowKind::Memory, "memory", zx81::PROG, m.len() - SYS_LEN81),
                    ],
                )
            }
            Inner::P81(p) => {
                let sv = p.sv;
                let row = |kind, name: &str, addr: u16, len: usize| Row { kind, name: name.into(), addr, len };
                (
                    Machine::Zx81,
                    vec![
                        row(RowKind::Sysvars, "system variables", zx81::ORIGIN, SYS_LEN81),
                        row(RowKind::Program, "program", zx81::PROG, sv.prog_len()),
                        row(RowKind::Display, "display", sv.d_file, (sv.vars - sv.d_file) as usize),
                        row(RowKind::Variables, "variables", sv.vars, (sv.e_line - sv.vars) as usize),
                    ],
                )
            }
            Inner::P80(p) => {
                let sv = p.sv;
                let row = |kind, name: &str, addr: u16, len: usize| Row { kind, name: name.into(), addr, len };
                (
                    Machine::Zx80,
                    vec![
                        row(RowKind::Sysvars, "system variables", zx80::ORIGIN, zx80::SYS_LEN),
                        row(RowKind::Program, "program", zx80::PROG, sv.prog_len()),
                        row(RowKind::Variables, "variables", sv.vars, (sv.e_line - sv.vars) as usize),
                    ],
                )
            }
        };
        Ok(Prog { machine, rows, inner, file_len, bytes })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The saved memory: the `.p` / `.o` contents up to E_LINE.
    pub fn mem(&self) -> &[u8] {
        match &self.inner {
            Inner::P81(p) => &p.p[..p.sv.saved_len()],
            Inner::P80(p) => &p.p[..p.sv.saved_len()],
            Inner::Raw81(m) => m,
        }
    }

    /// The program lines.
    pub fn prog(&self) -> &[u8] {
        match &self.inner {
            Inner::P81(p) => p.prog(),
            Inner::P80(p) => p.prog(),
            Inner::Raw81(m) => &m[SYS_LEN81..],
        }
    }

    /// The line a ZX81 program runs on load.
    pub fn autostart(&self) -> Option<u16> {
        match &self.inner {
            Inner::P81(p) => p.autostart(),
            Inner::P80(_) | Inner::Raw81(_) => None,
        }
    }

    /// The bytes of row `idx`.
    pub fn data(&self, idx: usize) -> Option<Vec<u8>> {
        let r = self.rows.get(idx)?;
        let from = match r.kind {
            RowKind::Sysvars => 0,
            _ => (r.addr - self.machine.origin()) as usize,
        };
        Some(self.mem().get(from..from + r.len)?.to_vec())
    }

    pub fn part(&self, idx: usize) -> Option<ProgPart> {
        let r = self.rows.get(idx)?;
        let data = self.data(idx)?;
        let (zx_start, zx_data) = match r.kind {
            RowKind::Program => (self.machine.origin(), self.mem().to_vec()),
            _ => (r.addr, data.clone()),
        };
        Some(ProgPart { kind: r.kind, name: r.name.clone(), file_name: r.kind.file_name().into(), data, zx_start, zx_data })
    }

    /// The summary, without `read-only`: `ZX81 program, 1,234 bytes: BASIC
    /// 300, display 793, variables 20, autostart line 10`.
    pub fn label(&self) -> String {
        if let Inner::Raw81(m) = &self.inner {
            return format!("ZX81 program, {} bytes: non-standard system variables", crate::tap::num(m.len() as u32));
        }
        let n = |k: RowKind| self.rows.iter().find(|r| r.kind == k).map_or(0, |r| r.len);
        let bytes = crate::tap::num(self.file_len as u32);
        let mut s = format!("{} program, {bytes} bytes: BASIC {}", self.machine.name(), crate::tap::num(n(RowKind::Program) as u32));
        if self.machine == Machine::Zx81 {
            s += &format!(", display {}", crate::tap::num(n(RowKind::Display) as u32));
        }
        s += &format!(", variables {}", crate::tap::num(n(RowKind::Variables) as u32));
        if let Some(l) = self.autostart() {
            s += &format!(", autostart line {l}");
        }
        s
    }

    /// The info page: the summary and the notes.
    pub fn header_lines(&self) -> Vec<String> {
        let mut out = vec![format!("{}, read-only", self.label())];
        if let Inner::P81(p) = &self.inner {
            if p.snapshot {
                out.push("From an EightyOne .z81 snapshot".to_string());
            }
        }
        out
    }

    /// The text of row `idx` (F3): the sysvars table, the display lines; the
    /// listing of `program` is the viewer's own.
    pub fn row_lines(&self, idx: usize) -> Option<Vec<String>> {
        let r = self.rows.get(idx)?;
        let data = self.data(idx)?;
        match (r.kind, &self.inner) {
            (RowKind::Sysvars, Inner::P81(_) | Inner::Raw81(_)) => Some(sysvar_lines("ZX81", zx81::ORIGIN, &data, &SYSVARS81)),
            (RowKind::Sysvars, Inner::P80(_)) => Some(sysvar_lines("ZX80", zx80::ORIGIN, &data, &zx80::SYSVARS)),
            (RowKind::Display, _) => Some(zx81::display_lines(&data)),
            _ => None,
        }
    }
}

/// A table of the system variables in `data` (which starts at `origin`):
/// name, address, value in hex and decimal.
fn sysvar_lines(machine: &str, origin: u16, data: &[u8], table: &[(&str, usize, usize)]) -> Vec<String> {
    let mut out = vec![
        format!("{machine} system variables, {} bytes from {origin} (#{origin:04X})", data.len()),
        String::new(),
        format!("{:<7} {:>5} {:>5}  {}", "Name", "Addr", "Hex", "Value"),
    ];
    for &(name, off, len) in table {
        let Some(v) = data.get(off..off + len) else { continue };
        let addr = origin as usize + off;
        let value = match len {
            1 => format!("#{:02X}  {}", v[0], v[0]),
            2 => {
                let w = u16::from_le_bytes([v[0], v[1]]);
                format!("#{w:04X}  {w}")
            }
            n => format!("{n} bytes"),
        };
        out.push(format!("{name:<7} {addr:>5} #{addr:04X}  {value}"));
    }
    out
}
