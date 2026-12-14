//! TR-DOS file system on top of a [`SectorDisk`].

use crate::disk::SectorDisk;
use crate::{Error, Result};

pub mod catalog;
pub mod ops;

pub use catalog::{is_trdos, DirEntry, DiskInfo};
pub use ops::new_trd;

pub struct TrDos<D: SectorDisk> {
    pub disk: D,
    pub info: DiskInfo,
    pub dir: Vec<DirEntry>,
}

impl<D: SectorDisk> TrDos<D> {
    pub fn open(disk: D) -> Result<Self> {
        let s9 = disk.read(0, 8)?;
        if !is_trdos(&s9) {
            return Err(Error::Format("not a TR-DOS disk".into()));
        }
        let info = DiskInfo::from_sector9(&s9);
        if info.files > 128 {
            return Err(Error::Format("too many files in catalog".into()));
        }
        let mut dir = Vec::with_capacity(info.files as usize);
        let mut sec = [0u8; 256];
        for i in 0..info.files as usize {
            if i % 16 == 0 {
                sec = disk.read(0, (i / 16) as u8)?;
            }
            let o = (i % 16) * 16;
            let raw: [u8; 16] = sec[o..o + 16].try_into().unwrap();
            dir.push(DirEntry::from_bytes(&raw));
        }
        Ok(TrDos { disk, info, dir })
    }

    /// As [`open`](Self::open), and also a disk whose sector 9 keeps the
    /// TR-DOS mark (0x10 at 0xE7) with invalid disk information (usually
    /// zeroed), as boot disks of loaders with their own format often do: the
    /// catalogue runs to the first entry starting with 0 (as TR-DOS lists it)
    /// or with a control code in its name (junk past the real entries; a
    /// deleted entry's first byte 1 excepted), and must not be empty. Such a
    /// disk should not be written (its free space is unknown): the caller's
    /// disk refuses writes.
    pub fn open_relaxed(disk: D) -> Result<Self> {
        let s9 = disk.read(0, 8)?;
        if is_trdos(&s9) || s9[0xE7] != 0x10 {
            return Self::open(disk);
        }
        let mut info = DiskInfo::from_sector9(&s9);
        let mut dir = Vec::new();
        'scan: for s in 0..8u8 {
            let sec = disk.read(0, s)?;
            for raw in sec.as_chunks::<16>().0 {
                let junk = raw[..8].iter().enumerate().any(|(i, &c)| c < 0x20 && !(i == 0 && c == 1));
                if raw[0] == 0 || junk {
                    break 'scan;
                }
                dir.push(DirEntry::from_bytes(raw));
            }
        }
        if dir.is_empty() {
            return Err(Error::Format("not a TR-DOS disk".into()));
        }
        info.files = dir.len() as u8;
        Ok(TrDos { disk, info, dir })
    }
}
