//! BS-DOS file system of MB-02 / MB-03 disks: `.mbd` floppy images and
//! `.mbh` hard-disk images (a row of 2 MiB slots, each an `.mbd` disk
//! padded with 0xFF). Sectors are 1024 bytes, numbered from 0 in image
//! order. Layout worked out on the user's samples and the BS-DOS 3.08 /
//! MBD plugin notes at hood.speccy.cz (see `boot` and `dir`).

pub mod boot;
pub mod convert;
pub mod dir;
pub mod view;
pub mod write;

use std::collections::BTreeMap;

pub use boot::{Geometry, LABEL_LEN};
pub use dir::BsdosEntry;
pub use view::{BsdosView, Folder};
pub use write::{sanitize_dir_name, sanitize_name, BsdosFile};

use crate::{Error, Result};
use boot::{Boot, LINK, USED, VALUE};
use dir::{ENTRY_LEN, NAME_LEN};

pub const SECTOR: usize = 1024;
/// One disk of a hard-disk image.
pub const SLOT_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn bad(msg: &str) -> Error {
    Error::Format(format!("BS-DOS: {msg}"))
}

/// A directory: `disk` is the slot number on a hard disk (0 on a floppy),
/// `dir` the BS-DOS directory number (0 = root).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Loc {
    pub disk: usize,
    pub dir: u16,
}

/// One formatted disk of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    /// Slot number (0 on a floppy).
    pub index: usize,
    /// Byte offset of the disk in the image.
    pub offset: u64,
    pub geometry: Geometry,
    pub label: [u8; LABEL_LEN],
    pub free_bytes: u64,
}

#[derive(Debug, Clone)]
struct DirData {
    header: [u8; ENTRY_LEN],
    sectors: Vec<usize>,
    files: Vec<BsdosEntry>,
}

#[derive(Debug, Clone)]
struct Dir {
    data: std::result::Result<DirData, String>,
    /// First sector, from the directory list.
    first: usize,
    /// Where the directory is shown: its parent when the chain of parents
    /// reaches the root, else the root.
    shown_in: u16,
    children: Vec<u16>,
}

#[derive(Debug, Clone)]
struct Disk {
    index: usize,
    offset: usize,
    boot: Boot,
    fat: Vec<u16>,
    dir_list: Vec<usize>,
    dirs: BTreeMap<u16, Dir>,
    error: Option<String>,
}

/// Floppy: the image is exactly one disk.
fn floppy(bytes: &[u8]) -> bool {
    boot::check(bytes, bytes.len()).is_some_and(|b| b.geometry.total_sectors() * SECTOR == bytes.len())
}

/// Slots of a hard-disk image that hold a disk.
fn hdd_slots(bytes: &[u8]) -> Vec<usize> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(SLOT_BYTES) {
        return Vec::new();
    }
    (0..bytes.len() / SLOT_BYTES)
        .filter(|&i| boot::check(&bytes[i * SLOT_BYTES..], SLOT_BYTES).is_some())
        .collect()
}

/// A floppy whose size is that of its geometry, or a hard-disk image of
/// whole 2 MiB slots with at least one disk.
pub fn is_bsdos(bytes: &[u8]) -> bool {
    floppy(bytes) || !hdd_slots(bytes).is_empty()
}

impl Disk {
    fn total(&self) -> usize {
        self.boot.geometry.total_sectors()
    }

    fn bytes<'a>(&self, img: &'a [u8], sector: usize) -> &'a [u8] {
        let o = self.offset + sector * SECTOR;
        &img[o..o + SECTOR]
    }

    /// Sectors of the chain from `first` (at most `limit`) and the bytes
    /// used in the last one. Errors on a sector outside the disk or not
    /// in use, a loop, a longer chain, a bad byte count.
    fn chain(&self, first: usize, limit: usize) -> Result<(Vec<usize>, usize)> {
        let total = self.total();
        let mut seen = vec![false; total];
        let mut out = Vec::new();
        let mut cur = first;
        loop {
            if !(2..total).contains(&cur) {
                return Err(bad("sector outside the disk in a chain"));
            }
            if seen[cur] {
                return Err(bad("FAT chain loops"));
            }
            seen[cur] = true;
            let v = self.fat[cur];
            if v & USED == 0 {
                return Err(bad("chain runs into a free sector"));
            }
            out.push(cur);
            if v & LINK == 0 {
                let used = (v & VALUE) as usize;
                if used == 0 || used > SECTOR {
                    return Err(bad("bad byte count in the last sector"));
                }
                return Ok((out, used));
            }
            if out.len() >= limit {
                return Err(bad("chain longer than its length"));
            }
            cur = (v & VALUE) as usize;
        }
    }

    /// Marks the chain from `first`, at most `limit` sectors, stopping at
    /// anything that is not a linked in-use sector of the disk.
    fn mark(&self, claimed: &mut [bool], first: usize, limit: usize) {
        let mut cur = first;
        for _ in 0..limit.clamp(1, self.total()) {
            if !(2..self.total()).contains(&cur) || claimed[cur] && cur != first {
                break;
            }
            claimed[cur] = true;
            let v = self.fat[cur];
            if v & (USED | LINK) != USED | LINK {
                break;
            }
            cur = (v & VALUE) as usize;
        }
    }

    fn parse(img: &[u8], index: usize, offset: usize, room: usize) -> Result<Disk> {
        let bytes = &img[offset..offset + room];
        let boot = boot::check(bytes, room).ok_or_else(|| bad("not a BS-DOS disk"))?;
        let fat = boot::load_fat(bytes, &boot);
        let mut d = Disk { index, offset, boot, fat, dir_list: Vec::new(), dirs: BTreeMap::new(), error: None };
        let total = d.total();
        match d.chain(d.boot.dir_list, total) {
            Ok((s, _)) => d.dir_list = s,
            Err(e) => {
                d.error = Some(format!("directory list: {e}"));
                return Ok(d);
            }
        }
        let mut firsts = Vec::new();
        for (k, &s) in d.dir_list.iter().enumerate() {
            for (j, it) in d.bytes(img, s).chunks(4).enumerate() {
                // Directory numbers past 255 cannot be anyone's parent and
                // BS-DOS has none: ignored, which also bounds the work here.
                let num = k * (SECTOR / 4) + j;
                if it[0] & 0x80 != 0 && num < write::MAX_DIRS {
                    let first = (u16::from_le_bytes([it[2], it[3]]) & VALUE) as usize;
                    if let Ok(num) = u16::try_from(num) {
                        firsts.push((num, first));
                    }
                }
            }
        }
        for (num, first) in firsts {
            let data = d.load_dir(img, num, first).map_err(|e| e.to_string());
            d.dirs.insert(num, Dir { data, first, shown_in: 0, children: Vec::new() });
        }
        if !d.dirs.get(&0).is_some_and(|r| r.data.is_ok()) {
            d.error = Some("no root directory".into());
            return Ok(d);
        }
        d.build_tree();
        Ok(d)
    }

    fn load_dir(&self, img: &[u8], num: u16, first: usize) -> Result<DirData> {
        let (sectors, _) = self.chain(first, self.total())?;
        let mut header = [0u8; ENTRY_LEN];
        header.copy_from_slice(&self.bytes(img, sectors[0])[..ENTRY_LEN]);
        let mut files = Vec::new();
        for (k, &s) in sectors.iter().enumerate() {
            for (j, raw) in self.bytes(img, s).chunks(ENTRY_LEN).enumerate() {
                let slot = k * (SECTOR / ENTRY_LEN) + j;
                if slot > 0 {
                    files.extend(dir::parse_entry(num, slot, raw));
                }
            }
        }
        Ok(DirData { header, sectors, files })
    }

    fn parent_raw(&self, num: u16) -> Option<u16> {
        match &self.dirs.get(&num)?.data {
            Ok(d) => Some(d.header[5] as u16),
            Err(_) => None,
        }
    }

    /// Parent links: a directory goes under its parent when following the
    /// parents reaches the root without a loop; anything else (its own
    /// parent, a loop, a missing or unreadable parent) under the root.
    /// Parents are one byte, so a walk of `MAX_DIRS` steps has looped.
    fn build_tree(&mut self) {
        let nums: Vec<u16> = self.dirs.keys().copied().filter(|&n| n != 0).collect();
        for &n in &nums {
            let mut cur = n;
            let mut reaches = false;
            for _ in 0..write::MAX_DIRS {
                match self.parent_raw(cur) {
                    Some(0) => {
                        reaches = true;
                        break;
                    }
                    Some(p) if p != cur && self.dirs.contains_key(&p) => cur = p,
                    _ => break,
                }
            }
            let shown_in = if reaches { self.parent_raw(n).unwrap_or(0) } else { 0 };
            if let Some(d) = self.dirs.get_mut(&n) {
                d.shown_in = shown_in;
            }
            if let Some(p) = self.dirs.get_mut(&shown_in) {
                p.children.push(n);
            }
        }
    }

    /// Sectors in use by the system, every directory and every live or odd
    /// file (at most as many sectors as its length needs).
    fn claimed(&self) -> Vec<bool> {
        self.claimed_without(&[], &[])
    }

    /// [`Self::claimed`] leaving out the files `(directory, slot)` and the
    /// directories `dirs` with their files: what everything else uses. A
    /// directory whose chain is broken claims what its chain reaches.
    fn claimed_without(&self, files: &[(u16, u16)], dirs: &[u16]) -> Vec<bool> {
        let total = self.total();
        let mut c = vec![false; total];
        c[0] = true;
        c[1] = true;
        for &s in self.boot.fat.iter().flatten() {
            c[s] = true;
        }
        self.mark(&mut c, self.boot.dir_list, total);
        for (&num, d) in self.dirs.iter().filter(|(n, _)| !dirs.contains(n)) {
            let Ok(data) = &d.data else {
                self.mark(&mut c, d.first, total);
                continue;
            };
            for &s in &data.sectors {
                c[s] = true;
            }
            for f in data.files.iter().filter(|f| !f.deleted && !files.contains(&(num, f.slot))) {
                self.mark(&mut c, f.first as usize, (f.length as usize).div_ceil(SECTOR));
            }
        }
        c
    }

    fn free_bytes(&self) -> u64 {
        let c = self.claimed();
        let free = (2..self.total()).filter(|&n| !c[n] && self.fat[n] & USED == 0).count();
        (free * SECTOR) as u64
    }

    fn label(&self, img: &[u8]) -> [u8; LABEL_LEN] {
        let mut l = [0u8; LABEL_LEN];
        l.copy_from_slice(&self.bytes(img, 0)[boot::LABEL_AT..boot::LABEL_AT + LABEL_LEN]);
        l
    }
}

/// A BS-DOS floppy or hard-disk image held in memory.
#[derive(Debug, Clone)]
pub struct Bsdos {
    image: Vec<u8>,
    disks: Vec<Disk>,
    hdd: bool,
}

impl Bsdos {
    /// Reads boot sectors, FATs and directories. File chains are followed
    /// only by `read`, so one broken file does not hide the others; a
    /// broken directory fails only its own listing. A floppy whose
    /// directory list or root is unreadable is an error; on a hard disk
    /// such a disk is kept and its listing fails.
    pub fn parse(bytes: &[u8]) -> Result<Bsdos> {
        if floppy(bytes) {
            let d = Disk::parse(bytes, 0, 0, bytes.len())?;
            if let Some(e) = &d.error {
                return Err(bad(e));
            }
            return Ok(Bsdos { image: bytes.to_vec(), disks: vec![d], hdd: false });
        }
        let slots = hdd_slots(bytes);
        if slots.is_empty() {
            return Err(bad("not a BS-DOS disk"));
        }
        let mut disks = Vec::new();
        for i in slots {
            disks.push(Disk::parse(bytes, i, i * SLOT_BYTES, SLOT_BYTES)?);
        }
        Ok(Bsdos { image: bytes.to_vec(), disks, hdd: true })
    }

    /// A hard-disk image (`.mbh`): several disks.
    pub fn is_hdd(&self) -> bool {
        self.hdd
    }

    fn disk(&self, index: usize) -> Result<&Disk> {
        self.disks.iter().find(|d| d.index == index).ok_or_else(|| bad("no such disk"))
    }

    fn dir(&self, loc: Loc) -> Result<(&Disk, &Dir, &DirData)> {
        let d = self.disk(loc.disk)?;
        if let Some(e) = &d.error {
            return Err(bad(e));
        }
        let dir = d.dirs.get(&loc.dir).ok_or_else(|| bad("no such directory"))?;
        match &dir.data {
            Ok(data) => Ok((d, dir, data)),
            Err(e) => Err(Error::Format(e.clone())),
        }
    }

    /// Formatted disks, in slot order.
    pub fn disks(&self) -> Vec<DiskInfo> {
        self.disks
            .iter()
            .map(|d| DiskInfo {
                index: d.index,
                offset: d.offset as u64,
                geometry: d.boot.geometry,
                label: d.label(&self.image),
                free_bytes: d.free_bytes(),
            })
            .collect()
    }

    pub fn geometry(&self, disk: usize) -> Option<Geometry> {
        self.disk(disk).ok().map(|d| d.boot.geometry)
    }

    /// Subdirectories (by number), then files in slot order, deleted and
    /// odd ones included.
    pub fn list(&self, loc: Loc) -> Result<Vec<BsdosEntry>> {
        let (disk, dir, data) = self.dir(loc)?;
        let mut out = Vec::new();
        for &c in &dir.children {
            let header = match disk.dirs.get(&c).map(|d| &d.data) {
                Some(Ok(cd)) => cd.header,
                _ => {
                    let mut h = [0u8; ENTRY_LEN];
                    h[0] = 0x80;
                    h[6..6 + NAME_LEN].fill(b'?');
                    h
                }
            };
            out.push(dir::dir_entry(c, &header));
        }
        out.extend(data.files.iter().cloned());
        Ok(out)
    }

    /// The directory a listing goes up to; `None` at the root or for an
    /// unknown directory.
    pub fn parent(&self, loc: Loc) -> Option<Loc> {
        if loc.dir == 0 {
            return None;
        }
        let d = self.disk(loc.disk).ok()?;
        let dir = d.dirs.get(&loc.dir)?;
        Some(Loc { disk: loc.disk, dir: dir.shown_in })
    }

    /// The 26-char name in the header of a directory.
    pub fn dir_name(&self, loc: Loc) -> Result<[u8; NAME_LEN]> {
        let (_, _, data) = self.dir(loc)?;
        let mut n = [0u8; NAME_LEN];
        n.copy_from_slice(&data.header[6..6 + NAME_LEN]);
        Ok(n)
    }

    /// Body of item `idx` of `list(loc)`, following its FAT chain. Errors
    /// on a subdirectory, a deleted or odd entry, a broken chain, or a chain
    /// whose length (full sectors + bytes used in the last) is not the
    /// directory length. A file without a body, or of length 0, is empty.
    pub fn read(&self, loc: Loc, idx: usize) -> Result<Vec<u8>> {
        let es = self.list(loc)?;
        let e = es.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.is_dir {
            return Err(bad("a directory"));
        }
        if e.deleted {
            return Err(bad("file is deleted"));
        }
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let len = e.length as usize;
        if !e.has_body || len == 0 {
            return Ok(Vec::new());
        }
        let disk = self.disk(loc.disk)?;
        let need = len.div_ceil(SECTOR);
        if need > disk.total() {
            return Err(bad("file larger than the disk"));
        }
        let (sectors, last) = disk.chain(e.first as usize, need)?;
        if (sectors.len() - 1) * SECTOR + last != len {
            return Err(bad("file length in the directory does not match the FAT"));
        }
        let mut out = Vec::with_capacity(need * SECTOR);
        for s in sectors {
            out.extend_from_slice(disk.bytes(&self.image, s));
        }
        out.truncate(len);
        Ok(out)
    }

    /// Name of the first disk, as stored (26 bytes).
    pub fn label(&self) -> [u8; LABEL_LEN] {
        self.disks.first().map(|d| d.label(&self.image)).unwrap_or([0; LABEL_LEN])
    }

    /// Free sectors × 1024 over all disks: FAT bit 15 clear and not
    /// claimed by any directory or file.
    pub fn free_bytes(&self) -> u64 {
        self.disks.iter().map(|d| d.free_bytes()).sum()
    }

    /// The whole image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.image.clone()
    }
}
