//! SAM Coupé BASIC program listing (detokenizer).
//!
//! A program (the data of a SAM BASIC file after its 9-byte header) is a run
//! of lines ended by a 0xFF byte where the next line would start; the
//! variables follow it. A line is stored as on the Spectrum: its number (2
//! bytes, big-endian), its length (2 bytes, little-endian) and that many
//! bytes ending with 0x0D. Keywords are one byte (0x85..=0xF6) or 0xFF and a
//! second byte (0x3B..=0x84: functions and operators); a number is its digits
//! and a hidden 0x0E with 5 bytes. The keyword table and the spacing are
//! those of SAM BASIC v3 (the ROM's LIST).

use crate::basic::END_MARKER;

/// SAM BASIC keywords from 0x3B (two-byte `0xFF nn` functions and operators
/// up to 0x84, then the one-byte commands 0x85..=0xF6); "" is not a keyword.
const KEYWORDS: [&str; 188] = [
    "PI", "RND", "POINT", "FREE", "LENGTH", "ITEM", "ATTR", "FN", "BIN", "XMOUSE", // 0x3B
    "YMOUSE", "XPEN", "YPEN", "RAMTOP", "", "INSTR", "INKEY$", "SCREEN$", "MEM$", "", // 0x45
    "PATH$", "STRING$", "", "", "SIN", "COS", "TAN", "ASN", "ACS", "ATN", // 0x4F
    "LN", "EXP", "ABS", "SGN", "SQR", "INT", "USR", "IN", "PEEK", "DPEEK", // 0x59
    "DVAR", "SVAR", "BUTTON", "EOF", "PTR", "", "UDG", "", "LEN", "CODE", // 0x63
    "VAL$", "VAL", "TRUNC$", "CHR$", "STR$", "BIN$", "HEX$", "USR$", "", "NOT", // 0x6D
    "", "", "", "MOD", "DIV", "BOR", "", "BAND", "OR", "AND", // 0x77
    "<>", "<=", ">=", "", "USING", "WRITE", "AT", "TAB", "OFF", "WHILE", // 0x81
    "UNTIL", "LINE", "THEN", "TO", "STEP", "DIR", "FORMAT", "ERASE", "MOVE", "SAVE", // 0x8B
    "LOAD", "MERGE", "VERIFY", "OPEN", "CLOSE", "CIRCLE", "PLOT", "LET", "BLITZ", "BORDER", // 0x95
    "CLS", "PALETTE", "PEN", "PAPER", "FLASH", "BRIGHT", "INVERSE", "OVER", "FATPIX", "CSIZE", // 0x9F
    "BLOCKS", "MODE", "GRAB", "PUT", "BEEP", "SOUND", "NEW", "RUN", "STOP", "CONTINUE", // 0xA9
    "CLEAR", "GO TO", "GO SUB", "RETURN", "REM", "READ", "DATA", "RESTORE", "PRINT", "LPRINT", // 0xB3
    "LIST", "LLIST", "DUMP", "FOR", "NEXT", "PAUSE", "DRAW", "DEFAULT", "DIM", "INPUT", // 0xBD
    "RANDOMIZE", "DEF FN", "DEF KEYCODE", "DEF PROC", "END PROC", "RENUM", "DELETE", "REF", "COPY", "", // 0xC7
    "KEYIN", "LOCAL", "LOOP IF", "DO", "LOOP", "EXIT IF", "IF", "IF", "ELSE", "ELSE", // 0xD1
    "END IF", "KEY", "ON ERROR", "ON", "GET", "OUT", "POKE", "DPOKE", "RENAME", "CALL", // 0xDB
    "ROLL", "SCROLL", "SCREEN", "DISPLAY", "BOOT", "LABEL", "FILL", "WINDOW", "AUTO", "POP", // 0xE5
    "RECORD", "DEVICE", "PROTECT", "HIDE", "ZAP", "POW", "BOOM", "ZOOM", // 0xEF
];

const FIRST_KEYWORD: u8 = 0x3B;
/// The first one-byte keyword.
const FIRST_COMMAND: u8 = 0x85;
/// 0xFF where a line would start ends the program; in a line it starts a
/// two-byte keyword.
const END: u8 = 0xFF;

fn keyword(b: u8) -> Option<&'static str> {
    KEYWORDS.get(b.checked_sub(FIRST_KEYWORD)? as usize).copied().filter(|k| !k.is_empty())
}

/// The program at the start of `data` (a SAM BASIC file without its header)
/// as listed lines: the line number right-aligned to 5, a space, the text.
/// Hidden numbers and the colour and position controls with their arguments
/// (0x10..0x15 one byte, 0x16 AT and 0x17 TAB two) are not shown, other
/// control codes are `?` (as LIST shows them). A line is shown up to its
/// first 0x0D. The 0xFF end of the program stops the listing; a broken line
/// or data ending before it end the listing with [`END_MARKER`].
pub fn listing(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0;
    loop {
        match data.get(pos) {
            Some(&END) => return out,
            None => break,
            Some(_) => {}
        }
        let Some(h) = data.get(pos..pos + 4) else { break };
        let num = u16::from_be_bytes([h[0], h[1]]);
        let len = u16::from_le_bytes([h[2], h[3]]) as usize;
        let Some(text) = data.get(pos + 4..pos + 4 + len) else {
            let rest = &data[pos + 4..];
            let end = line_end(rest);
            out.push(line_text(num, &rest[..end.unwrap_or(rest.len())]));
            if end.is_none() {
                out.push(END_MARKER.to_string());
            }
            return out;
        };
        out.push(line_text(num, text));
        pos += 4 + len;
    }
    out.push(END_MARKER.to_string());
    out
}

/// Spacing of a keyword as LIST prints it: a space before it (unless one
/// was just printed) and after it (when it ends in a letter or `$`).
#[derive(Clone, Copy)]
struct Spacing {
    before: bool,
    after: bool,
}

/// One-byte keywords are spaced on both sides; of the two-byte ones the
/// functions only after (`FN`, `BIN` and those from `SIN` on), `MOD`..`AND`
/// on both sides, the rest (`PI`, `INKEY$`, `<>` ...) not at all.
fn spacing(b: u8, two_byte: bool) -> Spacing {
    let (before, after) = match (two_byte, b) {
        (false, _) => (true, true),
        (true, 0x42 | 0x43) => (false, true),
        (true, ..=0x52) => (false, false),
        (true, ..=0x79) => (false, true),
        (true, ..=0x80) => (true, true),
        (true, _) => (false, false),
    };
    Spacing { before, after }
}

/// Where the text `t` of a line ends: its first 0x0D that is not one of
/// the 5 bytes of a hidden number (0x0E, outside quotes) or the second byte
/// of a two-byte keyword (0xFF nn, outside quotes).
fn line_end(t: &[u8]) -> Option<usize> {
    let mut quote = false;
    let mut i = 0;
    while let Some(&b) = t.get(i) {
        match b {
            0x0D => return Some(i),
            b'"' => quote = !quote,
            0x0E if !quote => i += 5,
            END if !quote => i += 1,
            _ => {}
        }
        i += 1;
    }
    None
}

fn line_text(num: u16, text: &[u8]) -> String {
    let text = &text[..line_end(text).unwrap_or(text.len())];
    let mut s = format!("{num:>5} ");
    let mut quote = false;
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        i += 1;
        match b {
            0x10..=0x15 => i += 1,
            0x16 | 0x17 => i += 2,
            0x0E if !quote => i += 5,
            0x00..=0x1F => s.push('?'),
            b'"' => {
                quote = !quote;
                s.push('"');
            }
            _ if quote => s.push(sam_char(b)),
            END => {
                let k = text.get(i).copied();
                i += 1;
                match k.and_then(keyword) {
                    Some(name) => push_keyword(&mut s, name, spacing(k.unwrap_or(0), true)),
                    None => s.push('?'),
                }
            }
            FIRST_COMMAND.. => match keyword(b) {
                Some(name) => push_keyword(&mut s, name, spacing(b, false)),
                None => s.push('?'),
            },
            _ => s.push(sam_char(b)),
        }
    }
    s.truncate(s.trim_end().len());
    s
}

fn push_keyword(s: &mut String, name: &str, sp: Spacing) {
    if sp.before && !s.ends_with(' ') {
        s.push(' ');
    }
    s.push_str(name);
    if sp.after && name.ends_with(|c: char| c.is_ascii_alphabetic() || c == '$') {
        s.push(' ');
    }
}

/// A character of the SAM set: ASCII with `£` at 0x60 and `©` at 0x7F; the
/// graphics and user characters from 0x80 are `.`.
fn sam_char(b: u8) -> char {
    match b {
        0x60 => '£',
        0x7F => '©',
        0x20..=0x7E => b as char,
        _ => '.',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: u16, text: &[u8]) -> Vec<u8> {
        let mut v = n.to_be_bytes().to_vec();
        v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
        v.extend_from_slice(text);
        v.push(0x0D);
        v
    }

    #[test]
    fn keyword_table_lines_up() {
        let k = |b| keyword(b).unwrap_or("");
        assert_eq!([k(0x3B), k(0x4B), k(0x53), k(0x7A), k(0x83)], ["PI", "INKEY$", "SIN", "MOD", ">="]);
        assert_eq!([k(0x85), k(0x9C), k(0xB4), k(0xBB), k(0xD7), k(0xF6)], ["USING", "LET", "GO TO", "PRINT", "IF", "ZOOM"]);
        assert_eq!((keyword(0x84), keyword(0xF7), keyword(0x3A)), (None, None, None));
    }

    /// A digit run followed by its hidden 5-byte number (small integer form).
    fn num(digits: &str, v: u8) -> Vec<u8> {
        let mut out = digits.as_bytes().to_vec();
        out.extend_from_slice(&[0x0E, 0, 0, v, 0, 0]);
        out
    }

    #[test]
    fn known_listing_as_list_spaces_it() {
        // The spacing rules of samfile's LLIST capture (SAM ROM v3, POGEN /
        // POMSG4): one-byte keywords spaced on both sides, ABS only after,
        // MOD on both sides, <> and PI with no spaces.
        let mut l10 = vec![0xC0, b'n', b'='];
        l10.extend(num("1", 1));
        l10.push(0x8E);
        l10.extend(num("10", 10));
        l10.push(0x8F);
        l10.extend(num("2", 2));
        l10.extend_from_slice(&[b':', 0xC1, b'n']);
        let mut l20 = vec![0x9C, b'x', b'=', 0xFF, 0x5B, b'-'];
        l20.extend(num("5", 5));
        l20.extend_from_slice(&[0xFF, 0x7A]);
        l20.extend(num("3", 3));
        l20.extend_from_slice(&[0xFF, 0x81, 0xFF, 0x3B]);
        // 30 LET a=13: PRINT a — 13 is stored 0E 00 00 0D 00 00
        let mut l30 = vec![0x9C, b'a', b'='];
        l30.extend(num("13", 13));
        l30.extend_from_slice(&[b':', 0xBB, b'a']);
        let mut p = line(10, &l10);
        p.extend(line(20, &l20));
        p.extend(line(30, &l30));
        p.push(0xFF);
        assert_eq!(
            listing(&p),
            ["   10 FOR n=1 TO 10 STEP 2: NEXT n", "   20 LET x=ABS -5 MOD 3<>PI", "   30 LET a=13: PRINT a"]
        );
    }

    #[test]
    fn keywords_numbers_and_the_end_byte() {
        // 10 PRINT "HI": 20 GO TO 10 / 65000 LET a=SIN 1 MOD 2
        let mut p = line(10, b"\xBB\"HI\"");
        p.extend(line(20, b"\xB410\x0E\x00\x00\x0A\x00\x00"));
        p.extend(line(65000, b"\x9Ca=\xFF\x531\x0E\x00\x00\x01\x00\x00\xFF\x7A2\x0E\x00\x00\x02\x00\x00"));
        p.push(0xFF);
        p.extend_from_slice(b"junk after the program");
        assert_eq!(listing(&p), ["   10 PRINT \"HI\"", "   20 GO TO 10", "65000 LET a=SIN 1 MOD 2"]);
    }

    #[test]
    fn strings_controls_and_two_byte_spacing() {
        // INK/AT controls hidden, a stray control shown as ?, keywords in a
        // string not spelled out, INKEY$ with no spaces around
        let t = b"\xBB\x10\x02\x16\x01\x02\"\xBB\x60\x7F\x90\";\x01:\x9Ca$=\xFF\x4B";
        let mut p = line(5, t);
        p.push(0xFF);
        assert_eq!(listing(&p), ["    5 PRINT \".£©.\";?: LET a$=INKEY$"]);
    }

    #[test]
    fn broken_data_ends_with_a_marker_and_never_panics() {
        let mut p = line(1, b"\xB6");
        assert_eq!(listing(&p), ["    1 RETURN", END_MARKER], "no 0xFF");
        p.extend_from_slice(&[0, 2, 50, 0, 0xBB]);
        assert_eq!(listing(&p), ["    1 RETURN", "    2 PRINT", END_MARKER]);
        assert_eq!(listing(&[0xFF]), Vec::<String>::new());
        // unknown tokens, a two-byte prefix at the very end
        let mut q = line(3, b"\xF7\xFF\x49\xFF");
        q.push(0xFF);
        assert_eq!(listing(&q), ["    3 ???"]);
        let mut x: u32 = 99;
        for _ in 0..300 {
            let junk: Vec<u8> = (0..80)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (x >> 16) as u8
                })
                .collect();
            let _ = listing(&junk);
        }
    }
}
