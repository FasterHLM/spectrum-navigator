//! CP866 for FAT short (8.3) names that have no long name.

use crate::{char_to_cp866, cp866_to_char};

#[derive(Debug)]
pub(crate) struct Cp866;

pub(crate) static CP866: Cp866 = Cp866;

impl fatfs::OemCpConverter for Cp866 {
    fn decode(&self, b: u8) -> char {
        cp866_to_char(b)
    }

    fn encode(&self, c: char) -> Option<u8> {
        match char_to_cp866(c) {
            b'?' if c != '?' => None,
            b => Some(b),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fatfs::OemCpConverter;

    #[test]
    fn cp866_both_ways() {
        assert_eq!(CP866.decode(0x8F), 'П');
        assert_eq!(CP866.decode(b'A'), 'A');
        assert_eq!(CP866.encode('П'), Some(0x8F));
        assert_eq!(CP866.encode('?'), Some(b'?'));
        assert_eq!(CP866.encode('€'), None);
    }
}
