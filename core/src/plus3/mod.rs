//! +3DOS (CP/M 2.2-style) filesystem on a DSK image.

pub mod amsdos;
pub mod dir;
pub mod header;
pub mod write;

pub use amsdos::AmsdosHeader;
pub use header::Plus3Header;

use crate::disk::DskImage;
use crate::tap::basic_line;
use crate::zxfile::catalog_fields;
use crate::{zx_name_display, Error, Result, ZxFile};
use dir::{DirEntry, Geometry, ENTRY_LEN};
use header::HEADER_LEN;

/// Largest body (with the BASIC tail) a TR-DOS file can hold (255 sectors).
const MAX_ZX_BODY: usize = 65280;

/// `NAME.EXT` without padding; no dot when the extension is blank.
pub fn name83(name: &[u8; 8], ext: &[u8; 3]) -> String {
    let n = zx_name_display(name).trim_end().to_string();
    let e = zx_name_display(ext).trim_end().to_string();
    if e.is_empty() {
        n
    } else {
        format!("{n}.{e}")
    }
}

impl Plus3File {
    /// As a TR-DOS/tape file: Program → `B` (start = the data length, length
    /// = param2, line = param1, `0x80 0xAA line` tail), Code → `C` (start =
    /// param1), Numbers/Chars →
    /// `D` (start = param1), headerless → `C` at `hobeta_start_addr`. The name
    /// is the 8-byte name; the extension is dropped. `TooLarge` past 65280 bytes.
    pub fn to_zx(&self, hobeta_start_addr: u16) -> Result<ZxFile> {
        let (typ, start, line) = match self.header {
            Some(h) if h.typ == 0 => (b'B', h.param2, Some(h.param1)),
            Some(h) if h.typ == 1 || h.typ == 2 => (b'D', h.param1, None),
            Some(h) => (b'C', h.param1, None),
            None => (b'C', hobeta_start_addr, None),
        };
        let len = self.data.len();
        let mut body = self.data.clone();
        if let Some(l) = line {
            body.extend_from_slice(&[0x80, 0xAA]);
            body.extend_from_slice(&l.to_le_bytes());
        }
        if body.len() > MAX_ZX_BODY {
            return Err(Error::TooLarge);
        }
        let sectors = body.len().div_ceil(256);
        body.resize(sectors * 256, 0);
        let (start, length) = catalog_fields(typ, start, len);
        Ok(ZxFile {
            name: self.name.to_vec(),
            typ,
            start,
            length,
            sectors: sectors as u8,
            line,
            body,
        })
    }

    /// From a TR-DOS/tape file, with the same header fields as
    /// `tap::file_blocks`: `B` → Program (param1 = autostart line, param2 =
    /// the program length), others → Code (param1 = start, param2 = 32768).
    /// The extension is the TR-DOS type letter; data is the first `data_len`
    /// bytes of the body (a shorter body cuts the header's length to match).
    pub fn from_zx(f: &ZxFile) -> Plus3File {
        let mut name = [b' '; 8];
        let k = f.name.len().min(8);
        name[..k].copy_from_slice(&f.name[..k]);
        let len = f.data().len();
        let length = len as u16;
        let header = if f.typ == b'B' {
            Plus3Header { typ: 0, length, param1: basic_line(f), param2: f.prog_len() as u16 }
        } else {
            Plus3Header { typ: 3, length, param1: f.start, param2: 32768 }
        };
        Plus3File {
            name,
            ext: [f.typ, b' ', b' '],
            user: 0,
            header: Some(header),
            data: f.body[..len].to_vec(),
        }
    }

    /// The file as stored on disk: header record (if any) followed by the data.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + HEADER_LEN);
        if let Some(h) = &self.header {
            out.extend_from_slice(&header::build(h, self.data.len()));
        }
        out.extend_from_slice(&self.data);
        out
    }
}

/// Disk format, as +3DOS tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plus3Format {
    /// Specification record in the boot sector (or the standard one for 0xE5).
    Plus3,
    /// Specification record of type 3 (PCW double-sided, double density).
    Pcw,
    /// Sector IDs from 0x41, two reserved tracks.
    CpcSystem,
    /// Sector IDs from 0xC1, no reserved tracks.
    CpcData,
}

impl Plus3Format {
    pub fn label(self) -> &'static str {
        match self {
            Plus3Format::Plus3 => "+3",
            Plus3Format::Pcw => "PCW",
            Plus3Format::CpcSystem => "CPC System",
            Plus3Format::CpcData => "CPC Data",
        }
    }
}

/// A file loaded from a +3 disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plus3File {
    pub name: [u8; 8],
    /// Extension without the attribute bits.
    pub ext: [u8; 3],
    pub user: u8,
    pub header: Option<Plus3Header>,
    /// File data without the 128-byte header.
    pub data: Vec<u8>,
}

/// A file as listed in the directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plus3Entry {
    pub name: [u8; 8],
    pub ext: [u8; 3],
    pub user: u8,
    pub header: Option<Plus3Header>,
    /// An AMSDOS header starting a file without a +3DOS one; it stays in the
    /// data (and in `size`).
    pub amsdos: Option<AmsdosHeader>,
    /// Data bytes, excluding the header.
    pub size: u32,
}

#[derive(Debug, Clone)]
pub struct Plus3Fs {
    pub disk: DskImage,
    pub files: Vec<Plus3Entry>,
    /// Set for irregular track layouts; reading still works.
    pub read_only: bool,
    pub(crate) geom: Geometry,
    /// Raw directory slots (`geom.dir_entries` of them).
    pub(crate) slots: Vec<[u8; ENTRY_LEN]>,
    /// For each entry of `files`: directory slot indices in extent order.
    pub(crate) extents: Vec<Vec<usize>>,
    /// Block allocation map, `geom.total_blocks` long; directory included.
    pub(crate) used: Vec<bool>,
    /// Opened by a relaxed rule (a flawed directory, or the standard format
    /// for an invalid specification); always read-only.
    pub(crate) relaxed: bool,
}

fn bad(msg: &str) -> Error {
    Error::Format(format!("+3DOS: {msg}"))
}

/// The directory area does not read, or holds no sound directory.
fn no_directory() -> Error {
    bad("no readable directory (copy-protected or custom-format disk)")
}

impl Plus3Fs {
    /// A directory with flaws (block pointers outside the disk, blocks shared by
    /// two entries, an extent twice; copy protection writes such decoys) opens
    /// read-only, listing only its sound entries with CP/M names (see
    /// `dir::DirEntry::named`); without any it is no directory at all (a
    /// copy-protected disk with a +3 boot track, or another system's disk).
    /// So does a disk read in the standard format for an invalid
    /// specification record: read-only, and only with a +3DOS/AMSDOS file.
    pub fn open(disk: DskImage) -> Result<Plus3Fs> {
        let geom = Geometry::detect(&disk)?;
        let mut read_only = !geom.regular(&disk);
        let slots = geom.read_directory(&disk).map_err(|_| no_directory())?;

        let in_disk = |b: &u16| (geom.dir_blocks as u16..geom.total_blocks).contains(b);
        let mut entries = Vec::new();
        let mut broken = 0usize;
        for (slot, raw) in slots.iter().enumerate() {
            match DirEntry::parse(raw, &geom) {
                Some(e) if e.blocks.iter().all(in_disk) => entries.push((slot, e)),
                Some(_) => broken += 1,
                None => {}
            }
        }
        let mut used = vec![false; geom.total_blocks as usize];
        for u in used.iter_mut().take(geom.dir_blocks as usize) {
            *u = true;
        }
        let shared = {
            let mut seen = used.clone();
            let mut shared = false;
            for b in entries.iter().flat_map(|(_, e)| &e.blocks) {
                shared |= std::mem::replace(&mut seen[*b as usize], true);
            }
            shared
        };
        let twice = {
            let mut seen = std::collections::HashSet::new();
            !entries.iter().all(|(_, e)| seen.insert((e.user, e.name, e.ext, geom.phys_extent(e.extent))))
        };
        let flawed = broken > 0 || shared || twice;
        if flawed {
            entries.retain(|(_, e)| e.named());
        }
        // A flawed directory, or the standard format standing in for an invalid
        // specification, must prove the disk +3 (below) and is never written.
        let relaxed = flawed || geom.substituted;
        read_only |= relaxed;
        // Group entries into files, in order of first appearance.
        let mut groups: Vec<Vec<(usize, DirEntry)>> = Vec::new();
        for (slot, e) in entries {
            for &b in &e.blocks {
                used[b as usize] = true;
            }
            match groups.iter_mut().find(|g| g[0].1.same_file(&e)) {
                Some(g) => g.push((slot, e)),
                None => groups.push(vec![(slot, e)]),
            }
        }

        let mut fs = Plus3Fs {
            disk,
            files: Vec::with_capacity(groups.len()),
            read_only,
            geom,
            slots,
            extents: Vec::with_capacity(groups.len()),
            used,
            relaxed,
        };
        for mut g in groups {
            // Logical extent order equals physical order; records of the
            // last entry count from logical extent 0 (`records_bytes`).
            let phys = |e: &DirEntry| fs.geom.phys_extent(e.extent);
            g.sort_by_key(|(_, e)| e.extent);
            if g.windows(2).any(|w| phys(&w[0].1) == phys(&w[1].1)) {
                // Two entries for one extent: the file is not CP/M's; the
                // first of each is kept, and the disk is not written.
                g.dedup_by(|b, a| phys(&a.1) == phys(&b.1));
                fs.read_only = true;
            }
            let last = &g[g.len() - 1].1;
            let nblocks: usize = g.iter().map(|(_, e)| e.blocks.len()).sum();
            let avail = (nblocks * fs.geom.block_size()) as u64;
            let rec_size = last.records_bytes().min(avail);
            let first = &g[0].1;
            let head = match first.blocks.first() {
                Some(&b) if phys(first) == 0 => fs.geom.read_block(&fs.disk, b).ok(),
                _ => None,
            };
            let hdr = head
                .as_deref()
                .and_then(header::parse)
                .filter(|&(_, total)| total as usize >= HEADER_LEN);
            let (header, size) = match hdr {
                Some((h, total)) => (Some(h), (total as u64).min(avail) - HEADER_LEN as u64),
                None => (None, rec_size),
            };
            let amsdos = if header.is_none() { head.as_deref().and_then(amsdos::parse) } else { None };
            fs.files.push(Plus3Entry {
                name: first.name,
                ext: first.ext,
                user: first.user,
                header,
                amsdos,
                size: size.min(u32::MAX as u64) as u32,
            });
            fs.extents.push(g.into_iter().map(|(s, _)| s).collect());
        }
        // Junk may pass for a few entries with printable names, another
        // system's blank disk for an empty directory; a +3DOS or AMSDOS header
        // (signature or checksum) at the start of a file may not.
        if relaxed && fs.files.iter().all(|f| f.header.is_none() && f.amsdos.is_none()) {
            return Err(no_directory());
        }
        Ok(fs)
    }

    /// Block numbers of file `idx`, in file order.
    pub(crate) fn file_blocks(&self, idx: usize) -> Result<Vec<u16>> {
        let slots = self.extents.get(idx).ok_or_else(|| bad("no such file"))?;
        let mut out = Vec::new();
        for &s in slots {
            let raw = self.slots.get(s).ok_or_else(|| bad("no such slot"))?;
            let e = DirEntry::parse(raw, &self.geom).ok_or_else(|| bad("stale slot"))?;
            out.extend(e.blocks);
        }
        Ok(out)
    }

    pub fn load(&self, idx: usize) -> Result<Plus3File> {
        let entry = self.files.get(idx).ok_or_else(|| bad("no such file"))?;
        let skip = if entry.header.is_some() {
            HEADER_LEN
        } else {
            0
        };
        let want = skip + entry.size as usize;
        let mut raw = Vec::with_capacity(want);
        for b in self.file_blocks(idx)? {
            if raw.len() >= want {
                break;
            }
            raw.extend(self.geom.read_block(&self.disk, b)?);
        }
        if raw.len() < want {
            return Err(bad("file data truncated"));
        }
        Ok(Plus3File {
            name: entry.name,
            ext: entry.ext,
            user: entry.user,
            header: entry.header,
            data: raw[skip..want].to_vec(),
        })
    }

    pub fn format(&self) -> Plus3Format {
        self.geom.format
    }

    pub fn free_kb(&self) -> u32 {
        let free = self.used.iter().filter(|&&u| !u).count();
        (free * self.geom.block_size() / 1024) as u32
    }
}
