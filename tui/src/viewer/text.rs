//! Text view: CP866 (or another encoding), tabs as in `MakeTabs`, wrapping to the window width.

use zxsn_core::encoding::{decode_char, utf8_chars, Encoding};

const TAB: usize = 8;

/// Splits `data` into lines (CR, LF and CRLF end a line), decoding CP866 and
/// expanding tabs to the next multiple-of-8 column (`MakeTabs`).
pub fn decode_lines(data: &[u8]) -> Vec<String> {
    decode_lines_in(data, Encoding::Cp866)
}

/// [`decode_lines`] in encoding `enc`. In ZX only 0x0D ends a line, LF and
/// tab show as `.` and keywords are spelled out.
pub fn decode_lines_in(data: &[u8], enc: Encoding) -> Vec<String> {
    if enc == Encoding::Utf8 {
        return utf8_lines(data);
    }
    let zx = enc == Encoding::Zx;
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cols = 0usize;
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'\r' if zx => {
                lines.push(std::mem::take(&mut cur));
                cols = 0;
            }
            b'\n' | b'\r' if !zx => {
                if data[i] == b'\r' && data.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                lines.push(std::mem::take(&mut cur));
                cols = 0;
            }
            b'\t' if !zx => {
                let n = TAB - cols % TAB;
                cur.extend(std::iter::repeat_n(' ', n));
                cols += n;
            }
            b => {
                let n = cur.len();
                decode_char(enc, b, &mut cur);
                cols += cur[n..].chars().count();
            }
        }
        i += 1;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// [`decode_lines_in`] for UTF-8: the text is decoded as a whole (see [`utf8_chars`]).
fn utf8_lines(data: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cols = 0usize;
    let mut chars = utf8_chars(data).peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' | '\r' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut cur));
                cols = 0;
            }
            '\t' => {
                let n = TAB - cols % TAB;
                cur.extend(std::iter::repeat_n(' ', n));
                cols += n;
            }
            _ => {
                cur.push(c);
                cols += 1;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Breaks every line into rows of at most `width` characters (CP866 text is single-width).
pub fn wrap(lines: &[String], width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::with_capacity(lines.len());
    for l in lines {
        let chars: Vec<char> = l.chars().collect();
        if chars.is_empty() {
            rows.push(String::new());
        }
        for chunk in chars.chunks(width) {
            rows.push(chunk.iter().collect());
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_endings() {
        assert_eq!(decode_lines(b"a\r\nb\rc\nd"), ["a", "b", "c", "d"]);
        assert_eq!(decode_lines(b"a\n\nb\n"), ["a", "", "b"]);
        assert!(decode_lines(b"").is_empty());
    }

    #[test]
    fn tabs_follow_make_tabs() {
        assert_eq!(decode_lines(b"\tx"), ["        x"]);
        assert_eq!(decode_lines(b"abc\tx"), ["abc     x"]);
        assert_eq!(decode_lines(b"1234567\tx"), ["1234567 x"]);
        assert_eq!(decode_lines(b"12345678\tx"), ["12345678        x"]);
    }

    #[test]
    fn cp866_and_wrap() {
        assert_eq!(decode_lines(&[0x8F, 0x80, 0x01]), ["ПА."]);
        let rows = wrap(&["abcdefg".into(), String::new(), "ab".into()], 3);
        assert_eq!(rows, ["abc", "def", "g", "", "ab"]);
    }

    #[test]
    fn zx_breaks_lines_only_on_0d() {
        assert_eq!(decode_lines_in(b"a\nb\tc\rd\r\ne", Encoding::Zx), ["a.b.c", "d", ".e"]);
        assert_eq!(decode_lines_in(b"a\nb\tc", Encoding::Cp1251), ["a", "b       c"]);
    }

    #[test]
    fn utf8_lines_bom_cyrillic_and_bad_bytes() {
        let data = "\u{feff}Привет\r\nмир\tx\n".as_bytes();
        assert_eq!(decode_lines_in(data, Encoding::Utf8), ["Привет", "мир     x"]);
        assert_eq!(decode_lines_in(b"a\xFFb\xD0\x01c", Encoding::Utf8), ["a.b..c"]);
    }
}
