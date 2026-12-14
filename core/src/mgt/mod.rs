//! MGT disk images (+D / DISCiPLE G+DOS, also SAM Coupé SAMDOS/MasterDOS):
//! 819200 bytes = 80 tracks × 2 sides × 10 sectors × 512, the file holding
//! track 0 side 0, track 0 side 1, track 1 side 0, … In addresses a side 1
//! track has bit 7 set (128–207). The directory is side 0 tracks 0–3:
//! 80 entries of 256 bytes, two per sector. Data sectors are side 0 tracks
//! 4–79 and all of side 1 (1560 sectors); each holds 510 bytes of the file
//! and the next track/sector in bytes 510–511 (0, 0 ends the chain). There
//! is no allocation table: a sector is used when a directory entry's
//! 195-byte sector map has its bit set (the maps are ORed together).
//! Layout: DISCiPLE/+D Technical Guide, SAM MasterDOS notes,
//! checked on the user's DT+Tool.mgt sample.
//!
//! No disk label: on a +D disk entry 0 is an ordinary file (its bytes
//! 210–219 hold the file header); only MasterDOS reuses them for a name.

pub mod convert;
pub mod dir;
pub mod sam;
pub mod write;

pub use dir::{type_name, MgtEntry, TAIL_LEN};
pub use write::{sanitize_name, MgtFile};

use crate::{Error, Result};
use dir::{ENTRY_LEN, SLOTS};

pub const SECTOR: usize = 512;
/// File bytes in a data sector (the last two are the link).
pub const DATA_PER_SECTOR: usize = 510;
pub const IMAGE_LEN: usize = 80 * 2 * 10 * SECTOR;
/// Data sectors, in sector-map order: side 0 tracks 4–79, then side 1.
pub const DATA_SECTORS: usize = 1560;
const SIDE0_DATA: usize = 760;

pub(crate) fn bad(msg: &str) -> Error {
    Error::Format(format!("MGT: {msg}"))
}

/// Image offset of track `t` (bit 7 = side 1, 0–79 each) sector `s` (1–10).
pub fn sector_offset(t: u8, s: u8) -> Option<usize> {
    let (cyl, side) = ((t & 0x7F) as usize, (t >> 7) as usize);
    if cyl >= 80 || !(1..=10).contains(&s) {
        return None;
    }
    Some(((cyl * 2 + side) * 10 + s as usize - 1) * SECTOR)
}

/// Data sector number (sector-map bit) of a track/sector; `None` for the
/// directory tracks and anything off the disk.
pub(crate) fn data_index(t: u8, s: u8) -> Option<usize> {
    sector_offset(t, s)?;
    let cyl = (t & 0x7F) as usize;
    let n = s as usize - 1;
    if t & 0x80 != 0 {
        Some(SIDE0_DATA + cyl * 10 + n)
    } else if cyl >= 4 {
        Some((cyl - 4) * 10 + n)
    } else {
        None
    }
}

/// Track/sector of data sector `i` (< `DATA_SECTORS`).
pub(crate) fn index_addr(i: usize) -> (u8, u8) {
    if i < SIDE0_DATA {
        (4 + (i / 10) as u8, (i % 10) as u8 + 1)
    } else {
        let j = i - SIDE0_DATA;
        (0x80 | (j / 10) as u8, (j % 10) as u8 + 1)
    }
}

/// Image offset of data sector `i`.
pub(crate) fn index_off(i: usize) -> usize {
    let (t, s) = index_addr(i);
    sector_offset(t, s).unwrap_or(0)
}

/// Image offset of directory slot `slot` (0–79).
pub(crate) fn slot_off(slot: usize) -> usize {
    let n = slot / 2;
    sector_offset((n / 10) as u8, (n % 10) as u8 + 1).unwrap_or(0) + (slot % 2) * ENTRY_LEN
}

/// 819200 bytes and a directory where every used entry has a known type,
/// a sector count that fits the disk and a first sector in the data area.
/// (`parse` takes any image of the right size and marks odd entries.)
pub fn is_mgt(bytes: &[u8]) -> bool {
    if bytes.len() != IMAGE_LEN {
        return false;
    }
    (0..SLOTS).all(|s| {
        let o = slot_off(s);
        match dir::parse_entry(s, &bytes[o..o + ENTRY_LEN]) {
            None => true,
            Some(e) => {
                !e.odd
                    && (1..=DATA_SECTORS).contains(&(e.sectors as usize))
                    && data_index(e.first_track, e.first_sector).is_some()
            }
        }
    })
}

/// An MGT disk image held in memory.
#[derive(Debug, Clone)]
pub struct Mgt {
    image: Vec<u8>,
    entries: Vec<MgtEntry>,
    /// Entry 0 byte 255: directory tracks beyond 4 (MasterDOS, Betados).
    extra_dir_tracks: u8,
    /// The file the image came in (plain, SAD, Extended DSK).
    pub(crate) holder: sam::Holder,
}

impl Mgt {
    /// Reads the directory of an 819200-byte image. Chains are followed
    /// only by `read`, so one broken file does not hide the others.
    pub fn parse(bytes: &[u8]) -> Result<Mgt> {
        if bytes.len() != IMAGE_LEN {
            return Err(bad("not an 819200-byte disk image"));
        }
        let entries = (0..SLOTS)
            .filter_map(|s| {
                let o = slot_off(s);
                dir::parse_entry(s, &bytes[o..o + ENTRY_LEN])
            })
            .collect();
        Ok(Mgt { image: bytes.to_vec(), entries, extra_dir_tracks: bytes[ENTRY_LEN - 1], holder: sam::Holder::Plain })
    }

    /// Used directory entries (type byte not 0), in directory order.
    pub fn entries(&self) -> Vec<MgtEntry> {
        self.entries.clone()
    }

    /// True when entry 0 says the directory is longer than 4 tracks: the
    /// extra tracks lie where the sector maps start, so files are listed
    /// and read from the first 80 entries but nothing is written. Also an
    /// Extended DSK without every sector of the 80×2×10×512 layout.
    pub fn read_only(&self) -> bool {
        self.extra_dir_tracks != 0 || self.holder.read_only()
    }

    /// Data sectors of entry `e`, following its chain: exactly `sectors`
    /// of them, each in the data area and visited once, the last linking
    /// to 0/0.
    pub(crate) fn chain(&self, e: &MgtEntry) -> Result<Vec<usize>> {
        let count = e.sectors as usize;
        if count == 0 {
            return Err(bad("file has no sectors"));
        }
        if count > DATA_SECTORS {
            return Err(bad("file larger than the disk"));
        }
        let mut seen = vec![false; DATA_SECTORS];
        let mut out = Vec::with_capacity(count);
        let (mut t, mut s) = (e.first_track, e.first_sector);
        loop {
            let i = data_index(t, s).ok_or_else(|| bad("sector outside the data area in a file chain"))?;
            if seen[i] {
                return Err(bad("file chain loops"));
            }
            seen[i] = true;
            out.push(i);
            let o = index_off(i);
            (t, s) = (self.image[o + 510], self.image[o + 511]);
            let end = t == 0 && s == 0;
            match (end, out.len() == count) {
                (true, true) => return Ok(out),
                (true, false) => return Err(bad("file chain shorter than its sector count")),
                (false, true) => return Err(bad("file chain longer than its sector count")),
                (false, false) => {}
            }
        }
    }

    /// The bytes a file's chain holds (510 per sector).
    pub(crate) fn stored(&self, e: &MgtEntry) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(e.sectors as usize * DATA_PER_SECTOR);
        for i in self.chain(e)? {
            let o = index_off(i);
            out.extend_from_slice(&self.image[o..o + DATA_PER_SECTOR]);
        }
        Ok(out)
    }

    /// Contents of entry `idx` (an index into `entries`). BASIC, arrays,
    /// code and SCREEN$ lose the 9-byte header that starts their first
    /// sector and are cut to the directory length (an error if the sectors
    /// hold less). SAM BASIC, arrays, CODE and SCREEN$ lose their 9-byte SAM header
    /// the same way when their length fits the chain. Snapshots are cut to 49152 / 131073 bytes when the
    /// chain holds that much; other types give the whole chain. Errors on
    /// an odd entry and a broken chain (see `chain`).
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let mut data = self.stored(e)?;
        if dir::has_header(e.typ) || dir::sam_body(e.typ, &e.tail, e.sectors).is_some() {
            let end = dir::HEADER_LEN + e.length as usize;
            if end > data.len() {
                return Err(bad("file longer than its sectors"));
            }
            data.truncate(end);
            data.drain(..dir::HEADER_LEN);
        } else {
            data.truncate(e.length as usize);
        }
        Ok(data)
    }

    /// Unused data sectors × 510.
    pub fn free_bytes(&self) -> u64 {
        let free = self.claimed(&[]).iter().filter(|&&c| !c).count();
        (free * DATA_PER_SECTOR) as u64
    }

    /// Data sectors used by any entry except `exclude` (indices into
    /// `entries`), odd ones included: every bit of its sector map, and the
    /// sectors its chain reaches (at most its sector count, stopping at a
    /// link outside the data area or already seen), in case a map is
    /// damaged.
    pub(crate) fn claimed(&self, exclude: &[usize]) -> Vec<bool> {
        let mut claimed = vec![false; DATA_SECTORS];
        for (k, e) in self.entries.iter().enumerate() {
            if exclude.contains(&k) {
                continue;
            }
            let o = slot_off(e.slot as usize) + dir::MAP_AT;
            for (i, c) in claimed.iter_mut().enumerate() {
                if self.image[o + i / 8] & (1 << (i % 8)) != 0 {
                    *c = true;
                }
            }
            let mut seen = vec![false; DATA_SECTORS];
            let (mut t, mut s) = (e.first_track, e.first_sector);
            for _ in 0..(e.sectors as usize).min(DATA_SECTORS) {
                let Some(i) = data_index(t, s) else { break };
                if seen[i] {
                    break;
                }
                seen[i] = true;
                claimed[i] = true;
                let o = index_off(i);
                (t, s) = (self.image[o + 510], self.image[o + 511]);
            }
        }
        claimed
    }

    /// The whole image in MGT order (see [`file_bytes`](Self::file_bytes)
    /// for the file it came in).
    pub fn to_bytes(&self) -> Vec<u8> {
        self.image.clone()
    }
}
