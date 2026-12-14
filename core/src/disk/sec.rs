//! A read-only sector disk built from a container that lists its sectors
//! (UDI, TD0): `(C, H, R, N)` and the data of each, per linear track.

use super::SectorDisk;
use crate::trdos::is_trdos;
use crate::{Error, Result};

/// One sector: its ID field and data.
#[derive(Debug, Clone)]
pub struct Sec {
    pub c: u8,
    pub h: u8,
    pub r: u8,
    pub n: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SecDisk {
    kind: &'static str,
    tracks: Vec<Vec<Sec>>,
    crc_ok: bool,
}

impl SecDisk {
    /// `kind` (`UDI`, `TD0`) names the container in messages; `tracks` are
    /// by linear track (cylinder * 2 + side).
    pub fn new(kind: &'static str, tracks: Vec<Vec<Sec>>) -> Result<Self> {
        let d = SecDisk { kind, tracks, crc_ok: true };
        match d.read(0, 8) {
            Ok(s9) if is_trdos(&s9) || s9[0xE7] == 0x10 => Ok(d),
            Ok(_) => Err(d.err("not a TR-DOS disk")),
            Err(_) => Err(d.foreign()),
        }
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// False when a checksum of the container did not match (the image opens anyway).
    pub fn crc_ok(&self) -> bool {
        self.crc_ok
    }

    pub fn set_crc_ok(&mut self, ok: bool) {
        self.crc_ok = ok;
    }

    fn err(&self, msg: &str) -> Error {
        Error::Format(format!("{}: {msg}", self.kind))
    }

    /// Why a disk without a TR-DOS sector 9 on track 0 is not TR-DOS.
    fn foreign(&self) -> Error {
        self.err("no TR-DOS catalogue (copy-protected or custom-format disk)")
    }

    /// Always: these images are never written.
    pub fn read_only(&self) -> bool {
        true
    }

    fn locate(&self, track: u8, sector: u8) -> Result<&Sec> {
        let list = self.tracks.get(track as usize).ok_or_else(|| self.err("no such track"))?;
        list.iter()
            .find(|s| s.r as usize == sector as usize + 1 && s.data.len() >= 256)
            .ok_or_else(|| self.err("no such sector"))
    }
}

impl SectorDisk for SecDisk {
    fn read(&self, track: u8, sector: u8) -> Result<[u8; 256]> {
        Ok(self.locate(track, sector)?.data[..256].try_into().unwrap())
    }

    fn write(&mut self, _track: u8, _sector: u8, _data: &[u8; 256]) -> Result<()> {
        Err(Error::ReadOnly)
    }

    fn tracks(&self) -> u16 {
        self.tracks.len() as u16
    }

    fn to_bytes(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// An IS-DOS disk (boot sector `18 5E` among the 1024-byte sectors of track 0)
/// as a raw image of blocks: five 1024-byte sectors a track in order of sector
/// number (1-4, 9; a missing one is zeros), for `Isdos::open_raw`.
pub fn isdos_raw(tracks: &[Vec<Sec>]) -> Option<Vec<u8>> {
    fn big(t: &[Sec]) -> Vec<&Sec> {
        let mut v: Vec<&Sec> = t.iter().filter(|s| s.n == 3 && s.data.len() >= 1024).collect();
        v.sort_by_key(|s| s.r);
        v.dedup_by_key(|s| s.r);
        v
    }
    if !big(tracks.first()?).first().is_some_and(|s| s.data.starts_with(&[0x18, 0x5E])) {
        return None;
    }
    let mut out = Vec::with_capacity(tracks.len() * 5 * 1024);
    for t in tracks {
        let v = big(t);
        for i in 0..5 {
            match v.get(i) {
                Some(s) => out.extend_from_slice(&s.data[..1024]),
                None => out.resize(out.len() + 1024, 0),
            }
        }
    }
    Some(out)
}
