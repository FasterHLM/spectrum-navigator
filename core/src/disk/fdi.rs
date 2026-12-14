//! FDI image (UKV spec): header, per-track sector lists, sector data.

use super::SectorDisk;
use crate::trdos::is_trdos;
use crate::{Error, Result};

/// One sector-list entry: R, N and the absolute file offset of its data.
type SecEntry = (u8, u8, usize);

#[derive(Debug, Clone)]
pub struct FdiDisk {
    data: Vec<u8>,
    /// Sector tables per linear track, parsed once at construction so that
    /// writes into the buffer can never change how sectors are located.
    tracks: Vec<Vec<SecEntry>>,
    /// Never written (a boot-only TR-DOS catalogue), besides the header's flag.
    read_only: bool,
}

fn bad(msg: &str) -> Error {
    Error::Format(format!("FDI: {msg}"))
}

impl FdiDisk {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        let (mut disk, cut_s9) = Self::parse(data)?;
        match disk.read(0, 8) {
            Ok(s9) if is_trdos(&s9) => Ok(disk),
            // The TR-DOS mark with invalid disk information (usually zeroed, a
            // disk type outside 0x16-0x19): a boot catalogue in front of a
            // loader's own format (see `TrDos::open_relaxed`); not written.
            Ok(s9) if s9[0xE7] == 0x10 => {
                disk.read_only = true;
                Ok(disk)
            }
            Ok(_) => Err(bad("not a TR-DOS disk")),
            Err(_) if cut_s9 => Err(bad("image cut short (sector 9 past the end of the file)")),
            Err(_) => Err(disk.foreign()),
        }
    }

    /// The FDI container alone (header and sector lists), whatever the disk
    /// holds: for formats with sectors of their own size (IS-DOS).
    pub fn from_bytes_raw(data: Vec<u8>) -> Result<Self> {
        Self::parse(data).map(|d| d.0)
    }

    /// The `idx`-th (0..) 1024-byte sector (N = 3) of linear `track` in order
    /// of sector number: how IS-DOS lays out its five sectors per track
    /// (numbered 1-4 and 9; an odd extra one, as 105, comes last).
    pub fn read_1k(&self, track: usize, idx: usize) -> Result<[u8; 1024]> {
        let list = self.tracks.get(track).ok_or_else(|| bad("no such track"))?;
        let mut big: Vec<&SecEntry> = list.iter().filter(|e| e.1 == 3).collect();
        big.sort_by_key(|e| e.0);
        let &&(_, _, off) = big.get(idx).ok_or_else(|| bad("no such sector"))?;
        let s = self.data.get(off..off + 1024).ok_or_else(|| bad("sector beyond the end of the file"))?;
        Ok(s.try_into().unwrap())
    }

    /// Linear tracks in the image.
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    fn parse(data: Vec<u8>) -> Result<(Self, bool)> {
        if data.len() < 0x0E || &data[..3] != b"FDI" {
            return Err(bad("missing FDI signature"));
        }
        let cyls = u16::from_le_bytes([data[4], data[5]]) as usize;
        let heads = u16::from_le_bytes([data[6], data[7]]) as usize;
        if heads != 2 {
            return Err(bad("must have 2 heads"));
        }
        if cyls * heads > 256 {
            return Err(bad("too many tracks"));
        }
        let data_off = u16::from_le_bytes([data[0x0A], data[0x0B]]) as usize;
        let ext = u16::from_le_bytes([data[0x0C], data[0x0D]]) as usize;
        let mut pos = 0x0E + ext;
        let mut tracks = Vec::with_capacity(cyls * heads);
        let mut cut_s9 = false;
        for _ in 0..cyls * heads {
            let hdr = data
                .get(pos..pos + 7)
                .ok_or_else(|| bad("track headers beyond file"))?;
            let track_off = u32::from_le_bytes(hdr[..4].try_into().unwrap()) as usize;
            let nsec = hdr[6] as usize;
            let end = pos + 7 + nsec * 7;
            if end > data.len() {
                return Err(bad("track headers beyond file"));
            }
            let mut list = Vec::with_capacity(nsec);
            for i in 0..nsec {
                let e = pos + 7 + i * 7;
                let (r, n) = (data[e + 2], data[e + 3]);
                let sec_off = u16::from_le_bytes([data[e + 5], data[e + 6]]) as usize;
                let off = data_off
                    .checked_add(track_off)
                    .and_then(|o| o.checked_add(sec_off))
                    .ok_or_else(|| bad("sector offset overflow"))?;
                // A sector past the end of a cut-short image is left out
                // (reading it fails, the rest of the disk still reads).
                if n == 1 && off + 256 > data.len() {
                    cut_s9 |= tracks.is_empty() && r == 9;
                    continue;
                }
                list.push((r, n, off));
            }
            tracks.push(list);
            pos = end;
        }
        if tracks.iter().flatten().any(|&(_, n, off)| n == 1 && off < pos) {
            return Err(bad("sector data overlaps headers"));
        }
        Ok((FdiDisk { data, tracks, read_only: false }, cut_s9))
    }

    /// Never written: the header's write-protect flag, or a boot catalogue
    /// opened by the relaxed rule.
    pub fn read_only(&self) -> bool {
        self.read_only || self.data[3] != 0
    }

    /// Why a disk without a 256-byte sector 9 on track 0 is not TR-DOS.
    fn foreign(&self) -> Error {
        let boot = self.tracks.first().and_then(|t| t.iter().find(|e| e.0 == 1));
        match boot {
            Some(&(_, 3, off)) if self.data.get(off..off + 2) == Some(&[0x18, 0x5E]) => {
                bad("IS-DOS disk (not supported)")
            }
            _ => bad("no TR-DOS catalogue (copy-protected or custom-format disk)"),
        }
    }

    /// File offset of sector `sector` (0..15, R = sector + 1) of `track`.
    fn locate(&self, track: u8, sector: u8) -> Result<usize> {
        let list = self
            .tracks
            .get(track as usize)
            .ok_or_else(|| bad("no such track"))?;
        let &(_, n, off) = list
            .iter()
            .find(|e| e.0 as usize == sector as usize + 1)
            .ok_or_else(|| bad("no such sector"))?;
        if n != 1 {
            return Err(bad("sector is not 256 bytes"));
        }
        Ok(off)
    }
}

impl SectorDisk for FdiDisk {
    fn read(&self, track: u8, sector: u8) -> Result<[u8; 256]> {
        let off = self.locate(track, sector)?;
        Ok(self.data[off..off + 256].try_into().unwrap())
    }

    fn write(&mut self, track: u8, sector: u8, data: &[u8; 256]) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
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
