//! KDI writes: blank disks, save, delete, rename, parameters, label,
//! compact, as K-DOS 2.1 does them (ZX-M8XXX `disk-kdos.js`, checked on the
//! samples): a new file goes to the first run of free blocks that holds it,
//! its entry to the first position whose byte in the table at 0x100 is 0,
//! and that byte becomes the hash of its name; a delete frees the blocks,
//! fills the entry with `A5` and zeroes its table byte (no closing up).

use super::{bad, Kdi, KdiFile, BITMAP, BLOCKS, BLOCK_SECTORS, DIR_BLOCKS, DIR_SECTORS, DIR_TRACK, ENTRY, SECTOR, SECTORS};
use crate::disk::dsk::DskImage;
use crate::opus::name10;
use crate::{Error, Result};

/// Entries of the directory: 16 a sector.
const SLOTS: usize = DIR_SECTORS as usize * (SECTOR / ENTRY);
/// The table after the bitmap: one byte per directory position, the hash of
/// the name there, 0 for a free position.
const TABLE: usize = 0x100;

/// K-DOS 2.1's hash of a 10-byte name (ROM `$14D6`): `C = RLCA(byte XOR C)`
/// over the bytes, 0 made 1 (0 marks a free position). `AUTO` is `93`.
pub fn name_hash(name: &[u8; 10]) -> u8 {
    let c = name.iter().fold(0u8, |c, &b| (b ^ c).rotate_left(1));
    if c == 0 {
        1
    } else {
        c
    }
}
/// Longest file: the length is a word.
const MAX_LEN: usize = 0xFFFF;

fn trim(s: &[u8]) -> &[u8] {
    &s[..s.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1)]
}

impl Kdi {
    /// A blank 80 x 2 disk as the samples' empty ones: everything `A5`, the
    /// disk record with `label`, the directory blocks used.
    pub fn blank(label: &[u8]) -> Result<Kdi> {
        let mut dsk = DskImage::blank_extended(80, 2, SECTORS, 0, 0x52, 0xE5, 0xA5);
        let rec = dsk.sector_mut(DIR_TRACK, 0, 0).ok_or_else(|| bad("no disk record"))?;
        rec.fill(0);
        rec[3..13].copy_from_slice(&name10(label));
        rec[0x10] = 0x80;
        rec[0x1B..0x24].copy_from_slice(&[0xA5, 0x32, 0x50, 0x09, 0x01, 0x00, 0x00, 0x20, 0x03]);
        rec[0x24..BITMAP].fill(0xA5);
        for b in DIR_BLOCKS {
            rec[BITMAP + b / 8] |= 1 << (b % 8);
        }
        rec[BITMAP + BLOCKS / 8..TABLE].fill(0xFF);
        // The table of name hashes stays 0: every position free.
        Kdi::from_dsk(dsk)
    }

    fn record_mut(&mut self) -> Result<&mut [u8]> {
        self.dsk.sector_mut(DIR_TRACK, 0, 0).ok_or_else(|| bad("no disk record"))
    }

    fn set_used(&mut self, b: usize, used: bool) -> Result<()> {
        let rec = self.record_mut()?;
        let (at, bit) = (BITMAP + b / 8, 1u8 << (b % 8));
        if used {
            rec[at] |= bit;
        } else {
            rec[at] &= !bit;
        }
        Ok(())
    }

    /// The first run of `n` free blocks.
    fn find_run(&self, n: usize) -> Option<usize> {
        let (mut start, mut len) = (0, 0);
        for b in 0..self.blocks {
            if self.block_used(b) {
                len = 0;
                start = b + 1;
            } else {
                len += 1;
                if len == n {
                    return Some(start);
                }
            }
        }
        None
    }

    /// All the 144 slots as they are on the disk.
    fn raw_slots(&self) -> Vec<[u8; ENTRY]> {
        let mut v = Vec::with_capacity(SLOTS);
        for r in 1..=DIR_SECTORS {
            let s = self.dsk.sector(DIR_TRACK, 0, r).unwrap_or(&[]);
            v.extend(s.as_chunks::<ENTRY>().0.iter().copied());
        }
        v.resize(SLOTS, [0xA5; ENTRY]);
        v
    }

    fn put_slots(&mut self, slots: &[[u8; ENTRY]]) -> Result<()> {
        for (i, r) in (1..=DIR_SECTORS).enumerate() {
            let s = self.dsk.sector_mut(DIR_TRACK, 0, r).ok_or_else(|| bad("a directory sector is missing"))?;
            for (k, e) in slots[i * 16..i * 16 + 16].iter().enumerate() {
                s[k * ENTRY..(k + 1) * ENTRY].copy_from_slice(e);
            }
        }
        self.read_directory();
        Ok(())
    }

    fn slot_is_free(e: &[u8; ENTRY]) -> bool {
        e.iter().all(|&c| c == 0xA5) || e.iter().all(|&c| c == 0)
    }

    fn clash(&self, name: &[u8], except: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, e)| Some(i) != except && trim(&e.name) == trim(name))
    }

    /// The sectors of blocks `first..first + n` exist.
    fn blocks_present(&self, first: usize, n: usize) -> bool {
        (first..first + n).all(|b| {
            let (t, s, r) = Kdi::locate(b);
            (0..BLOCK_SECTORS as u8).all(|k| self.dsk.sector(t, s, r + k).is_some())
        })
    }

    fn write_block(&mut self, b: usize, data: &[u8]) {
        let (t, s, r) = Kdi::locate(b);
        for (k, chunk) in data.chunks(SECTOR).enumerate() {
            if let Some(sec) = self.dsk.sector_mut(t, s, r + k as u8) {
                sec.fill(0);
                sec[..chunk.len()].copy_from_slice(chunk);
            }
        }
    }

    /// Stores `f` in the first run of free blocks that holds it: `DiskFull` if
    /// there is none, `DirFull` without a free slot, `File exists` for a name in
    /// use, `TooLarge` past 65535 bytes. A file without a header (kind past 3)
    /// is code at 0.
    pub fn save(&mut self, f: &KdiFile) -> Result<()> {
        if f.data.is_empty() {
            return Err(bad("empty file"));
        }
        if f.data.len() > MAX_LEN {
            return Err(Error::TooLarge);
        }
        let name = name10(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        let mut slots = self.raw_slots();
        // K-DOS takes the first position whose table byte is 0.
        let table = self.table()?;
        let slot = (0..SLOTS).find(|&i| table[i] == 0 && Kdi::slot_is_free(&slots[i])).ok_or(Error::DirFull)?;
        let need = f.data.len().div_ceil(1024);
        let first = self.find_run(need).ok_or(Error::DiskFull)?;
        if !self.blocks_present(first, need) {
            return Err(bad("a sector of the disk is missing"));
        }
        for (k, chunk) in f.data.chunks(1024).enumerate() {
            self.write_block(first + k, chunk);
            self.set_used(first + k, true)?;
        }
        let (kind, p1, p2) = if f.kind <= 3 { (f.kind, f.param1, f.param2) } else { (3, 0, 0) };
        let mut e = [0u8; ENTRY];
        e[2] = kind;
        e[3..13].copy_from_slice(&name);
        e[13..15].copy_from_slice(&(f.data.len() as u16).to_le_bytes());
        e[15..17].copy_from_slice(&p1.to_le_bytes());
        e[17..19].copy_from_slice(&p2.to_le_bytes());
        e[22] = need as u8;
        e[23..25].copy_from_slice(&(first as u16).to_le_bytes());
        slots[slot] = e;
        self.record_mut()?[TABLE + slot] = name_hash(&name);
        self.put_slots(&slots)
    }

    /// The table of name hashes, one byte per position.
    fn table(&mut self) -> Result<Vec<u8>> {
        Ok(self.record_mut()?[TABLE..TABLE + SLOTS].to_vec())
    }

    /// Refuses with `DiskFull` / `DirFull` if `files`, saved one after the
    /// other, would not all fit.
    pub fn check_room(&self, files: &[&KdiFile]) -> Result<()> {
        let mut t = self.clone();
        for (i, f) in files.iter().enumerate() {
            // A name in use is the save's own refusal, not the room's: unique names here.
            let mut f = (*f).clone();
            f.name = name10(format!("~room{i}").as_bytes());
            t.save(&f)?;
        }
        Ok(())
    }

    /// Removes the rows `idxs` as K-DOS does: the blocks are freed, each entry
    /// becomes `A5` and its table byte 0; the other entries stay where they are.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        if idxs.iter().any(|&i| i >= self.entries.len()) {
            return Err(bad("no such file"));
        }
        let gone: Vec<usize> = idxs.iter().map(|&i| self.entries[i].slot).collect();
        let freed: Vec<usize> = idxs.iter().filter(|&&i| self.entries[i].ok).flat_map(|&i| self.extent(i)).collect();
        let keep: Vec<usize> = (0..self.entries.len()).filter(|i| !idxs.contains(i)).flat_map(|i| self.extent(i)).collect();
        for b in freed {
            if !keep.contains(&b) && !DIR_BLOCKS.contains(&b) {
                self.set_used(b, false)?;
            }
        }
        let mut slots = self.raw_slots();
        for &i in &gone {
            slots[i] = [0xA5; ENTRY];
            self.record_mut()?[TABLE + i] = 0;
        }
        self.put_slots(&slots)
    }

    /// The blocks of row `i`.
    fn extent(&self, i: usize) -> std::ops::Range<usize> {
        let e = &self.entries[i];
        usize::from(e.first)..usize::from(e.first) + usize::from(e.blocks)
    }

    fn patch_entry(&mut self, idx: usize, change: impl FnOnce(&mut [u8])) -> Result<()> {
        let slot = self.entries.get(idx).ok_or_else(|| bad("no such file"))?.slot;
        let s = self.dsk.sector_mut(DIR_TRACK, 0, 1 + (slot / 16) as u8).ok_or_else(|| bad("a directory sector is missing"))?;
        change(&mut s[slot % 16 * ENTRY..(slot % 16 + 1) * ENTRY]);
        self.read_directory();
        Ok(())
    }

    /// Renames row `idx` (10 bytes; the same name writes nothing).
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let n = name10(name);
        let cur = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if cur.name == n {
            return Ok(());
        }
        if self.clash(&n, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let slot = cur.slot;
        self.record_mut()?[TABLE + slot] = name_hash(&n);
        self.patch_entry(idx, |e| e[3..13].copy_from_slice(&n))
    }

    /// Sets the disk label (10 bytes).
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        let n = name10(label);
        self.record_mut()?[3..13].copy_from_slice(&n);
        self.label = n;
        Ok(())
    }

    /// Changes the header of row `idx`: type (0-3) and the two parameters.
    pub fn set_params(&mut self, idx: usize, kind: u8, param1: u16, param2: u16) -> Result<()> {
        if kind > 3 {
            return Err(bad("type must be 0-3"));
        }
        self.patch_entry(idx, |e| {
            e[2] = kind;
            e[15..17].copy_from_slice(&param1.to_le_bytes());
            e[17..19].copy_from_slice(&param2.to_le_bytes());
        })
    }

    /// Where `compact` puts each file (rows in the order of their first block):
    /// `(row, new first block)`, on a copy of the bitmap that holds the
    /// blocks no file owns.
    fn plan_compact(&self) -> Result<Vec<(usize, usize)>> {
        if self.entries.iter().any(|e| !e.ok) {
            return Err(bad("a file lies outside the disk"));
        }
        let mut used: Vec<bool> = (0..self.blocks).map(|b| self.block_used(b)).collect();
        for i in 0..self.entries.len() {
            for b in self.extent(i) {
                if !DIR_BLOCKS.contains(&b) {
                    used[b] = false;
                }
            }
        }
        let mut order: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].blocks > 0).collect();
        order.sort_by_key(|&i| self.entries[i].first);
        let mut plan = Vec::new();
        for i in order {
            let n = usize::from(self.entries[i].blocks);
            let mut at = None;
            let mut len = 0;
            for (b, &u) in used.iter().enumerate() {
                len = if u { 0 } else { len + 1 };
                if len == n {
                    at = Some(b + 1 - n);
                    break;
                }
            }
            let at = at.ok_or_else(|| bad("no room to move a file"))?;
            used[at..at + n].fill(true);
            plan.push((i, at));
        }
        Ok(plan)
    }

    /// A file would move down (a gap lies before it).
    pub fn fragmented(&self) -> bool {
        self.plan_compact().is_ok_and(|p| p.iter().any(|&(i, at)| at != usize::from(self.entries[i].first)))
    }

    /// Moves the files down, in the order of their blocks, so that no gap is left
    /// between them (the directory keeps its order).
    pub fn compact(&mut self) -> Result<()> {
        let plan = self.plan_compact()?;
        for &(i, at) in &plan {
            let e = self.entries[i].clone();
            let (old, n) = (usize::from(e.first), usize::from(e.blocks));
            if at == old {
                continue;
            }
            for k in 0..n {
                let mut data = Vec::new();
                self.read_block(old + k, &mut data)?;
                self.write_block(at + k, &data);
            }
        }
        for i in 0..self.entries.len() {
            for b in self.extent(i) {
                if !DIR_BLOCKS.contains(&b) {
                    self.set_used(b, false)?;
                }
            }
        }
        for &(i, at) in &plan {
            let n = usize::from(self.entries[i].blocks);
            for b in at..at + n {
                self.set_used(b, true)?;
            }
            let slot = self.entries[i].slot;
            let s = self.dsk.sector_mut(DIR_TRACK, 0, 1 + (slot / 16) as u8).ok_or_else(|| bad("a directory sector is missing"))?;
            let e = &mut s[slot % 16 * ENTRY..(slot % 16 + 1) * ENTRY];
            e[23..25].copy_from_slice(&(at as u16).to_le_bytes());
        }
        self.read_directory();
        Ok(())
    }
}
