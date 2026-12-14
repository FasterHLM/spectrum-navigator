//! CP866 decoding for display of ZX file names.

const BOX: [char; 48] = [
    '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕', '╣', '║', '╗', '╝', '╜', '╛', '┐', //
    '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦', '╠', '═', '╬', '╧', //
    '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐', '▀',
];

const TAIL: [char; 16] = [
    'Ё', 'ё', 'Є', 'є', 'Ї', 'ї', 'Ў', 'ў', '°', '∙', '·', '√', '№', '¤', '■', '\u{a0}',
];

/// Decode one CP866 byte. Control bytes (0x00..0x1F) and 0x7F show as `'.'`.
pub fn cp866_to_char(b: u8) -> char {
    match b {
        0x00..=0x1F | 0x7F => '.',
        0x20..=0x7E => b as char,
        0x80..=0xAF => char::from_u32(0x0410 + (b - 0x80) as u32).unwrap(),
        0xB0..=0xDF => BOX[(b - 0xB0) as usize],
        0xE0..=0xEF => char::from_u32(0x0440 + (b - 0xE0) as u32).unwrap(),
        0xF0..=0xFF => TAIL[(b - 0xF0) as usize],
    }
}

/// Inverse of [`cp866_to_char`] for typed text; characters CP866 lacks become `?`.
pub fn char_to_cp866(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        _ => (0x80..=0xFFu8).find(|&b| cp866_to_char(b) == c).unwrap_or(b'?'),
    }
}

/// CP437 0x80..0xFF, then 0xE0..0xFF (0xB0..0xDF are the box characters of CP866 too).
const CP437_HIGH: [char; 48] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', //
    'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', //
    'á', 'í', 'ó', 'ú', 'ñ', 'Ñ', 'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»',
];
const CP437_TAIL: [char; 32] = [
    'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩', //
    '≡', '±', '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{a0}',
];

/// Decode one CP437 byte (the code page of zip names in zip tools that do not say
/// theirs; zxart.ee lists the files of its archives so).
pub fn cp437_to_char(b: u8) -> char {
    match b {
        0x00..=0x7F => b as char,
        0x80..=0xAF => CP437_HIGH[(b - 0x80) as usize],
        0xB0..=0xDF => BOX[(b - 0xB0) as usize],
        0xE0..=0xFF => CP437_TAIL[(b - 0xE0) as usize],
    }
}

/// The upper half of CP850 (DOS Western Europe: `ã` 0xC6, as Portuguese and
/// Spanish zips' names have it).
const CP850_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";

/// Decode one CP850 byte.
pub fn cp850_to_char(b: u8) -> char {
    if b < 0x80 {
        return b as char;
    }
    CP850_HIGH.chars().nth(usize::from(b - 0x80)).unwrap_or('?')
}

pub fn zx_name_display(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| cp866_to_char(b)).collect()
}

#[cfg(test)]
mod tests {

    #[test]
    fn cp850_reads_western_dos_names() {
        // `impressÆo` in CP437: `impressão` (AERI's zip on zxart.ee).
        let name: String = b"impress\xC6o".iter().map(|&b| super::cp850_to_char(b)).collect();
        assert_eq!(name, "impressão");
        assert_eq!(super::cp850_to_char(0x80), 'Ç');
        assert_eq!(super::cp850_to_char(0xA4), 'ñ');
        assert_eq!(super::cp850_to_char(0xFF), '\u{a0}');
        assert_eq!(super::cp850_to_char(b'A'), 'A');
    }

    use super::*;

    #[test]
    fn table_samples() {
        assert_eq!(cp866_to_char(b'A'), 'A');
        assert_eq!(cp866_to_char(0x01), '.');
        assert_eq!(cp866_to_char(0x80), 'А');
        assert_eq!(cp866_to_char(0xAF), 'п');
        assert_eq!(cp866_to_char(0xB0), '░');
        assert_eq!(cp866_to_char(0xDF), '▀');
        assert_eq!(cp866_to_char(0xE0), 'р');
        assert_eq!(cp866_to_char(0xEF), 'я');
        assert_eq!(cp866_to_char(0xF0), 'Ё');
        assert_eq!(cp866_to_char(0xF1), 'ё');
        assert_eq!(cp866_to_char(0xFC), '№');
        assert_eq!(char_to_cp866('A'), b'A');
        assert_eq!(char_to_cp866('Я'), 0x9F);
        assert_eq!(char_to_cp866('я'), 0xEF);
        assert_eq!(char_to_cp866('日'), b'?');
        assert_eq!(zx_name_display(&[0x8F, 0x80, 0x01]), "ПА.");
    }
}
