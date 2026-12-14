//! MDOS file system of Didaktik 40/80 disks (.d40/.d80 images): boot
//! sector with the format, label and "SDOS"; 12-bit FAT, one entry per
//! 512-byte logical sector; 128-entry directory; data from sector 14.
//! Layout: "Rutiny ROM D40" (George K., Proxima 1993), checked on real images.

pub mod convert;
pub mod dir;
pub mod fat;
pub mod write;

pub use dir::{Geometry, MdosEntry};
pub use write::MdosFile;

use crate::{Error, Result};
use dir::{DIR_FIRST, DIR_SLOTS, ENTRY_LEN, FIRST_DATA, LABEL_AT, LABEL_LEN, SIGNATURE, SIGNATURE_AT};

pub const SECTOR: usize = 512;

pub(crate) fn bad(msg: &str) -> Error {
    Error::Format(format!("MDOS: {msg}"))
}

/// Geometry when the image is an MDOS disk: signature, a format with room for
/// the system sectors within the FAT, and an image of the format's size
/// (`exact`) or any whole number of sectors holding the directory: a disk
/// formatted to fewer tracks (MDOS formats any count; the FAT reserves the
/// rest) in a full-size image, or an image cut short.
fn check(bytes: &[u8], exact: bool) -> Option<Geometry> {
    if bytes.get(SIGNATURE_AT..SIGNATURE_AT + 4)? != SIGNATURE {
        return None;
    }
    let g = Geometry::from_boot(bytes)?;
    let total = g.total_sectors();
    if total <= FIRST_DATA || total > fat::FAT_ENTRIES {
        return None;
    }
    let fits = if exact {
        bytes.len() == total * SECTOR
    } else {
        bytes.len().is_multiple_of(SECTOR) && (FIRST_DATA * SECTOR..=fat::FAT_ENTRIES * SECTOR).contains(&bytes.len())
    };
    fits.then_some(g)
}

/// "SDOS" in the boot sector, a sane format, and an image of that size
/// (368640 for 40×2×9, 737280 for 80×2×9).
pub fn is_mdos(bytes: &[u8]) -> bool {
    check(bytes, true).is_some()
}

/// An MDOS disk image held in memory.
#[derive(Debug, Clone)]
pub struct Mdos {
    image: Vec<u8>,
    geometry: Geometry,
    /// Sectors files may use: the format's, at most the image's.
    sectors: usize,
    entries: Vec<MdosEntry>,
}

impl Mdos {
    /// Reads the boot sector and directory. File chains are followed only
    /// by `read`, so one broken file does not hide the others. The image may
    /// be larger than the format (kept as is) or shorter (read-only; sectors past its
    /// end are outside the disk).
    pub fn parse(bytes: &[u8]) -> Result<Mdos> {
        let geometry = check(bytes, false).ok_or_else(|| bad("not an MDOS disk"))?;
        let sectors = geometry.total_sectors().min(bytes.len() / SECTOR);
        let mut entries = Vec::new();
        for slot in 0..DIR_SLOTS {
            let o = dir::sector_off(DIR_FIRST) + slot * ENTRY_LEN;
            if let Some(e) = dir::parse_entry(slot, &bytes[o..o + ENTRY_LEN]) {
                entries.push(e);
            }
        }
        Ok(Mdos { image: bytes.to_vec(), geometry, sectors, entries })
    }

    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    /// An image shorter than its format (cut short) is never written; one
    /// formatted to fewer tracks than it holds is.
    pub fn read_only(&self) -> bool {
        self.sectors < self.geometry.total_sectors()
    }

    /// Files and deleted entries, in directory order.
    pub fn entries(&self) -> Vec<MdosEntry> {
        self.entries.clone()
    }

    /// Contents of entry `idx` (an index into `entries`), following its FAT
    /// chain. Errors on a deleted or odd entry, a loop, a sector outside the
    /// data area or the disk, a free/bad/reserved link, or a chain whose
    /// sector count does not match the directory length. The remainder kept
    /// in the last FAT entry (0xE00 + length % 512) is not checked: the
    /// directory length wins.
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.deleted {
            return Err(bad("file is deleted"));
        }
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let total = self.sectors;
        let len = e.length as usize;
        let need = len.div_ceil(SECTOR);
        if need > total - FIRST_DATA {
            return Err(bad("file larger than the disk"));
        }
        let mut cur = e.first as usize;
        let in_data = |n: usize| (FIRST_DATA..total).contains(&n);
        if len == 0 {
            return match fat::get(&self.image, cur) {
                Some(v) if in_data(cur) && (v == fat::EMPTY_FILE || v >= fat::END) => Ok(Vec::new()),
                _ => Err(bad("broken empty file")),
            };
        }
        let mut seen = vec![false; total];
        let mut out = Vec::with_capacity(need * SECTOR);
        loop {
            if !in_data(cur) {
                return Err(bad("sector outside the disk in a file chain"));
            }
            if seen[cur] {
                return Err(bad("FAT chain loops"));
            }
            seen[cur] = true;
            let o = dir::sector_off(cur);
            out.extend_from_slice(&self.image[o..o + SECTOR]);
            let link = fat::get(&self.image, cur).ok_or_else(|| bad("FAT too short"))?;
            let n = out.len() / SECTOR;
            if link >= fat::END {
                if n != need {
                    return Err(bad("file chain shorter than its length"));
                }
                out.truncate(len);
                return Ok(out);
            }
            if n >= need {
                return Err(bad("file chain longer than its length"));
            }
            match link {
                fat::FREE | fat::EMPTY_FILE | fat::RESERVED | fat::BAD => {
                    return Err(bad("broken FAT chain"))
                }
                next => cur = next as usize,
            }
        }
    }

    /// Disk name, zero-padded.
    pub fn label(&self) -> [u8; LABEL_LEN] {
        let mut l = [0u8; LABEL_LEN];
        l.copy_from_slice(&self.image[LABEL_AT..LABEL_AT + LABEL_LEN]);
        l
    }

    /// Free data sectors × 512: FAT entry 0 and not claimed by any file
    /// (on a damaged disk a file may point to a sector the FAT calls free).
    pub fn free_bytes(&self) -> u64 {
        let claimed = self.claimed(&[]);
        let free = (FIRST_DATA..self.sectors)
            .filter(|&n| !claimed[n] && fat::get(&self.image, n) == Some(fat::FREE))
            .count();
        (free * SECTOR) as u64
    }

    /// Sectors reachable from every live or odd entry except `exclude`
    /// (indices into `entries`): its first sector and the chain after it,
    /// at most as many sectors as its length needs, stopping at any link
    /// that is not a data sector. Indexed by logical sector.
    pub(crate) fn claimed(&self, exclude: &[usize]) -> Vec<bool> {
        let total = self.sectors;
        let mut claimed = vec![false; total];
        for (i, e) in self.entries.iter().enumerate() {
            if e.deleted || exclude.contains(&i) {
                continue;
            }
            let mut cur = e.first as usize;
            for _ in 0..(e.length as usize).div_ceil(SECTOR).clamp(1, total) {
                if !(FIRST_DATA..total).contains(&cur) {
                    break;
                }
                claimed[cur] = true;
                match fat::get(&self.image, cur) {
                    Some(v) if (FIRST_DATA..total).contains(&(v as usize)) => cur = v as usize,
                    _ => break,
                }
            }
        }
        claimed
    }

    /// The whole image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.image.clone()
    }
}
