//! ZX80 programs: `.o` files and their BASIC listing.
//!
//! A `.o` file is the ZX80 memory from 16384 to E_LINE − 1: the 40 system
//! variables (ERR_NR at 16384 … CH_ADD at 16422), the program lines from
//! 16424 up to VARS and the variables (ending with 0x80) up to E_LINE. The
//! display file lies after E_LINE and is not saved.
//!
//! A line is its number (2 bytes, big-endian), the text and NEWLINE (0x76);
//! a number inside the text is just its digits. Characters 0x00..0x3F (the
//! ROM's own set: the signs `- + * / = > <` come before the digits, not as
//! in the ZX81) and keywords 0xD3..0xFF come from the ZX80 4K ROM (character
//! generator at 0x0E00, keyword table at 0x00BB).

/// Address of the first byte of a `.o` file (ERR_NR).
pub const ORIGIN: u16 = 0x4000;
/// Address of the first program line.
pub const PROG: u16 = 0x4028;
/// Bytes of system variables.
pub const SYS_LEN: usize = 40;

const VARS: usize = 8;
const E_LINE: usize = 10;

/// The system variables of the ZX80: name, offset, length.
pub const SYSVARS: [(&str, usize, usize); 22] = [
    ("ERR_NR", 0, 1),
    ("FLAGS", 1, 1),
    ("PPC", 2, 2),
    ("P_PTR", 4, 2),
    ("E_PPC", 6, 2),
    ("VARS", 8, 2),
    ("E_LINE", 10, 2),
    ("D_FILE", 12, 2),
    ("DF_EA", 14, 2),
    ("DF_END", 16, 2),
    ("DF_SZ", 18, 1),
    ("S_TOP", 19, 2),
    ("X_PTR", 21, 2),
    ("OLDPPC", 23, 2),
    ("FLAGX", 25, 1),
    ("T_ADDR", 26, 2),
    ("SEED", 28, 2),
    ("FRAMES", 30, 2),
    ("DEST", 32, 2),
    ("RESULT", 34, 2),
    ("S_POSN", 36, 2),
    ("CH_ADD", 38, 2),
];

/// The system variables that place the parts of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sysvars {
    pub vars: u16,
    pub e_line: u16,
}

impl Sysvars {
    /// Bytes of the program lines.
    pub fn prog_len(&self) -> usize {
        (self.vars - PROG) as usize
    }

    /// Bytes from ERR_NR to E_LINE, what `SAVE` writes.
    pub fn saved_len(&self) -> usize {
        (self.e_line - ORIGIN) as usize
    }
}

fn word(p: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([p[at], p[at + 1]])
}

/// Whether `name` has a ZX80 program extension (`.o`, `.80`).
pub fn has_ext(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|e| matches!(e.to_string_lossy().to_ascii_lowercase().as_str(), "o" | "80"))
}

/// The system variables of `.o` contents `p`, when they are sane:
/// 0x4028 ≤ VARS < E_LINE and the data reaching E_LINE (more after it is
/// allowed).
pub fn sysvars(p: &[u8]) -> Option<Sysvars> {
    if p.len() < SYS_LEN {
        return None;
    }
    let sv = Sysvars { vars: word(p, VARS), e_line: word(p, E_LINE) };
    let ok = PROG <= sv.vars && sv.vars < sv.e_line && sv.saved_len() <= p.len();
    ok.then_some(sv)
}

/// A ZX80 program found in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The file contents.
    pub p: Vec<u8>,
    pub sv: Sysvars,
}

impl Program {
    /// `.o` contents in `data`, when sane (see [`sysvars`]).
    pub fn parse(data: &[u8]) -> Option<Program> {
        let sv = sysvars(data)?;
        Some(Program { p: data.to_vec(), sv })
    }

    /// The program lines (0x4028 up to VARS).
    pub fn prog(&self) -> &[u8] {
        &self.p[SYS_LEN..SYS_LEN + self.sv.prog_len()]
    }

    /// The variables (VARS up to E_LINE).
    pub fn variables(&self) -> &[u8] {
        &self.p[(self.sv.vars - ORIGIN) as usize..self.sv.saved_len()]
    }

    /// The header lines: sizes and addresses, then an empty line.
    pub fn header(&self) -> Vec<String> {
        let sv = self.sv;
        let extra = self.p.len() - sv.saved_len();
        let extra = if extra > 0 { format!(" (+{extra} after E_LINE)") } else { String::new() };
        vec![
            format!("ZX80 program: {} bytes{extra}, BASIC {} bytes", self.p.len(), sv.prog_len()),
            format!("VARS {:04X}  E_LINE {:04X}", sv.vars, sv.e_line),
            String::new(),
        ]
    }

    /// The header and the listing (what is left before VARS and is no line is
    /// noted at the end); the number of header lines.
    pub fn view_lines(&self) -> (Vec<String>, usize) {
        let mut out = self.header();
        let n = out.len();
        let prog = self.prog();
        let (l, pos) = lines_upto(prog);
        if l.is_empty() && pos == prog.len() {
            out.push("-- no program lines --".to_string());
        }
        out.extend(l);
        if pos < prog.len() {
            out.push(format!("-- {} bytes up to VARS are not BASIC lines --", prog.len() - pos));
        }
        (out, n)
    }
}

/// The last line of a listing whose data does not end at a line boundary.
pub const END_MARKER: &str = "-- end of program data --";

/// The program lines `prog` listed: the line number right-aligned to 4, a
/// space, the text up to the NEWLINE.
pub fn listing(prog: &[u8]) -> Vec<String> {
    let (mut out, pos) = lines_upto(prog);
    if pos < prog.len() {
        out.push(END_MARKER.to_string());
    }
    out
}

/// The lines of `prog` that [`listing`] shows, and where they end (a line
/// without its NEWLINE is not one).
fn lines_upto(prog: &[u8]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(h) = prog.get(pos..pos + 2) {
        let num = u16::from_be_bytes([h[0], h[1]]);
        let Some(len) = prog[pos + 2..].iter().position(|&b| b == 0x76) else { break };
        out.push(line_text(num, &prog[pos + 2..pos + 2 + len]));
        pos += 3 + len;
    }
    (out, pos)
}

/// Characters 0x00..0x3F.
const CHARS: [char; 64] = [
    ' ', '"', '▌', '▄', '▘', '▝', '▖', '▗', '▞', '▒', '▒', '▒', '£', '$', ':', '?', //
    '(', ')', '-', '+', '*', '/', '=', '>', '<', ';', ',', '.', '0', '1', '2', '3', //
    '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', //
    'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

/// Inverse graphics 0x80..0x8B: the complementary blocks.
const INVERSE_GRAPHICS: [char; 12] = ['█', '"', '▐', '▀', '▟', '▙', '▜', '▛', '▚', '▒', '▒', '▒'];

/// Keywords 0xD3..0xFF as the ROM's table has them (`·` is an entry the ROM
/// leaves unused, 0xD4 is a quote there).
const TOKENS: [&str; 45] = [
    "·", "\"", "THEN", "TO", ";", ",", ")", "(", "NOT", "-", "+", "*", "/", "AND", "OR", "**", //
    "=", ">", "<", "LIST", "RETURN", "CLS", "DIM", "SAVE", "FOR", "GO TO", "POKE", "INPUT", "RANDOMISE", "LET", "·", //
    "·", "NEXT", "PRINT", "·", "NEW", "RUN", "STOP", "CONTINUE", "IF", "GO SUB", "LOAD", "CLEAR", "REM", "·",
];

/// Shown for a code the ROM has no glyph or keyword for: 0x40..0x7F (the video
/// hardware executes those as instructions; 0x76 ends the line, 0x70..0x77 are
/// control keys) and 0xC0..0xD2. They occur in machine code behind REM. A real `?` is
/// character 0x0F, so it is not used for them.
const NO_GLYPH: char = '·';

/// The first keyword code.
const FIRST_TOKEN: u8 = 0xD3;

fn line_text(num: u16, text: &[u8]) -> String {
    let mut s = format!("{num:>4} ");
    for &b in text {
        match b {
            0x00..=0x3F => s.push(CHARS[b as usize]),
            0x80..=0x8B => s.push(INVERSE_GRAPHICS[(b - 0x80) as usize]),
            0x8C..=0xBF => s.push(CHARS[(b - 0x80) as usize]),
            FIRST_TOKEN..=0xFF => token(&mut s, b),
            _ => s.push(NO_GLYPH),
        }
    }
    s.truncate(s.trim_end().len());
    s
}

/// A keyword: THEN, TO, AND and OR get a space before them (unless there is
/// one), a keyword ending with a letter or `$` one after it.
fn token(s: &mut String, b: u8) {
    let t = TOKENS[(b - FIRST_TOKEN) as usize];
    if matches!(t, "THEN" | "TO" | "AND" | "OR") && !s.ends_with(' ') {
        s.push(' ');
    }
    s.push_str(t);
    if t.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '$') {
        s.push(' ');
    }
}
