//! BS-DOS writes: blank disks, save, delete (a folder with everything in
//! it), rename, parameters, label, new folders. Every change is made on a
//! copy of the image, which is parsed again before it replaces the old one,
//! so a failed call leaves `self` as it was.
//!
//! New sectors are only ever taken from those the FAT marks free (bit 15
//! clear) and no directory or live file points to (the claimed walk), so
//! a write never lands in another file's sectors, even on a damaged disk.
//! Both FAT copies are written from the same table with the checksum
//! recomputed; the other bytes of the table (word 0 low byte, word 1, the
//! words past the end of the disk) stay as they were.
//!
//! Delete follows BS-DOS's erase as far as the sources show it (an error
//! list that knows "erased sectors" and "unerase a sector that is not
//! erased"): bit 7 of the directory entry and bit 15 of each FAT word of
//! the chain are cleared, everything else is kept.

use super::boot::{LABEL_AT, LINK, USED, VALUE};
use super::dir::{ENTRY_LEN, F_BODY, F_HEADER, F_USED, NAME_LEN};
use super::{bad, Bsdos, DirData, Disk, Loc, LABEL_LEN, SECTOR};
use crate::{Error, Result};

/// Bytes of a file name (the tape header name).
pub const FILE_NAME_LEN: usize = 10;
/// Where BS-DOS put the first file on both samples: new file data goes
/// from here up (then into the free sectors below it), new directory
/// sectors from the bottom up.
pub const FIRST_DATA: usize = 128;
/// Directory numbers 0–255: a directory header keeps its parent in a byte.
pub const MAX_DIRS: usize = 256;
/// PROG of a plain 48K Spectrum: where a program is saved from.
const PROG: u16 = 0x5CCB;
const SLOTS: usize = SECTOR / ENTRY_LEN;
const DIRS_PER_SECTOR: usize = SECTOR / 4;
/// Byte 1 of the root's directory-list entry on docs.mbd (meaning unknown).
const DIR_LIST_BYTE1: u8 = 0x06;

/// A file to store on a BS-DOS disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BsdosFile {
    /// Tape type: 0 program, 1 number array, 2 character array, 3 bytes.
    pub typ: u8,
    /// Up to 10 bytes are used; see [`sanitize_name`].
    pub name: Vec<u8>,
    /// Start address (program: autostart line).
    pub param1: u16,
    /// Program: length without variables.
    pub param2: u16,
    /// False: a headerless block (type, name and parameters unused).
    pub has_header: bool,
    pub data: Vec<u8>,
}

/// `s` without trailing zeros and spaces.
fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

/// Cut to `N` bytes, trailing zeros/spaces dropped, bytes other than
/// printable ASCII become `_`, padded with `pad`.
fn clean<const N: usize>(s: &[u8], pad: u8) -> [u8; N] {
    let s = trim(&s[..s.len().min(N)]);
    let mut out = [pad; N];
    for (d, &c) in out.iter_mut().zip(s) {
        *d = if (0x20..=0x7E).contains(&c) { c } else { b'_' };
    }
    out
}

/// File name: cut to 10 bytes, trailing zeros and spaces dropped, control
/// and non-ASCII bytes become `_`, padded with spaces (as BS-DOS and tape
/// headers store it); an empty name becomes `_`.
pub fn sanitize_name(name: &[u8]) -> [u8; FILE_NAME_LEN] {
    let mut n = clean::<FILE_NAME_LEN>(name, b' ');
    if trim(&n).is_empty() {
        n[0] = b'_';
    }
    n
}

/// Directory name: as [`sanitize_name`], 26 bytes.
pub fn sanitize_dir_name(name: &[u8]) -> [u8; NAME_LEN] {
    let mut n = clean::<NAME_LEN>(name, b' ');
    if trim(&n).is_empty() {
        n[0] = b'_';
    }
    n
}

/// "File exists": a live file of this type and name in `data`, other than
/// slot `except`.
fn clash(data: &DirData, typ: u8, name: &[u8], except: Option<u16>) -> bool {
    data.files.iter().any(|f| {
        Some(f.slot) != except
            && !f.deleted
            && !f.odd
            && f.has_header
            && f.typ == typ
            && trim(&f.name) == trim(name)
    })
}

fn exists() -> Error {
    Error::Format("File exists".into())
}

/// The first slot a new file may take: never used or deleted (odd ones
/// never).
fn free_slot(data: &DirData) -> Option<usize> {
    (1..data.sectors.len() * SLOTS)
        .find(|&s| !data.files.iter().any(|f| f.slot as usize == s && !f.deleted))
}

/// The 26-char header name of directory `num`, if it can be read.
fn dir_name_of(disk: &Disk, num: u16) -> Option<&[u8]> {
    match &disk.dirs.get(&num)?.data {
        Ok(d) => Some(&d.header[6..6 + NAME_LEN]),
        Err(_) => None,
    }
}

/// True if a folder in `parent` other than `except` has this name.
fn dir_clash(disk: &Disk, parent: u16, name: &[u8], except: Option<u16>) -> bool {
    disk.dirs.get(&parent).is_some_and(|p| {
        p.children
            .iter()
            .any(|&c| Some(c) != except && dir_name_of(disk, c).is_some_and(|n| trim(n) == trim(name)))
    })
}

/// Image offset of `slot` in a directory of `disk`.
fn slot_at(disk: &Disk, data: &DirData, slot: usize) -> Result<usize> {
    let s = data.sectors.get(slot / SLOTS).ok_or_else(|| bad("no such slot"))?;
    Ok(disk.offset + s * SECTOR + slot % SLOTS * ENTRY_LEN)
}

/// A change to one disk, made on a copy of the image.
struct Edit<'a> {
    disk: &'a Disk,
    img: Vec<u8>,
    fat: Vec<u16>,
    /// Sectors a new chain may not take.
    taken: Vec<bool>,
}

impl<'a> Edit<'a> {
    /// `claimed`: what the disk's directories and files use.
    fn new(image: &[u8], disk: &'a Disk, claimed: &[bool]) -> Edit<'a> {
        let taken = claimed.iter().zip(&disk.fat).map(|(&c, &v)| c || v & USED != 0).collect();
        Edit { disk, img: image.to_vec(), fat: disk.fat.clone(), taken }
    }

    fn at(&self, sector: usize) -> usize {
        self.disk.offset + sector * SECTOR
    }

    fn free_count(&self) -> usize {
        (2..self.disk.total()).filter(|&s| !self.taken[s]).count()
    }

    /// `n` free sectors, lowest first: file data from [`FIRST_DATA`] up
    /// and then below it, directory sectors from 2 up.
    fn alloc(&mut self, n: usize, data: bool) -> Result<Vec<usize>> {
        let total = self.disk.total();
        let lo = if data { FIRST_DATA.min(total) } else { 2 };
        let got: Vec<usize> = (lo..total).chain(2..lo).filter(|&s| !self.taken[s]).take(n).collect();
        if got.len() < n {
            return Err(Error::DiskFull);
        }
        for &s in &got {
            self.taken[s] = true;
        }
        Ok(got)
    }

    /// Stores `data` in `sectors` (zero past its end) and chains them:
    /// 0xC000 | next, the last 0x8000 | bytes used in it.
    fn put_chain(&mut self, sectors: &[usize], data: &[u8]) {
        for (i, &s) in sectors.iter().enumerate() {
            let chunk = data.get(i * SECTOR..data.len().min((i + 1) * SECTOR)).unwrap_or(&[]);
            let o = self.at(s);
            self.img[o..o + SECTOR].fill(0);
            self.img[o..o + chunk.len()].copy_from_slice(chunk);
            self.fat[s] = match sectors.get(i + 1) {
                Some(&n) => USED | LINK | n as u16,
                None => USED | chunk.len() as u16,
            };
        }
    }

    /// A new, zeroed directory sector, alone in its chain.
    fn new_dir_sector(&mut self) -> Result<usize> {
        let s = self.alloc(1, false)?[0];
        let o = self.at(s);
        self.img[o..o + SECTOR].fill(0);
        self.fat[s] = USED | SECTOR as u16;
        Ok(s)
    }

    /// Erases the chain from `first`, at most `limit` sectors: bit 15 of
    /// each word cleared, the link kept. Stops at a sector outside the
    /// disk, already visited, not in use, or one `keep` says something else
    /// uses (cross-linked chains stay intact).
    fn erase(&mut self, first: usize, limit: usize, keep: &[bool]) {
        let total = self.disk.total();
        let mut seen = vec![false; total];
        let mut cur = first;
        for _ in 0..limit.clamp(1, total) {
            if !(2..total).contains(&cur) || seen[cur] || keep[cur] {
                break;
            }
            seen[cur] = true;
            let v = self.fat[cur];
            if v & USED == 0 {
                break;
            }
            self.fat[cur] = v & !USED;
            if v & LINK == 0 {
                break;
            }
            cur = (v & VALUE) as usize;
        }
    }

    fn slot_at(&self, data: &DirData, slot: usize) -> Result<usize> {
        slot_at(self.disk, data, slot)
    }

    fn dir_list_at(&self, num: usize) -> Result<usize> {
        let s = self.disk.dir_list.get(num / DIRS_PER_SECTOR).ok_or_else(|| bad("no such directory"))?;
        Ok(self.at(*s) + num % DIRS_PER_SECTOR * 4)
    }

    /// The image with the FAT written to both copies.
    fn finish(mut self) -> Vec<u8> {
        let (o, room) = (self.disk.offset, self.disk.total() * SECTOR);
        super::boot::store_fat(&mut self.img[o..o + room], &self.disk.boot, &self.fat);
        self.img
    }
}

/// The 32-byte entry of a new file.
fn file_entry(f: &BsdosFile, len: u32, first: usize, (time, date): (u16, u16)) -> [u8; ENTRY_LEN] {
    let mut e = [0u8; ENTRY_LEN];
    e[0] = F_USED;
    e[1..3].copy_from_slice(&time.to_le_bytes());
    e[3..5].copy_from_slice(&date.to_le_bytes());
    if f.has_header {
        e[0] |= F_HEADER;
        e[5] = f.typ;
        e[6..16].copy_from_slice(&sanitize_name(&f.name));
        e[16..18].copy_from_slice(&(len.min(0xFFFF) as u16).to_le_bytes());
        e[18..20].copy_from_slice(&f.param1.to_le_bytes());
        e[20..22].copy_from_slice(&f.param2.to_le_bytes());
        let addr = if f.typ == 0 { PROG } else { f.param1 };
        e[22..24].copy_from_slice(&addr.to_le_bytes());
    }
    if len > 0 || !f.has_header {
        e[0] |= F_BODY;
        e[24..28].copy_from_slice(&len.to_le_bytes());
        e[28] = 0xFF;
        e[30..32].copy_from_slice(&(first as u16).to_le_bytes());
    }
    e
}

/// 32 bytes that tell disks apart (the identity at boot 0x40), from the
/// clock and `salt` (disks made in the same tick differ by it; no new
/// dependencies).
fn random_id(salt: u64) -> [u8; 32] {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED);
    let mut x = (t ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1;
    let mut out = [0u8; 32];
    for b in &mut out {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = (x >> 24) as u8;
    }
    out
}

impl Bsdos {
    /// A freshly formatted 82×2×11 floppy laid out like docs.mbd: boot
    /// (geometry, FAT copies in sectors 2–5 and 6–9, directory list in 10,
    /// the constants seen at 0x16–0x25, the label, 32 random identity
    /// bytes at 0x40), FAT with the system chains and 0xFFFF past the
    /// disk, the root in sector 11 named "..noname..", the rest zero.
    pub fn blank(label: &[u8]) -> Result<Bsdos> {
        Bsdos::parse(&blank_disk(label, 0))
    }

    /// A hard-disk image (`.mbh`) of `disks` freshly formatted floppies, one
    /// in each 2 MiB slot, the rest of the slot 0xFF, as in formatted_hdd.mbh
    /// of Unreal Speccy: every disk has `label` (the panel numbers them) and
    /// an identity of its own.
    pub fn blank_hdd(label: &[u8], disks: usize) -> Result<Bsdos> {
        if !(1..=MAX_HDD_DISKS).contains(&disks) {
            return Err(bad("a new hard disk holds 1 to 16 disks"));
        }
        let mut img = Vec::with_capacity(disks * super::SLOT_BYTES);
        for k in 0..disks {
            let start = img.len();
            img.extend_from_slice(&blank_disk(label, k as u64 + 1));
            img.resize(start + super::SLOT_BYTES, 0xFF);
        }
        Bsdos::parse(&img)
    }
}

/// Most disks [`Bsdos::blank_hdd`] makes: 32 MiB, what is held in memory.
pub const MAX_HDD_DISKS: usize = 16;

/// The bytes of [`Bsdos::blank`]; `salt` makes the identity differ.
fn blank_disk(label: &[u8], salt: u64) -> Vec<u8> {
    let (tracks, spt, sides) = (82u16, 11u16, 2u16);
    let total = tracks as usize * spt as usize * sides as usize;
    let mut img = vec![0u8; total * SECTOR];
    img[..4].copy_from_slice(&[0x18, 0x7E, 0x80, 0x02]);
    for (at, v) in [(4, tracks), (6, spt), (8, sides), (0x0A, 1), (0x0C, 10), (0x0E, 4), (0x10, 0x1000), (0x12, 2), (0x14, 6)] {
        img[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    img[0x16..0x26].copy_from_slice(&[0, 0xFF, 0x1E, 0, 3, 7, 4, 8, 5, 9, 0, 1, 1, 0, 0, 0]);
    img[LABEL_AT..LABEL_AT + LABEL_LEN].copy_from_slice(&clean::<LABEL_LEN>(label, 0));
    img[0x40..0x60].copy_from_slice(&random_id(salt));
    let mut t = vec![0u8; 0x1000];
    let mut set = |n: usize, v: u16| t[2 * n..2 * n + 2].copy_from_slice(&v.to_le_bytes());
    set(1, 0xFF00);
    for n in [2, 3, 4, 6, 7, 8] {
        set(n, USED | LINK | (n as u16 + 1));
    }
    for n in [5, 9, 10, 11] {
        set(n, USED | SECTOR as u16);
    }
    for n in total..0x800 {
        set(n, 0xFFFF);
    }
    t[0] = 1;
    t[1] = t[2..].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    img[2 * SECTOR..6 * SECTOR].copy_from_slice(&t);
    img[6 * SECTOR..10 * SECTOR].copy_from_slice(&t);
    img[10 * SECTOR..10 * SECTOR + 4].copy_from_slice(&[0x80, DIR_LIST_BYTE1, 11, 0x80]);
    let (time, date) = crate::zip::dos_now();
    let root = 11 * SECTOR;
    img[root] = 0x80;
    img[root + 1..root + 3].copy_from_slice(&time.to_le_bytes());
    img[root + 3..root + 5].copy_from_slice(&date.to_le_bytes());
    img[root + 6..root + 32].copy_from_slice(&sanitize_dir_name(b"..noname.."));
    img
}

impl Bsdos {
    /// Replaces `self` with `img` once it parses with disk `disk` whole.
    fn commit(&mut self, img: Vec<u8>, disk: usize) -> Result<()> {
        let m = Bsdos::parse(&img)?;
        if let Some(e) = &m.disk(disk)?.error {
            return Err(bad(e));
        }
        *self = m;
        Ok(())
    }

    /// Refuses with `DiskFull` if `files` would not all fit in `loc`
    /// (data sectors plus the directory sectors the new entries need).
    pub fn check_room(&self, loc: Loc, files: &[&BsdosFile]) -> Result<()> {
        let (disk, _, data) = self.dir(loc)?;
        let slots = (1..data.sectors.len() * SLOTS)
            .filter(|&s| !data.files.iter().any(|f| f.slot as usize == s && !f.deleted))
            .count();
        let grow = files.len().saturating_sub(slots).div_ceil(SLOTS);
        let need: usize = files.iter().map(|f| f.data.len().div_ceil(SECTOR)).sum::<usize>() + grow;
        if need > Edit::new(&[], disk, &disk.claimed()).free_count() {
            return Err(Error::DiskFull);
        }
        Ok(())
    }

    /// Saves `f` in directory `loc`: the first free slot (the directory
    /// grows by a sector when it has none) and the lowest free sectors from
    /// [`FIRST_DATA`] up. Flags 0xB0 (0xA0 for an empty file, 0x90 for a
    /// headerless block), the time now, the tape header, the address
    /// (PROG for a program, else param 1), the 32-bit length, flag byte
    /// 0xFF, first sector. `File exists` for the same type and name,
    /// `TooLarge` past 32 bits, `DiskFull`.
    pub fn save(&mut self, loc: Loc, f: &BsdosFile) -> Result<()> {
        let (disk, _, data) = self.dir(loc)?;
        if f.has_header && f.typ > 3 {
            return Err(bad("bad file type"));
        }
        let len = u32::try_from(f.data.len()).map_err(|_| Error::TooLarge)?;
        if f.has_header && clash(data, f.typ, &sanitize_name(&f.name), None) {
            return Err(exists());
        }
        let mut e = Edit::new(&self.image, disk, &disk.claimed());
        let at = match free_slot(data) {
            Some(slot) => e.slot_at(data, slot)?,
            None => {
                if data.sectors.len() * SLOTS > u16::MAX as usize - SLOTS {
                    return Err(Error::DirFull);
                }
                let last = *data.sectors.last().ok_or_else(|| bad("empty directory chain"))?;
                let s = e.new_dir_sector()?;
                e.fat[last] = USED | LINK | s as u16;
                e.at(s)
            }
        };
        let sectors = e.alloc(f.data.len().div_ceil(SECTOR), true)?;
        e.put_chain(&sectors, &f.data);
        let raw = file_entry(f, len, sectors.first().copied().unwrap_or(0), crate::zip::dos_now());
        e.img[at..at + ENTRY_LEN].copy_from_slice(&raw);
        let img = e.finish();
        self.commit(img, loc.disk)
    }

    /// Deletes items of `list(loc)`. A file: bit 7 of its entry and bit 15
    /// of its FAT words cleared (BS-DOS's erase). A folder: the same for
    /// every file and folder in it, its own sectors, and bit 7 of its
    /// directory-list entry. Already deleted entries are skipped; an odd
    /// entry or a bad index refuses the whole call. A chain is erased up to
    /// the first sector outside the disk, visited, not in use, or used by
    /// anything not being deleted.
    pub fn delete(&mut self, loc: Loc, idxs: &[usize]) -> Result<()> {
        let es = self.list(loc)?;
        let (disk, _, _) = self.dir(loc)?;
        let mut files: Vec<(u16, u16)> = Vec::new();
        let mut dirs: Vec<u16> = Vec::new();
        for &i in idxs {
            let e = es.get(i).ok_or_else(|| bad("no such file"))?;
            if e.is_dir {
                let mut todo = vec![e.dir];
                while let Some(d) = todo.pop() {
                    if d == 0 || dirs.contains(&d) {
                        continue;
                    }
                    dirs.push(d);
                    if let Some(dir) = disk.dirs.get(&d) {
                        todo.extend(&dir.children);
                    }
                }
            } else if e.odd {
                return Err(bad("damaged directory entry"));
            } else if !e.deleted && !files.contains(&(loc.dir, e.slot)) {
                files.push((loc.dir, e.slot));
            }
        }
        for &d in &dirs {
            if let Some(Ok(data)) = disk.dirs.get(&d).map(|x| &x.data) {
                files.extend(data.files.iter().filter(|f| !f.deleted).map(|f| (d, f.slot)));
            }
        }
        let keep = disk.claimed_without(&files, &dirs);
        let mut ed = Edit::new(&self.image, disk, &keep);
        for &(d, slot) in &files {
            let Some(Ok(data)) = disk.dirs.get(&d).map(|x| &x.data) else { continue };
            let Some(f) = data.files.iter().find(|f| f.slot == slot) else { continue };
            if f.has_body && f.length > 0 {
                ed.erase(f.first as usize, (f.length as usize).div_ceil(SECTOR), &keep);
            }
            let at = ed.slot_at(data, slot as usize)?;
            ed.img[at] &= !F_USED;
        }
        for &d in &dirs {
            let Some(dir) = disk.dirs.get(&d) else { continue };
            let total = disk.total();
            ed.erase(dir.first, total, &keep);
            let at = ed.dir_list_at(d as usize)?;
            ed.img[at] &= !0x80;
        }
        let img = ed.finish();
        self.commit(img, loc.disk)
    }

    /// Renames item `idx` of `list(loc)`: a file (10 bytes, same type;
    /// `File exists` if the type + name is taken) or a folder (26 bytes in
    /// its header; `File exists` if a folder beside it has the name).
    pub fn rename(&mut self, loc: Loc, idx: usize, name: &[u8]) -> Result<()> {
        let es = self.list(loc)?;
        let e = es.get(idx).ok_or_else(|| bad("no such file"))?;
        let (disk, _, data) = self.dir(loc)?;
        let mut img = self.image.clone();
        if e.is_dir {
            let n = sanitize_dir_name(name);
            if dir_clash(disk, loc.dir, &n, Some(e.dir)) {
                return Err(exists());
            }
            let Some(Ok(sub)) = disk.dirs.get(&e.dir).map(|x| &x.data) else {
                return Err(bad("damaged directory"));
            };
            let at = slot_at(disk, sub, 0)? + 6;
            img[at..at + NAME_LEN].copy_from_slice(&n);
        } else {
            live_with_header(e)?;
            let n = sanitize_name(name);
            if clash(data, e.typ, &n, Some(e.slot)) {
                return Err(exists());
            }
            let at = slot_at(disk, data, e.slot as usize)? + 6;
            img[at..at + FILE_NAME_LEN].copy_from_slice(&n);
        }
        self.commit(img, loc.disk)
    }

    /// Changes the tape type (0–3) and the two parameters (start /
    /// autostart, length without variables) of a file; the length, the
    /// address at 22 and the data stay.
    pub fn set_params(&mut self, loc: Loc, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        let es = self.list(loc)?;
        let e = es.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.is_dir {
            return Err(bad("a directory"));
        }
        live_with_header(e)?;
        if typ > 3 {
            return Err(bad("bad file type"));
        }
        let (disk, _, data) = self.dir(loc)?;
        if clash(data, typ, &e.name, Some(e.slot)) {
            return Err(exists());
        }
        let at = slot_at(disk, data, e.slot as usize)?;
        let mut img = self.image.clone();
        img[at + 5] = typ;
        img[at + 18..at + 20].copy_from_slice(&param1.to_le_bytes());
        img[at + 20..at + 22].copy_from_slice(&param2.to_le_bytes());
        self.commit(img, loc.disk)
    }

    /// Name of disk `disk`: up to 26 bytes, cleaned like a file name,
    /// zero-padded as on the samples (may be empty).
    pub fn set_label(&mut self, disk: usize, label: &[u8]) -> Result<()> {
        let d = self.disk(disk)?;
        if let Some(e) = &d.error {
            return Err(bad(e));
        }
        let at = d.offset + LABEL_AT;
        let mut img = self.image.clone();
        img[at..at + LABEL_LEN].copy_from_slice(&clean::<LABEL_LEN>(label, 0));
        self.commit(img, disk)
    }

    /// New folder in `loc`: the lowest free directory number (1–255), one
    /// zeroed directory sector with the header (0x80, the time now, the
    /// parent number, the 26-char name) and the directory-list entry
    /// (0x80, byte 1 as on the samples, first sector | 0x8000). `File
    /// exists` for a folder of that name beside it, `DirFull` when no
    /// number is free.
    pub fn mkdir(&mut self, loc: Loc, name: &[u8]) -> Result<Loc> {
        let (disk, _, _) = self.dir(loc)?;
        let parent = u8::try_from(loc.dir).map_err(|_| bad("directory number past 255"))?;
        let n = sanitize_dir_name(name);
        if dir_clash(disk, loc.dir, &n, None) {
            return Err(exists());
        }
        let mut ed = Edit::new(&self.image, disk, &disk.claimed());
        let limit = MAX_DIRS.min(disk.dir_list.len() * DIRS_PER_SECTOR);
        let mut num = None;
        for k in 1..limit {
            let at = ed.dir_list_at(k)?;
            if ed.img[at] & 0x80 == 0 {
                num = Some(k);
                break;
            }
        }
        let num = num.ok_or(Error::DirFull)?;
        let s = ed.new_dir_sector()?;
        let (time, date) = crate::zip::dos_now();
        let o = ed.at(s);
        ed.img[o] = 0x80;
        ed.img[o + 1..o + 3].copy_from_slice(&time.to_le_bytes());
        ed.img[o + 3..o + 5].copy_from_slice(&date.to_le_bytes());
        ed.img[o + 5] = parent;
        ed.img[o + 6..o + 32].copy_from_slice(&n);
        let at = ed.dir_list_at(num)?;
        let word = 0x8000 | s as u16;
        ed.img[at..at + 4].copy_from_slice(&[0x80, DIR_LIST_BYTE1, word as u8, (word >> 8) as u8]);
        let img = ed.finish();
        self.commit(img, loc.disk)?;
        Ok(Loc { disk: loc.disk, dir: num as u16 })
    }
}

/// A file that may be renamed or changed: not deleted, not odd, with a
/// tape header.
fn live_with_header(e: &super::BsdosEntry) -> Result<()> {
    if e.deleted {
        return Err(bad("file is deleted"));
    }
    if e.odd {
        return Err(bad("damaged directory entry"));
    }
    if !e.has_header {
        return Err(bad("file has no header"));
    }
    Ok(())
}
