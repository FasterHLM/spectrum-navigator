//! ZX81 programs: `.p` files (and the `.p` held in an EightyOne `.z81`
//! snapshot) and their BASIC listing.
//!
//! A `.p` file is the ZX81 memory from VERSN (0x4009) to E_LINE − 1: the
//! system variables, the program from 0x407D up to D_FILE, the display file
//! and the variables. Characters and keywords are the ZX81's own (ZX81 manual,
//! appendix A "The character set"; ZX81 ROM token table at 0x0111).

/// Address of the first byte of a `.p` file (VERSN).
pub const ORIGIN: u16 = 0x4009;
/// Address of the first program line.
pub const PROG: u16 = 0x407D;

const D_FILE: usize = 0x400C - ORIGIN as usize;
const VARS: usize = 0x4010 - ORIGIN as usize;
const E_LINE: usize = 0x4014 - ORIGIN as usize;
const NXTLIN: usize = 0x4029 - ORIGIN as usize;

/// The system variables that place the parts of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sysvars {
    pub d_file: u16,
    pub vars: u16,
    pub e_line: u16,
    /// The next line to run (where a program saved by itself goes on after LOAD).
    pub nxtlin: u16,
}

impl Sysvars {
    /// Bytes of the program lines.
    pub fn prog_len(&self) -> usize {
        (self.d_file - PROG) as usize
    }

    /// Bytes from VERSN to E_LINE, what `SAVE` writes.
    pub fn saved_len(&self) -> usize {
        (self.e_line - ORIGIN) as usize
    }
}

fn word(p: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([p[at], p[at + 1]])
}

/// The system variables of `.p` contents `p`, when they are sane:
/// 0x407D ≤ D_FILE < VARS < E_LINE, the data reaching E_LINE (more after it
/// is allowed). VERSN and the byte at D_FILE are not checked: games poke
/// them.
pub fn sysvars(p: &[u8]) -> Option<Sysvars> {
    if p.len() <= PROG as usize - ORIGIN as usize {
        return None;
    }
    let sv = Sysvars { d_file: word(p, D_FILE), vars: word(p, VARS), e_line: word(p, E_LINE), nxtlin: word(p, NXTLIN) };
    let ok = PROG <= sv.d_file && sv.d_file < sv.vars && sv.vars < sv.e_line && sv.saved_len() <= p.len();
    ok.then_some(sv)
}

/// Whether `name` has a ZX81 program extension (`.p`, `.z81`).
pub fn has_ext(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|e| matches!(e.to_string_lossy().to_ascii_lowercase().as_str(), "p" | "z81"))
}

/// The `.p` contents of an EightyOne `.z81` snapshot: a text file whose
/// `[MEMORY]` section has `MEMRANGE start end` followed by the bytes in hex,
/// `*NNNN VV` being NNNN (hex) copies of VV. `None` when it is not one or
/// the memory does not hold 0x4009 up to E_LINE.
pub fn from_z81(data: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(data).ok()?;
    if !text.trim_start().starts_with('[') {
        return None;
    }
    let mem = text.split("[MEMORY]").nth(1)?;
    let mut start: Option<usize> = None;
    let mut bytes = Vec::new();
    'lines: for line in mem.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            break;
        }
        let mut w = line.split_ascii_whitespace();
        while let Some(t) = w.next() {
            if t == "MEMRANGE" {
                if start.is_some() {
                    break 'lines; // one range is enough: the first holds 0x4009
                }
                start = Some(usize::from_str_radix(w.next()?, 16).ok()?);
                continue 'lines;
            }
            if start.is_none() {
                continue 'lines; // RAM_PACK 16k and the like
            }
            if let Some(n) = t.strip_prefix('*') {
                let n = usize::from_str_radix(n, 16).ok()?;
                let v = u8::from_str_radix(w.next()?, 16).ok()?;
                if n > 0x10000usize.saturating_sub(bytes.len()) {
                    return None;
                }
                bytes.resize(bytes.len() + n, v);
            } else if t.len() == 2 {
                bytes.push(u8::from_str_radix(t, 16).ok()?);
            } else {
                continue 'lines;
            }
            if bytes.len() > 0x10000 {
                return None;
            }
        }
    }
    let from = (ORIGIN as usize).checked_sub(start?)?;
    let p = bytes.get(from..)?;
    let sv = sysvars(p)?;
    Some(p[..sv.saved_len()].to_vec())
}

/// A ZX81 program found in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The `.p` contents (for a `.z81`, taken out of the snapshot).
    pub p: Vec<u8>,
    /// Length of the file it came from.
    pub file_len: usize,
    /// Came from an EightyOne `.z81` snapshot.
    pub snapshot: bool,
    pub sv: Sysvars,
}

impl Program {
    /// `.p` contents or a `.z81` snapshot in `data`, when sane (see [`sysvars`]).
    pub fn parse(data: &[u8]) -> Option<Program> {
        let (p, snapshot) = match sysvars(data) {
            Some(_) => (data.to_vec(), false),
            None => (from_z81(data)?, true),
        };
        let sv = sysvars(&p)?;
        Some(Program { p, file_len: data.len(), snapshot, sv })
    }

    /// The program lines (0x407D up to D_FILE).
    pub fn prog(&self) -> &[u8] {
        let from = (PROG - ORIGIN) as usize;
        &self.p[from..from + self.sv.prog_len()]
    }

    /// The line the program goes on with after LOAD: a `.p` saved by a
    /// `SAVE` in the program keeps NXTLIN at the line after it. Only when
    /// NXTLIN is the start of one of the lines, and never for a snapshot (it
    /// goes on from where the CPU was).
    pub fn autostart(&self) -> Option<u16> {
        if self.snapshot {
            return None;
        }
        let target = self.sv.nxtlin.checked_sub(PROG)? as usize;
        let prog = self.prog();
        let mut pos = 0;
        while let Some(h) = prog.get(pos..pos + 4) {
            if h[0] >= 0x40 {
                return None;
            }
            if pos == target {
                return Some(u16::from_be_bytes([h[0], h[1]]));
            }
            pos += 4 + u16::from_le_bytes([h[2], h[3]]) as usize;
        }
        None
    }

    /// The header lines: sizes and addresses, then an empty line.
    pub fn header(&self) -> Vec<String> {
        let sv = self.sv;
        let first = match self.snapshot {
            true => format!(
                "ZX81 snapshot (.z81): {} bytes; program {} bytes, BASIC {} bytes",
                self.file_len,
                self.p.len(),
                sv.prog_len()
            ),
            false => {
                let extra = self.file_len - sv.saved_len();
                let extra = if extra > 0 { format!(" (+{extra} after E_LINE)") } else { String::new() };
                format!("ZX81 program: {} bytes{extra}, BASIC {} bytes", self.file_len, sv.prog_len())
            }
        };
        let mut second = format!("D_FILE {:04X}  VARS {:04X}  E_LINE {:04X}", sv.d_file, sv.vars, sv.e_line);
        if let Some(n) = self.autostart() {
            second.push_str(&format!("  runs on load at line {n}"));
        }
        vec![first, second, String::new()]
    }

    /// The header and the listing (bytes left before D_FILE that are no lines,
    /// often machine code, noted at the end); the number of header lines.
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
            out.push(format!("-- {} bytes up to D_FILE are not BASIC lines --", prog.len() - pos));
        }
        (out, n)
    }
}

/// The last line of a listing whose data does not end at a line boundary.
pub const END_MARKER: &str = "-- end of program data --";

/// The program lines `prog` listed: the line number right-aligned to 4, a
/// space, the text. A line is its number (2 bytes, big-endian), its length
/// (2 bytes, little-endian) and the text ending with 0x76 (NEWLINE). As in the
/// ROM's LIST, a hidden number (0x7E and 5 bytes) is not shown, the text ends
/// at the first 0x76, a number byte of 0x40 or more ends the program.
pub fn listing(prog: &[u8]) -> Vec<String> {
    let (mut out, pos) = lines_upto(prog);
    if pos < prog.len() {
        out.push(END_MARKER.to_string());
    }
    out
}

/// The lines of `prog` that [`listing`] shows, and where they end.
fn lines_upto(prog: &[u8]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < prog.len() {
        let Some(h) = prog.get(pos..pos + 4).filter(|h| h[0] < 0x40) else { break };
        let num = u16::from_be_bytes([h[0], h[1]]);
        let len = u16::from_le_bytes([h[2], h[3]]) as usize;
        let Some(text) = prog.get(pos + 4..pos + 4 + len) else { break };
        out.push(line_text(num, text));
        pos += 4 + len;
    }
    (out, pos)
}

/// Characters 0x00..0x3F; 0x80..0xBF are the same in inverse video.
const CHARS: [char; 64] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▒', '▒', '▒', '"', '£', '$', ':', '?', //
    '(', ')', '>', '<', '=', '+', '-', '*', '/', ';', ',', '.', '0', '1', '2', '3', //
    '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', //
    'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

/// Inverse space and graphics 0x80..0x8A: the complementary blocks.
const INVERSE_GRAPHICS: [char; 11] = ['█', '▟', '▙', '▄', '▜', '▐', '▚', '▗', '▒', '▒', '▒'];

/// Keywords 0xC0..0xFF (0xC3 is unused and lists as `?`).
const TOKENS: [&str; 64] = [
    "\"\"", "AT", "TAB", "?", "CODE", "VAL", "LEN", "SIN", "COS", "TAN", "ASN", "ACS", "ATN", "LN", "EXP", "INT", //
    "SQR", "SGN", "ABS", "PEEK", "USR", "STR$", "CHR$", "NOT", "**", "OR", "AND", "<=", ">=", "<>", "THEN", "TO", //
    "STEP", "LPRINT", "LLIST", "STOP", "SLOW", "FAST", "NEW", "SCROLL", "CONT", "DIM", "REM", "FOR", "GOTO", "GOSUB",
    "INPUT", "LOAD", //
    "LIST", "LET", "PAUSE", "NEXT", "POKE", "PRINT", "PLOT", "RUN", "SAVE", "RAND", "IF", "CLS", "UNPLOT", "CLEAR",
    "RETURN", "COPY",
];

/// Functions 0x40..0x42.
const FUNCS: [&str; 3] = ["RND", "INKEY$", "PI"];

/// The display file `d` (D_FILE up to VARS) as text lines: after the first
/// NEWLINE each line ends at the next 0x76; characters as in listings
/// (inverse letters in lowercase, other inverse characters as plain ones,
/// keywords and other codes as `?`). At most 24 lines.
pub fn display_lines(d: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let body = d.get(1..).unwrap_or(&[]);
    for row in body.split(|&b| b == 0x76).take(24) {
        let s: String = row
            .iter()
            .map(|&b| match b {
                0x00..=0x3F => CHARS[b as usize],
                0x80..=0x8A => INVERSE_GRAPHICS[(b - 0x80) as usize],
                0x8B..=0xBF => CHARS[(b - 0x80) as usize].to_ascii_lowercase(),
                _ => '?',
            })
            .collect();
        out.push(s.trim_end().to_string());
    }
    while out.last().is_some_and(|l| l.is_empty()) && out.len() > 1 {
        out.pop();
    }
    out
}

fn line_text(num: u16, text: &[u8]) -> String {
    let mut s = format!("{num:>4} ");
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        i += 1;
        match b {
            0x76 => break,
            0x7E => i += 5,
            0x00..=0x3F => s.push(CHARS[b as usize]),
            0x80..=0x8A => s.push(INVERSE_GRAPHICS[(b - 0x80) as usize]),
            0x8B..=0xBF => s.push(CHARS[(b - 0x80) as usize]),
            0x40..=0x42 => s.push_str(FUNCS[(b - 0x40) as usize]),
            0xC0..=0xFF => token(&mut s, b),
            _ => s.push('?'),
        }
    }
    s.truncate(s.trim_end().len());
    s
}

/// A keyword 0xC0..0xFF as the ROM's TOKENS / TOKEN-ADD print it: `**` and
/// on (0xD8..0xFF) get a space before them when they start with a letter and
/// the last character was not a space; every keyword ending with a letter, a
/// digit or `$` gets a space after it. Functions (`CODE` .. `NOT`, `AT`,
/// `TAB`) and RND, INKEY$, PI (0x40..0x42, printed bare) get no space before.
fn token(s: &mut String, b: u8) {
    let t = TOKENS[(b - 0xC0) as usize];
    let alnum = |c: char| c.is_ascii_alphanumeric();
    if b >= 0xD8 && t.starts_with(alnum) && !s.ends_with(' ') {
        s.push(' ');
    }
    s.push_str(t);
    if t.ends_with(alnum) || t.ends_with('$') {
        s.push(' ');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ZX81 text from ASCII (letters, digits, a few signs).
    fn zx(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| match c {
                ' ' => 0x00,
                '"' => 0x0B,
                '$' => 0x0D,
                ';' => 0x19,
                ',' => 0x1A,
                '=' => 0x14,
                '+' => 0x15,
                '*' => 0x17,
                '(' => 0x10,
                ')' => 0x11,
                '0'..='9' => c as u8 - b'0' + 0x1C,
                'A'..='Z' => c as u8 - b'A' + 0x26,
                _ => panic!("{c}"),
            })
            .collect()
    }

    /// A stored line: number (big-endian), length (little-endian), text, 0x76.
    fn line(n: u16, text: &[u8]) -> Vec<u8> {
        let mut v = n.to_be_bytes().to_vec();
        v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
        v.extend_from_slice(text);
        v.push(0x76);
        v
    }

    /// Digits followed by the hidden number.
    fn num(d: &str) -> Vec<u8> {
        let mut v = zx(d);
        v.extend_from_slice(&[0x7E, 0x84, 0x20, 0, 0, 0]);
        v
    }

    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn print_and_goto() {
        let p = cat(&[&line(10, &cat(&[&[0xF5, 0x0B], &zx("HELLO"), &[0x0B]])), &line(20, &cat(&[&[0xEC], &num("10")]))]);
        assert_eq!(listing(&p), ["  10 PRINT \"HELLO\"", "  20 GOTO 10"]);
    }

    #[test]
    fn keyword_spacing_follows_the_rom() {
        // 30 IF A=1 OR B<>2 THEN LET C=INT (RND*6)+LEN A$
        let t = cat(&[
            &[0xFA],
            &zx("A="),
            &num("1"),
            &[0xD9],
            &zx("B"),
            &[0xDD],
            &num("2"),
            &[0xDE, 0xF1],
            &zx("C="),
            &[0xCF],
            &zx("("),
            &[0x40],
            &zx("*"),
            &num("6"),
            &zx(")+"),
            &[0xC6],
            &zx("A$"),
        ]);
        assert_eq!(listing(&line(30, &t)), ["  30 IF A=1 OR B<>2 THEN LET C=INT (RND*6)+LEN A$"]);
        // PRINT AT 0,0;"" ; ** and "" without spaces
        let t = cat(&[&[0xF5, 0xC1], &num("0"), &zx(","), &num("0"), &zx(";"), &[0xC0], &zx("A"), &[0xD8], &num("2")]);
        assert_eq!(listing(&line(1, &t)), ["   1 PRINT AT 0,0;\"\"A**2"]);
    }

    #[test]
    fn inverse_graphics_and_rem_code() {
        // REM, inverse space and "AB", graphics, then machine code with 0x7E/0x76
        let t = cat(&[&[0xEA, 0x80, 0xA6, 0xA7, 0x00, 0x01, 0x83, 0x08, 0x50, 0x7F]]);
        assert_eq!(listing(&line(1, &t)), ["   1 REM █AB ▘▄▒??"]);
        // the text ends at the first NEWLINE, as LIST shows it
        let t = [0xEA, 0x26, 0x76, 0x27, 0x28];
        let p = cat(&[&1u16.to_be_bytes(), &(t.len() as u16).to_le_bytes(), &t]);
        assert_eq!(listing(&p), ["   1 REM A"]);
    }

    #[test]
    fn line_zero_and_ends() {
        let mut p = line(0, &[0xEA]);
        p.extend(line(9999, &[0xFE]));
        assert_eq!(listing(&p), ["   0 REM", "9999 RETURN"]);
        // a number byte 0x40 or above ends the program; so does a cut line
        let mut q = p.clone();
        q.extend_from_slice(&[0x76, 0x00]);
        assert_eq!(listing(&q), ["   0 REM", "9999 RETURN", END_MARKER]);
        let mut q = p.clone();
        q.extend_from_slice(&[0, 5, 9, 0, 0xF5]);
        assert_eq!(listing(&q).last().unwrap(), END_MARKER);
        assert!(listing(&[]).is_empty());
        // a hidden number cut by the line end
        assert_eq!(listing(&line(2, &[0x1D, 0x7E, 0x00])), ["   2 1"]);
    }

    #[test]
    fn junk_never_panics() {
        let mut x: u32 = 777;
        for n in 0..300 {
            let junk: Vec<u8> = (0..(n % 200))
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (x >> 16) as u8
                })
                .collect();
            let _ = listing(&junk);
            let _ = sysvars(&junk);
            let _ = from_z81(&junk);
            if let Some(p) = Program::parse(&junk) {
                let _ = p.view_lines();
            }
        }
    }

    /// A `.p`: system variables, `prog`, a collapsed display file, one variable.
    pub fn p_file(prog: &[u8], nxtlin_line: Option<usize>) -> Vec<u8> {
        let mut p = vec![0u8; (PROG - ORIGIN) as usize];
        let d_file = PROG + prog.len() as u16;
        let vars = d_file + 25;
        let e_line = vars + 1 + 1;
        p[D_FILE..D_FILE + 2].copy_from_slice(&d_file.to_le_bytes());
        p[VARS..VARS + 2].copy_from_slice(&vars.to_le_bytes());
        p[E_LINE..E_LINE + 2].copy_from_slice(&e_line.to_le_bytes());
        let next = nxtlin_line.map_or(d_file, |at| PROG + at as u16);
        p[NXTLIN..NXTLIN + 2].copy_from_slice(&next.to_le_bytes());
        p.extend_from_slice(prog);
        p.extend_from_slice(&[0x76; 25]);
        p.extend_from_slice(&[0x80, 0x80]); // end of variables, then E_LINE's byte excluded
        p.truncate((e_line - ORIGIN) as usize);
        p
    }

    #[test]
    fn sysvars_sanity() {
        let prog = line(10, &[0xFB]);
        let p = p_file(&prog, None);
        let sv = sysvars(&p).unwrap();
        assert_eq!(sv.d_file, PROG + prog.len() as u16);
        assert_eq!(sv.prog_len(), prog.len());
        assert_eq!(sv.saved_len(), p.len());
        // extra bytes after E_LINE are allowed, missing ones are not
        let mut longer = p.clone();
        longer.push(0);
        assert!(sysvars(&longer).is_some());
        assert!(sysvars(&p[..p.len() - 1]).is_none());
        // VERSN is not checked (games poke it); D_FILE below the program, VARS before D_FILE
        let mut other = p.clone();
        other[0] = 1;
        assert!(sysvars(&other).is_some());
        let mut bad = p.clone();
        bad[D_FILE..D_FILE + 2].copy_from_slice(&0x4000u16.to_le_bytes());
        assert!(sysvars(&bad).is_none());
        let mut bad = p.clone();
        bad[VARS..VARS + 2].copy_from_slice(&sv.d_file.to_le_bytes());
        assert!(sysvars(&bad).is_none());
        assert!(sysvars(&p[..100]).is_none());
    }

    #[test]
    fn program_header_and_autostart() {
        let l1 = line(10, &[0xFB]);
        let prog = cat(&[&l1, &line(20, &[0xF8])]);
        let p = p_file(&prog, None);
        let pr = Program::parse(&p).unwrap();
        assert!(!pr.snapshot);
        assert_eq!(pr.autostart(), None);
        let (lines, n) = pr.view_lines();
        assert_eq!(n, 3);
        assert_eq!(lines[0], format!("ZX81 program: {} bytes, BASIC {} bytes", p.len(), prog.len()));
        let sv = pr.sv;
        assert_eq!(lines[1], format!("D_FILE {:04X}  VARS {:04X}  E_LINE {:04X}", sv.d_file, sv.vars, sv.e_line));
        assert_eq!(&lines[2..], ["", "  10 CLS", "  20 SAVE"]);
        // NXTLIN at the second line: a program saved by itself runs on load
        let pr = Program::parse(&p_file(&prog, Some(l1.len()))).unwrap();
        assert_eq!(pr.autostart(), Some(20));
        assert!(pr.header()[1].ends_with("  runs on load at line 20"));
        // NXTLIN inside a line is not a line start
        assert_eq!(Program::parse(&p_file(&prog, Some(1))).unwrap().autostart(), None);
        // bytes after E_LINE are counted; no lines gives a note
        let mut longer = p.clone();
        longer.extend_from_slice(&[0, 0]);
        assert!(Program::parse(&longer).unwrap().header()[0].contains("(+2 after E_LINE)"));
        let (l, _) = Program::parse(&p_file(&[], None)).unwrap().view_lines();
        assert_eq!(l.last().unwrap(), "-- no program lines --");
        // machine code after the last line, before D_FILE
        let code = cat(&[&prog, &[0x76, 0x01, 0xC9]]);
        let (l, _) = Program::parse(&p_file(&code, None)).unwrap().view_lines();
        assert_eq!(&l[3..], ["  10 CLS", "  20 SAVE", "-- 3 bytes up to D_FILE are not BASIC lines --"]);
        let (l, _) = Program::parse(&p_file(&[0x76], None)).unwrap().view_lines();
        assert_eq!(&l[3..], ["-- 1 bytes up to D_FILE are not BASIC lines --"]);
    }

    fn z81_text(p: &[u8], start: u16) -> Vec<u8> {
        let mut mem = vec![0u8; (ORIGIN - start) as usize];
        mem.extend_from_slice(p);
        mem.resize(mem.len() + 40, 0);
        let mut s = String::from("[MACHINE]\r\nMODEL ZX81\r\n[CPU]\r\nPC 0000\r\n\r\n[MEMORY]\r\nRAM_PACK 16k\r\n");
        s += &format!("MEMRANGE {:04X} {:04X}\r\n", start, start as usize + mem.len() - 1);
        // the zeros before 0x4009 as a run, the rest byte by byte
        s += &format!("*{:04X} 00 ", ORIGIN - start);
        for b in &mem[(ORIGIN - start) as usize..] {
            s += &format!("{b:02X} ");
        }
        s += "\r\n\r\n[ADVANCED]\r\nROM zx81.rom\r\n[EOF]\r\n";
        s.into_bytes()
    }

    #[test]
    fn z81_snapshot_gives_the_p_contents() {
        let prog = line(10, &[0xFB]);
        let p = p_file(&prog, None);
        for start in [0x2000, 0x4000] {
            let z = z81_text(&p, start);
            assert_eq!(from_z81(&z).as_deref(), Some(&p[..]), "{start:04X}");
            let pr = Program::parse(&z).unwrap();
            assert!(pr.snapshot);
            assert!(pr.header()[0].starts_with(&format!("ZX81 snapshot (.z81): {} bytes; program {} bytes", z.len(), p.len())));
            assert_eq!(pr.view_lines().0.last().unwrap(), "  10 CLS");
        }
        // a snapshot goes on from the CPU state: NXTLIN is not an autostart
        let z = z81_text(&p_file(&cat(&[&prog, &line(20, &[0xFB])]), Some(prog.len())), 0x4000);
        assert_eq!(Program::parse(&z).unwrap().autostart(), None);
        // memory starting after 0x4009, cut before E_LINE, or no memory: none
        assert!(from_z81(&z81_text(&p, 0x4000)[..200]).is_none());
        assert!(from_z81(b"[CPU]\r\nPC 0000\r\n[EOF]\r\n").is_none());
        assert!(from_z81(b"[MEMORY]\nMEMRANGE 4010 FFFF\n00 00\n").is_none());
        assert!(from_z81(b"[MEMORY]\nMEMRANGE 4000 FFFF\n*FFFF 00 *FFFF 00\n").is_none());
    }

    #[test]
    fn names() {
        assert!(has_ext("game.p") && has_ext("GAME.P") && has_ext("x.Z81"));
        assert!(!has_ext("game.pp") && !has_ext("p") && !has_ext("a.tap"));
    }

    #[test]
    fn z81_hostile_run_is_refused() {
        let t = b"[ZX81]\n[MEMORY]\nMEMRANGE 4000 7FFF\n00 00 *FFFFFFFFFFFFFFFF 00\n";
        assert_eq!(from_z81(t), None);
        let t = b"[ZX81]\n[MEMORY]\nMEMRANGE 4000 7FFF\n*FFFF 00 *FFFF 00\n";
        assert_eq!(from_z81(t), None);
        let t = b"[ZX81]\n[MEMORY]\nMEMRANGE FFFFFFFFFFFFFFFF 7FFF\n00\n";
        assert_eq!(from_z81(t), None);
    }
}
