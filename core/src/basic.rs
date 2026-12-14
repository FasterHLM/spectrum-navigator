//! ZX BASIC program listing (detokenizer).

use crate::encoding::{decode_char, Encoding};

/// The last line of a listing whose data does not end at a line boundary.
pub const END_MARKER: &str = "-- end of program data --";

/// The first stored number that is not a line: the ROM lists 0..=16383 (#3FFF)
/// though only 1..=9999 can be typed (loaders use bigger ones).
const FIRST_NOT_A_LINE: u16 = 0x4000;

/// The program area `prog` (without the variables) as listed lines:
/// the line number right-aligned to 4, a space, the line text; see
/// [`listing_in`].
pub fn listing(prog: &[u8]) -> Vec<String> {
    listing_in(prog, prog.len())
}

/// The listing of a BASIC file `data`: the program, its first `prog_len`
/// bytes, then the variables; lines as LIST shows them, the line number
/// right-aligned to 4, a space, the line text.
///
/// A line is stored as its number (2 bytes, big-endian), its length (2 bytes,
/// little-endian) and that many bytes ending with 0x0D. As LIST: lines go on
/// while a number is below 16384 (10000-16383 cannot be typed but are listed),
/// so a program longer than `prog_len` says is listed whole and the variables
/// (names 0x41 and up, the 0x80 end) stop it; a line is printed up to its
/// first 0x0D (not one inside a hidden number) whatever its length says (a
/// line of length 0, with a false length or without its 0x0D shows the bytes
/// after it, into the variables if need be; machine code after a 0x0D in a
/// REM is not shown), and the next line starts after the length. Only the
/// last line may end by its length alone, at the very end of the data.
/// Hidden numbers (0x0E and 5 bytes) and the colour and position
/// controls with their arguments (0x10..0x15 one byte, 0x16 AT and 0x17 TAB
/// two) are not shown; keywords are spelled out as the ROM lists them.
///
/// [`END_MARKER`] ends a listing whose last line runs to the end of the data
/// with no 0x0D, and one stopped inside the first `prog_len` bytes by what is
/// neither a line nor well-formed variables (machine code, a broken header).
pub fn listing_in(data: &[u8], prog_len: usize) -> Vec<String> {
    let prog_len = prog_len.min(data.len());
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let Some(h) = data.get(pos..pos + 4) else { break };
        let num = u16::from_be_bytes([h[0], h[1]]);
        let len = u16::from_le_bytes([h[2], h[3]]) as usize;
        if num >= FIRST_NOT_A_LINE {
            break;
        }
        let rest = &data[pos + 4..];
        match line_end(rest) {
            Some(end) => out.push(line_text(num, &rest[..end])),
            // The last line, ending by its length alone at the end of the data.
            None if len == rest.len() => out.push(line_text(num, rest)),
            None => {
                out.push(line_text(num, rest));
                out.push(END_MARKER.to_string());
                return out;
            }
        }
        pos += 4 + len;
    }
    if pos < prog_len && !variables(&data[pos..]) {
        out.push(END_MARKER.to_string());
    }
    out
}

/// Where the text `t` of a line ends: its first 0x0D, not counting the 5
/// bytes of a hidden number after 0x0E (`13` is stored `0E 00 00 0D 00 00`).
/// As in the ROM, the arguments of the colour and position controls are not
/// skipped: a 0x0D there ends the line too.
fn line_end(t: &[u8]) -> Option<usize> {
    let mut i = 0;
    while let Some(&b) = t.get(i) {
        match b {
            0x0D => return Some(i),
            0x0E => i += 6,
            _ => i += 1,
        }
    }
    None
}

/// `v` is a well-formed variables area: whole variables up to the 0x80 end
/// byte or the end of `v`. A name byte holds the kind in bits 5-7 and the
/// letter (1-26) in bits 0-4: 011 a number (5 bytes), 101 a number with a
/// long name (its last letter has bit 7 set), 100 and 110 number and
/// character arrays and 010 a string (a 2-byte length), 111 a FOR variable
/// (18 bytes).
fn variables(v: &[u8]) -> bool {
    let mut i = 0;
    loop {
        let Some(&b) = v.get(i) else { return true };
        if b == 0x80 {
            return true;
        }
        if !(1..=26).contains(&(b & 0x1F)) {
            return false;
        }
        let size = match b >> 5 {
            0b011 => 6,
            0b111 => 19,
            0b010 | 0b100 | 0b110 => match v.get(i + 1..i + 3) {
                Some(l) => 3 + usize::from(u16::from_le_bytes([l[0], l[1]])),
                None => return false,
            },
            0b101 => match v.get(i + 1..).and_then(|r| r.iter().position(|&c| c & 0x80 != 0)) {
                Some(last) => 1 + last + 1 + 5,
                None => return false,
            },
            _ => return false,
        };
        i += size;
        if i > v.len() {
            return false;
        }
    }
}

fn line_text(num: u16, text: &[u8]) -> String {
    let mut s = format!("{num:>4} ");
    let mut i = 0;
    while i < text.len() {
        i += match text[i] {
            0x0E => 6,
            0x10..=0x15 => 2,
            0x16 | 0x17 => 3,
            b => {
                decode_char(Encoding::Zx, b, &mut s);
                1
            }
        };
    }
    s.truncate(s.trim_end().len());
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored line: number (big-endian), length (little-endian), text, 0x0D.
    fn line(n: u16, text: &[u8]) -> Vec<u8> {
        let mut v = n.to_be_bytes().to_vec();
        v.extend_from_slice(&((text.len() + 1) as u16).to_le_bytes());
        v.extend_from_slice(text);
        v.push(0x0D);
        v
    }

    /// A digit run followed by its hidden 5-byte number.
    fn num(digits: &str, v: u8) -> Vec<u8> {
        let mut out = digits.as_bytes().to_vec();
        out.extend_from_slice(&[0x0E, 0, 0, v, 0, 0]);
        out
    }

    #[test]
    fn print_hi() {
        assert_eq!(listing(&line(10, b"\xF5\"HI\"")), ["  10 PRINT \"HI\""]);
    }

    #[test]
    fn for_next_with_hidden_numbers() {
        let mut t = vec![0xEB, b'I', b'='];
        t.extend(num("1", 1));
        t.push(0xCC);
        t.extend(num("10", 10));
        t.extend_from_slice(&[b':', 0xF3, b'I']);
        let mut prog = line(10, b"\xF5\"HI\"");
        prog.extend(line(20, &t));
        assert_eq!(listing(&prog), ["  10 PRINT \"HI\"", "  20 FOR I=1 TO 10: NEXT I"]);
    }

    #[test]
    fn line_numbers_right_aligned() {
        let mut prog = line(1, b"\xFB");
        prog.extend(line(100, b"\xFB"));
        prog.extend(line(9999, b"\xFE"));
        assert_eq!(listing(&prog), ["   1 CLS", " 100 CLS", "9999 RETURN"]);
    }

    #[test]
    fn colour_controls_are_skipped() {
        // PRINT INK 2;"A": the "2" is shown, the embedded 0x10 0x02 is not
        let mut t = vec![0xF5, 0xD9];
        t.extend(num("2", 2));
        t.extend_from_slice(b";\x10\x02\x11\x07\x16\x01\x02\x17\x05\x00\"A\x13\x01\"");
        assert_eq!(listing(&line(5, &t)), ["   5 PRINT INK 2;\"A\""]);
    }

    #[test]
    fn garbage_and_truncation_end_with_a_marker() {
        let good = line(10, b"\xFB");
        // length running past the data: listed as LIST does, to the end
        let mut p = good.clone();
        p.extend_from_slice(&[0, 20, 50, 0, 0xF5]);
        assert_eq!(listing(&p), ["  10 CLS", "  20 PRINT", END_MARKER]);
        // line number 16384 and up: not a line
        let mut p = good.clone();
        p.extend(line(16384, b"\xFB"));
        assert_eq!(listing(&p), ["  10 CLS", END_MARKER]);
        // a partial line header
        let mut p = good.clone();
        p.push(0);
        assert_eq!(listing(&p), ["  10 CLS", END_MARKER]);
        // a hidden number cut by the end of the line, a control code at the very end
        assert_eq!(listing(&line(1, b"1\x0E\x00")), ["   1 1"]);
        assert_eq!(listing(&line(1, b"\x10")), ["   1"]);
        // nothing at all; random bytes never panic
        assert!(listing(&[]).is_empty());
        let mut x: u32 = 12345;
        for _ in 0..200 {
            let junk: Vec<u8> = (0..64)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (x >> 16) as u8
                })
                .collect();
            let _ = listing(&junk);
        }
    }

    #[test]
    fn false_length_lists_into_the_variables_like_the_rom() {
        // HDE's boot.B: 4353 OVER USR, length #F340, no 0x0D; the variable x
        // follows (its name is the USR operand); a 0x0D further on ends it.
        let mut data = vec![0x11, 0x01, 0x40, 0xF3, 0xDE, 0xC0];
        data.extend_from_slice(b"x\x8F\x3A\x76\x00");
        data.extend_from_slice(b"\x0D\x80");
        assert_eq!(listing_in(&data, 6), ["4353 OVER USR x█:v."]);
        // with no 0x0D at all: the line to the end of the file, then the marker
        assert_eq!(listing_in(&data[..11], 6).last().map(String::as_str), Some(END_MARKER));
        // a sane program is listed the same either way
        let mut p = line(10, b"\xFB");
        p.extend_from_slice(b"a\x00\x00\x00\x00\x00");
        assert_eq!(listing_in(&p, 6), listing(&p[..6]));
    }

    #[test]
    fn a_program_length_too_short_does_not_hide_lines() {
        // LIST goes by the line numbers: a wrong (0) program length lists
        // all the lines, the variables still stop it (no marker)
        let mut p = line(10, b"\xFB");
        p.extend(line(20, b"\xFE"));
        p.extend_from_slice(b"a\x00\x00\x01\x00\x00\x80");
        assert_eq!(listing_in(&p, 0), ["  10 CLS", "  20 RETURN"]);
        assert_eq!(listing_in(&p, 6), ["  10 CLS", "  20 RETURN"]);
    }

    #[test]
    fn lines_as_list_prints_them() {
        // length 0: LIST prints the bytes after the header up to the 0x0D,
        // then looks for the next line right there (0xF9: not a line)
        let mut p = vec![0, 1, 0, 0];
        p.extend_from_slice(b"\xF9\xC0\x30\x0E\x00\x00\x00\x00\x00\x0D\x80");
        assert_eq!(listing(&p), ["   1 RANDOMIZE USR 0", END_MARKER]);
        // no 0x0D at all: the rest of the data, then the marker
        let mut p = vec![0, 1, 0, 0];
        p.extend_from_slice(b"\xF9\xC0\x30\x0E\x00\x00\x00\x00\x00\x21");
        assert_eq!(listing(&p), ["   1 RANDOMIZE USR 0!", END_MARKER]);
        // a REM with code after a 0x0D: the code is not shown
        let mut p = line(10, b"\xEA\x0D\xC9\x0D");
        p.extend(line(20, b"\xFE"));
        assert_eq!(listing(&p), ["  10 REM", "  20 RETURN"]);
    }

    #[test]
    fn a_0x0d_inside_a_hidden_number_does_not_end_the_line() {
        // 10 LET a=13: PRINT a — 13 is stored 0E 00 00 0D 00 00
        let mut t = b"\xF1a=".to_vec();
        t.extend(num("13", 13));
        t.extend_from_slice(b":\xF5a");
        let mut p = line(10, &t);
        p.extend(line(20, b"\xFE"));
        assert_eq!(listing(&p), ["  10 LET a=13: PRINT a", "  20 RETURN"]);
        // but a 0x0D as the argument of INK ends the line, as in the ROM
        assert_eq!(listing(&line(5, b"\xF5\x10\x0D\"A\"")), ["   5 PRINT"]);
    }

    #[test]
    fn a_line_without_its_0x0d_runs_on_as_list_shows_it() {
        // length 2 (no 0x0D), more bytes follow: LIST prints on to the
        // first 0x0D, here in the variables; the next line comes after the
        // length (the variable a: not a line)
        let mut p = vec![0, 10, 2, 0, 0xFB, b':'];
        p.extend_from_slice(b"a\x00\x00\x01\x00\x0D\x80");
        assert_eq!(listing_in(&p, 6), ["  10 CLS :a...."]);
        // no 0x0D anywhere: to the end of the data, then the marker
        let mut p = vec![0, 10, 2, 0, 0xFB, b':'];
        p.extend_from_slice(b"a\x00\x00\x01\x00\x00\x80");
        assert_eq!(listing_in(&p, 6), ["  10 CLS :a.....", END_MARKER]);
    }

    #[test]
    fn variables_inside_the_program_length_end_it_cleanly() {
        // whole length in both catalog fields: the variables (a, a$, long
        // name ab, array, FOR i) and the 0x80 end inside `prog_len`
        let mut p = line(10, b"\xFB");
        p.extend_from_slice(b"\x61\x00\x00\x01\x00\x00");
        p.extend_from_slice(b"\x41\x02\x00hi");
        p.extend_from_slice(b"\xA1\xE2\x00\x00\x02\x00\x00");
        p.extend_from_slice(b"\x81\x03\x00\x01\x01\x00");
        p.extend_from_slice(&[0xE9; 19]);
        p.push(0x80);
        assert_eq!(listing(&p), ["  10 CLS"]);
        // the 0x80 0xAA tail counted in: still clean
        p.extend_from_slice(&[0xAA, 10, 0]);
        assert_eq!(listing(&p), ["  10 CLS"]);
        // code after the last line is not variables
        let mut q = line(10, b"\xFB");
        q.extend_from_slice(&[0xF3, 0xC9, 0x00]);
        assert_eq!(listing(&q), ["  10 CLS", END_MARKER]);
        // a broken variable
        let mut q = line(10, b"\xFB");
        q.extend_from_slice(&[0x41, 0x50, 0x00]);
        assert_eq!(listing(&q), ["  10 CLS", END_MARKER]);
    }

    #[test]
    fn numbers_past_9999_are_listed_as_the_rom_does() {
        let mut p = line(10000, b"\xFB");
        p.extend(line(16383, b"\xFB"));
        assert_eq!(listing(&p), ["10000 CLS", "16383 CLS"]);
    }

    #[test]
    fn line_without_final_enter_and_zx_chars() {
        // length 3 with no 0x0D: all of it is text; £, block and UDG through the ZX table
        let mut p = 7u16.to_be_bytes().to_vec();
        p.extend_from_slice(&[3, 0, 0x60, 0x8F, 0x90]);
        assert_eq!(listing(&p), ["   7 £█A"]);
    }
}
