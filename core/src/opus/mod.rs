//! Opus Discovery (Opus Supplies, 1984) disk images (`.opd`, `.opu`).
//!
//! The rules below were reconstructed from the sample images and checked
//! against 149 real ones (see `core/tests/disk_sweep.rs`; Fuse, ZXSP and
//! Spectaculator read the same container: the sectors of 256 bytes one after
//! another, 18 a track). dskmanager-rust's `opus.rs` agrees with them, except
//! that it masks word 0 of a record to 12 bits where SN wants its high byte 0:
//!
//! - The image is the disk sector by sector: 40 tracks of one side (184320
//!   bytes), 80 tracks (368640) or 80 tracks of two sides (737280). Byte 2 of
//!   the first sector (the `18 05 nn 12` boot code) is the number of tracks.
//! - The first 256 bytes are the boot sector; byte 4 bit 4 marks two sides.
//!   Logical sector `n` (the numbers the directory uses) is physical sector
//!   `s = n + 1` counted through all tracks of side 0, then side 1, while the
//!   image keeps the two sides of a track together: it lies at byte
//!   `((s / 18 % tracks * sides + s / (tracks * 18)) * 18 + s % 18) * 256`
//!   (on one side simply `s * 256`; checked on the six two-sided samples).
//! - The directory starts at logical sector 0. Its records are 16 bytes: three
//!   little-endian words, then a 10-byte name. Record 0 is the disk: the name
//!   is the disk label, words `00FF`, `0000` (first sector) and the last sector
//!   of the directory (6 on a full disk: 7 sectors, 111 files; 3 or 1 on
//!   smaller ones). A name starting with `E5` is a free record (the disk is
//!   formatted with `E5`).
//! - File record: word 0 = bytes in the last sector minus 1 (low byte; the
//!   high byte is 0), word 1 = first sector, word 2 = last sector. A file is
//!   contiguous: its size with the header is
//!   `(last - first) * 256 + word0 + 1` (checked with the header length of
//!   every file of the samples).
//! - The file starts with a 7-byte Spectrum tape header: type (0 program,
//!   1 number array, 2 character array, 3 code), length, parameter 1 (the
//!   autostart line of a program, the start of code), parameter 2 (the
//!   length of the program without variables), all words little-endian. The
//!   data follows.
//! - No allocation map was found: the free space is what the files and the
//!   directory leave of the disk.
//! - Boot sector (all samples): `18 05`, tracks, 18, flags (`0x40` 256-byte
//!   sectors, `0x10` two sides), two id bytes, the same 24 bytes of geometry
//!   loader, `FF` to the end. After the files the directory holds the end
//!   marker(s) `FF 00`, number of sectors of the disk, `FF FF`, the label
//!   (1 on 111 of 149 disks, up to 51 on others); free records are `E5`.
//!   Programs without an autostart carry a line of `0x8000` or more.
//! - Writing keeps the directory dense and sorted by first sector with one
//!   marker; a new file goes to the start of the largest gap.

use crate::zxfile::catalog_fields;
use crate::{zx_name_display, Error, Result, ZxFile};

const SECTOR: usize = 256;
const SECTORS_PER_TRACK: usize = 18;
/// Bytes of the tape header every file starts with.
pub const HEADER: usize = 7;
const RECORD: usize = 16;
pub(crate) const MAX_ZX_BODY: usize = 65280;

mod write;
pub(crate) use write::name10;

fn bad(msg: &str) -> Error {
    Error::Format(format!("Opus Discovery: {msg}"))
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// A directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusEntry {
    pub name: [u8; 10],
    /// First and last logical sector.
    pub first: u16,
    pub last: u16,
    /// Bytes of the file with its 7-byte header; 0 when the extent is damaged.
    pub total: u32,
    /// Type of the tape header (0-3; 255 for none or an unknown one).
    pub kind: u8,
    pub param1: u16,
    pub param2: u16,
    /// Bytes of data of a file with a header.
    pub hlen: u32,
    /// The extent lies inside the disk.
    pub ok: bool,
}

impl OpusEntry {
    /// Bytes of data after the header.
    pub fn size(&self) -> u32 {
        if self.known() {
            self.hlen
        } else {
            self.total
        }
    }

    /// The header has a type of a Spectrum file.
    pub fn known(&self) -> bool {
        self.ok && self.kind <= 3
    }

    /// Letter of the type as a tape shows it: `P`, `N`, `C` (character
    /// array), `B` (bytes); `?` for a damaged or unknown one.
    pub fn letter(&self) -> char {
        match (self.known(), self.kind) {
            (true, 0) => 'P',
            (true, 1) => 'N',
            (true, 2) => 'C',
            (true, 3) => 'B',
            _ if self.ok => 'D',
            _ => '?',
        }
    }

    /// The name for the panel, without trailing spaces.
    pub fn display_name(&self) -> String {
        name_text(&self.name)
    }
}

fn name_text(name: &[u8]) -> String {
    let shown: Vec<u8> = name.iter().map(|&c| if c < 0x20 { b' ' } else { c }).collect();
    zx_name_display(&shown).trim_end().to_string()
}

/// A file read from the disk: its name, the tape header and the data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusFile {
    pub name: [u8; 10],
    /// Type of the header (0 program, 1 number array, 2 character array, 3
    /// code; other: no header, `data` is all the file holds).
    pub kind: u8,
    pub param1: u16,
    pub param2: u16,
    pub data: Vec<u8>,
}

impl OpusFile {
    /// The type letter as a tape shows it (`D` for a file without a header).
    pub fn letter(&self) -> u8 {
        match self.kind {
            0 => b'P',
            1 => b'N',
            2 => b'C',
            3 => b'B',
            _ => b'D',
        }
    }

    /// The name for messages.
    pub fn display_name(&self) -> String {
        name_text(&self.name)
    }

    /// As a tape/TR-DOS file: a program → `B` (line = parameter 1, the
    /// `0x80 0xAA line` tail, length = parameter 2), arrays → `D` (the
    /// header's parameter 1 as start), code → `C` at its address; a file
    /// without a header is code at 0. `TooLarge` past 65280 bytes.
    pub fn to_zx(&self) -> Result<ZxFile> {
        let (typ, start, line) = match self.kind {
            0 => (b'B', self.param2, Some(self.param1)),
            1 | 2 => (b'D', self.param1, None),
            3 => (b'C', self.param1, None),
            _ => (b'C', 0, None),
        };
        let mut body = self.data.clone();
        if let Some(l) = line {
            body.extend_from_slice(&[0x80, 0xAA]);
            body.extend_from_slice(&l.to_le_bytes());
        }
        if body.len() > MAX_ZX_BODY {
            return Err(Error::TooLarge);
        }
        let sectors = body.len().div_ceil(SECTOR);
        body.resize(sectors * SECTOR, 0);
        let mut name: Vec<u8> = self.name.iter().map(|&c| if c < 0x20 { b' ' } else { c }).collect();
        while name.last() == Some(&b' ') {
            name.pop();
        }
        name.resize(10, b' ');
        let (start, length) = catalog_fields(typ, start, self.data.len());
        Ok(ZxFile { name, typ, start, length, sectors: sectors as u8, line, body })
    }

    /// The line of a program for display, `None` without an autostart.
    pub fn autostart(&self) -> Option<u16> {
        (self.kind == 0 && self.param1 <= 9999).then_some(self.param1)
    }

}

/// An Opus Discovery disk.
#[derive(Debug, Clone)]
pub struct Opus {
    bytes: Vec<u8>,
    /// The 16 bytes of each directory record of `entries`.
    raws: Vec<[u8; RECORD]>,
    /// Records after the last file hold something that is not a record (file
    /// data on a few images): the directory is not rewritten.
    junk: bool,
    /// The first directory sector (the disk record and 15 files) was overwritten with a
    /// copy of the boot sector (Scene+ 056): the disk is read-only and the label is
    /// taken from the end marker.
    lost_first: bool,
    /// Tracks of a side and sides (from the boot sector when it agrees with
    /// the image size; else one side).
    tracks: usize,
    sides: usize,
    label: [u8; 10],
    dir_sectors: usize,
    entries: Vec<OpusEntry>,
}

impl Opus {
    /// True if `bytes` look like an Opus Discovery disk: whole tracks of 18
    /// sectors, the disk record at the start of the directory.
    pub fn is_opus(bytes: &[u8]) -> bool {
        Opus::check(bytes).is_some() || Opus::check_lost(bytes).is_some()
    }

    /// Sectors of the directory when `bytes` hold a plausible disk record.
    fn check(bytes: &[u8]) -> Option<usize> {
        let track = SECTOR * SECTORS_PER_TRACK;
        if bytes.len() < 2 * SECTOR || !bytes.len().is_multiple_of(track) || bytes.len() > 4096 * track {
            return None;
        }
        let r = &bytes[SECTOR..SECTOR + RECORD];
        let last = usize::from(word(r, 4));
        let sane = r[0] == 0xFF && r[1] == 0 && word(r, 2) == 0 && (1..=15).contains(&last) && (last + 2) * SECTOR <= bytes.len();
        sane.then_some(last + 1)
    }

    /// A disk whose first directory sector (logical 0, the disk record) holds a copy of
    /// the boot sector instead: the directory is the sectors from logical 1 on that
    /// hold file records, free records and the end marker. Sectors of the directory.
    fn check_lost(bytes: &[u8]) -> Option<usize> {
        let track = SECTOR * SECTORS_PER_TRACK;
        if bytes.len() < 4 * SECTOR || !bytes.len().is_multiple_of(track) || bytes.len() > 4096 * track {
            return None;
        }
        if bytes[..2] != [0x18, 0x05] || bytes[..SECTOR] != bytes[SECTOR..2 * SECTOR] {
            return None;
        }
        let sectors = bytes.len() / SECTOR - 1;
        let mut files = 0;
        let mut n = 1;
        while n < 16 && (n + 2) * SECTOR <= bytes.len() {
            let mut sector_files = 0;
            for r in bytes[(n + 1) * SECTOR..(n + 2) * SECTOR].chunks(RECORD) {
                if r[6] == 0xE5 || r.iter().all(|&c| c == r[0]) || (r[0] == 0xFF && word(r, 4) == 0xFFFF) {
                    continue;
                }
                let (a, f, l) = (word(r, 0), usize::from(word(r, 2)), usize::from(word(r, 4)));
                if a >= 256 || f > l || l >= sectors {
                    return if files > 0 { Some(n) } else { None };
                }
                sector_files += 1;
            }
            files += sector_files;
            n += 1;
        }
        (files > 0).then_some(n)
    }

    /// Tracks of a side and sides: byte 2 of the boot sector is the tracks,
    /// bit 4 of byte 4 two sides; one side when that disagrees with the size.
    fn geometry(bytes: &[u8]) -> (usize, usize) {
        let track = SECTOR * SECTORS_PER_TRACK;
        let (tracks, sides) = (usize::from(bytes[2]), if bytes[4] & 0x10 != 0 { 2 } else { 1 });
        if tracks > 0 && tracks * sides * track == bytes.len() {
            (tracks, sides)
        } else {
            (bytes.len() / track, 1)
        }
    }

    /// Byte offset of logical sector `n`: the sectors after the boot sector
    /// run through all tracks of side 0, then side 1, while the image keeps
    /// the sides of each track together.
    fn offset(&self, n: usize) -> usize {
        let s = n + 1;
        let per_side = self.tracks * SECTORS_PER_TRACK;
        let (side, track, sec) = (s / per_side, (s / SECTORS_PER_TRACK) % self.tracks, s % SECTORS_PER_TRACK);
        ((track * self.sides + side) * SECTORS_PER_TRACK + sec) * SECTOR
    }

    /// `len` bytes from logical sector `first` on.
    fn read(&self, first: usize, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut n = first;
        while out.len() < len {
            let at = self.offset(n);
            let take = (len - out.len()).min(SECTOR);
            out.extend_from_slice(&self.bytes[at..at + take]);
            n += 1;
        }
        out
    }

    pub fn parse(bytes: Vec<u8>) -> Result<Opus> {
        let (dir_sectors, lost_first) = match Opus::check(&bytes) {
            Some(d) => (d, false),
            None => (Opus::check_lost(&bytes).ok_or_else(|| bad("no disk record in the directory"))?, true),
        };
        let (tracks, sides) = Opus::geometry(&bytes);
        let mut disk = Opus { bytes, raws: Vec::new(), junk: false, lost_first, tracks, sides, label: [0; 10], dir_sectors, entries: Vec::new() };
        disk.read_directory();
        Ok(disk)
    }

    /// The label and the entries (the directory lies on track 0, where the
    /// logical sectors follow the image).
    fn read_directory(&mut self) {
        let dir_sectors = self.dir_sectors;
        let bytes = &self.bytes;
        let at = SECTOR;
        let mut label: [u8; 10] = bytes[at + 6..at + 16].try_into().unwrap();
        let from = if self.lost_first { SECTOR / RECORD } else { 1 };
        let sectors = bytes.len() / SECTOR - 1;
        let mut entries = Vec::new();
        let mut raws: Vec<[u8; RECORD]> = Vec::new();
        for i in from..dir_sectors * SECTOR / RECORD {
            let r = &bytes[at + i * RECORD..at + (i + 1) * RECORD];
            if self.lost_first && r[0] == 0xFF && word(r, 4) == 0xFFFF {
                label = r[6..16].try_into().unwrap();
            }
            // `FF 00 nn nn FF FF` + the label: not a file (a marker the disks carry
            // 1-4 times after the files; nn nn is the last sector of the disk).
            if word(r, 4) == 0xFFFF {
                continue;
            }
            if r[6] == 0xE5 || r.iter().all(|&c| c == r[0]) {
                continue;
            }
            let (a, first, last) = (word(r, 0), word(r, 2), word(r, 4));
            let (f, l) = (usize::from(first), usize::from(last));
            let fits = a < 256 && f >= dir_sectors && f <= l && l < sectors;
            let total = if fits { ((l - f) * SECTOR + usize::from(a) + 1) as u32 } else { 0 };
            let (mut kind, mut param1, mut param2, mut hlen) = (255, 0, 0, 0);
            if fits && total >= HEADER as u32 {
                let h = self.read(f, HEADER);
                // A header is believed when its length is the data (or one byte
                // less): data files have none (the first byte of a text may be 0-3).
                let hl = u32::from(word(&h, 1));
                let data = total - HEADER as u32;
                if h[0] <= 3 && (hl == data || hl + 1 == data) {
                    kind = h[0];
                    hlen = hl;
                    param1 = word(&h, 3);
                    param2 = word(&h, 5);
                }
            }
            raws.push(r.try_into().unwrap());
            entries.push(OpusEntry {
                name: r[6..16].try_into().unwrap(),
                first,
                last,
                total,
                kind,
                param1,
                param2,
                hlen,
                ok: fits,
            });
        }
        // Junk after the last file (a directory that ends before its last sector):
        // in the samples 4 disks hold file data there.
        let mut junk = false;
        while entries.last().is_some_and(|e: &OpusEntry| !e.ok) {
            entries.pop();
            raws.pop();
            junk = true;
        }
        self.label = label;
        self.entries = entries;
        self.raws = raws;
        self.junk = junk;
    }

    pub fn entries(&self) -> &[OpusEntry] {
        &self.entries
    }

    /// The disk label.
    pub fn label(&self) -> String {
        name_text(&self.label)
    }

    /// Tracks of the disk as the boot sector says; the image size decides
    /// when it does not say.
    pub fn tracks(&self) -> usize {
        self.tracks
    }

    /// Sides of the disk.
    pub fn sides(&self) -> usize {
        self.sides
    }

    /// True when the first directory sector (with up to 15 files) is lost.
    pub fn lost_first(&self) -> bool {
        self.lost_first
    }

    /// Sectors of the directory.
    pub fn dir_sectors(&self) -> usize {
        self.dir_sectors
    }

    /// Sectors the disk holds (without the boot sector).
    pub fn total_sectors(&self) -> usize {
        self.bytes.len() / SECTOR - 1
    }

    /// Sectors the files occupy.
    pub fn used_sectors(&self) -> usize {
        self.dir_sectors + self.entries.iter().filter(|e| e.total > 0).map(|e| usize::from(e.last - e.first) + 1).sum::<usize>()
    }

    /// Free bytes: the disk less the directory and the files.
    pub fn free_bytes(&self) -> usize {
        self.total_sectors().saturating_sub(self.used_sectors()) * SECTOR
    }

    /// The bytes of the image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }

    /// Entry `idx` with its data.
    pub fn load(&self, idx: usize) -> Result<OpusFile> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.total == 0 {
            return Err(bad("the file lies outside the disk"));
        }
        let body = &self.read(usize::from(e.first), e.total as usize);
        if e.known() {
            Ok(OpusFile { name: e.name, kind: e.kind, param1: e.param1, param2: e.param2, data: body[HEADER..HEADER + e.hlen as usize].to_vec() })
        } else {
            Ok(OpusFile { name: e.name, kind: 255, param1: 0, param2: 0, data: body.to_vec() })
        }
    }
}
