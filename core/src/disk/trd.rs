//! Raw TRD image: offset = track * 4096 + sector * 256.

use super::SectorDisk;
use crate::{Error, Result};

const TRACK_BYTES: usize = 4096;

#[derive(Debug, Clone)]
pub struct TrdDisk {
    data: Vec<u8>,
    /// Never written: a boot catalogue opened by the relaxed rule
    /// (`TrDos::open_relaxed`), whose free space is unknown.
    pub read_only: bool,
}

impl TrdDisk {
    /// Needs at least the catalog and sector 9 (0x900 bytes). Short images
    /// (e.g. after pack) read as zeros past their end.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        if data.len() < 0x900 {
            return Err(Error::Format("TRD image shorter than 0x900 bytes".into()));
        }
        Ok(TrdDisk { data, read_only: false })
    }

    /// Cuts the image to `len` bytes (never below 0x900) and returns the
    /// resulting length. A longer `len` leaves the image unchanged.
    pub fn truncate(&mut self, len: usize) -> usize {
        self.data.truncate(len.max(0x900));
        self.data.len()
    }

    fn offset(track: u8, sector: u8) -> Result<usize> {
        if sector > 15 {
            return Err(Error::Format(format!("sector {sector} out of range")));
        }
        Ok(track as usize * TRACK_BYTES + sector as usize * 256)
    }
}

impl SectorDisk for TrdDisk {
    fn read(&self, track: u8, sector: u8) -> Result<[u8; 256]> {
        let off = Self::offset(track, sector)?;
        let mut out = [0u8; 256];
        if off < self.data.len() {
            let end = (off + 256).min(self.data.len());
            out[..end - off].copy_from_slice(&self.data[off..end]);
        }
        Ok(out)
    }

    fn write(&mut self, track: u8, sector: u8, data: &[u8; 256]) -> Result<()> {
        if self.read_only {
            return Err(Error::ReadOnly);
        }
        let off = Self::offset(track, sector)?;
        if self.data.len() < off + 256 {
            self.data.resize(off + 256, 0);
        }
        self.data[off..off + 256].copy_from_slice(data);
        Ok(())
    }

    fn tracks(&self) -> u16 {
        let stored = self.data.len().div_ceil(TRACK_BYTES) as u16;
        let by_type = match self.data.get(0x8E3) {
            Some(0x16) => 160,
            Some(0x17) | Some(0x18) => 80,
            Some(0x19) => 40,
            _ => 0,
        };
        stored.max(by_type)
    }

    fn to_bytes(&self) -> Vec<u8> {
        self.data.clone()
    }
}
