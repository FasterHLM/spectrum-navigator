//! IS-DOS (Iskra Soft DOS, ZX Spectrum / ATM) disks in an FDI container,
//! read only.
//!
//! The format as the sample disks show it (no public specification was
//! reachable; every rule below was checked against 31 real images):
//!
//! - A track holds five sectors of 1024 bytes (numbered 1-4 and 9). The disk
//!   is addressed in 256-byte blocks: block `c` is the `(c % 4)`-th quarter of
//!   the `(c % 20) / 4`-th sector of linear track `c / 20` (cylinder * 2 + side).
//! - Sector 0 is the boot sector: `18 5E` (JR), the volume name in bytes 2..13,
//!   the block of the root directory in bytes 0x14-0x15 (3 or 4).
//! - A directory is a file: 32-byte entries, the first one is its own header
//!   (the entry the parent holds, with the real size), then the files and
//!   folders. An entry whose first name byte is 0 is free.
//! - Entry: 0-7 name, 8-10 extension (cp866, space-padded), 11 attributes,
//!   12-13 load address of a code file (0 for data), 14-16 length in bytes
//!   (24 bits; a folder: 16), 17-18 first block, or the block of the extent
//!   table for a fragmented file; 19 `systemFlag` and 20-25 reserved in xISD
//!   (`iSDOS.hpp`), SN reads neither. xISD tells a free entry by attribute
//!   bit `0x01`, not by the first name byte.
//!   Attributes: `0x20` folder (`0xFF`, the system files `device.sys` and
//!   `boot.sys`, is not one), `0x40` the file is contiguous from its first
//!   block; without it the file is the extents of its table.
//! - Extent table (one block): a count, then that many 3-byte extents (first
//!   block 16 bits, number of blocks 8 bits).

use std::collections::HashSet;

use crate::bsdos::Loc;
use crate::disk::FdiDisk;
use crate::{cp866_to_char, zx_name_display, Error, Result, ZxFile};

/// Where the blocks are: an FDI of 1024-byte sectors, or a raw image of the
/// blocks one after another (`sv_image.com` IMG).
#[derive(Debug, Clone)]
enum Media {
    Fdi(FdiDisk),
    Raw(Vec<u8>),
}

/// Bytes of a block, the unit files and folders are allocated in.
pub const BLOCK: usize = 256;
const BLOCKS_PER_TRACK: u32 = 20;
const ENTRY: usize = 32;
/// Extents one table block holds.
const MAX_EXTENTS: usize = (BLOCK - 1) / 3;
/// Folders listed at most / folders nested at most (a tree is never walked
/// unbounded, whatever a damaged disk says).
const MAX_DIRS: usize = 4096;
const MAX_DEPTH: usize = 24;
/// Entries read in all folders at most, and unreadable folders kept with
/// their reason: a damaged disk never costs more than this.
const MAX_ROWS: usize = 65536;
const MAX_BROKEN: usize = 256;

const ATTR_EXISTS: u8 = 0x01;
const ATTR_DIR: u8 = 0x20;
const ATTR_CONTIGUOUS: u8 = 0x40;
const ATTR_SYSTEM: u8 = 0xFF;

fn bad(msg: &str) -> Error {
    Error::Format(format!("IS-DOS: {msg}"))
}

/// A directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsdosEntry {
    pub name: [u8; 8],
    pub ext: [u8; 3],
    pub attr: u8,
    /// Load address of a code file; 0 for any other.
    pub load: u16,
    pub size: u32,
    /// First block, or the extent table of a fragmented file.
    pub start: u16,
    pub is_dir: bool,
    /// Deleted: bit 0 of the attributes clear (Info Guide #07: 0 deleted,
    /// 1 there). Its blocks may hold other files by now: in the samples the
    /// checksum of 793 of 833 such files with one no longer agrees.
    pub deleted: bool,
    /// Date of creation (bytes 30-31, MS-DOS packing: year - 1980, month,
    /// day) as (year, month, day); `None` when the field holds no date.
    pub date: Option<(u16, u8, u8)>,
    /// Checksum of the file (bytes 26-27; `ch+2.com` of IS-DOS checks it).
    pub sum: u16,
}

fn trim_end(b: &[u8]) -> &[u8] {
    let n = b.iter().rposition(|&c| c != b' ' && c != 0).map_or(0, |p| p + 1);
    &b[..n]
}

/// `NAME.EXT` as bytes (no dot without an extension).
fn name_bytes(name: &[u8; 8], ext: &[u8; 3]) -> Vec<u8> {
    let mut out = trim_end(name).to_vec();
    let x = trim_end(ext);
    if !x.is_empty() {
        out.push(b'.');
        out.extend_from_slice(x);
    }
    out
}

/// PC name of `NAME.EXT`: cp866 as Unicode, `_` for what a PC name cannot
/// hold (control codes, `\ / : * ? " < > |`, trailing dots and spaces); `_`
/// for an empty name, `_` after a Windows device name.
fn pc_name_of(name: &[u8; 8], ext: &[u8; 3]) -> String {
    let s: String = name_bytes(name, ext)
        .iter()
        .map(|&c| match c {
            0..=0x1F | b'\\' | b'/' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|' | 0x7F => '_',
            c => cp866_to_char(c),
        })
        .collect();
    let s = s.trim_end_matches(['.', ' ']);
    if s.is_empty() {
        "_".to_string()
    } else {
        crate::pcname::not_device(s)
    }
}

/// An MS-DOS packed date (`yyyyyyym mmmddddd`, year from 1980); `None` for a
/// month or day out of range, or a year IS-DOS cannot have written (it
/// appeared in 1992; in the 31 sample disks 9288 of 9411 entries date from
/// 1992-2019, the rest is 0 or junk such as 1980 and 2071).
fn dos_date(d: u16) -> Option<(u16, u8, u8)> {
    let (y, m, day) = (1980 + (d >> 9), (d >> 5 & 15) as u8, (d & 31) as u8);
    let days = match m {
        2 if y % 4 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    ((1990..=2050).contains(&y) && (1..=12).contains(&m) && (1..=days).contains(&day)).then_some((y, m, day))
}

impl IsdosEntry {
    /// The date as `dd.mm.yy`, or empty.
    pub fn date_text(&self) -> String {
        self.date.map_or_else(String::new, |(y, m, d)| format!("{d:02}.{m:02}.{:02}", y % 100))
    }
}

impl IsdosEntry {
    fn parse(b: &[u8]) -> IsdosEntry {
        let attr = b[11];
        let deleted = attr & ATTR_EXISTS == 0 && attr != ATTR_SYSTEM;
        let folder = attr & ATTR_DIR != 0 && attr != ATTR_SYSTEM;
        IsdosEntry {
            name: b[..8].try_into().unwrap(),
            ext: b[8..11].try_into().unwrap(),
            attr,
            load: u16::from_le_bytes([b[12], b[13]]),
            // A folder's byte 16 is not part of its length.
            size: u32::from(b[14]) | u32::from(b[15]) << 8 | if folder { 0 } else { u32::from(b[16]) << 16 },
            start: u16::from_le_bytes([b[17], b[18]]),
            // A deleted folder is not entered (its blocks may be reused).
            is_dir: folder && !deleted,
            deleted,
            date: dos_date(u16::from_le_bytes([b[30], b[31]])),
            sum: u16::from_le_bytes([b[26], b[27]]),
        }
    }

    /// The file is contiguous from `start` (no extent table).
    pub fn contiguous(&self) -> bool {
        self.attr & ATTR_CONTIGUOUS != 0
    }

    /// `NAME.EXT` for the panel.
    pub fn display_name(&self) -> String {
        zx_name_display(&name_bytes(&self.name, &self.ext))
    }

    /// The name of the file written to a PC.
    pub fn pc_name(&self) -> String {
        pc_name_of(&self.name, &self.ext)
    }
}

/// A file read out of the disk, as it is: the bytes, the name, the load
/// address of a code file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsdosFile {
    pub name: [u8; 8],
    pub ext: [u8; 3],
    pub attr: u8,
    pub load: u16,
    pub data: Vec<u8>,
}

impl IsdosFile {
    /// `NAME.EXT` for messages.
    pub fn display_name(&self) -> String {
        zx_name_display(&name_bytes(&self.name, &self.ext))
    }

    /// The name of the file written to a PC.
    pub fn pc_name(&self) -> String {
        pc_name_of(&self.name, &self.ext)
    }

    /// A code file with a load address that a Spectrum CODE file can hold:
    /// the only IS-DOS file with an obvious form on another disk.
    pub fn is_code(&self) -> bool {
        self.load != 0 && !self.data.is_empty() && self.data.len() <= 255 * BLOCK
    }

    /// The file as a Spectrum CODE file at its load address (the name cut to
    /// 8 bytes); `TooLarge` when it is not [`code`](Self::is_code).
    pub fn to_zx(&self) -> Result<ZxFile> {
        if !self.is_code() {
            return Err(Error::TooLarge);
        }
        let sectors = self.data.len().div_ceil(BLOCK);
        let mut body = self.data.clone();
        body.resize(sectors * BLOCK, 0);
        Ok(ZxFile {
            name: trim_end(&self.name).to_vec(),
            typ: b'C',
            start: self.load,
            length: self.data.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        })
    }
}

/// A folder read at open: its place in the tree and its entries.
#[derive(Debug, Clone)]
struct Dir {
    /// `0` for the root, else the folder's first block (or table).
    id: u16,
    parent: Option<usize>,
    name: Vec<u8>,
    rows: Vec<IsdosEntry>,
}

/// An IS-DOS disk (read only) with the folder a panel is in.
#[derive(Debug, Clone)]
pub struct Isdos {
    disk: Media,
    /// Blocks the image holds.
    total: u32,
    /// Blocks of the disk as block 0 says (bytes 18-19): more than `total`
    /// when the image was cut (an FDI of 79 cylinders of a disk of 80).
    volume: u32,
    /// Free blocks by the allocation map (block 1 on, a bit a block, bit 7
    /// first: of 85215 blocks of files in the samples 1 is not marked so,
    /// 180 the other way round); `None` when the map does not read.
    free: Option<u32>,
    label: Vec<u8>,
    dirs: Vec<Dir>,
    /// Folders that could not be read: `(id, why)`, the first [`MAX_BROKEN`].
    broken: Vec<(u16, String)>,
    /// How many could not be read (a damaged disk may have thousands).
    broken_count: usize,
    at: usize,
    /// The container a disk was read from (`UDI`, `TD0`) and whether its checksums held.
    container: Option<(&'static str, bool)>,
}

impl Isdos {
    /// Opens the disk of an FDI container; the whole folder tree is read.
    pub fn open(disk: FdiDisk) -> Result<Isdos> {
        let boot = disk.read_1k(0, 0)?;
        if boot[..2] != [0x18, 0x5E] {
            return Err(bad("no IS-DOS boot sector"));
        }
        let total = disk.track_count() as u32 * BLOCKS_PER_TRACK;
        Isdos::open_media(Media::Fdi(disk), &boot, total)
    }

    /// True if `bytes` look like a raw IS-DOS image (the blocks one after
    /// another, as `sv_image.com` saves a disk or a hard disk partition): the
    /// `DSK` mark at 10 or 13 of block 0, the root folder inside the image.
    pub fn is_raw(bytes: &[u8]) -> bool {
        bytes.len() >= 3 * BLOCK
            && bytes.len().is_multiple_of(BLOCK)
            && (bytes[10..13] == *b"DSK" || bytes[13..16] == *b"DSK")
            && (bytes[..2] == [0, 0] || bytes[..2] == [0x18, 0x5E])
            && (1..bytes.len() / BLOCK).contains(&usize::from(u16::from_le_bytes([bytes[0x14], bytes[0x15]])))
    }

    /// Opens a raw image of blocks (the `.img` of `sv_image.com`).
    pub fn open_raw(bytes: Vec<u8>) -> Result<Isdos> {
        if !Isdos::is_raw(&bytes) {
            return Err(bad("not an IS-DOS image"));
        }
        let boot = bytes[..BLOCK].to_vec();
        let total = (bytes.len() / BLOCK) as u32;
        Isdos::open_media(Media::Raw(bytes), &boot, total)
    }

    fn open_media(disk: Media, boot: &[u8], total: u32) -> Result<Isdos> {
        // The name: 8 characters before the `DSK` mark at 10, 11 before the
        // one at 13 (from 22.01.1997, zxbyte.org).
        let label = if boot[10..13] == *b"DSK" { boot[2..10].to_vec() } else { boot[2..13].to_vec() };
        let volume = match u32::from(u16::from_le_bytes([boot[18], boot[19]])) {
            0 => total,
            v => v,
        };
        let mut fs =
            Isdos { disk, total, volume, free: None, label, dirs: Vec::new(), broken: Vec::new(), broken_count: 0, at: 0, container: None };
        fs.free = fs.count_free();
        let root_at = u32::from(u16::from_le_bytes([boot[0x14], boot[0x15]]));
        if root_at == 0 {
            return Err(bad("no root directory"));
        }
        let header = fs.block(root_at)?;
        let root = IsdosEntry::parse(&header[..ENTRY]);
        if !root.is_dir {
            return Err(bad("the root directory is not one"));
        }
        let rows = fs.read_dir(&root)?;
        fs.dirs.push(Dir { id: 0, parent: None, name: Vec::new(), rows, });
        fs.walk();
        Ok(fs)
    }

    /// Reads every folder below the root, breadth first.
    fn walk(&mut self) {
        let mut seen: HashSet<u16> = HashSet::new();
        let mut depth = vec![0usize];
        let mut rows_read = self.dirs.first().map_or(0, |d| d.rows.len());
        let mut next = 0;
        while next < self.dirs.len() {
            let subs: Vec<usize> = (0..self.dirs[next].rows.len()).filter(|&i| self.dirs[next].rows[i].is_dir).collect();
            for i in subs {
                let e = self.dirs[next].rows[i].clone();
                let why = if depth[next] + 1 > MAX_DEPTH {
                    Some("folders nested too deep".to_string())
                } else if self.dirs.len() >= MAX_DIRS || rows_read >= MAX_ROWS {
                    Some("too many folders or files on the disk".to_string())
                } else if e.start == 0 || !seen.insert(e.start) {
                    // A folder met twice (a loop, an alias) is listed once.
                    Some("the folder is listed elsewhere (a loop)".to_string())
                } else {
                    match self.read_dir(&e) {
                        Ok(rows) => {
                            rows_read += rows.len();
                            self.dirs.push(Dir { id: e.start, parent: Some(next), name: name_bytes(&e.name, &e.ext), rows });
                            depth.push(depth[next] + 1);
                            None
                        }
                        Err(err) => Some(err.to_string()),
                    }
                };
                if let Some(why) = why {
                    // Not entered (see `sub_folder`: a loop leads nowhere).
                    self.broken_count += 1;
                    if self.broken.len() < MAX_BROKEN {
                        self.broken.push((e.start, why));
                    }
                }
            }
            next += 1;
        }
    }

    /// Volume name from the boot sector.
    pub fn label(&self) -> Vec<u8> {
        trim_end(&self.label).to_vec()
    }

    /// Linear blocks of the image.
    pub fn blocks(&self) -> u32 {
        self.total
    }

    /// Blocks of the disk as block 0 says (more than [`Isdos::blocks`] when
    /// the image is cut short).
    pub fn volume(&self) -> u32 {
        self.volume
    }

    /// Free blocks by the allocation map.
    pub fn free_blocks(&self) -> Option<u32> {
        self.free
    }

    /// Records that the disk came out of a UDI or TD0 container (`crc_ok`: its checksums held).
    pub fn set_container(&mut self, kind: &'static str, crc_ok: bool) {
        self.container = Some((kind, crc_ok));
    }

    /// `UDI`, `TD0`, `IMG` or `FDI`: where the disk was read from.
    pub fn container(&self) -> &'static str {
        match (self.container, &self.disk) {
            (Some((k, _)), _) => k,
            (None, Media::Raw(_)) => "IMG",
            (None, _) => "FDI",
        }
    }

    /// True when the container checksum did not match.
    pub fn crc_error(&self) -> bool {
        matches!(self.container, Some((_, false)))
    }

    /// True for a raw image of blocks (IMG), false for an FDI.
    pub fn is_img(&self) -> bool {
        matches!(self.disk, Media::Raw(_))
    }

    fn count_free(&self) -> Option<u32> {
        let bits = BLOCK as u32 * 8;
        let mut free = 0;
        for b in 0..self.volume.div_ceil(bits) {
            let map = self.block(1 + b).ok()?;
            for (i, &byte) in map.iter().enumerate() {
                for bit in 0..8u32 {
                    let c = b * bits + i as u32 * 8 + bit;
                    if c < self.volume && (byte << bit) & 0x80 == 0 {
                        free += 1;
                    }
                }
            }
        }
        Some(free)
    }

    fn block(&self, c: u32) -> Result<[u8; BLOCK]> {
        if c >= self.total {
            return Err(bad("block beyond the end of the disk"));
        }
        match &self.disk {
            Media::Fdi(disk) => {
                let sector = disk.read_1k((c / BLOCKS_PER_TRACK) as usize, (c % BLOCKS_PER_TRACK / 4) as usize)?;
                let o = (c % 4) as usize * BLOCK;
                Ok(sector[o..o + BLOCK].try_into().unwrap())
            }
            Media::Raw(bytes) => {
                let o = c as usize * BLOCK;
                Ok(bytes[o..o + BLOCK].try_into().unwrap())
            }
        }
    }

    /// The blocks holding the first `size` bytes of `e`.
    fn blocks_of(&self, e: &IsdosEntry, size: u32) -> Result<Vec<u32>> {
        let n = size.div_ceil(BLOCK as u32);
        if n > self.total {
            return Err(bad("file longer than the disk"));
        }
        let start = u32::from(e.start);
        if e.contiguous() {
            if n > 0 && start + n > self.total {
                return Err(bad("file beyond the end of the disk"));
            }
            return Ok((start..start + n).collect());
        }
        if n == 0 {
            return Ok(Vec::new());
        }
        let table = self.block(start)?;
        let mut out = Vec::with_capacity(n as usize);
        for x in table[1..].as_chunks::<3>().0.iter().take((table[0] as usize).min(MAX_EXTENTS)) {
            let first = u32::from(u16::from_le_bytes([x[0], x[1]]));
            for c in first..first + u32::from(x[2]) {
                if out.len() < n as usize {
                    out.push(c);
                }
            }
        }
        if out.len() < n as usize {
            return Err(bad("the extents are shorter than the file"));
        }
        Ok(out)
    }

    fn read_blocks(&self, blocks: &[u32], size: usize) -> Result<Vec<u8>> {
        let mut data = Vec::with_capacity(blocks.len() * BLOCK);
        for &c in blocks {
            data.extend_from_slice(&self.block(c)?);
        }
        data.truncate(size);
        Ok(data)
    }

    /// The entries of folder `e` (its header, the first entry, is left out).
    /// The size in the header wins over the parent's when it is smaller: a
    /// folder that shrank keeps the larger size in its parent's entry.
    fn read_dir(&self, e: &IsdosEntry) -> Result<Vec<IsdosEntry>> {
        let blocks = self.blocks_of(e, e.size)?;
        let Some(&first) = blocks.first() else { return Ok(Vec::new()) };
        let head = self.block(first)?;
        let own = u32::from(u16::from_le_bytes([head[14], head[15]]));
        let size = if own > 0 && own < e.size { own } else { e.size };
        let data = self.read_blocks(&blocks[..size.div_ceil(BLOCK as u32) as usize], size as usize)?;
        Ok(data.as_chunks::<ENTRY>().0.iter().skip(1).filter(|c| c[0] != 0).map(|c| IsdosEntry::parse(c)).collect())
    }

    /// Entries of the folder the panel is in.
    pub fn rows(&self) -> &[IsdosEntry] {
        &self.dirs[self.at].rows
    }

    /// Files, not counting folders, in the folder the panel is in.
    pub fn file_count(&self) -> usize {
        self.rows().iter().filter(|e| !e.is_dir && !e.deleted).count()
    }

    /// Every file on the disk, in all folders.
    pub fn total_files(&self) -> usize {
        self.dirs.iter().map(|d| d.rows.iter().filter(|e| !e.is_dir && !e.deleted).count()).sum()
    }

    /// Folders on the disk that were read (the root is not counted).
    pub fn total_folders(&self) -> usize {
        self.dirs.len() - 1
    }

    /// Folders that could not be read (damaged, nested too deep, a loop).
    pub fn broken_folders(&self) -> usize {
        self.broken_count
    }

    /// The folder the panel is in (`Loc::dir` 0 is the root).
    pub fn folder(&self) -> Option<Loc> {
        Some(Loc { disk: 0, dir: self.dirs[self.at].id })
    }

    fn find(&self, id: u16) -> Option<usize> {
        self.dirs.iter().position(|d| d.id == id)
    }

    /// Goes to a folder; `None` is the root. An error leaves the panel where
    /// it was.
    pub fn set_folder(&mut self, f: Option<Loc>) -> Result<()> {
        let Some(loc) = f else {
            self.at = 0;
            return Ok(());
        };
        match self.find(loc.dir).filter(|_| loc.disk == 0) {
            Some(i) => {
                self.at = i;
                Ok(())
            }
            None => Err(match self.broken.iter().find(|b| b.0 == loc.dir) {
                Some((_, why)) => bad(&format!("folder cannot be read ({why})")),
                None => bad("no such folder"),
            }),
        }
    }

    /// The folder row `idx` opens, `None` for a file.
    /// A row naming a folder read as another folder's child (a loop, an
    /// alias) leads nowhere: `None`, so copies and totals never walk round it.
    pub fn sub_folder(&self, idx: usize) -> Option<Loc> {
        let e = self.rows().get(idx).filter(|e| e.is_dir)?;
        match self.find(e.start) {
            Some(i) if i == 0 || self.dirs[i].parent != Some(self.at) => None,
            _ => Some(Loc { disk: 0, dir: e.start }),
        }
    }

    /// Opens folder row `idx`; false (nothing changes) for a file.
    pub fn enter(&mut self, idx: usize) -> Result<bool> {
        match self.sub_folder(idx) {
            Some(loc) => self.set_folder(Some(loc)).map(|_| true),
            None if self.rows().get(idx).is_some_and(|e| e.is_dir) => {
                Err(bad("folder cannot be read (the folder is listed elsewhere: a loop)"))
            }
            None => Ok(false),
        }
    }

    /// The folder one level up; `None` in the root.
    pub fn up_folder(&self) -> Option<Option<Loc>> {
        let p = self.dirs[self.at].parent?;
        Some(Some(Loc { disk: 0, dir: self.dirs[p].id }))
    }

    /// Path of the folder for titles: the names, each ending in `/`; `""` in
    /// the root.
    pub fn path_text(&self) -> String {
        let mut names = Vec::new();
        let mut at = Some(self.at);
        while let Some(i) = at {
            if i == 0 || names.len() > MAX_DEPTH {
                break;
            }
            names.push(zx_name_display(&self.dirs[i].name));
            at = self.dirs[i].parent;
        }
        names.iter().rev().map(|n| format!("{n}/")).collect()
    }

    /// The file of row `idx` as it is on the disk.
    pub fn load(&self, idx: usize) -> Result<IsdosFile> {
        let e = self.rows().get(idx).ok_or_else(|| Error::Format("no such file".into()))?;
        if e.is_dir {
            return Err(bad("a folder is not a file"));
        }
        let blocks = self.blocks_of(e, e.size)?;
        Ok(IsdosFile {
            name: e.name,
            ext: e.ext,
            attr: e.attr,
            load: e.load,
            data: self.read_blocks(&blocks, e.size as usize)?,
        })
    }

    /// The checksum of file `idx` checked (`ch+2.com` of IS-DOS): the 16-bit
    /// sum of its bytes plus the stored one is 0. `None`: a folder, or no sum
    /// stored (0, as the system files have). In the 31 sample disks 6070
    /// files agree, 1098 do not (files patched after they were written:
    /// drivers, configured programs), 1218 have none.
    pub fn sum_ok(&self, idx: usize) -> Result<Option<bool>> {
        let e = self.rows().get(idx).ok_or_else(|| Error::Format("no such file".into()))?;
        if e.is_dir || e.sum == 0 {
            return Ok(None);
        }
        let f = self.load(idx)?;
        Ok(Some(f.data.iter().fold(e.sum, |a, &b| a.wrapping_add(u16::from(b))) == 0))
    }

    /// The bytes of the image file.
    pub fn to_bytes(&self) -> Vec<u8> {
        use crate::disk::SectorDisk;
        match &self.disk {
            Media::Fdi(disk) => disk.to_bytes(),
            Media::Raw(bytes) => bytes.clone(),
        }
    }
}


