/// A file as stored on a ZX Spectrum disk (TR-DOS layout).
///
/// For a BASIC program (type `B`) TR-DOS keeps the whole length (program and
/// variables, the bytes `LOAD` reads; the `0x80 0xAA line` autostart tail
/// follows them) in `start` (catalog +9) and the program alone, without the
/// variables, in `length` (+11): see [`ZxFile::data_len`] and
/// [`ZxFile::prog_len`]. Other types keep the start address and the length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZxFile {
    /// 8 bytes (up to 10 for TAP).
    pub name: Vec<u8>,
    pub typ: u8,
    pub start: u16,
    pub length: u16,
    pub sectors: u8,
    pub line: Option<u16>,
    /// `sectors * 256` bytes.
    pub body: Vec<u8>,
}

impl ZxFile {
    /// Name padded with spaces / truncated to 8 bytes.
    pub fn name8(&self) -> [u8; 8] {
        let mut n = [b' '; 8];
        let k = self.name.len().min(8);
        n[..k].copy_from_slice(&self.name[..k]);
        n
    }

    /// Bytes of data: for BASIC the whole length (program and variables,
    /// see [`basic_lengths`]), else `length`. May be more than the body holds.
    pub fn data_len(&self) -> usize {
        match self.typ {
            b'B' => basic_lengths(self.start, self.length, &self.body).0,
            _ => usize::from(self.length),
        }
    }

    /// The data: the first [`ZxFile::data_len`] bytes of the body (fewer
    /// when the body is shorter).
    pub fn data(&self) -> &[u8] {
        &self.body[..self.data_len().min(self.body.len())]
    }

    /// BASIC: the program without the variables (see [`basic_lengths`]), at
    /// most the data the body holds.
    pub fn prog_len(&self) -> usize {
        basic_lengths(self.start, self.length, &self.body).1.min(self.data().len())
    }
}

/// `(whole length, program length)` of a TR-DOS BASIC file with catalog
/// fields `start` (+9) and `length` (+11) and data `body`. TR-DOS keeps the
/// whole length (program and variables; the `0x80 0xAA line` tail follows
/// them) in `start` and the program in `length`. Files written by zxsn 2.0
/// and older have them the other way round (start the program, length the
/// whole, the tail after `length`): such a file, `length > start` with the
/// tail at `length` and none at `start`, is read that way. The program is
/// never longer than the whole.
pub fn basic_lengths(start: u16, length: u16, body: &[u8]) -> (usize, usize) {
    let (s, l) = (usize::from(start), usize::from(length));
    let tail_at = |o: usize| body.get(o..o + 2) == Some(&[0x80, 0xAA][..]);
    if l > s && tail_at(l) && !tail_at(s) {
        (l, s)
    } else {
        (s, l.min(s))
    }
}

/// The `(start, length)` catalog fields of a file of type `typ` with `len`
/// bytes of data: BASIC `(len, prog_len)`, else `(start, len)`. `param` is
/// the program length for BASIC (a tape header's param 2), else the start.
pub fn catalog_fields(typ: u8, param: u16, len: usize) -> (u16, u16) {
    let len = len.min(u16::MAX as usize) as u16;
    if typ == b'B' {
        (len, param)
    } else {
        (param, len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(typ: u8, start: u16, length: u16, body: usize) -> ZxFile {
        ZxFile { name: b"x".to_vec(), typ, start, length, sectors: 1, line: None, body: vec![0; body] }
    }

    #[test]
    fn basic_keeps_the_whole_length_in_start() {
        // HDE's boot.B: 170 bytes in all, a 6-byte program
        let b = f(b'B', 170, 6, 256);
        assert_eq!((b.data_len(), b.prog_len(), b.data().len()), (170, 6, 170));
        // a broken entry: the program longer than the data is cut to it
        assert_eq!(f(b'B', 248, 65535, 256).prog_len(), 248);
        let c = f(b'C', 32768, 300, 512);
        assert_eq!((c.data_len(), c.data().len()), (300, 300));
        // a body shorter than the length
        assert_eq!(f(b'C', 0, 300, 256).data().len(), 256);
        assert_eq!(catalog_fields(b'B', 6, 170), (170, 6));
        assert_eq!(catalog_fields(b'C', 32768, 300), (32768, 300));
    }
}
