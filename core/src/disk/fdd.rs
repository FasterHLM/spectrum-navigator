//! FDD (Scorpion/MOA "SPM DISK") image, as read by SN's `fddReadSector`.

use super::SectorDisk;
use crate::trdos::is_trdos;
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct FddDisk {
    data: Vec<u8>,
    /// File offset of the data of every sector (0..15) per track, parsed once
    /// at construction so that writes into the buffer can never change how
    /// sectors are located.
    tracks: Vec<[usize; 16]>,
}

fn bad(msg: &str) -> Error {
    Error::Format(format!("FDD: {msg}"))
}

fn u32_at(data: &[u8], pos: usize) -> Result<usize> {
    let b = data.get(pos..pos.saturating_add(4)).ok_or_else(|| bad("pointer outside file"))?;
    Ok(u32::from_le_bytes(b.try_into().unwrap()) as usize)
}

impl FddDisk {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        if data.len() < 0x20 || &data[..8] != b"SPM DISK" {
            return Err(bad("missing SPM DISK signature"));
        }
        if data[0x1F] != 2 {
            return Err(bad("must have 2 heads"));
        }
        let count = data[0x1E] as usize * 2;
        // Track table (4 bytes per track) and the headers it points to.
        let mut headers_end = 36 + count * 4;
        let mut tracks = Vec::with_capacity(count);
        for t in 0..count {
            let hdr = u32_at(&data, 36 + t * 4)?;
            let mut offs = [0usize; 16];
            for (s, o) in offs.iter_mut().enumerate() {
                *o = u32_at(&data, hdr.saturating_add(2 + s * 8 + 4))?;
                if o.saturating_add(256) > data.len() {
                    return Err(bad("sector data beyond file"));
                }
            }
            headers_end = headers_end.max(hdr.saturating_add(2 + 16 * 8));
            tracks.push(offs);
        }
        if headers_end > data.len() {
            return Err(bad("track headers beyond file"));
        }
        if tracks.iter().flatten().any(|&off| off < headers_end) {
            return Err(bad("sector data overlaps headers"));
        }
        let disk = FddDisk { data, tracks };
        let s9 = disk.read(0, 8)?;
        if !is_trdos(&s9) {
            return Err(bad("not a TR-DOS disk"));
        }
        Ok(disk)
    }

    fn locate(&self, track: u8, sector: u8) -> Result<usize> {
        self.tracks
            .get(track as usize)
            .and_then(|t| t.get(sector as usize))
            .copied()
            .ok_or_else(|| bad("no such sector"))
    }
}

impl SectorDisk for FddDisk {
    fn read(&self, track: u8, sector: u8) -> Result<[u8; 256]> {
        let off = self.locate(track, sector)?;
        Ok(self.data[off..off + 256].try_into().unwrap())
    }

    fn write(&mut self, track: u8, sector: u8, data: &[u8; 256]) -> Result<()> {
        let off = self.locate(track, sector)?;
        self.data[off..off + 256].copy_from_slice(data);
        Ok(())
    }

    fn tracks(&self) -> u16 {
        self.tracks.len() as u16
    }

    fn to_bytes(&self) -> Vec<u8> {
        self.data.clone()
    }
}
