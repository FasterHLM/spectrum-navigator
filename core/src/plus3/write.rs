//! +3DOS writing: save, delete, rename and header edits.
//!
//! Every operation validates first, then works on a copy of the disk and
//! re-opens it; on error `self` is left untouched.

use super::dir::{DELETED, ENTRY_LEN, RECORD};
use super::header::{self, HEADER_LEN};
use super::{Plus3File, Plus3Fs, Plus3Header};
use crate::disk::DskImage;
use crate::{Error, Result};

/// Characters CP/M does not allow in a file name.
const ILLEGAL: &[u8] = b"<>.,;:=?*[]";
/// New files always go to user 0.
const SAVE_USER: u8 = 0;
/// Records per logical extent.
const EXTENT_RECORDS: usize = 128;
/// Highest S2 value (logical extent / 32).
const MAX_S2: usize = 0x3F;

fn bad(msg: &str) -> Error {
    Error::Format(format!("+3DOS: {msg}"))
}

fn clean<const N: usize>(raw: &[u8; N]) -> [u8; N] {
    let end = raw.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1);
    let mut out = [b' '; N];
    for (d, &c) in out.iter_mut().zip(&raw[..end]) {
        *d = if !(32..128).contains(&c) || c == b' ' || ILLEGAL.contains(&c) {
            b'_'
        } else {
            c.to_ascii_uppercase()
        };
    }
    out
}

/// Makes an 8.3 name valid for +3DOS: upper case, illegal characters,
/// inner spaces and non-ASCII bytes become `_`, padded with spaces. An
/// empty base name (CP/M could not address it) becomes `_`.
pub fn sanitize(name: &[u8; 8], ext: &[u8; 3]) -> ([u8; 8], [u8; 3]) {
    let mut base = clean(name);
    if base == [b' '; 8] {
        base[0] = b'_';
    }
    (base, clean(ext))
}

impl Plus3Fs {
    fn writable(&self) -> Result<()> {
        if self.read_only {
            Err(Error::ReadOnly)
        } else {
            Ok(())
        }
    }

    /// Bytes on disk: header record (if any) plus data.
    fn stored_len(f: &Plus3File) -> usize {
        f.data.len() + if f.header.is_some() { HEADER_LEN } else { 0 }
    }

    /// (blocks, directory entries) needed for `f`.
    fn needs(&self, f: &Plus3File) -> (usize, usize) {
        let blocks = Self::stored_len(f).div_ceil(self.geom.block_size());
        let entries = blocks.div_ceil(self.geom.ptrs_per_entry()).max(1);
        (blocks, entries)
    }

    fn free_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s[0] == DELETED)
            .map(|(i, _)| i)
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit.
    pub fn check_room(&self, files: &[&Plus3File]) -> Result<()> {
        self.writable()?;
        let (blocks, entries) = files.iter().fold((0, 0), |(b, e), f| {
            let (nb, ne) = self.needs(f);
            (b + nb, e + ne)
        });
        if blocks > self.used.iter().filter(|&&u| !u).count() {
            return Err(Error::DiskFull);
        }
        if entries > self.free_slots().count() {
            return Err(Error::DirFull);
        }
        Ok(())
    }

    /// True if another file (not `except`) has this user and 8.3 name,
    /// ignoring case and attribute bits.
    fn exists(&self, user: u8, name: &[u8; 8], ext: &[u8; 3], except: Option<usize>) -> bool {
        self.files.iter().enumerate().any(|(i, e)| {
            Some(i) != except
                && e.user == user
                && e.name.eq_ignore_ascii_case(name)
                && e.ext.eq_ignore_ascii_case(ext)
        })
    }

    /// Writes the directory to `disk` and re-opens it as `self`.
    fn commit(&mut self, mut disk: DskImage, slots: &[[u8; ENTRY_LEN]]) -> Result<()> {
        self.geom.write_area(&mut disk, 0, slots.as_flattened())?;
        *self = Plus3Fs::open(disk)?;
        Ok(())
    }

    /// Saves `f` as a new file in user 0; `f.user` is ignored. A user-0
    /// file with the same 8.3 name (case-insensitive) is `File exists`.
    pub fn save(&mut self, f: &Plus3File) -> Result<()> {
        self.writable()?;
        let (name, ext) = sanitize(&f.name, &f.ext);
        if self.exists(SAVE_USER, &name, &ext, None) {
            return Err(Error::Format("File exists".into()));
        }
        self.check_room(&[f])?;

        let mut content = Vec::with_capacity(Self::stored_len(f) + RECORD);
        if let Some(h) = &f.header {
            content.extend_from_slice(&header::build(h, f.data.len()));
        }
        content.extend_from_slice(&f.data);
        let records = content.len().div_ceil(RECORD);
        content.resize(records * RECORD, 0x1A);

        let (nblocks, nentries) = self.needs(f);
        let blocks: Vec<usize> = (0..self.used.len())
            .filter(|&b| !self.used[b])
            .take(nblocks)
            .collect();
        let free: Vec<usize> = self.free_slots().take(nentries).collect();
        if blocks.len() < nblocks || free.len() < nentries {
            return Err(Error::DiskFull);
        }

        let bs = self.geom.block_size();
        let mut disk = self.disk.clone();
        for (chunk, &b) in content.chunks(bs).zip(&blocks) {
            let mut buf = vec![0xE5; bs];
            buf[..chunk.len()].copy_from_slice(chunk);
            self.geom.write_area(&mut disk, b * bs, &buf)?;
        }

        let ptrs = self.geom.ptrs_per_entry();
        let per_entry = self.geom.exm as usize + 1;
        let mut slots = self.slots.clone();
        for (k, &slot) in free.iter().enumerate() {
            let last = k + 1 == nentries;
            // EX/S2 hold the highest logical extent this entry reaches;
            // RC counts records in that logical extent.
            let (logical, rc) = if !last {
                (k * per_entry + per_entry - 1, EXTENT_RECORDS)
            } else if records == 0 {
                (0, 0)
            } else {
                let l = (records - 1) / EXTENT_RECORDS;
                (l, records - l * EXTENT_RECORDS)
            };
            if logical / 32 > MAX_S2 {
                return Err(Error::TooLarge);
            }
            let mut raw = [0u8; ENTRY_LEN];
            raw[0] = SAVE_USER;
            raw[1..9].copy_from_slice(&name);
            raw[9..12].copy_from_slice(&ext);
            raw[12] = (logical % 32) as u8;
            raw[14] = (logical / 32) as u8;
            raw[15] = rc as u8;
            let own = blocks.iter().skip(k * ptrs).take(ptrs);
            if self.geom.wide_ptrs {
                for (d, &b) in raw[16..].as_chunks_mut::<2>().0.iter_mut().zip(own) {
                    *d = (b as u16).to_le_bytes();
                }
            } else {
                for (d, &b) in raw[16..].iter_mut().zip(own) {
                    *d = b as u8;
                }
            }
            slots[slot] = raw;
        }
        self.commit(disk, &slots)
    }

    /// Marks every extent of the given files deleted.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        if idxs.iter().any(|&i| i >= self.files.len()) {
            return Err(bad("no such file"));
        }
        let mut slots = self.slots.clone();
        for &i in idxs {
            for &s in &self.extents[i] {
                slots[s][0] = DELETED;
            }
        }
        self.commit(self.disk.clone(), &slots)
    }

    /// Renames a file; attribute bits (bit 7) of the name are kept.
    pub fn rename(&mut self, idx: usize, name: [u8; 8], ext: [u8; 3]) -> Result<()> {
        self.writable()?;
        let entry = self.files.get(idx).ok_or_else(|| bad("no such file"))?;
        let (name, ext) = sanitize(&name, &ext);
        if self.exists(entry.user, &name, &ext, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let mut slots = self.slots.clone();
        for &s in &self.extents[idx] {
            let raw = &mut slots[s];
            for (d, &c) in raw[1..12].iter_mut().zip(name.iter().chain(&ext)) {
                *d = (*d & 0x80) | c;
            }
        }
        self.commit(self.disk.clone(), &slots)
    }

    /// Replaces the BASIC header of a file that has a `PLUS3DOS` record.
    pub fn set_header(&mut self, idx: usize, h: Plus3Header) -> Result<()> {
        self.writable()?;
        let entry = self.files.get(idx).ok_or_else(|| bad("no such file"))?;
        if entry.header.is_none() {
            return Err(Error::Format("no +3DOS header".into()));
        }
        let first = *self
            .file_blocks(idx)?
            .first()
            .ok_or_else(|| bad("no data blocks"))?;
        let mut blk = self.geom.read_block(&self.disk, first)?;
        header::patch(&mut blk, &h).ok_or_else(|| bad("short block"))?;
        let mut disk = self.disk.clone();
        let off = first as usize * self.geom.block_size();
        self.geom.write_area(&mut disk, off, &blk[..HEADER_LEN])?;
        let slots = self.slots.clone();
        self.commit(disk, &slots)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.disk.to_bytes()
    }
}
