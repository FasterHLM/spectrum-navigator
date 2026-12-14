//! Hobeta (`.$x`) file container: 17-byte header + body.

use crate::cp866::cp866_to_char;
use crate::pcname::RESERVED;
use crate::zxfile::ZxFile;

/// Checksum over header bytes 0..15: sum of (257*h[i] + i) mod 65536.
pub fn checksum(h: &[u8; 17]) -> u16 {
    let mut s: u32 = 0;
    for (i, &b) in h.iter().take(15).enumerate() {
        s += 257 * b as u32 + i as u32;
    }
    (s % 65536) as u16
}

pub fn header(f: &ZxFile) -> [u8; 17] {
    let mut h = [0u8; 17];
    h[..8].copy_from_slice(&f.name8());
    h[8] = f.typ;
    h[9..11].copy_from_slice(&f.start.to_le_bytes());
    h[11..13].copy_from_slice(&f.length.to_le_bytes());
    h[13] = 0;
    h[14] = f.sectors;
    let c = checksum(&h);
    h[15..17].copy_from_slice(&c.to_le_bytes());
    h
}

/// Parse a Hobeta file; `None` if too short or the checksum is wrong.
pub fn parse(data: &[u8]) -> Option<ZxFile> {
    if data.len() < 17 {
        return None;
    }
    let h: [u8; 17] = data[..17].try_into().ok()?;
    if checksum(&h) != u16::from_le_bytes([h[15], h[16]]) {
        return None;
    }
    let sectors = h[14];
    let mut body = data[17..].to_vec();
    body.resize(sectors as usize * 256, 0);
    Some(ZxFile {
        name: h[..8].to_vec(),
        typ: h[8],
        start: u16::from_le_bytes([h[9], h[10]]),
        length: u16::from_le_bytes([h[11], h[12]]),
        sectors,
        line: None,
        body,
    })
}

/// Convert a TR-DOS name to a PC-safe name part (case preserved).
pub fn hob2pc(name: &[u8]) -> String {
    let start = name.iter().position(|&b| b != b' ').unwrap_or(name.len());
    let end = name.iter().rposition(|&b| b != b' ').map_or(start, |p| p + 1);
    let trimmed = &name[start..end];
    let mut bytes = trimmed.to_vec();
    let lower: String = trimmed.iter().map(|&b| (b as char).to_ascii_lowercase()).collect();
    if RESERVED.contains(&lower.as_str()) {
        bytes.extend_from_slice(trimmed);
    }
    bytes.iter().map(|&b| pc_char(b)).collect()
}

/// One TR-DOS byte as a PC file-name character (the mapping of `hob2pc`).
pub(crate) fn pc_char(b: u8) -> char {
    match b {
        b' ' => '_',
        b'.' | b':' | b',' | b'\\' | b'/' | b'?' | b'*' | b'>' | b'<' | b'+' | b'"' | b'\''
        | b'|' => '-',
        0x00..=0x09 => (b'0' + b) as char,
        0x0A..=0x1F => (b'A' + b - 0x0A) as char,
        0x21..=0x7E => b as char,
        _ => cp866_to_char(b),
    }
}

/// PC file name as `hobSave` builds it: `name.$t`, `raw` appends `!`.
pub fn pc_file_name(f: &ZxFile, raw: bool) -> String {
    let mut name = hob2pc(&f.name8()).to_lowercase();
    if name.is_empty() {
        name = "________".to_string();
    }
    let t = pc_char(f.typ).to_lowercase().next().unwrap_or('_');
    let mut s = format!("{name}.${t}");
    if raw {
        s.push('!');
    }
    s
}
