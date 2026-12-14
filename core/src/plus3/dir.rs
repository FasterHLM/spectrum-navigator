//! +3DOS disk parameters, sector addressing and directory entries.

use super::Plus3Format;
use crate::disk::DskImage;
use crate::{Error, Result};

pub const ENTRY_LEN: usize = 32;
pub const DELETED: u8 = 0xE5;
/// Highest user number that denotes a file entry.
pub const MAX_USER: u8 = 15;
/// Bytes addressed by one logical extent (128 records of 128 bytes).
pub const EXTENT_BYTES: usize = 16384;
pub const RECORD: usize = 128;

/// Standard +3 parameters used when the boot sector is unformatted (0xE5).
const STD_SPEC: [u8; 10] = [0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52];
/// Lowest sector ID of a CPC Data format track.
const CPC_DATA_R: u8 = 0xC1;
/// Lowest sector ID of a CPC System format track.
const CPC_SYSTEM_R: u8 = 0x41;
/// Most tracks a +3DOS format may have.
const MAX_TRACKS: u8 = 83;
/// Tracks of the fixed CPC formats (DSM 179 / 170); further cylinders are unused.
const CPC_TRACKS: u8 = 40;

pub(crate) fn not_plus3() -> Error {
    Error::Format("not a +3 disk".into())
}

fn bad(msg: &str) -> Error {
    Error::Format(format!("+3DOS: {msg}"))
}

/// A first track whose boot sector is the standard one: lowest ID 1, 512
/// bytes (copy protection often spoils the other sectors of track 0, which
/// +3DOS does not read).
fn standard_track(ids: &[(u8, usize, u8)]) -> bool {
    let first = ids.iter().min_by_key(|x| x.0);
    first.is_some_and(|&(r, len, n)| r == 1 && len == 512 && n == 2)
}

/// DPB-like parameters derived from the disk specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub format: Plus3Format,
    /// 0 single-sided, 1 double-sided alternating, 2 double-sided
    /// successive (PCW: side 0 outwards, then side 1 back, see `track_pos`).
    pub sidedness: u8,
    pub tracks: u8,
    pub sectors: u8,
    /// Sector size code: size = 128 << n.
    pub n: u8,
    pub reserved: u8,
    /// Block size code: size = 128 << blk_shift.
    pub blk_shift: u8,
    pub dir_blocks: u8,
    pub total_blocks: u16,
    /// Block pointers are 2 bytes (8 per entry) instead of 1 (16 per entry).
    pub wide_ptrs: bool,
    pub dir_entries: usize,
    pub exm: u8,
    /// The standard format stands in for an invalid specification record
    /// (`detect`): the disk is +3 only if its directory proves it.
    pub substituted: bool,
}

impl Geometry {
    /// Chooses the format as +3DOS does: by the lowest sector ID on track 0,
    /// side 0 (0xC1 CPC Data, 0x41 CPC System), else by the specification
    /// record in that track's first sector.
    pub fn detect(disk: &DskImage) -> Result<Geometry> {
        let ids = disk.track_ids(0, 0).ok_or_else(not_plus3)?;
        let min_r = ids.iter().map(|x| x.0).min().ok_or_else(not_plus3)?;
        let tracks = disk.cylinders().min(CPC_TRACKS);
        let cpc = |format, reserved| Geometry::build(format, [0, tracks, 9, 2, reserved, 3, 2]);
        match min_r {
            CPC_DATA_R => cpc(Plus3Format::CpcData, 0),
            CPC_SYSTEM_R => cpc(Plus3Format::CpcSystem, 2),
            _ => {
                let spec = disk.sector(0, 0, min_r).ok_or_else(not_plus3)?;
                // Another system's boot sector: a PC/MSX BPB (a jump first),
                // MDOS (`SDOS` at 204, whatever the first byte).
                if matches!(spec.first(), Some(0xEB | 0xE9)) || spec.get(204..208) == Some(b"SDOS") {
                    return Err(not_plus3());
                }
                // An invalid record (zeros, junk) on a standard first track
                // means the standard +3 format, as +3DOS takes it; the directory
                // still has to prove the disk +3 (`Plus3Fs::open`).
                Geometry::from_spec(spec).or_else(|e| {
                    if standard_track(&ids) {
                        let mut g = Geometry::from_spec(&STD_SPEC)?;
                        g.substituted = true;
                        Ok(g)
                    } else {
                        Err(e)
                    }
                })
            }
        }
    }

    pub fn from_spec(spec: &[u8]) -> Result<Geometry> {
        let spec = spec.get(..10).ok_or_else(not_plus3)?;
        let spec = if spec[0] == 0xE5 { &STD_SPEC[..] } else { spec };
        let (kind, sidedness, tracks, sectors, n, reserved, blk_shift, dir_blocks) = (
            spec[0],
            spec[1] & 0x03,
            spec[2],
            spec[3],
            spec[4],
            spec[5],
            spec[6],
            spec[7],
        );
        if !matches!(kind, 0 | 3)
            || n != 2
            || !(1..=18).contains(&sectors)
            || !(1..=MAX_TRACKS).contains(&tracks)
            || sidedness > 2
            || !(1..=4).contains(&blk_shift)
        {
            return Err(not_plus3());
        }
        let format = if kind == 3 { Plus3Format::Pcw } else { Plus3Format::Plus3 };
        Geometry::build(format, [sidedness, tracks, sectors, n, reserved, blk_shift, dir_blocks])
    }

    /// From `[sidedness, tracks, sectors, n, reserved, blk_shift, dir_blocks]`.
    fn build(format: Plus3Format, p: [u8; 7]) -> Result<Geometry> {
        let [sidedness, tracks, sectors, n, reserved, blk_shift, dir_blocks] = p;
        let mut g = Geometry {
            format,
            sidedness,
            tracks,
            sectors,
            n,
            reserved,
            blk_shift,
            dir_blocks,
            total_blocks: 0,
            wide_ptrs: false,
            dir_entries: 0,
            exm: 0,
            substituted: false,
        };
        let data_tracks = (g.logical_tracks() as usize).saturating_sub(reserved as usize);
        let total = data_tracks * sectors as usize * g.sector_size() / g.block_size();
        g.total_blocks = total as u16;
        g.wide_ptrs = total > 255;
        g.dir_entries = dir_blocks as usize * g.block_size() / ENTRY_LEN;
        let span = g.ptrs_per_entry() * g.block_size();
        if dir_blocks == 0 || dir_blocks as usize >= total || span < EXTENT_BYTES {
            return Err(bad("unsupported disk geometry"));
        }
        g.exm = (span / EXTENT_BYTES - 1) as u8;
        Ok(g)
    }

    pub fn sector_size(&self) -> usize {
        128 << self.n
    }

    pub fn block_size(&self) -> usize {
        128 << self.blk_shift
    }

    /// Sides the format uses: 1, or 2 (alternating or successive).
    pub fn sides(&self) -> u8 {
        if self.sidedness == 0 {
            1
        } else {
            2
        }
    }

    pub fn logical_tracks(&self) -> u16 {
        self.tracks as u16 * self.sides() as u16
    }

    /// Physical extent (directory-entry index within a file) holding a
    /// logical extent: one entry covers `k*(EXM+1) ..= k*(EXM+1)+EXM`, and
    /// EX stores the highest logical extent the entry reaches.
    pub fn phys_extent(&self, logical: u16) -> u16 {
        logical / (self.exm as u16 + 1)
    }

    pub fn ptrs_per_entry(&self) -> usize {
        if self.wide_ptrs {
            8
        } else {
            16
        }
    }

    /// Logical track -> (cylinder, head): one side; alternating sides
    /// (sidedness 1); successive sides (2, PCW): side 0 outwards, then side 1
    /// back from the last cylinder (libdsk's "out and back"). `t` must be
    /// below `logical_tracks` (callers check; past it the result is no track
    /// of the format).
    pub fn track_pos(&self, t: u16) -> (u8, u8) {
        debug_assert!(t < self.logical_tracks(), "logical track {t} out of range");
        let tracks = self.tracks as u16;
        match self.sidedness {
            0 => (t as u8, 0),
            1 => ((t / 2) as u8, (t % 2) as u8),
            _ if t < tracks => (t as u8, 0),
            _ => ((2 * tracks).saturating_sub(1 + t) as u8, 1),
        }
    }

    /// (cylinder, head) -> logical track; `None` for a track the format leaves unused.
    pub fn logical_of(&self, cyl: u8, head: u8) -> Option<u16> {
        let (c, tracks) = (cyl as u16, self.tracks as u16);
        let t = match (self.sidedness, head) {
            (0, 0) => c,
            (1, 0 | 1) => c * 2 + head as u16,
            (2, 0) if c < tracks => c,
            (2, 1) if c < tracks => 2 * tracks - 1 - c,
            _ => return None,
        };
        (t < self.logical_tracks()).then_some(t)
    }

    /// Logical data-area sector index (0 = first sector after reserved
    /// tracks) -> (cylinder, head, R).
    pub fn sector_pos(&self, disk: &DskImage, idx: usize) -> Option<(u8, u8, u8)> {
        let t = self.reserved as usize + idx / self.sectors as usize;
        let s = idx % self.sectors as usize;
        if t >= self.logical_tracks() as usize {
            return None;
        }
        let (cyl, head) = self.track_pos(t as u16);
        let min_r = disk.track_ids(cyl, head)?.iter().map(|x| x.0).min()?;
        let r = (min_r as usize).checked_add(s)?;
        Some((cyl, head, u8::try_from(r).ok()?))
    }

    /// Lowest sector ID every track of a CPC format must have; `None` for +3/PCW.
    pub fn base_r(&self) -> Option<u8> {
        match self.format {
            Plus3Format::CpcData => Some(CPC_DATA_R),
            Plus3Format::CpcSystem => Some(CPC_SYSTEM_R),
            Plus3Format::Plus3 | Plus3Format::Pcw => None,
        }
    }

    /// True if every used track has exactly `sectors` sectors of
    /// `128 << n` bytes with consecutive R (on CPC formats from the format's base ID).
    pub fn regular(&self, disk: &DskImage) -> bool {
        (0..self.logical_tracks()).all(|t| {
            let (cyl, head) = self.track_pos(t);
            let Some(ids) = disk.track_ids(cyl, head) else {
                return false;
            };
            if ids.len() != self.sectors as usize
                || ids
                    .iter()
                    .any(|&(_, len, n)| n != self.n || len != self.sector_size())
            {
                return false;
            }
            let mut rs: Vec<u8> = ids.iter().map(|x| x.0).collect();
            rs.sort_unstable();
            self.base_r().is_none_or(|b| rs.first() == Some(&b))
                && rs.windows(2).all(|w| w[0].checked_add(1) == Some(w[1]))
        })
    }

    /// Reads `len` bytes at byte offset `off` of the data area.
    pub fn read_area(&self, disk: &DskImage, off: usize, len: usize) -> Result<Vec<u8>> {
        let ss = self.sector_size();
        let mut out = Vec::with_capacity(len);
        let mut pos = off;
        while out.len() < len {
            let (cyl, head, r) = self
                .sector_pos(disk, pos / ss)
                .ok_or_else(|| bad("sector outside disk"))?;
            let sec = disk
                .sector(cyl, head, r)
                .ok_or_else(|| bad("missing sector"))?;
            let start = pos % ss;
            let take = (ss - start).min(len - out.len());
            let chunk = sec
                .get(start..start + take)
                .ok_or_else(|| bad("short sector"))?;
            out.extend_from_slice(chunk);
            pos += take;
        }
        Ok(out)
    }

    /// Writes `bytes` at byte offset `off` of the data area.
    pub fn write_area(&self, disk: &mut DskImage, off: usize, bytes: &[u8]) -> Result<()> {
        let ss = self.sector_size();
        let mut done = 0;
        while done < bytes.len() {
            let pos = off + done;
            let (cyl, head, r) = self
                .sector_pos(disk, pos / ss)
                .ok_or_else(|| bad("sector outside disk"))?;
            let sec = disk
                .sector_mut(cyl, head, r)
                .ok_or_else(|| bad("missing sector"))?;
            let start = pos % ss;
            let take = (ss - start).min(bytes.len() - done);
            sec.get_mut(start..start + take)
                .ok_or_else(|| bad("short sector"))?
                .copy_from_slice(&bytes[done..done + take]);
            done += take;
        }
        Ok(())
    }

    pub fn read_block(&self, disk: &DskImage, block: u16) -> Result<Vec<u8>> {
        let bs = self.block_size();
        self.read_area(disk, block as usize * bs, bs)
    }

    pub fn read_directory(&self, disk: &DskImage) -> Result<Vec<[u8; ENTRY_LEN]>> {
        let raw = self.read_area(disk, 0, self.dir_entries * ENTRY_LEN)?;
        Ok(raw.as_chunks::<ENTRY_LEN>().0.to_vec())
    }
}

/// A parsed file directory entry (one physical extent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirEntry {
    pub user: u8,
    pub name: [u8; 8],
    /// Extension with attribute bits stripped.
    pub ext: [u8; 3],
    /// Logical extent number: S2 * 32 + EX.
    pub extent: u16,
    pub rc: u8,
    /// Non-zero block pointers, in order.
    pub blocks: Vec<u16>,
}

impl DirEntry {
    /// `None` for deleted and non-file entries.
    pub fn parse(raw: &[u8; ENTRY_LEN], g: &Geometry) -> Option<DirEntry> {
        let user = raw[0];
        if user == DELETED || user > MAX_USER {
            return None;
        }
        let mut name = [0u8; 8];
        let mut ext = [0u8; 3];
        for (d, s) in name.iter_mut().zip(&raw[1..9]) {
            *d = s & 0x7F;
        }
        for (d, s) in ext.iter_mut().zip(&raw[9..12]) {
            *d = s & 0x7F;
        }
        let extent = (raw[14] as u16 & 0x3F) * 32 + (raw[12] as u16 & 0x1F);
        let ptrs = &raw[16..32];
        let blocks = if g.wide_ptrs {
            ptrs.as_chunks::<2>()
                .0
                .iter()
                .map(|&c| u16::from_le_bytes(c))
                .filter(|&b| b != 0)
                .collect()
        } else {
            ptrs.iter().map(|&b| b as u16).filter(|&b| b != 0).collect()
        };
        Some(DirEntry {
            user,
            name,
            ext,
            extent,
            rc: raw[15].min(0x80),
            blocks,
        })
    }

    /// A name CP/M could have written: printable ASCII, not starting with a space.
    pub fn named(&self) -> bool {
        self.name[0] != b' ' && self.name.iter().chain(&self.ext).all(|c| (0x20..0x7F).contains(c))
    }

    pub fn same_file(&self, other: &DirEntry) -> bool {
        self.user == other.user && self.name == other.name && self.ext == other.ext
    }

    /// File size in bytes implied by this entry being the last extent.
    pub fn records_bytes(&self) -> u64 {
        (self.extent as u64 * 128 + self.rc as u64) * RECORD as u64
    }
}
