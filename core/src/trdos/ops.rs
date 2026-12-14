//! TR-DOS write operations. Everything mutates the in-memory disk together
//! with `info` and `dir`; persisting the image is the caller's job.

use super::{DirEntry, TrDos};
use crate::disk::{SectorDisk, TrdDisk};
use crate::{Error, Result, ZxFile};

const MAX_FILES: usize = 128;
/// Tracks 0..=255 are addressable with the u8 track number.
const MAX_POS: usize = 256 * 16;

/// Linear sector position -> (track, sector).
fn ts(pos: usize) -> Result<(u8, u8)> {
    if pos >= MAX_POS {
        return Err(Error::Format("sector position beyond track 255".into()));
    }
    Ok(((pos / 16) as u8, (pos % 16) as u8))
}

fn entry_pos(e: &DirEntry) -> usize {
    e.first_track as usize * 16 + e.first_sector as usize
}

/// Deleted (1) or never used (0), as SN's `trdMove` treats them.
fn is_dead(e: &DirEntry) -> bool {
    e.name[0] <= 1
}

fn bad_index(idx: usize) -> Error {
    Error::Format(format!("no catalog entry {idx}"))
}

/// A blank, formatted TRD image (`trdMakeImage`). `tracks` must be 40 or 80,
/// otherwise `Error::Format`; only 40 gets the 0x17 disk type.
pub fn new_trd(tracks: u8, label: &[u8]) -> Result<TrdDisk> {
    if tracks != 40 && tracks != 80 {
        return Err(Error::Format(format!("unsupported track count {tracks}")));
    }
    let mut d = vec![0u8; tracks as usize * 8192];
    let free = (tracks as u16 * 2 - 1) * 16;
    d[0x8E1] = 0;
    d[0x8E2] = 1;
    d[0x8E3] = if tracks == 40 { 0x17 } else { 0x16 };
    d[0x8E4] = 0;
    d[0x8E5..0x8E7].copy_from_slice(&free.to_le_bytes());
    d[0x8E7] = 0x10;
    d[0x8F4] = 0;
    // 11 bytes: the 8 TR-DOS shows and the 3 unused ones after them.
    let mut name = [b' '; 11];
    let k = label.len().min(11);
    name[..k].copy_from_slice(&label[..k]);
    d[0x8F5..0x900].copy_from_slice(&name);
    TrdDisk::from_bytes(d)
}

impl<D: SectorDisk> TrDos<D> {
    fn free_pos(&self) -> usize {
        self.info.first_free_track as usize * 16 + self.info.first_free_sector as usize
    }

    fn set_free_pos(&mut self, pos: usize) -> Result<()> {
        let (t, s) = ts(pos)?;
        self.info.first_free_track = t;
        self.info.first_free_sector = s;
        Ok(())
    }

    /// Writes `info` into sector 9 of track 0, keeping its other bytes.
    fn flush_info(&mut self) -> Result<()> {
        let mut s = self.disk.read(0, 8)?;
        self.info.write_to(&mut s);
        self.disk.write(0, 8, &s)
    }

    /// Writes catalog entry `i` (0-based) from `dir`.
    fn flush_entry(&mut self, i: usize) -> Result<()> {
        let sec = (i / 16) as u8;
        let mut s = self.disk.read(0, sec)?;
        let o = (i % 16) * 16;
        s[o..o + 16].copy_from_slice(&self.dir[i].to_bytes());
        self.disk.write(0, sec, &s)
    }

    fn read_run(&self, pos: usize, sectors: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(sectors * 256);
        for p in pos..pos + sectors {
            let (t, s) = ts(p)?;
            out.extend_from_slice(&self.disk.read(t, s)?);
        }
        Ok(out)
    }

    fn write_run(&mut self, pos: usize, data: &[u8]) -> Result<()> {
        for (i, chunk) in data.chunks(256).enumerate() {
            let (t, s) = ts(pos + i)?;
            let mut buf = [0u8; 256];
            buf[..chunk.len()].copy_from_slice(chunk);
            self.disk.write(t, s, &buf)?;
        }
        Ok(())
    }

    fn entry_mut(&mut self, idx: usize) -> Result<&mut DirEntry> {
        self.dir.get_mut(idx).ok_or_else(|| bad_index(idx))
    }

    /// File body: `sectors * 256` bytes from the entry's first sector.
    pub fn load(&self, idx: usize) -> Result<ZxFile> {
        let e = *self.dir.get(idx).ok_or_else(|| bad_index(idx))?;
        Ok(ZxFile {
            name: e.name.to_vec(),
            typ: e.typ,
            start: e.start,
            length: e.length,
            sectors: e.sectors,
            line: None,
            body: self.read_run(entry_pos(&e), e.sectors as usize)?,
        })
    }

    /// Appends a file at the first free sector (`trdSave`). Nothing is
    /// touched when the catalog or the disk is full.
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        let n = f.sectors as usize;
        if self.dir.len() >= MAX_FILES || self.info.files as usize >= MAX_FILES {
            return Err(Error::DirFull);
        }
        if (self.info.free as usize) < n {
            return Err(Error::DiskFull);
        }
        if f.body.len() < n * 256 {
            return Err(Error::Format("file body shorter than its sector count".into()));
        }
        let pos = self.free_pos();
        let end = pos + n;
        // Both the file's start and the next free position must be
        // representable as (track, sector).
        let (track, sector) = ts(pos)?;
        ts(end)?;
        let entry = DirEntry {
            name: f.name8(),
            typ: f.typ,
            start: f.start,
            length: f.length,
            sectors: f.sectors,
            first_sector: sector,
            first_track: track,
        };

        self.write_run(pos, &f.body[..n * 256])?;
        self.dir.push(entry);
        self.info.files = self.dir.len() as u8;
        self.info.free -= f.sectors as u16;
        self.set_free_pos(end)?;
        self.flush_entry(self.dir.len() - 1)?;
        self.flush_info()
    }

    /// Marks entries deleted (`trdDel`); `compact` follows with `auto_move`.
    pub fn delete(&mut self, idxs: &[usize], auto_move: bool) -> Result<()> {
        if let Some(&bad) = idxs.iter().find(|&&i| i >= self.dir.len()) {
            return Err(bad_index(bad));
        }
        for &i in idxs {
            if is_dead(&self.dir[i]) {
                continue;
            }
            self.dir[i].name[0] = 1;
            self.info.deleted = self.info.deleted.saturating_add(1);
            self.flush_entry(i)?;
        }
        self.flush_info()?;
        if auto_move {
            self.compact()?;
        }
        Ok(())
    }

    /// Drops deleted entries and slides the data together (`trdMove`).
    pub fn compact(&mut self) -> Result<()> {
        if self.info.deleted == 0 && !self.dir.iter().any(is_dead) {
            return Ok(());
        }
        let old_len = self.dir.len();
        let total: usize = self.dir.iter().map(|e| e.sectors as usize).sum::<usize>()
            + self.info.free as usize;
        let live_sectors: usize = self
            .dir
            .iter()
            .filter(|e| !is_dead(e))
            .map(|e| e.sectors as usize)
            .sum();

        let first_dead = self.dir.iter().position(is_dead).unwrap_or(old_len);
        let mut pos = match self.dir.get(first_dead) {
            Some(e) => entry_pos(e),
            None => self.free_pos(),
        };
        // Validate the whole plan first so a bad catalog changes nothing.
        let disk_sectors = self.disk.tracks() as usize * 16;
        if first_dead < old_len && pos < 16 {
            return Err(Error::Format("catalog out of order".into()));
        }
        let mut dest = pos;
        for e in self.dir[first_dead..].iter().filter(|e| !is_dead(e)) {
            let src = entry_pos(e);
            if dest < 16 || dest > src || src + e.sectors as usize > disk_sectors {
                return Err(Error::Format("catalog out of order".into()));
            }
            dest += e.sectors as usize;
        }
        let mut live: Vec<DirEntry> = self.dir[..first_dead].to_vec();
        for e in self.dir[first_dead..].iter().filter(|e| !is_dead(e)) {
            let src = entry_pos(e);
            if src != pos {
                for k in 0..e.sectors as usize {
                    let (st, ss) = ts(src + k)?;
                    let (dt, ds) = ts(pos + k)?;
                    let data = self.disk.read(st, ss)?;
                    self.disk.write(dt, ds, &data)?;
                }
            }
            let (t, s) = ts(pos)?;
            let mut n = *e;
            n.first_track = t;
            n.first_sector = s;
            live.push(n);
            pos += e.sectors as usize;
        }

        self.dir = live;
        for i in 0..self.dir.len() {
            self.flush_entry(i)?;
        }
        for i in self.dir.len()..MAX_FILES {
            let sec = (i / 16) as u8;
            let mut s = self.disk.read(0, sec)?;
            if s[(i % 16) * 16] != 0 {
                s[(i % 16) * 16] = 0;
                self.disk.write(0, sec, &s)?;
            }
        }
        self.info.files = self.dir.len() as u8;
        self.info.deleted = 0;
        self.info.free = (total - live_sectors).min(u16::MAX as usize) as u16;
        self.set_free_pos(pos)?;
        self.flush_info()
    }

    /// Changes name and type of an entry (`trdRename`).
    pub fn rename(&mut self, idx: usize, name: [u8; 8], typ: u8) -> Result<()> {
        let e = self.entry_mut(idx)?;
        let was_dead = is_dead(e);
        e.name = name;
        e.typ = typ;
        let now_dead = is_dead(e);
        if was_dead && !now_dead {
            self.info.deleted = self.info.deleted.saturating_sub(1);
            self.flush_info()?;
        }
        self.flush_entry(idx)
    }

    pub fn set_label(&mut self, label: [u8; 11]) -> Result<()> {
        self.info.label = label;
        self.flush_info()
    }

    /// Rewrites catalog fields of an entry (`zxEditParam`). Data never moves:
    /// the first sector/track of the existing entry are kept. `line` (BASIC
    /// only) is stored as `0x80 0xAA lo hi` right after the whole length of
    /// the file's data (program and variables: `start`, or `length` in an old
    /// zxsn file, see `zxfile::basic_lengths`); it is skipped (the rest is
    /// still stored) when it does not fit in the sectors the file really owns.
    pub fn edit_params(&mut self, idx: usize, e: DirEntry, line: Option<u16>) -> Result<()> {
        let old = *self.dir.get(idx).ok_or_else(|| bad_index(idx))?;
        let mut new = e;
        new.first_sector = old.first_sector;
        new.first_track = old.first_track;

        let tail = match line {
            Some(l) if new.typ == b'B' => {
                // After the whole length: `start`, or `length` in a file
                // written by zxsn 2.0 and older (`basic_lengths`).
                let owned = old.sectors.min(new.sectors) as usize * 256;
                let body = self.read_run(entry_pos(&old), owned / 256).unwrap_or_default();
                let off = crate::zxfile::basic_lengths(new.start, new.length, &body).0;
                (off + 4 <= owned).then_some((off, l))
            }
            _ => None,
        };
        if let Some((off, l)) = tail {
            let first = entry_pos(&old) + off / 256;
            let last = entry_pos(&old) + (off + 3) / 256;
            let mut buf = self.read_run(first, last - first + 1)?;
            let o = off % 256;
            buf[o..o + 4].copy_from_slice(&[0x80, 0xAA, l as u8, (l >> 8) as u8]);
            self.write_run(first, &buf)?;
        }
        self.dir[idx] = new;
        self.flush_entry(idx)
    }

    /// `compact`, then zero everything unused (Alt+C): free sectors, unused
    /// catalog entries, 0x800..=0x8E0 and sectors 9..15 of track 0.
    pub fn clean(&mut self) -> Result<()> {
        self.compact()?;
        let zero = [0u8; 256];

        let start = self.free_pos();
        let end = (start + self.info.free as usize).min(MAX_POS);
        for p in start..end {
            let (t, s) = ts(p)?;
            // Skipping zero sectors keeps short (packed) images from growing.
            if self.disk.read(t, s)? != zero {
                self.disk.write(t, s, &zero)?;
            }
        }

        let used = self.dir.len();
        for sec in 0..8usize {
            let first = sec * 16;
            if first + 16 <= used {
                continue;
            }
            let mut s = self.disk.read(0, sec as u8)?;
            let from = used.saturating_sub(first) * 16;
            s[from..].fill(0);
            self.disk.write(0, sec as u8, &s)?;
        }

        let mut s8 = self.disk.read(0, 8)?;
        s8[..=0xE0].fill(0);
        self.disk.write(0, 8, &s8)?;
        for sec in 9..16u8 {
            self.disk.write(0, sec, &zero)?;
        }
        Ok(())
    }

    /// Image size in bytes up to the first free sector (Alt+P).
    pub fn pack_len(&self) -> usize {
        self.free_pos() * 256
    }
}

impl TrDos<TrdDisk> {
    /// `compact`, then cut the image after the first free sector (Alt+P).
    /// Returns the new image length.
    pub fn pack(&mut self) -> Result<usize> {
        self.compact()?;
        Ok(self.disk.truncate(self.pack_len()))
    }
}
