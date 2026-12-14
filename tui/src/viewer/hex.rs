//! Hex view: offset, hex bytes, characters (CP866 or another encoding).

use zxsn_core::encoding::{decode_cell, Encoding};

/// 16 bytes per row from 78 columns up, 8 otherwise.
pub fn bytes_per_row(width: u16) -> usize {
    if width >= 78 {
        16
    } else {
        8
    }
}

/// Row `row` of `data` with `n` bytes per row (the last row is padded).
pub fn line(data: &[u8], row: usize, n: usize) -> String {
    line_in(data, row, n, Encoding::Cp866)
}

/// [`line`] with the characters in encoding `enc`, one cell per byte.
pub fn line_in(data: &[u8], row: usize, n: usize, enc: Encoding) -> String {
    let start = row * n;
    let chunk = &data[start.min(data.len())..(start + n).min(data.len())];
    let mut s = format!("{start:08X} ");
    for i in 0..n {
        if i > 0 && i % 8 == 0 {
            s.push(' ');
        }
        match chunk.get(i) {
            Some(b) => s.push_str(&format!(" {b:02X}")),
            None => s.push_str("   "),
        }
    }
    s.push_str("  ");
    s.extend(chunk.iter().map(|&b| decode_cell(enc, b)));
    s
}

pub fn rows(len: usize, n: usize) -> usize {
    len.div_ceil(n)
}

/// Column of the first hex digit of byte `i` of a row (see [`line_in`]).
pub fn hex_col(i: usize) -> usize {
    9 + i * 3 + i / 8 + 1
}

/// Column of the character of byte `i` in a row of `n` bytes.
pub fn char_col(n: usize, i: usize) -> usize {
    9 + n * 3 + n.saturating_sub(1) / 8 + 2 + i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_format() {
        let d: Vec<u8> = (0x40..0x4A).collect();
        assert_eq!(
            line(&d, 0, 16),
            "00000000  40 41 42 43 44 45 46 47  48 49                    @ABCDEFGHI"
        );
        assert_eq!(line(&d, 1, 8), "00000008  48 49                    HI");
        assert_eq!(line(&[0x01, 0x8F], 0, 8), "00000000  01 8F                    .П");
        assert_eq!(rows(10, 8), 2);
        // The columns of the highlight match the row text.
        let s = line(&d, 0, 16);
        for i in [0usize, 7, 8, 9] {
            let c: Vec<char> = s.chars().collect();
            assert_eq!(c[hex_col(i)], format!("{:02X}", d[i]).chars().next().unwrap(), "hex {i}");
            assert_eq!(c[char_col(16, i)], d[i] as char, "char {i}");
        }
        let s8 = line(&d, 0, 8);
        assert_eq!(s8.chars().nth(char_col(8, 3)), Some(d[3] as char));
    }
}
