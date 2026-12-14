//! TR-DOS catalog structures (sector 9 info block and 16-byte entries).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirEntry {
    pub name: [u8; 8],
    pub typ: u8,
    pub start: u16,
    pub length: u16,
    pub sectors: u8,
    pub first_sector: u8,
    pub first_track: u8,
}

impl DirEntry {
    pub fn from_bytes(b: &[u8; 16]) -> Self {
        DirEntry {
            name: b[0..8].try_into().unwrap(),
            typ: b[8],
            start: u16::from_le_bytes([b[9], b[10]]),
            length: u16::from_le_bytes([b[11], b[12]]),
            sectors: b[13],
            first_sector: b[14],
            first_track: b[15],
        }
    }

    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0..8].copy_from_slice(&self.name);
        b[8] = self.typ;
        b[9..11].copy_from_slice(&self.start.to_le_bytes());
        b[11..13].copy_from_slice(&self.length.to_le_bytes());
        b[13] = self.sectors;
        b[14] = self.first_sector;
        b[15] = self.first_track;
        b
    }

    pub fn is_deleted(&self) -> bool {
        self.name[0] == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskInfo {
    /// 0xE1
    pub first_free_sector: u8,
    /// 0xE2
    pub first_free_track: u8,
    /// 0xE3
    pub disk_type: u8,
    /// 0xE4
    pub files: u8,
    /// 0xE5, little endian
    pub free: u16,
    /// 0xF4
    pub deleted: u8,
    /// 0xF5..0xFF: 8 bytes TR-DOS shows, then 3 it does not use (see `label_text`)
    pub label: [u8; 11],
}

impl DiskInfo {
    pub fn from_sector9(s: &[u8; 256]) -> Self {
        DiskInfo {
            first_free_sector: s[0xE1],
            first_free_track: s[0xE2],
            disk_type: s[0xE3],
            files: s[0xE4],
            free: u16::from_le_bytes([s[0xE5], s[0xE6]]),
            deleted: s[0xF4],
            label: s[0xF5..0x100].try_into().unwrap(),
        }
    }

    /// The label as text: the 8 standard bytes, then the 3 extra ones up to the first byte
    /// that is not printable ASCII (older images keep zeros or junk there); trailing
    /// spaces dropped.
    pub fn label_text(&self) -> String {
        let tail = self.label[8..].iter().take_while(|b| (0x20..=0x7E).contains(*b)).count();
        crate::zx_name_display(&self.label[..8 + tail]).trim_end().to_string()
    }

    /// Writes only the fields this struct owns; other bytes are left as is.
    pub fn write_to(&self, s: &mut [u8; 256]) {
        s[0xE1] = self.first_free_sector;
        s[0xE2] = self.first_free_track;
        s[0xE3] = self.disk_type;
        s[0xE4] = self.files;
        s[0xE5..0xE7].copy_from_slice(&self.free.to_le_bytes());
        s[0xF4] = self.deleted;
        s[0xF5..0x100].copy_from_slice(&self.label);
    }
}

pub fn is_trdos(s9: &[u8; 256]) -> bool {
    matches!(s9[0xE3], 0x16..=0x19) && s9[0xE4] <= 142 && s9[0xE7] == 0x10
}
