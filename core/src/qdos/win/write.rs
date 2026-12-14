//! Writes into a QLWA disk: blank disks, save, delete (folders with all they
//! hold), rename (a folder's whole subtree renamed with it), parameters,
//! volume name, new folders; and putting the changes of a disk read in place
//! back into its file ([`QlWin::commit_file`]).
//!
//! As SMSQ/E and sQLux do it (sQLux `QDisk.c` `QLWA_GetFreeBlock`,
//! `QLWA_KillFile`, `QLWA_CreateNewFile`; qxltool `getcluster`,
//! `updatefree`, `makenewfile`): groups are taken from the head of the free
//! chain (0x32, count 0x2C) and a deleted chain goes back in front of it; a
//! new entry takes the first slot whose length is 0, else the directory
//! grows by 64 bytes (and by a group when its last is full; the root's
//! length is 0x36, a subdirectory's is in its entry in the parent); a
//! deleted entry gets length 0 and name length 0. A new file starts with 64
//! zero bytes (SMSQ/E writes no header copy there). A new directory is a
//! type 255 entry of length 64 and one zeroed group. Each call adds one to
//! the update count (0x1E).
//!
//! Names are whole paths (`docs_old_a`): a file saved or renamed into a
//! folder gets the folder's name and `_` in front, cut to 36 bytes; a name
//! that starts with a subfolder's name and `_` goes into that subfolder, and
//! a new (or renamed) folder takes in the entries of its parent whose names
//! start with its own and `_`, as SMSQ/E keeps them. Renaming a folder
//! renames every name inside it.
//!
//! Every needed group is counted before anything changes: `DiskFull`
//! leaves the disk as it was. A disk the opening check did not find whole
//! is never written (see [`QlWin::read_only_why`]).

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use super::{bad, be32, has_prefix, Dir, Groups, Listing, QlWin, Row, Store, HEADER_BYTES, MAX_DIR_BYTES, SECTOR, VOLUME_NAME_LEN};
use crate::bsdos::Loc;
use crate::qdos::write::{entry_bytes, ql_now, sanitize_name, trim};
use crate::qdos::{be16, QdosFile, ENTRY_LEN, HEADER_LEN, NAME_LEN, TYPE_DIR};
use crate::sd;
use crate::{Error, Result};

/// The sizes the new-disk window offers, in MB; the cursor starts on 16M.
pub const BLANK_SIZES_MB: [u32; 5] = [1, 4, 16, 32, 64];
pub const BLANK_SIZE_DEFAULT: usize = 2;

/// Volume name: cut to 20 bytes, control and non-ASCII bytes become `_`,
/// padded with spaces.
pub fn sanitize_volume(label: &[u8]) -> [u8; VOLUME_NAME_LEN] {
    let s = trim(&label[..label.len().min(VOLUME_NAME_LEN)]);
    let mut out = [b' '; VOLUME_NAME_LEN];
    for (d, &c) in out.iter_mut().zip(s) {
        *d = if (0x20..=0x7E).contains(&c) { c } else { b'_' };
    }
    out
}

/// Header `raw` and `map` into image bytes `b` (long enough: the header
/// check saw the map inside the image).
pub(super) fn put_meta(b: &mut [u8], raw: &[u8; HEADER_BYTES], map: &[u16]) {
    b[..HEADER_BYTES].copy_from_slice(raw);
    for (g, &n) in map.iter().enumerate() {
        b[HEADER_BYTES + 2 * g..HEADER_BYTES + 2 * g + 2].copy_from_slice(&n.to_be_bytes());
    }
}

/// A write of bytes at an offset of the image file.
type Put<'a> = dyn FnMut(&mut std::fs::File, u64, &[u8]) -> Result<()> + 'a;

/// The header and map as bytes (0x40 + 2 × groups).
fn meta_bytes(raw: &[u8; HEADER_BYTES], map: &[u16]) -> Vec<u8> {
    let mut b = vec![0u8; HEADER_BYTES + 2 * map.len()];
    put_meta(&mut b, raw, map);
    b
}

fn exists() -> Error {
    Error::Format("File exists".into())
}

fn set16(raw: &mut [u8], at: usize, v: u16) {
    raw[at..at + 2].copy_from_slice(&v.to_be_bytes());
}

fn set32(raw: &mut [u8], at: usize, v: u32) {
    raw[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// The name of entry `raw`, as stored (at most 36 bytes).
fn raw_name(raw: &[u8]) -> &[u8] {
    &raw[0x10..0x10 + (be16(raw, 0x0E) as usize).min(NAME_LEN)]
}

/// Entry `raw` named `name` (≤ 36 bytes).
fn with_name(raw: &[u8], name: &[u8]) -> [u8; ENTRY_LEN] {
    let mut e = [0u8; ENTRY_LEN];
    e.copy_from_slice(&raw[..ENTRY_LEN]);
    set16(&mut e, 0x0E, name.len() as u16);
    e[0x10..0x10 + NAME_LEN].fill(0);
    e[0x10..0x10 + name.len()].copy_from_slice(name);
    e
}

/// Slot `n` of directory bytes `b`.
fn slot(b: &[u8], n: usize) -> &[u8] {
    &b[n * ENTRY_LEN..(n + 1) * ENTRY_LEN]
}

/// Marks slot `n` of directory bytes `b` deleted (length and name length 0).
fn clear(b: &mut [u8], n: usize) {
    set32(b, n * ENTRY_LEN, 0);
    set16(b, n * ENTRY_LEN + 0x0E, 0);
}

/// Free slots of directory bytes `b`.
fn holes(b: &[u8]) -> usize {
    (1..b.len() / ENTRY_LEN).filter(|&n| be32(b, n * ENTRY_LEN) == 0).count()
}

impl QlWin {
    /// A blank disk of `size_mb` MB as SMSQ/E formats one (the layout of the
    /// user's QPC2/QL-SD images): 4 sectors per group, the map in groups 0… (as many as
    /// its sectors need), the root directory in the next group (only its
    /// header slot), the rest free and chained in order; one map, no
    /// geometry, the random word from the clock.
    pub fn blank(label: &[u8], size_mb: u32) -> Result<QlWin> {
        if !BLANK_SIZES_MB.contains(&size_mb) {
            return Err(bad("size must be 1, 4, 16, 32 or 64 MB"));
        }
        let bytes = size_mb as usize * 1024 * 1024;
        let sectors = bytes / SECTOR;
        // As the samples (1, 25, 80 MB): up to 128 MB 4 sectors keep the groups
        // within 65535; interleave, geometry and park cylinder stay 0 as there.
        let spg = 4;
        let groups = sectors / spg;
        let spm = (HEADER_BYTES + 2 * groups).div_ceil(SECTOR);
        let map_groups = spm.div_ceil(spg);
        let root = map_groups;
        let mut raw = [0u8; HEADER_BYTES];
        raw[..4].copy_from_slice(super::SIGNATURE);
        let name = sanitize_volume(label);
        set16(&mut raw, 4, trim(&name).len() as u16);
        raw[6..6 + VOLUME_NAME_LEN].copy_from_slice(&name);
        let now = ql_now();
        set16(&mut raw, 0x1C, (now ^ (now >> 16)) as u16 | 1);
        set16(&mut raw, 0x22, spg as u16);
        set16(&mut raw, 0x2A, groups as u16);
        set16(&mut raw, 0x2C, (groups - map_groups - 1) as u16);
        set16(&mut raw, 0x2E, spm as u16);
        set16(&mut raw, 0x30, 1);
        set16(&mut raw, 0x32, (root + 1) as u16);
        set16(&mut raw, 0x34, root as u16);
        set32(&mut raw, 0x36, ENTRY_LEN as u32);
        let mut map = vec![0u16; groups];
        for (g, m) in map.iter_mut().enumerate() {
            let last = g + 1 == map_groups || g == root || g + 1 == groups;
            *m = if last { 0 } else { g as u16 + 1 };
        }
        let mut b = vec![0u8; bytes];
        put_meta(&mut b, &raw, &map);
        QlWin::parse(b)
    }

    fn writable(&self) -> Result<()> {
        match self.block {
            Some(why) => Err(bad(&format!("{why}: read-only"))),
            None => Ok(()),
        }
    }

    fn read_group_bytes(&self, first: u16, len: usize) -> Result<Vec<u8>> {
        let b = self.meta().read_chain(&mut self.src()?, first, len)?;
        self.unchanged()?;
        Ok(b)
    }

    /// The bytes of directory `d` (its length).
    fn dir_bytes(&self, d: usize) -> Result<Vec<u8>> {
        let (first, len) = (self.dirs[d].first, self.dirs[d].len);
        if !len.is_multiple_of(ENTRY_LEN) {
            return Err(bad("directory length not whole entries"));
        }
        self.read_group_bytes(first, len)
    }

    /// Writes `data` (≤ a group, the rest zeros) as group `g` (in memory;
    /// for a file read in place, kept until the commit).
    fn put_group(&mut self, g: usize, data: &[u8]) -> Result<()> {
        let gb = self.group_bytes();
        if g < self.head.map_groups() || g >= self.head.groups || data.len() > gb {
            return Err(bad("group outside the disk"));
        }
        let mut buf = vec![0u8; gb];
        buf[..data.len()].copy_from_slice(data);
        let end = ((g + 1) * gb) as u64;
        let before = match &mut self.store {
            Store::Mem(b) => {
                if (b.len() as u64) < end {
                    b.resize(end as usize, 0);
                }
                let old = b[g * gb..(g + 1) * gb].to_vec();
                b[g * gb..(g + 1) * gb].copy_from_slice(&buf);
                Some(old)
            }
            Store::File { dirty, order, .. } => {
                order.push(g);
                dirty.insert(g, buf)
            }
        };
        if let Some(u) = &mut self.undo {
            u.push((g, before));
        }
        self.len = self.len.max(end);
        Ok(())
    }

    /// Runs write `f`; if it fails, everything it changed is put back (the
    /// header, map, tree and view, every group it wrote), so the disk in
    /// memory is as it was.
    fn txn<T>(&mut self, f: impl FnOnce(&mut QlWin) -> Result<T>) -> Result<T> {
        self.writable()?;
        let (raw, head, map, dirs) = (self.raw.clone(), self.head.clone(), self.map.clone(), self.dirs.clone());
        let (at, entries, rows, slots, block, len) =
            (self.at, self.entries.clone(), self.rows.clone(), self.slots.clone(), self.block, self.len);
        let order_len = match &self.store {
            Store::File { order, .. } => order.len(),
            Store::Mem(_) => 0,
        };
        self.undo = Some(Vec::new());
        let r = f(self);
        let undo = self.undo.take().unwrap_or_default();
        if r.is_err() {
            let gb = self.group_bytes();
            for (g, before) in undo.into_iter().rev() {
                match (&mut self.store, before) {
                    (Store::Mem(b), Some(old)) => b[g * gb..(g + 1) * gb].copy_from_slice(&old),
                    (Store::Mem(_), None) => {}
                    (Store::File { dirty, .. }, Some(old)) => {
                        dirty.insert(g, old);
                    }
                    (Store::File { dirty, .. }, None) => {
                        dirty.remove(&g);
                    }
                }
            }
            match &mut self.store {
                Store::Mem(b) => b.truncate(len as usize),
                Store::File { order, .. } => order.truncate(order_len),
            }
            (self.raw, self.head, self.map, self.dirs) = (raw, head, map, dirs);
            (self.at, self.entries, self.rows, self.slots, self.block, self.len) = (at, entries, rows, slots, block, len);
        }
        r
    }

    fn set_free(&mut self, free: usize, first: u16) {
        self.head.free = free;
        self.head.first_free = first;
        set16(&mut self.raw[..], 0x2C, free as u16);
        set16(&mut self.raw[..], 0x32, first);
    }

    /// `n` groups from the head of the free chain, chained in that order.
    fn alloc(&mut self, n: usize) -> Result<Vec<usize>> {
        if n > self.head.free {
            return Err(Error::DiskFull);
        }
        let mut out = Vec::with_capacity(n);
        let mut g = self.head.first_free as usize;
        for _ in 0..n {
            if g == 0 || g >= self.head.groups {
                return Err(bad("damaged free chain"));
            }
            out.push(g);
            g = self.map[g] as usize;
        }
        for i in 0..n {
            self.map[out[i]] = out.get(i + 1).map_or(0, |&x| x as u16);
        }
        self.set_free(self.head.free - n, g as u16);
        Ok(out)
    }

    /// Puts the chain `groups` in front of the free chain.
    fn release(&mut self, groups: &[usize]) {
        let (Some(&first), Some(&last)) = (groups.first(), groups.last()) else { return };
        for w in groups.windows(2) {
            self.map[w[0]] = w[1] as u16;
        }
        self.map[last] = self.head.first_free;
        self.set_free(self.head.free + groups.len(), first as u16);
    }

    /// Frees the groups of an entry (`first`, length with the header).
    fn release_entry(&mut self, first: u16, len: usize) -> Result<()> {
        if first == 0 {
            return Ok(());
        }
        let gs = self.meta().chain(first, len)?;
        self.release(&gs);
        Ok(())
    }

    /// Groups a directory of `len` bytes gains when it grows to `to`.
    fn growth(&self, len: usize, to: usize) -> usize {
        let gb = self.group_bytes();
        to.div_ceil(gb).saturating_sub(len.div_ceil(gb))
    }

    /// Writes directory `d` as `new` (`old`: as it is; never shorter): a
    /// group more when it outgrows its chain, only groups that differ, and
    /// its new length where it is kept (0x36, or its entry in the parent).
    fn store_dir(&mut self, d: usize, old: &[u8], new: Vec<u8>) -> Result<()> {
        let gb = self.group_bytes();
        if new.len() > MAX_DIR_BYTES {
            return Err(Error::DirFull);
        }
        let mut gs = self.meta().chain(self.dirs[d].first, old.len())?;
        let have = gs.len();
        let need = new.len().div_ceil(gb);
        if need > have {
            let more = self.alloc(need - have)?;
            if let Some(&last) = gs.last() {
                self.map[last] = more[0] as u16;
            }
            gs.extend(more);
        }
        let part = |b: &[u8], i: usize| b.get(i * gb..((i + 1) * gb).min(b.len())).unwrap_or(&[]).to_vec();
        for (i, &g) in gs.iter().enumerate().take(need) {
            let n = part(&new, i);
            if i >= have || n != part(old, i) {
                self.put_group(g, &n)?;
            }
        }
        if new.len() != old.len() {
            self.dirs[d].len = new.len();
            if d == 0 {
                self.head.root_len = new.len();
                set32(&mut self.raw[..], 0x36, new.len() as u32);
            } else {
                let (p, s) = (self.dirs[d].parent, self.dirs[d].slot);
                let pold = self.dir_bytes(p)?;
                let mut pnew = pold.clone();
                if (s + 1) * ENTRY_LEN > pnew.len() {
                    return Err(bad("directory entry outside its directory"));
                }
                set32(&mut pnew, s * ENTRY_LEN, new.len() as u32);
                self.store_dir(p, &pold, pnew)?;
            }
        }
        Ok(())
    }

    /// Puts entry `e` into directory `d` (bytes `old`): the first free
    /// slot, else a new one at the end. Returns the slot.
    fn insert(&mut self, d: usize, e: &[u8; ENTRY_LEN]) -> Result<usize> {
        let old = self.dir_bytes(d)?;
        let mut new = old.clone();
        let n = match (1..old.len() / ENTRY_LEN).find(|&n| be32(&old, n * ENTRY_LEN) == 0) {
            Some(n) => n,
            None => {
                new.resize(old.len() + ENTRY_LEN, 0);
                old.len() / ENTRY_LEN
            }
        };
        new[n * ENTRY_LEN..(n + 1) * ENTRY_LEN].copy_from_slice(e);
        self.store_dir(d, &old, new)?;
        Ok(n)
    }

    /// Groups `insert` of `n` entries into directory bytes `b` may take.
    fn insert_growth(&self, b: &[u8], n: usize) -> usize {
        let appended = n.saturating_sub(holes(b));
        self.growth(b.len(), b.len() + appended * ENTRY_LEN)
    }

    /// The whole name for `short` in directory `d`: its prefix and `_` in
    /// front, cut to 36 bytes (see `sanitize_name`), trailing spaces dropped
    /// after the cut.
    fn full_name(&self, d: usize, short: &[u8]) -> Result<Vec<u8>> {
        let s = sanitize_name(short);
        let p = &self.dirs[d].full;
        if p.is_empty() {
            return Ok(s);
        }
        let room = NAME_LEN.checked_sub(p.len() + 1).filter(|&r| r > 0).ok_or_else(|| bad("folder path too long for a name"))?;
        let cut = trim(&s[..s.len().min(room)]);
        if cut.is_empty() {
            return Err(bad("no room for the name in this folder"));
        }
        let mut full = p.clone();
        full.push(b'_');
        full.extend_from_slice(cut);
        Ok(full)
    }

    /// The directory a name belongs in, from `d` down: the subdirectory
    /// (not `except`) whose name and `_` it starts with (the longest such
    /// name: `a_b` before `a`), and so on.
    fn home(&self, mut d: usize, full: &[u8], except: Option<usize>) -> usize {
        loop {
            let sub = (1..self.dirs.len())
                .filter(|&k| self.dirs[k].parent == d && Some(k) != except && k != d && has_prefix(full, &self.dirs[k].full))
                .max_by_key(|&k| self.dirs[k].full.len());
            match sub {
                Some(k) => d = k,
                None => return d,
            }
        }
    }

    /// True if a live entry of `list` (not in slot `except`) is named `full`.
    fn clash(list: &Listing, full: &[u8], except: Option<usize>) -> bool {
        list.iter().any(|(s, e)| Some(*s) != except && e.name.eq_ignore_ascii_case(full))
    }

    /// `File exists` if `full` is taken in `target` (bytes `tb`) or, when the
    /// name goes elsewhere, in the directory shown (`except`: the slot of the
    /// entry being renamed, in the directory shown).
    fn check_free_name(&self, target: usize, tb: &[u8], full: &[u8], except: Option<usize>) -> Result<()> {
        let in_target = QlWin::clash(&self.meta().list_bytes(tb), full, if target == self.at { except } else { None });
        let here = target != self.at && QlWin::clash(&self.meta().list_bytes(&self.dir_bytes(self.at)?), full, except);
        if in_target || here {
            return Err(exists());
        }
        Ok(())
    }

    /// The update count + 1, the header and map into the bytes held, and
    /// the rows shown read again.
    fn finish(&mut self) -> Result<()> {
        self.head.update = self.head.update.wrapping_add(1);
        set16(&mut self.raw[..], 0x1E, self.head.update);
        self.head.label = trim(&self.raw[6..6 + (be16(&self.raw[..], 4) as usize).min(VOLUME_NAME_LEN)]).to_vec();
        if let Store::Mem(b) = &mut self.store {
            put_meta(b, &self.raw, &self.map);
        }
        self.show(self.at)
    }

    /// The tree built again (after folders changed), the view in the
    /// directory with the same first group (or the root); the check run
    /// again, so a disk this left inconsistent is not written further.
    fn rebuild(&mut self) -> Result<()> {
        let at = self.dirs[self.at].first;
        let (dirs, _, found) = self.meta().tree(&mut self.src()?)?;
        self.block = super::header_block(&self.raw[..]).or_else(|| self.meta().check(&found));
        self.dirs = dirs;
        self.at = (0..self.dirs.len()).find(|&d| self.dirs[d].first == at).unwrap_or(0);
        Ok(())
    }

    /// Directory index of first group `first` (the root's included).
    fn dir_by_first(&self, first: u16) -> Result<usize> {
        (0..self.dirs.len()).find(|&d| self.dirs[d].first == first).ok_or_else(|| bad("no such directory"))
    }

    /// Directory `k` and every directory below it.
    fn subtree(&self, k: usize) -> Vec<usize> {
        let mut out = vec![k];
        let mut i = 0;
        while i < out.len() {
            let d = out[i];
            out.extend((1..self.dirs.len()).filter(|&m| m != d && self.dirs[m].parent == d));
            i += 1;
        }
        out
    }

    /// Entries the last rename moved: into the renamed folder from its new
    /// parent, and the renamed entry itself when its name put it into another
    /// folder (for the status line).
    pub fn last_moved(&self) -> usize {
        self.moved
    }

    /// The folder `short` names in the directory shown, wherever its whole
    /// name puts it (a subfolder whose name it starts with): where a copy
    /// merges into an existing folder.
    pub fn folder_named(&self, short: &[u8]) -> Option<Loc> {
        let full = self.full_name(self.at, short).ok()?;
        // Level by level: the folder itself, else the subfolder the name goes into.
        let mut d = self.at;
        for _ in 0..=super::MAX_DEPTH {
            let named = (1..self.dirs.len()).find(|&k| self.dirs[k].parent == d && self.dirs[k].full.eq_ignore_ascii_case(&full));
            if let Some(k) = named {
                return Some(Loc { disk: 0, dir: self.dirs[k].first });
            }
            let sub = self.home(d, &full, None);
            if sub == d {
                return None;
            }
            d = sub;
        }
        None
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit in
    /// the directory shown.
    pub fn check_room(&self, files: &[&QdosFile]) -> Result<()> {
        self.writable()?;
        let b = self.dir_bytes(self.at)?;
        let appended = files.len().saturating_sub(holes(&b));
        if b.len() + appended * ENTRY_LEN > MAX_DIR_BYTES {
            return Err(Error::DirFull);
        }
        let gb = self.group_bytes();
        let data: usize = files.iter().map(|f| (f.data.len() + HEADER_LEN).div_ceil(gb)).sum();
        if data + self.insert_growth(&b, files.len()) > self.head.free {
            return Err(Error::DiskFull);
        }
        Ok(())
    }

    /// Saves `f` in the directory shown (or the subdirectory its name
    /// belongs in): its whole name, a new chain from the free one, the
    /// first free slot. `File exists` for a used name, `TooLarge` past 4
    /// GB, `DiskFull`, `DirFull`; a directory (type 255) refuses. A failed
    /// call leaves the disk as it was.
    pub fn save(&mut self, f: &QdosFile) -> Result<()> {
        self.txn(|w| w.save_in(f))
    }

    fn save_in(&mut self, f: &QdosFile) -> Result<()> {
        if f.typ == TYPE_DIR {
            return Err(bad("directories are not written as files"));
        }
        if f.data.len() > (u32::MAX as usize) - HEADER_LEN {
            return Err(Error::TooLarge);
        }
        let full = self.full_name(self.at, &f.name)?;
        let d = self.home(self.at, &full, None);
        let old = self.dir_bytes(d)?;
        self.check_free_name(d, &old, &full, None)?;
        let gb = self.group_bytes();
        let n = (f.data.len() + HEADER_LEN).div_ceil(gb);
        if n + self.insert_growth(&old, 1) > self.head.free {
            return Err(Error::DiskFull);
        }
        let gs = self.alloc(n)?;
        let mut stored = vec![0u8; HEADER_LEN];
        stored.extend_from_slice(&f.data);
        for (&g, part) in gs.iter().zip(stored.chunks(gb)) {
            self.put_group(g, part)?;
        }
        self.insert(d, &entry_bytes(f, &full, gs[0] as u16))?;
        self.finish()
    }

    /// Row `idx` if it may be changed: (entry bytes, slot, row).
    fn live(&self, idx: usize) -> Result<([u8; ENTRY_LEN], usize, Row)> {
        self.writable()?;
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let (s, row) = (self.slots[idx], self.rows[idx]);
        if row == Row::Unindexed {
            return Err(bad(super::NOT_INDEXED_WHY));
        }
        let b = self.dir_bytes(self.at)?;
        if (s + 1) * ENTRY_LEN > b.len() || be32(&b, s * ENTRY_LEN) == 0 {
            return Err(bad("no such file"));
        }
        let mut raw = [0u8; ENTRY_LEN];
        raw.copy_from_slice(slot(&b, s));
        Ok((raw, s, row))
    }

    /// Deletes rows `idxs`: a file's chain goes in front of the free chain
    /// and its entry gets length 0 and name length 0; a folder goes with
    /// everything in it. An odd entry or a bad index refuses the call.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.txn(|w| w.delete_in(idxs))
    }

    fn delete_in(&mut self, idxs: &[usize]) -> Result<()> {
        let mut picked = Vec::new();
        for &i in idxs {
            let p = self.live(i)?;
            if !picked.iter().any(|q: &([u8; ENTRY_LEN], usize, Row)| q.1 == p.1) {
                picked.push(p);
            }
        }
        let mut dirs_gone = false;
        for (raw, _, row) in &picked {
            match *row {
                Row::Dir(k) => {
                    dirs_gone = true;
                    for m in self.subtree(k) {
                        let b = self.dir_bytes(m)?;
                        for (_, e) in self.meta().list_bytes(&b) {
                            if e.typ != TYPE_DIR {
                                self.release_entry(e.file, e.length as usize + HEADER_LEN)?;
                            }
                        }
                        let Dir { first, len, .. } = self.dirs[m];
                        self.release_entry(first, len)?;
                    }
                }
                _ => self.release_entry(be16(raw, 0x3A), be32(raw, 0) as usize)?,
            }
        }
        let old = self.dir_bytes(self.at)?;
        let mut new = old.clone();
        for (_, s, _) in &picked {
            clear(&mut new, *s);
        }
        self.store_dir(self.at, &old, new)?;
        if dirs_gone {
            self.rebuild()?;
        }
        self.finish()
    }

    /// New name for row `idx` (see [`sanitize_name`]; the folder's prefix
    /// goes in front). `File exists` if another entry has it; a name that
    /// belongs in a subfolder moves the entry there. A folder renames every
    /// name inside it (refused if one would pass 36 bytes) and takes in the
    /// files (not folders) of its new parent that start with its new name.
    /// [`QlWin::last_moved`] counts what moved. The same name writes nothing.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.moved = 0;
        self.txn(|w| w.rename_in(idx, name))
    }

    fn rename_in(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let (raw, s, row) = self.live(idx)?;
        let old_full = raw_name(&raw).to_vec();
        let full = self.full_name(self.at, name)?;
        if full == old_full {
            return Ok(());
        }
        let k = match row {
            Row::Dir(k) => Some(k),
            _ => None,
        };
        let target = self.home(self.at, &full, k);
        let tb = self.dir_bytes(target)?;
        self.check_free_name(target, &tb, &full, Some(s))?;
        let tlist = self.meta().list_bytes(&tb);
        let mut need = if target == self.at { 0 } else { self.insert_growth(&tb, 1) };
        let relocated = usize::from(target != self.at);
        let Some(k) = k else {
            if need > self.head.free {
                return Err(Error::DiskFull);
            }
            self.move_entry(s, target, &with_name(&raw, &full))?;
            self.moved = relocated;
            return self.finish();
        };
        // Every name below the folder, renamed (all checked before any is written).
        let mut renamed: Vec<(usize, Vec<u8>, Vec<u8>)> = Vec::new();
        for m in self.subtree(k) {
            let old = self.dir_bytes(m)?;
            let mut new = old.clone();
            for (n, _) in self.meta().list_bytes(&old) {
                let name = raw_name(slot(&old, n));
                if has_prefix(name, &old_full) {
                    let mut nn = full.clone();
                    nn.extend_from_slice(&name[old_full.len()..]);
                    if nn.len() > NAME_LEN {
                        return Err(bad("a name inside the folder would pass 36 characters"));
                    }
                    let e = with_name(slot(&old, n), &nn);
                    new[n * ENTRY_LEN..(n + 1) * ENTRY_LEN].copy_from_slice(&e);
                }
            }
            if new != old {
                renamed.push((m, old, new));
            }
        }
        // Files the folder takes in from its new parent (folders stay).
        let movers = tlist.iter().filter(|(n, e)| !(target == self.at && *n == s) && e.typ != TYPE_DIR && has_prefix(&e.name, &full)).count();
        need += self.growth(self.dirs[k].len, self.dirs[k].len + movers * ENTRY_LEN);
        if need > self.head.free {
            return Err(Error::DiskFull);
        }
        // The contents first, then the entry that names them.
        for (m, old, new) in renamed {
            self.store_dir(m, &old, new)?;
        }
        let kfirst = self.dirs[k].first;
        let tfirst = self.dirs[target].first;
        self.move_entry(s, target, &with_name(&raw, &full))?;
        self.rebuild()?;
        let taken = self.absorb(self.dir_by_first(tfirst)?, self.dir_by_first(kfirst)?, false)?;
        self.moved = relocated + taken;
        self.finish()
    }

    /// Entry `e` (from slot `s` of the directory shown) into slot `s` again
    /// when `target` is the directory shown, else into `target` and only then
    /// `s` freed (a crash between leaves it in both, never in neither). The
    /// tree is built again when a folder moved.
    fn move_entry(&mut self, s: usize, target: usize, e: &[u8; ENTRY_LEN]) -> Result<()> {
        if target == self.at {
            let old = self.dir_bytes(self.at)?;
            let mut new = old.clone();
            new[s * ENTRY_LEN..(s + 1) * ENTRY_LEN].copy_from_slice(e);
            return self.store_dir(self.at, &old, new);
        }
        let at = self.dirs[self.at].first;
        self.insert(target, e)?;
        let here = self.dir_by_first(at)?;
        let old = self.dir_bytes(here)?;
        let mut new = old.clone();
        clear(&mut new, s);
        self.store_dir(here, &old, new)?;
        if e[5] == TYPE_DIR {
            self.rebuild()?;
        }
        Ok(())
    }

    /// Moves the entries of directory `p` whose names start with the name of
    /// its subdirectory `k` and `_` into `k` (folders too only when `dirs`;
    /// room counted by the caller): into `k` first, then out of `p`. Returns
    /// how many moved.
    fn absorb(&mut self, p: usize, k: usize, dirs: bool) -> Result<usize> {
        let old = self.dir_bytes(p)?;
        let ks = self.dirs[k].slot;
        let kfull = self.dirs[k].full.clone();
        let movers: Vec<usize> = self
            .meta()
            .list_bytes(&old)
            .iter()
            .filter(|(n, e)| *n != ks && (dirs || e.typ != TYPE_DIR) && has_prefix(&e.name, &kfull))
            .map(|(n, _)| *n)
            .collect();
        if movers.is_empty() {
            return Ok(0);
        }
        let (kfirst, pfirst) = (self.dirs[k].first, self.dirs[p].first);
        for &n in &movers {
            let mut e = [0u8; ENTRY_LEN];
            e.copy_from_slice(slot(&old, n));
            let k = self.dir_by_first(kfirst)?;
            self.insert(k, &e)?;
        }
        // `k`'s length in `p` may have changed meanwhile: read `p` again.
        let p = self.dir_by_first(pfirst)?;
        let old = self.dir_bytes(p)?;
        let mut new = old.clone();
        for &n in &movers {
            clear(&mut new, n);
        }
        self.store_dir(p, &old, new)?;
        self.rebuild()?;
        Ok(movers.len())
    }

    /// A new folder `name` in the directory shown (or the subfolder its name
    /// belongs in): a type 255 entry of length 64 and a zeroed group; the
    /// entries there that start with its name and `_` go into it (SMSQ/E's
    /// `MAKE_DIR`). `File exists` for a used name. Returns the new folder.
    pub fn mkdir(&mut self, name: &[u8]) -> Result<Loc> {
        self.txn(|w| w.mkdir_in(name))
    }

    fn mkdir_in(&mut self, name: &[u8]) -> Result<Loc> {
        let full = self.full_name(self.at, name)?;
        let target = self.home(self.at, &full, None);
        let tb = self.dir_bytes(target)?;
        self.check_free_name(target, &tb, &full, None)?;
        let tlist = self.meta().list_bytes(&tb);
        let movers = tlist.iter().filter(|(_, e)| has_prefix(&e.name, &full)).count();
        let need = 1 + self.insert_growth(&tb, 1) + self.growth(ENTRY_LEN, ENTRY_LEN * (1 + movers));
        if need > self.head.free {
            return Err(Error::DiskFull);
        }
        let g = self.alloc(1)?[0];
        self.put_group(g, &[])?;
        // As SMSQ/E makes one: no dates, no version.
        let mut e = [0u8; ENTRY_LEN];
        set32(&mut e, 0, ENTRY_LEN as u32);
        e[5] = TYPE_DIR;
        set16(&mut e, 0x3A, g as u16);
        let tfirst = self.dirs[target].first;
        self.insert(target, &with_name(&e, &full))?;
        self.rebuild()?;
        self.absorb(self.dir_by_first(tfirst)?, self.dir_by_first(g as u16)?, true)?;
        self.finish()?;
        Ok(Loc { disk: 0, dir: g as u16 })
    }

    /// Type (0 data, 1 executable, 2 relocatable) and data space of row
    /// `idx`; only an executable keeps a data space. The same values write
    /// nothing; other types (a folder) refuse.
    pub fn set_params(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        self.txn(|w| w.set_params_in(idx, typ, data_space))
    }

    fn set_params_in(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        let (raw, s, _) = self.live(idx)?;
        if typ > 2 || raw[5] > 2 {
            return Err(bad("only data, executable and relocatable files have parameters"));
        }
        let data_space = if typ == 1 { data_space } else { 0 };
        if (raw[5], be32(&raw, 6)) == (typ, data_space) {
            return Ok(());
        }
        let mut e = raw;
        e[5] = typ;
        set32(&mut e, 6, data_space);
        self.move_entry(s, self.at, &e)?;
        self.finish()
    }

    /// New volume name (see [`sanitize_volume`]); the same name writes nothing.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        self.txn(|w| {
            let l = sanitize_volume(label);
            if w.raw[6..6 + VOLUME_NAME_LEN] == l && be16(&w.raw[..], 4) as usize == trim(&l).len() {
                return Ok(());
            }
            set16(&mut w.raw[..], 4, trim(&l).len() as u16);
            w.raw[6..6 + VOLUME_NAME_LEN].copy_from_slice(&l);
            w.finish()
        })
    }

    /// For a disk read in place: writes the changes into the file at `path`
    /// where they belong, only groups and map sectors that changed, in an
    /// order a crash leaves whole, at worst with lost groups:
    ///
    /// - groups taken (a save, a new folder, a directory growing): the new
    ///   groups; sector 0 with the new free count and first free group and
    ///   its part of the map (the rest of the header as it was); the other
    ///   map sectors; the directories (in the order they were written: what
    ///   is named before what names it); the header (root length, update
    ///   count, volume name);
    /// - groups freed (a delete): the directories; the map past sector 0;
    ///   sector 0 with the header.
    ///
    /// A commit that would both take and free groups is refused (commit
    /// between such writes). So is one of a disk that does not check whole
    /// now. `Changed` if the file is not as it was when opened, or `path`
    /// is another file; a write that fails part way says the disk may be
    /// inconsistent. A disk in memory is not written here (`false`: the
    /// caller writes `to_bytes` whole).
    pub fn commit_file(&self, path: &Path) -> Result<bool> {
        self.commit_cut(path, usize::MAX)
    }

    /// [`QlWin::commit_file`] that stops after `writes` writes, as a crash
    /// would (for tests).
    #[doc(hidden)]
    pub fn commit_cut(&self, path: &Path, writes: usize) -> Result<bool> {
        let Store::File { path: own, stamp, dirty, order, disk_map, disk_head } = &self.store else { return Ok(false) };
        let same = own == path || matches!((std::fs::canonicalize(own), std::fs::canonicalize(path)), (Ok(a), Ok(b)) if a == b);
        if !same || sd::stamp(path)? != *stamp {
            return Err(Error::Changed);
        }
        let new_meta = meta_bytes(&self.raw, &self.map);
        let old_meta = meta_bytes(disk_head, disk_map);
        if dirty.is_empty() && new_meta == old_meta {
            return Ok(true);
        }
        // What is about to be written checks whole (free chain as long as its
        // count, no group in two chains).
        self.group_use().map_err(|e| bad(&format!("not saved, the disk would not be whole: {e}")))?;
        let groups = self.head.groups;
        let free_set = |first: usize, count: usize, map: &[u16]| {
            let mut s = Groups::new(groups);
            let mut g = first;
            for _ in 0..count.min(groups) {
                if g == 0 || g >= groups || s.has(g) {
                    break;
                }
                s.put(g);
                g = map[g] as usize;
            }
            s
        };
        let was_free = free_set(be16(&disk_head[..], 0x32) as usize, be16(&disk_head[..], 0x2C) as usize, disk_map);
        let now_free = free_set(self.head.first_free as usize, self.head.free, &self.map);
        let taken = (1..groups).any(|g| was_free.has(g) && !now_free.has(g));
        let freed = (1..groups).any(|g| !was_free.has(g) && now_free.has(g));
        if taken && freed {
            return Err(bad("groups both taken and freed: commit between such writes"));
        }
        // Groups in use on disk, in the order they were last written.
        let mut last: Vec<(usize, usize)> = Vec::new();
        for (i, &g) in order.iter().enumerate() {
            match last.iter_mut().find(|(_, x)| *x == g) {
                Some(e) => e.0 = i,
                None => last.push((i, g)),
            }
        }
        last.sort_unstable();
        let used: Vec<usize> = last.into_iter().map(|(_, g)| g).filter(|&g| !was_free.has(g) && dirty.contains_key(&g)).collect();
        let fresh: Vec<usize> = dirty.keys().copied().filter(|&g| was_free.has(g)).collect();
        let gb = self.group_bytes() as u64;
        let mut f = OpenOptions::new().read(true).write(true).open(path)?;
        let mut done = 0usize;
        let mut put = |f: &mut std::fs::File, at: u64, b: &[u8]| -> Result<()> {
            if done >= writes {
                return Err(bad("write cut short"));
            }
            done += 1;
            f.seek(SeekFrom::Start(at))?;
            f.write_all(b)?;
            Ok(())
        };
        let sync = |f: &std::fs::File| -> Result<()> { Ok(f.sync_data()?) };
        // Sector 0: `head` and the new map's part of it.
        let sector0 = |head: &[u8]| {
            let mut s = new_meta[..SECTOR.min(new_meta.len())].to_vec();
            s[..HEADER_BYTES].copy_from_slice(&head[..HEADER_BYTES]);
            s
        };
        let old0 = &old_meta[..SECTOR.min(old_meta.len())];
        let map_rest = |f: &mut std::fs::File, put: &mut Put| -> Result<()> {
            for (k, (a, b)) in old_meta.chunks(SECTOR).zip(new_meta.chunks(SECTOR)).enumerate().skip(1) {
                if a != b {
                    put(f, (k * SECTOR) as u64, b)?;
                }
            }
            Ok(())
        };
        let mut run = || -> Result<()> {
            if freed {
                for &g in &used {
                    put(&mut f, g as u64 * gb, &dirty[&g])?;
                }
                sync(&f)?;
                map_rest(&mut f, &mut put)?;
                sync(&f)?;
                let s0 = sector0(&self.raw[..]);
                if s0 != old0 {
                    put(&mut f, 0, &s0)?;
                }
            } else {
                for &g in &fresh {
                    put(&mut f, g as u64 * gb, &dirty[&g])?;
                }
                sync(&f)?;
                // The free chain moves on with the map: new count and first free group.
                let mut mid = disk_head.to_vec();
                mid[0x2C..0x2E].copy_from_slice(&self.raw[0x2C..0x2E]);
                mid[0x32..0x34].copy_from_slice(&self.raw[0x32..0x34]);
                let s0 = sector0(&mid);
                if s0 != old0 {
                    put(&mut f, 0, &s0)?;
                }
                map_rest(&mut f, &mut put)?;
                sync(&f)?;
                for &g in &used {
                    put(&mut f, g as u64 * gb, &dirty[&g])?;
                }
                sync(&f)?;
                if self.raw[..] != mid[..] {
                    put(&mut f, 0, &self.raw[..])?;
                }
            }
            Ok(f.sync_all()?)
        };
        run().map_err(|e| match e {
            Error::Format(m) if m.contains("write cut short") => Error::Format(m),
            e => bad(&format!("{e}; the disk may be inconsistent, reopen it")),
        })?;
        Ok(true)
    }
}
