//! A small synthetic Opus Discovery disk (40 tracks, three files).
#![allow(dead_code)]

pub const BASIC: &[u8] = &[0, 10, 4, 0, 0xF1, b'a', b'=', b'1', 0x0D];

pub fn put(img: &mut [u8], sector: usize, data: &[u8]) {
    let at = (sector + 1) * 256;
    img[at..at + data.len()].copy_from_slice(data);
}

pub fn record(img: &mut [u8], i: usize, name: &[u8; 10], first: u16, last: u16, total: usize) {
    let at = 256 + i * 16;
    let a = ((total - 1) & 0xFF) as u16;
    img[at..at + 2].copy_from_slice(&a.to_le_bytes());
    img[at + 2..at + 4].copy_from_slice(&first.to_le_bytes());
    img[at + 4..at + 6].copy_from_slice(&last.to_le_bytes());
    img[at + 6..at + 16].copy_from_slice(name);
}

/// A 40-track disk: a BASIC program `hello` (autostart line 10, sector 7), a
/// code file `code` (300 bytes at 32768, sectors 8-9) and a number array.
pub fn disk() -> Vec<u8> {
    let mut d = vec![0xE5u8; 40 * 18 * 256];
    d[..4].copy_from_slice(&[0x18, 0x05, 0x28, 0x12]);
    d[256..262].copy_from_slice(&[0xFF, 0, 0, 0, 6, 0]);
    d[262..272].copy_from_slice(b"TESTDISK  ");
    let mut basic = vec![0u8];
    basic.extend_from_slice(&(BASIC.len() as u16).to_le_bytes());
    basic.extend_from_slice(&10u16.to_le_bytes());
    basic.extend_from_slice(&(BASIC.len() as u16).to_le_bytes());
    basic.extend_from_slice(BASIC);
    put(&mut d, 7, &basic);
    record(&mut d, 1, b"hello     ", 7, 7, basic.len());
    let mut code = vec![3u8, 0x2C, 0x01, 0x00, 0x80, 0, 0];
    code.extend((0..300).map(|i| i as u8));
    put(&mut d, 8, &code);
    record(&mut d, 2, b"code      ", 8, 9, code.len());
    let arr = [1u8, 3, 0, 0x41, 0, 0, 0, 1, 2, 3];
    put(&mut d, 10, &arr);
    record(&mut d, 3, b"nums      ", 10, 10, arr.len());
    d
}

