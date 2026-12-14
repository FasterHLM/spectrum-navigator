//! Text encodings of the viewer: CP866, CP1251, KOI8-R and the ZX Spectrum
//! character set (block graphics, UDG letters, BASIC keywords).

use crate::cp866::cp866_to_char;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Cp866,
    Cp1251,
    Koi8r,
    /// UTF-8; invalid bytes show as `'.'`.
    Utf8,
    /// The ZX Spectrum character set.
    Zx,
}

impl Encoding {
    /// The next encoding of the F8 cycle.
    pub fn next(self) -> Encoding {
        match self {
            Encoding::Cp866 => Encoding::Cp1251,
            Encoding::Cp1251 => Encoding::Koi8r,
            Encoding::Koi8r => Encoding::Utf8,
            Encoding::Utf8 => Encoding::Zx,
            Encoding::Zx => Encoding::Cp866,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Encoding::Cp866 => "CP866",
            Encoding::Cp1251 => "CP1251",
            Encoding::Koi8r => "KOI8-R",
            Encoding::Utf8 => "UTF-8",
            Encoding::Zx => "ZX",
        }
    }
}

const CP1251_HI: [char; 64] = [
    'Ђ', 'Ѓ', '‚', 'ѓ', '„', '…', '†', '‡', '€', '‰', 'Љ', '‹', 'Њ', 'Ќ', 'Ћ', 'Џ', //
    'ђ', '‘', '’', '“', '”', '•', '–', '—', '.', '™', 'љ', '›', 'њ', 'ќ', 'ћ', 'џ', //
    '\u{a0}', 'Ў', 'ў', 'Ј', '¤', 'Ґ', '¦', '§', 'Ё', '©', 'Є', '«', '¬', '-', '®', 'Ї', //
    '°', '±', 'І', 'і', 'ґ', 'µ', '¶', '·', 'ё', '№', 'є', '»', 'ј', 'Ѕ', 'ѕ', 'ї',
];

const KOI8R_HI: [char; 128] = [
    '─', '│', '┌', '┐', '└', '┘', '├', '┤', '┬', '┴', '┼', '▀', '▄', '█', '▌', '▐', //
    '░', '▒', '▓', '⌠', '■', '∙', '√', '≈', '≤', '≥', '\u{a0}', '⌡', '°', '²', '·', '÷', //
    '═', '║', '╒', 'ё', '╓', '╔', '╕', '╖', '╗', '╘', '╙', '╚', '╛', '╜', '╝', '╞', //
    '╟', '╠', '╡', 'Ё', '╢', '╣', '╤', '╥', '╦', '╧', '╨', '╩', '╪', '╫', '╬', '©', //
    'ю', 'а', 'б', 'ц', 'д', 'е', 'ф', 'г', 'х', 'и', 'й', 'к', 'л', 'м', 'н', 'о', //
    'п', 'я', 'р', 'с', 'т', 'у', 'ж', 'в', 'ь', 'ы', 'з', 'ш', 'э', 'щ', 'ч', 'ъ', //
    'Ю', 'А', 'Б', 'Ц', 'Д', 'Е', 'Ф', 'Г', 'Х', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', //
    'П', 'Я', 'Р', 'С', 'Т', 'У', 'Ж', 'В', 'Ь', 'Ы', 'З', 'Ш', 'Э', 'Щ', 'Ч', 'Ъ',
];

/// 0x80..0x8F: 2x2 quadrants; bit 0 top right, 1 top left, 2 bottom right, 3 bottom left.
const ZX_BLOCKS: [char; 16] =
    [' ', '▝', '▘', '▀', '▗', '▐', '▚', '▜', '▖', '▞', '▌', '▛', '▄', '▟', '▙', '█'];

/// Keywords 0xA3..0xFF (0xA3, 0xA4: the 128K `SPECTRUM` and `PLAY`).
const ZX_TOKENS: [&str; 93] = [
    "SPECTRUM", "PLAY", "RND", "INKEY$", "PI", "FN", "POINT", "SCREEN$", "ATTR", "AT", "TAB", "VAL$", "CODE",
    "VAL", "LEN", "SIN", "COS", "TAN", "ASN", "ACS", "ATN", "LN", "EXP", "INT", "SQR", "SGN", "ABS", "PEEK",
    "IN", "USR", "STR$", "CHR$", "NOT", "BIN", "OR", "AND", "<=", ">=", "<>", "LINE", "THEN", "TO", "STEP",
    "DEF FN", "CAT", "FORMAT", "MOVE", "ERASE", "OPEN #", "CLOSE #", "MERGE", "VERIFY", "BEEP", "CIRCLE",
    "INK", "PAPER", "FLASH", "BRIGHT", "INVERSE", "OVER", "OUT", "LPRINT", "LLIST", "STOP", "READ", "DATA",
    "RESTORE", "NEW", "BORDER", "CONTINUE", "DIM", "REM", "FOR", "GO TO", "GO SUB", "INPUT", "LOAD", "LIST",
    "LET", "PAUSE", "NEXT", "POKE", "PRINT", "PLOT", "RUN", "SAVE", "RANDOMIZE", "IF", "CLS", "DRAW", "CLEAR",
    "RETURN", "COPY",
];

/// The BASIC keyword of a ZX byte (0xA3..0xFF), without spaces.
pub fn zx_token(b: u8) -> Option<&'static str> {
    b.checked_sub(0xA3).map(|i| ZX_TOKENS[i as usize])
}

/// One byte as one character cell. CP866 is [`cp866_to_char`] with its own
/// glyphs for control bytes and 0x7F. In CP1251 and KOI8-R, control bytes and
/// 0x7F show as `'.'`. In ZX, control bytes show as `'.'`, and so does a
/// keyword byte, because it takes several cells.
pub fn decode_cell(enc: Encoding, b: u8) -> char {
    match enc {
        Encoding::Cp866 => cp866_to_char(b),
        _ if b < 0x20 => '.',
        Encoding::Cp1251 | Encoding::Koi8r | Encoding::Utf8 if b == 0x7F => '.',
        // A multi-byte UTF-8 character can't sit in one cell per byte.
        Encoding::Utf8 if b >= 0x80 => '.',
        _ if b < 0x80 && enc != Encoding::Zx => b as char,
        Encoding::Cp1251 if b < 0xC0 => CP1251_HI[(b - 0x80) as usize],
        Encoding::Cp1251 => char::from_u32(0x0410 + (b - 0xC0) as u32).unwrap_or('.'),
        Encoding::Koi8r => KOI8R_HI[(b - 0x80) as usize],
        _ => match b {
            0x60 => '£',
            0x7F => '©',
            0x20..=0x7E => b as char,
            0x80..=0x8F => ZX_BLOCKS[(b - 0x80) as usize],
            0x90..=0xA2 => (b'A' + (b - 0x90)) as char,
            _ => '.',
        },
    }
}

/// Appends byte `b` decoded to `out`. A ZX keyword is spelled out as the ROM
/// lists it: a space before it when it is a command or operator word (0xC5 on,
/// and the 128K 0xA3/0xA4) starting with a letter and `out` does not end in a
/// space or is empty; a space after it when it ends with a letter or `$`.
pub fn decode_char(enc: Encoding, b: u8, out: &mut String) {
    let Some(tok) = zx_token(b).filter(|_| enc == Encoding::Zx) else {
        out.push(decode_cell(enc, b));
        return;
    };
    let command = !(0xA5..0xC5).contains(&b);
    let starts_letter = tok.starts_with(|c: char| c.is_ascii_alphabetic());
    if command && starts_letter && !out.is_empty() && !out.ends_with(' ') {
        out.push(' ');
    }
    out.push_str(tok);
    if tok.ends_with(|c: char| c.is_ascii_alphabetic() || c == '$') {
        out.push(' ');
    }
}

/// `data` decoded with [`decode_char`]; UTF-8 is decoded as a whole (see [`utf8_chars`]).
pub fn decode(enc: Encoding, data: &[u8]) -> String {
    if enc == Encoding::Utf8 {
        return utf8_chars(data).collect();
    }
    let mut s = String::new();
    for &b in data {
        decode_char(enc, b, &mut s);
    }
    s
}

/// `true` when `data` reads as UTF-8 text: no NUL byte and valid UTF-8; a
/// sequence cut at the very end counts (a 4 MiB cut can split one).
pub fn is_utf8_text(data: &[u8]) -> bool {
    !data.contains(&0)
        && match std::str::from_utf8(data) {
            Ok(_) => true,
            Err(e) => e.error_len().is_none(),
        }
}

/// The encoding a viewer opens `data` in when `kept` is the one chosen with F8:
/// UTF-8 text with non-ASCII characters (a BOM too) opens as UTF-8; other data
/// falls back from UTF-8 to CP866; ZX is kept as chosen.
pub fn auto(kept: Encoding, data: &[u8]) -> Encoding {
    if kept == Encoding::Zx {
        kept
    } else if is_utf8_text(data) && (kept == Encoding::Utf8 || !data.is_ascii()) {
        Encoding::Utf8
    } else if kept == Encoding::Utf8 {
        Encoding::Cp866
    } else {
        kept
    }
}

/// The characters of UTF-8 `data`: a leading BOM is dropped, every invalid
/// byte becomes `'.'`, control characters other than CR, LF and tab become `'.'`.
pub fn utf8_chars(data: &[u8]) -> impl Iterator<Item = char> + '_ {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    data.utf8_chunks().flat_map(|c| {
        let valid = c.valid().chars().map(|ch| match ch {
            '\r' | '\n' | '\t' => ch,
            _ if ch.is_control() => '.',
            _ => ch,
        });
        valid.chain(std::iter::repeat_n('.', c.invalid().len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_decode() {
        assert_eq!(decode(Encoding::Utf8, "\u{feff}Ёж £".as_bytes()), "Ёж £");
        assert_eq!(decode(Encoding::Utf8, b"a\xC3b\x07"), "a.b.");
        assert_eq!(decode_cell(Encoding::Utf8, b'A'), 'A');
        assert_eq!(decode_cell(Encoding::Utf8, 0xD0), '.');
        assert_eq!(decode_cell(Encoding::Utf8, 0x01), '.');
    }

    #[test]
    fn auto_picks_utf8_for_utf8_text() {
        let utf8 = "Привет".as_bytes();
        assert_eq!(auto(Encoding::Cp866, utf8), Encoding::Utf8);
        assert_eq!(auto(Encoding::Koi8r, utf8), Encoding::Utf8);
        assert_eq!(auto(Encoding::Zx, utf8), Encoding::Zx);
        // Cut inside the last character (the 4 MiB limit) is still UTF-8.
        assert_eq!(auto(Encoding::Cp866, &utf8[..utf8.len() - 1]), Encoding::Utf8);
        // CP866 text, a NUL byte, plain ASCII.
        let cp866 = [0xAF, 0xE0, 0xA8, 0xA2, 0xA5, 0xE2];
        assert_eq!(auto(Encoding::Utf8, &cp866), Encoding::Cp866);
        assert_eq!(auto(Encoding::Cp1251, &cp866), Encoding::Cp1251);
        assert_eq!(auto(Encoding::Cp866, b"\xD0\x9F\x00"), Encoding::Cp866);
        assert_eq!(auto(Encoding::Utf8, b"\xD0\x9F\x00"), Encoding::Cp866);
        assert_eq!(auto(Encoding::Koi8r, b"abc"), Encoding::Koi8r);
        assert_eq!(auto(Encoding::Utf8, b"abc"), Encoding::Utf8);
    }

    #[test]
    fn cycle_and_labels() {
        let mut e = Encoding::default();
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(e.label());
            e = e.next();
        }
        assert_eq!(seen, ["CP866", "CP1251", "KOI8-R", "UTF-8", "ZX"]);
        assert_eq!(e, Encoding::Cp866);
    }

    #[test]
    fn cp1251_samples() {
        assert_eq!(decode_cell(Encoding::Cp1251, 0xC0), 'А');
        assert_eq!(decode_cell(Encoding::Cp1251, 0xFF), 'я');
        assert_eq!(decode_cell(Encoding::Cp1251, 0xA8), 'Ё');
        assert_eq!(decode_cell(Encoding::Cp1251, 0xB8), 'ё');
        assert_eq!(decode_cell(Encoding::Cp1251, 0xB9), '№');
        assert_eq!(decode_cell(Encoding::Cp1251, b'A'), 'A');
        assert_eq!(decode_cell(Encoding::Cp1251, 0x01), '.');
        assert_eq!(decode_cell(Encoding::Cp1251, 0x7F), '.');
    }

    #[test]
    fn koi8r_samples() {
        assert_eq!(decode_cell(Encoding::Koi8r, 0xC1), 'а');
        assert_eq!(decode_cell(Encoding::Koi8r, 0xE1), 'А');
        assert_eq!(decode_cell(Encoding::Koi8r, 0xFF), 'Ъ');
        assert_eq!(decode_cell(Encoding::Koi8r, 0xA3), 'ё');
        assert_eq!(decode_cell(Encoding::Koi8r, 0xB3), 'Ё');
        assert_eq!(decode_cell(Encoding::Koi8r, 0x80), '─');
        assert_eq!(decode_cell(Encoding::Koi8r, b'z'), 'z');
    }

    #[test]
    fn cp866_is_the_old_table() {
        for b in 0..=255u8 {
            assert_eq!(decode_cell(Encoding::Cp866, b), cp866_to_char(b));
        }
    }

    #[test]
    fn zx_samples() {
        let z = |b| decode_cell(Encoding::Zx, b);
        assert_eq!(z(0x60), '£');
        assert_eq!(z(0x7F), '©');
        assert_eq!(z(b'a'), 'a');
        assert_eq!(z(0x80), ' ');
        assert_eq!(z(0x81), '▝');
        assert_eq!(z(0x82), '▘');
        assert_eq!(z(0x84), '▗');
        assert_eq!(z(0x88), '▖');
        assert_eq!(z(0x8F), '█');
        assert_eq!(z(0x90), 'A');
        assert_eq!(z(0xA2), 'S');
        assert_eq!(z(0x0D), '.');
        assert_eq!(z(0xF5), '.');
        assert_eq!(zx_token(0xF5), Some("PRINT"));
        assert_eq!(zx_token(0xA3), Some("SPECTRUM"));
        assert_eq!(zx_token(0xA4), Some("PLAY"));
        assert_eq!(zx_token(0xA5), Some("RND"));
        assert_eq!(zx_token(0xCE), Some("DEF FN"));
        assert_eq!(zx_token(0xFF), Some("COPY"));
        assert_eq!(zx_token(0xA2), None);
        assert_eq!(decode(Encoding::Zx, &[0xF5]), "PRINT ");
    }

    #[test]
    fn zx_keyword_spacing() {
        // PRINT RND*10: no space before a function
        assert_eq!(decode(Encoding::Zx, &[0xF5, 0xA5, b'*', b'1']), "PRINT RND *1");
        // 1 TO 2, a<>b: a command word gets a leading space, an operator none
        assert_eq!(decode(Encoding::Zx, b"1\xCC2"), "1 TO 2");
        assert_eq!(decode(Encoding::Zx, b"a\xC9b"), "a<>b");
        assert_eq!(decode(Encoding::Zx, b"a$=\xA6"), "a$=INKEY$ ");
        assert_eq!(decode(Encoding::Zx, &[0xD3, b'4']), "OPEN #4");
        assert_eq!(decode(Encoding::Cp866, &[0xF5]), "ї");
    }
}
