//! Sinclair QL floppy images (QDOS / SMSQ "QL5A", HD "QL5B"): the raw
//! sectors, track 0 side 0, track 0 side 1, track 1 side 0, … — 720 KB =
//! 80 × 2 × 9 × 512 (DD), 1440 KB = 80 × 2 × 18 × 512 (HD).
//!
//! Files see *logical* sectors. Logical sector `ls` lies on track
//! `ls / spc` (spc = sectors per cylinder); the byte `table[ls % spc]` of
//! sector 0 (offset 0x28, `spc` bytes) gives the side (bit 7) and the
//! sector on that track, which is then skewed by `track × soff` (mod
//! sectors per track) — qltools' `LTP`, checked on the user's
//! PICole2.img (text files read whole only this way).
//!
//! Sector 0 (big-endian words): 0 `QL5A`, 4 label (10, space-padded),
//! 0x0E random, 0x10 update count (long), 0x14 free / 0x16 good / 0x18
//! total sectors, 0x1A sectors per track, 0x1C per cylinder, 0x1E tracks,
//! 0x20 sectors per cluster, 0x22/0x24 end of directory (sector, byte),
//! 0x26 skew, 0x28 logical → physical table, 0x3A physical → logical,
//! 0x4C spare, 0x60 the map: 3 bytes per cluster, 12 bits owner file and
//! 12 bits block of that file. Owners: 0 directory, 0xF80 the map itself,
//! 0xFDx free (x = low nibble of the erased file), 0xFEF bad, 0xFFF none.
//! There are no chains: a file is the clusters it owns, by block number.
//!
//! The directory is file 0: 64-byte entries, entry `n` for file `n`
//! (entry 0 is the directory's own header slot). Entry: 0 length with the
//! 64-byte header (long), 4 access, 5 type (0 data, 1 executable,
//! 2 relocatable, 255 level-2 directory), 6 data space (long), 0x0A
//! extra, 0x0E name length, 0x10 name (36), 0x34 update date, 0x38
//! version, 0x3A file number, 0x3C backup date. A file's first 64 bytes
//! are its header copy (qltools writes the entry there; the sample has
//! zeros) and its data follows. Layout: qltools `qltools.h` / `qltools.c`.

pub mod mdv;
pub mod medium;
pub mod pcfile;
pub mod win;
pub mod write;

pub use pcfile::{from_pc, to_pc, PcFile};
pub use medium::QlMedium;
pub use win::QlWin;
pub use write::{sanitize_label, sanitize_name, QdosFile};

use crate::{Error, Result};

pub const SECTOR: usize = 512;
/// 720 KB double density.
pub const DD_LEN: usize = 80 * 2 * 9 * SECTOR;
/// 1440 KB high density.
pub const HD_LEN: usize = 80 * 2 * 18 * SECTOR;
pub const ENTRY_LEN: usize = 64;
/// The header copy that starts every file.
pub const HEADER_LEN: usize = 64;
pub const NAME_LEN: usize = 36;
pub const LABEL_LEN: usize = 10;
pub(crate) const MAP_AT: usize = 0x60;

pub(crate) const OWNER_DIR: u16 = 0;
pub(crate) const OWNER_MAP: u16 = 0xF80;
/// Owners from here up are not files.
pub(crate) const FIRST_SPECIAL: u16 = 0xF80;

/// Type of a level-2 directory.
pub const TYPE_DIR: u8 = 255;

pub(crate) fn bad(msg: &str) -> Error {
    Error::Format(format!("QDOS: {msg}"))
}

pub(crate) fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

pub(crate) fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Owner is a free (unused or erased) cluster.
pub(crate) fn is_free(owner: u16) -> bool {
    owner & 0xFF0 == 0xFD0
}

/// A QL disk image by size and signature (`QL5A` / `QL5B`); `parse` checks
/// the rest, so a damaged QL disk is still taken for one and reports why.
pub fn is_qdos(bytes: &[u8]) -> bool {
    (bytes.len() == DD_LEN || bytes.len() == HD_LEN) && (bytes.starts_with(b"QL5A") || bytes.starts_with(b"QL5B"))
}

/// A QL name or label as text: printable ASCII as it is, other bytes `?`.
pub fn name_text(name: &[u8]) -> String {
    name.iter().map(|&c| if (0x20..=0x7E).contains(&c) { c as char } else { '?' }).collect()
}

/// Disk geometry from sector 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub spt: usize,
    pub spc: usize,
    pub allc: usize,
    pub soff: usize,
    pub total: usize,
    pub clusters: usize,
    /// Logical sector in cylinder → side (bit 7) and sector.
    pub table: Vec<u8>,
    /// Whole clusters the header and map take (logical sectors from 0).
    pub map_clusters: usize,
}

impl Geometry {
    fn read(b: &[u8]) -> Result<Geometry> {
        if !is_qdos(b) {
            return Err(bad("not a QL disk image (QL5A/QL5B, 720K or 1440K)"));
        }
        let spt = be16(b, 0x1A) as usize;
        let spc = be16(b, 0x1C) as usize;
        let tracks = be16(b, 0x1E) as usize;
        let allc = be16(b, 0x20) as usize;
        let soff = be16(b, 0x26) as usize;
        let total = be16(b, 0x18) as usize;
        if !(1..=18).contains(&spt) || spc != 2 * spt || tracks == 0 || tracks * spc * SECTOR != b.len() {
            return Err(bad("geometry does not match the image size"));
        }
        if total != tracks * spc || allc == 0 || allc > 64 || !total.is_multiple_of(allc) {
            return Err(bad("bad sector or cluster count"));
        }
        let table = b[0x28..0x28 + spc].to_vec();
        let mut seen = vec![false; spc];
        for &t in &table {
            let (side, s) = ((t >> 7) as usize, (t & 0x7F) as usize);
            if s >= spt || seen[side * spt + s] {
                return Err(bad("bad sector table"));
            }
            seen[side * spt + s] = true;
        }
        if table[0] != 0 {
            return Err(bad("sector 0 is not the first sector"));
        }
        let clusters = total / allc;
        let map_sectors = (MAP_AT + 3 * clusters).div_ceil(SECTOR);
        let map_clusters = map_sectors.div_ceil(allc);
        if map_clusters >= clusters {
            return Err(bad("map larger than the disk"));
        }
        Ok(Geometry { spt, spc, allc, soff, total, clusters, table, map_clusters })
    }

    /// Image offset of logical sector `ls` (< `total`).
    pub fn sector_off(&self, ls: usize) -> usize {
        let track = ls / self.spc;
        let t = self.table[ls % self.spc] as usize;
        let side = t >> 7;
        let s = ((t & 0x7F) + track * self.soff) % self.spt;
        ((track * 2 + side) * self.spt + s) * SECTOR
    }

    pub fn cluster_bytes(&self) -> usize {
        self.allc * SECTOR
    }
}

/// One used directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QdosEntry {
    /// File number = directory slot (1…).
    pub file: u16,
    /// Data bytes `read` gives (directory length less the 64-byte header).
    pub length: u32,
    pub access: u8,
    /// 0 data, 1 executable, 2 relocatable, 255 directory.
    pub typ: u8,
    /// Data space of an executable.
    pub data_space: u32,
    pub extra: u32,
    /// Up to 36 bytes; `_` separates directories by convention.
    pub name: Vec<u8>,
    pub update: u32,
    pub version: u16,
    pub backup: u32,
    /// The 64 bytes as stored.
    pub raw: [u8; ENTRY_LEN],
    /// Damaged entry (name longer than 36, length below the header or
    /// past the disk): listed, never read or changed, its clusters kept.
    pub odd: bool,
}

impl QdosEntry {
    pub(crate) fn parse(file: u16, raw: &[u8], disk_bytes: usize) -> Option<QdosEntry> {
        let len = be32(raw, 0) as usize;
        let nl = be16(raw, 0x0E) as usize;
        if len == 0 && nl == 0 {
            return None;
        }
        let mut r = [0u8; ENTRY_LEN];
        r.copy_from_slice(&raw[..ENTRY_LEN]);
        Some(QdosEntry {
            file,
            length: len.saturating_sub(HEADER_LEN) as u32,
            access: raw[4],
            typ: raw[5],
            data_space: be32(raw, 6),
            extra: be32(raw, 0x0A),
            name: raw[0x10..0x10 + nl.min(NAME_LEN)].to_vec(),
            update: be32(raw, 0x34),
            version: be16(raw, 0x38),
            backup: be32(raw, 0x3C),
            raw: r,
            odd: nl > NAME_LEN || len < HEADER_LEN || len > disk_bytes,
        })
    }

    /// Short type name.
    pub fn type_name(&self) -> &'static str {
        type_name(self.typ)
    }
}

/// `data`, `exec`, `rel`, `dir` or `?`.
pub fn type_name(typ: u8) -> &'static str {
    match typ {
        0 => "data",
        1 => "exec",
        2 => "rel",
        TYPE_DIR => "dir",
        _ => "?",
    }
}

/// A QL disk image held in memory.
#[derive(Debug, Clone)]
pub struct Qdos {
    image: Vec<u8>,
    geo: Geometry,
    /// (owner, block) per cluster.
    map: Vec<(u16, u16)>,
    /// Directory clusters by block.
    dir: Vec<usize>,
    /// Directory length in bytes (entry 0 included).
    eod: usize,
    entries: Vec<QdosEntry>,
}

impl Qdos {
    /// Reads sector 0, the map and the directory. Refuses a bad geometry or
    /// sector table, a map whose first clusters are not the map's, and a
    /// directory with missing or doubled blocks or an end past its
    /// clusters. Files are checked only by `read`, so one broken file does
    /// not hide the others.
    pub fn parse(bytes: &[u8]) -> Result<Qdos> {
        let geo = Geometry::read(bytes)?;
        let mut meta = Vec::with_capacity(geo.map_clusters * geo.cluster_bytes());
        for ls in 0..geo.map_clusters * geo.allc {
            let o = geo.sector_off(ls);
            meta.extend_from_slice(&bytes[o..o + SECTOR]);
        }
        let map: Vec<(u16, u16)> = (0..geo.clusters)
            .map(|c| {
                let x = &meta[MAP_AT + 3 * c..MAP_AT + 3 * c + 3];
                (((x[0] as u16) << 4) | (x[1] as u16 >> 4), (((x[1] & 0x0F) as u16) << 8) | x[2] as u16)
            })
            .collect();
        if map[..geo.map_clusters].iter().any(|&(o, _)| o != OWNER_MAP) {
            return Err(bad("map clusters not marked in the map"));
        }
        let dir = blocks_of(&map, OWNER_DIR, usize::MAX).ok_or_else(|| bad("directory blocks missing or doubled"))?;
        if dir.is_empty() {
            return Err(bad("no directory"));
        }
        let (eb, ey) = (be16(&meta, 0x22) as usize, be16(&meta, 0x24) as usize);
        let eod = eb * SECTOR + ey;
        if ey >= SECTOR || !ey.is_multiple_of(ENTRY_LEN) || eod < ENTRY_LEN || eod > dir.len() * geo.cluster_bytes() {
            return Err(bad("bad end of directory"));
        }
        // Slot n is file n: owners from 0xF80 up are the map's and free
        // clusters', so a longer directory would name files after them.
        if eod / ENTRY_LEN > FIRST_SPECIAL as usize {
            return Err(bad("directory too long"));
        }
        let mut q = Qdos { image: bytes.to_vec(), geo, map, dir, eod, entries: Vec::new() };
        let disk_bytes = q.geo.total * SECTOR;
        let dirbytes = q.dir_bytes();
        q.entries = (1..q.eod / ENTRY_LEN)
            .filter_map(|n| QdosEntry::parse(n as u16, &dirbytes[n * ENTRY_LEN..(n + 1) * ENTRY_LEN], disk_bytes))
            .collect();
        Ok(q)
    }

    pub(crate) fn geo(&self) -> &Geometry {
        &self.geo
    }

    pub(crate) fn image(&self) -> &[u8] {
        &self.image
    }

    pub(crate) fn map(&self) -> &[(u16, u16)] {
        &self.map
    }

    pub(crate) fn dir_clusters(&self) -> &[usize] {
        &self.dir
    }

    pub(crate) fn eod(&self) -> usize {
        self.eod
    }

    /// The bytes of cluster `c`.
    pub(crate) fn cluster(&self, c: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.geo.cluster_bytes());
        for i in 0..self.geo.allc {
            let o = self.geo.sector_off(c * self.geo.allc + i);
            out.extend_from_slice(&self.image[o..o + SECTOR]);
        }
        out
    }

    /// The directory file up to its end.
    pub(crate) fn dir_bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.dir.iter().flat_map(|&c| self.cluster(c)).collect();
        out.truncate(self.eod);
        out
    }

    /// Used entries, in file-number order.
    pub fn entries(&self) -> Vec<QdosEntry> {
        self.entries.clone()
    }

    pub(crate) fn entry(&self, idx: usize) -> Result<&QdosEntry> {
        self.entries.get(idx).ok_or_else(|| bad("no such file"))
    }

    /// Label, trailing spaces dropped.
    pub fn label(&self) -> Vec<u8> {
        write::trim(&self.image[4..4 + LABEL_LEN]).to_vec()
    }

    /// The update counter of sector 0.
    pub fn update_count(&self) -> u32 {
        be32(&self.meta_sector0(), 0x10)
    }

    /// Free sectors as sector 0 records them (writes keep it equal to the
    /// map's count).
    pub fn header_free_sectors(&self) -> u16 {
        be16(&self.meta_sector0(), 0x14)
    }

    fn meta_sector0(&self) -> Vec<u8> {
        self.image[..SECTOR].to_vec()
    }

    /// True for an HD (`QL5B`) disk.
    pub fn is_hd(&self) -> bool {
        self.image.len() == HD_LEN
    }

    /// True when a level-2 directory is on the disk: files are read, but
    /// nothing is written (files inside such a directory are listed in its
    /// own file, not here).
    pub fn read_only(&self) -> bool {
        self.entries.iter().any(|e| e.typ == TYPE_DIR)
    }

    /// Clusters of file `n` by block, `need` blocks of them, each once.
    pub(crate) fn file_clusters(&self, n: u16, need: usize) -> Result<Vec<usize>> {
        if n == OWNER_DIR || n >= FIRST_SPECIAL {
            return Err(bad("file number of a special owner"));
        }
        let mut out = vec![usize::MAX; need];
        for (c, &(o, b)) in self.map.iter().enumerate() {
            if o == n && (b as usize) < need {
                if out[b as usize] != usize::MAX {
                    return Err(bad("a block of the file is in the map twice"));
                }
                out[b as usize] = c;
            }
        }
        if out.contains(&usize::MAX) {
            return Err(bad("file longer than its clusters"));
        }
        Ok(out)
    }

    /// The stored bytes of entry `e` (header copy and data).
    fn stored(&self, e: &QdosEntry) -> Result<Vec<u8>> {
        let len = e.length as usize + HEADER_LEN;
        let need = len.div_ceil(self.geo.cluster_bytes());
        let mut out = Vec::with_capacity(need * self.geo.cluster_bytes());
        for c in self.file_clusters(e.file, need)? {
            out.extend_from_slice(&self.cluster(c));
        }
        out.truncate(len);
        Ok(out)
    }

    /// Data of entry `idx` (an index into `entries`), without the 64-byte
    /// header. Errors on an odd entry and a block missing or doubled in
    /// the map.
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let mut d = self.stored(e)?;
        d.drain(..HEADER_LEN);
        Ok(d)
    }

    /// Free clusters × cluster bytes, counted in the map.
    pub fn free_bytes(&self) -> u64 {
        (self.free_clusters().len() * self.geo.cluster_bytes()) as u64
    }

    /// Free clusters, lowest first.
    pub(crate) fn free_clusters(&self) -> Vec<usize> {
        (0..self.map.len()).filter(|&c| is_free(self.map[c].0)).collect()
    }

    /// The whole image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.image.clone()
    }
}

/// Clusters owned by `owner`, by block: blocks 0…n-1, each once (`None`
/// otherwise); at most `limit` blocks.
fn blocks_of(map: &[(u16, u16)], owner: u16, limit: usize) -> Option<Vec<usize>> {
    let mut v: Vec<(u16, usize)> =
        map.iter().enumerate().filter(|(_, &(o, _))| o == owner).map(|(c, &(_, b))| (b, c)).collect();
    v.sort_unstable();
    if v.len() > limit || v.iter().enumerate().any(|(i, &(b, _))| b as usize != i) {
        return None;
    }
    Some(v.into_iter().map(|(_, c)| c).collect())
}
