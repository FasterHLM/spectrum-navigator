//! MDOS writes: blank disks, save, delete, rename, parameters, label.
//! Every change is made on a copy of the image, which is parsed again
//! before it replaces the old one, so a failed call leaves `self` as it was.

use super::dir::{self, DELETED, DIR_FIRST, DIR_SLOTS, ENTRY_LEN, FIRST_DATA, LABEL_AT, LABEL_LEN};
use super::{bad, fat, Mdos, MdosEntry, SECTOR};
use crate::{Error, Result};

/// Largest file: 24-bit length.
pub const MAX_LEN: usize = 0xFF_FFFF;
/// Attributes of a new file: R, W, E, D allowed.
pub const DEFAULT_ATTR: u8 = 0x0F;

/// A file to store on an MDOS disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdosFile {
    /// Up to 10 bytes are used; see [`sanitize_name`].
    pub name: Vec<u8>,
    /// Type letter (`P`, `B`, `N`, `C`, `S`, `Q`, any printable ASCII).
    pub typ: u8,
    pub param1: u16,
    pub param2: u16,
    pub attr: u8,
    pub data: Vec<u8>,
}

/// `s` without trailing zeros and spaces.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

/// Cut to 10 bytes, then trailing zeros/spaces dropped, bad bytes `_`.
fn clean(s: &[u8]) -> [u8; LABEL_LEN] {
    let s = trim(&s[..s.len().min(LABEL_LEN)]);
    let mut out = [0u8; LABEL_LEN];
    for (d, &c) in out.iter_mut().zip(s) {
        *d = if (0x20..=0x7E).contains(&c) && c != b'"' { c } else { b'_' };
    }
    out
}

/// MDOS file name: cut to 10 bytes, trailing zeros and spaces dropped,
/// control, non-ASCII bytes and `"` become `_`, padded with zeros; an
/// empty name becomes `_`.
pub fn sanitize_name(name: &[u8]) -> [u8; 10] {
    let mut n = clean(name);
    if n == [0; 10] {
        n[0] = b'_';
    }
    n
}

fn valid_type(t: u8) -> bool {
    (0x21..=0x7E).contains(&t)
}

fn slot_off(slot: usize) -> usize {
    dir::sector_off(DIR_FIRST) + slot * ENTRY_LEN
}

/// Sectors taken by a file of `len` bytes (an empty file keeps one).
fn sectors_for(len: usize) -> usize {
    len.div_ceil(SECTOR).max(1)
}

/// Drive record at 0x80/0x8C/0xB0: marker (0x81 = the drive that
/// formatted the disk), flags, tracks, sectors, 0, flags, tracks, sectors.
fn drive_record(marker: u8, flags: u8, tracks: u8) -> [u8; 8] {
    [marker, flags, tracks, 9, 0, flags, tracks, 9]
}

/// Format flags: bit 4 double-sided, bit 3 D40, bit 2 set on 80-track disks.
const FLAGS_D80: u8 = 0x14;
const FLAGS_D40: u8 = 0x18;

impl Mdos {
    /// A freshly formatted double-sided disk of 40 (D40) or 80 (D80) tracks
    /// with 9 sectors: boot as MDOS writes it (drive records with this
    /// format in drive A and the other drive type in drive B, the format at
    /// 0xB0, label, two random bytes, `SDOS`), FAT 0xDDD for sectors 0–13
    /// and past the disk, directory and data 0xE5.
    pub fn blank(tracks: u8, label: &[u8]) -> Result<Mdos> {
        // The other drive is recorded with 80 tracks on both samples.
        let (flags, other_flags, other_tracks) = match tracks {
            80 => (FLAGS_D80, FLAGS_D40, 80),
            40 => (FLAGS_D40, FLAGS_D80, 80),
            _ => return Err(bad("tracks must be 40 or 80")),
        };
        let total = tracks as usize * 2 * 9;
        let mut img = vec![DELETED; total * SECTOR];
        img[..DIR_FIRST * SECTOR].fill(0);
        let rec = drive_record(0x81, flags, tracks);
        img[0x80..0x88].copy_from_slice(&rec);
        img[0x8C..0x94].copy_from_slice(&drive_record(0, other_flags, other_tracks));
        img[0xB0..0xB8].copy_from_slice(&rec);
        img[LABEL_AT..LABEL_AT + LABEL_LEN].copy_from_slice(&clean(label));
        img[202..204].copy_from_slice(&random_id());
        img[dir::SIGNATURE_AT..dir::SIGNATURE_AT + 4].copy_from_slice(dir::SIGNATURE);
        for k in 0..fat::FAT_ENTRIES / fat::PER_SECTOR {
            // Spare low nibble at the end of each FAT sector, as MDOS leaves it.
            img[(fat::FAT_FIRST + k) * SECTOR + SECTOR - 1] = 0x0D;
        }
        for n in (0..FIRST_DATA).chain(total..fat::FAT_ENTRIES) {
            fat::set(&mut img, n, fat::RESERVED);
        }
        Mdos::parse(&img)
    }

    /// Sectors a new file may take: FAT says free and no file points to it.
    fn free_sectors(&self) -> impl Iterator<Item = usize> + '_ {
        let claimed = self.claimed(&[]);
        (FIRST_DATA..self.sectors)
            .filter(move |&n| !claimed[n] && fat::get(&self.image, n) == Some(fat::FREE))
    }

    /// Slots a new file may take: never used or deleted (odd slots never).
    fn free_slots(&self) -> impl Iterator<Item = usize> + '_ {
        (0..DIR_SLOTS).filter(|&s| {
            let o = slot_off(s);
            match dir::parse_entry(s, &self.image[o..o + ENTRY_LEN]) {
                None => true,
                Some(e) => e.deleted,
            }
        })
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit.
    pub fn check_room(&self, files: &[&MdosFile]) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        let need: usize = files.iter().map(|f| sectors_for(f.data.len())).sum();
        if need > self.free_sectors().count() {
            return Err(Error::DiskFull);
        }
        if files.len() > self.free_slots().count() {
            return Err(Error::DirFull);
        }
        Ok(())
    }

    /// True if another live file (not `except`) has this type and name,
    /// ignoring case (MDOS finds files by type + name).
    fn clash(&self, typ: u8, name: &[u8; 10], except: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, e)| {
            Some(i) != except
                && !e.deleted
                && !e.odd
                && e.typ.eq_ignore_ascii_case(&typ)
                && trim(&e.name).eq_ignore_ascii_case(trim(name))
        })
    }

    /// The entry `idx` if it may be changed (not deleted, not odd).
    fn live(&self, idx: usize) -> Result<&MdosEntry> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.deleted {
            return Err(bad("file is deleted"));
        }
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        Ok(e)
    }

    /// Replaces `self` with `img` once it parses.
    fn commit(&mut self, img: Vec<u8>) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        *self = Mdos::parse(&img)?;
        Ok(())
    }

    /// Saves `f` as a new file in the first free slot and the lowest free
    /// sectors (as MDOS's FRBLOCK does). `File exists` for the same type and
    /// name (case-insensitive), `TooLarge` past 24 bits, `DiskFull`,
    /// `DirFull`.
    pub fn save(&mut self, f: &MdosFile) -> Result<()> {
        if !valid_type(f.typ) {
            return Err(bad("bad file type"));
        }
        let len = f.data.len();
        if len > MAX_LEN {
            return Err(Error::TooLarge);
        }
        let name = sanitize_name(&f.name);
        if self.clash(f.typ, &name, None) {
            return Err(Error::Format("File exists".into()));
        }
        self.check_room(&[f])?;
        let slot = self.free_slots().next().ok_or(Error::DirFull)?;
        let sectors: Vec<usize> = self.free_sectors().take(sectors_for(len)).collect();
        let mut img = self.image.clone();
        for (i, &s) in sectors.iter().enumerate() {
            let o = dir::sector_off(s);
            let chunk = f.data.get(i * SECTOR..len.min((i + 1) * SECTOR)).unwrap_or(&[]);
            img[o..o + SECTOR].fill(0);
            img[o..o + chunk.len()].copy_from_slice(chunk);
            let link = match sectors.get(i + 1) {
                Some(&n) => n as u16,
                None if len == 0 => fat::EMPTY_FILE,
                None => fat::END + (len % SECTOR) as u16,
            };
            fat::set(&mut img, s, link);
        }
        let mut e = [DELETED; ENTRY_LEN];
        e[0] = f.typ;
        e[1..11].copy_from_slice(&name);
        e[11..13].copy_from_slice(&(len as u16).to_le_bytes());
        e[13..15].copy_from_slice(&f.param1.to_le_bytes());
        e[15..17].copy_from_slice(&f.param2.to_le_bytes());
        e[17..19].copy_from_slice(&(sectors[0] as u16).to_le_bytes());
        e[19] = 0;
        e[20] = f.attr;
        e[21] = (len >> 16) as u8;
        let o = slot_off(slot);
        img[o..o + ENTRY_LEN].copy_from_slice(&e);
        self.commit(img)
    }

    /// Deletes the files: type byte 0xE5 (the rest of the entry stays, as
    /// in MDOS) and their sectors freed. Already deleted entries are
    /// skipped; an odd entry or a bad index refuses the whole call. A chain
    /// is freed up to (not including) the first sector outside the data
    /// area, already visited, marked free/reserved/bad, or claimed by
    /// another live or odd file (cross-linked chains stay intact).
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        for &i in idxs {
            let e = self.entries.get(i).ok_or_else(|| bad("no such file"))?;
            if e.odd {
                return Err(bad("damaged directory entry"));
            }
        }
        let total = self.sectors;
        let claimed = self.claimed(idxs);
        let mut img = self.image.clone();
        for &i in idxs {
            let e = &self.entries[i];
            if e.deleted {
                continue;
            }
            let mut seen = vec![false; total];
            let mut cur = e.first as usize;
            for _ in 0..sectors_for(e.length as usize).min(total) {
                if !(FIRST_DATA..total).contains(&cur) || seen[cur] || claimed[cur] {
                    break;
                }
                seen[cur] = true;
                let v = match fat::get(&img, cur) {
                    None | Some(fat::FREE | fat::RESERVED | fat::BAD) => break,
                    Some(v) => v,
                };
                fat::set(&mut img, cur, fat::FREE);
                if v == fat::EMPTY_FILE || v >= fat::END {
                    break;
                }
                cur = v as usize;
            }
            img[slot_off(e.slot as usize)] = DELETED;
        }
        self.commit(img)
    }

    /// Renames a file (same type); `File exists` if the type + name is taken.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.rename_typed(idx, Some(name), None)
    }

    /// New name and/or type in one step: `None` keeps that part as it is on
    /// disk (the name bytes are not passed through [`sanitize_name`] then).
    /// The clash is checked once, for the new type + name; nothing changing
    /// writes nothing.
    pub fn rename_typed(&mut self, idx: usize, name: Option<&[u8]>, typ: Option<u8>) -> Result<()> {
        let e = self.live(idx)?;
        let new_name = name.map(sanitize_name);
        let new_typ = typ.unwrap_or(e.typ);
        if !valid_type(new_typ) {
            return Err(bad("bad file type"));
        }
        let name_now = new_name.unwrap_or(e.name);
        let name_changed = new_name.is_some_and(|n| trim(&n) != trim(&e.name));
        if !name_changed && new_typ == e.typ {
            return Ok(());
        }
        if self.clash(new_typ, &name_now, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let o = slot_off(e.slot as usize);
        let mut img = self.image.clone();
        img[o] = new_typ;
        if name_changed {
            img[o + 1..o + 11].copy_from_slice(&name_now);
        }
        self.commit(img)
    }

    /// Changes the type letter and the two parameters (start / autostart,
    /// length without variables); length and data stay.
    pub fn set_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        let e = self.live(idx)?;
        if !valid_type(typ) {
            return Err(bad("bad file type"));
        }
        if self.clash(typ, &e.name, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let o = slot_off(e.slot as usize);
        let mut img = self.image.clone();
        img[o] = typ;
        img[o + 13..o + 15].copy_from_slice(&param1.to_le_bytes());
        img[o + 15..o + 17].copy_from_slice(&param2.to_le_bytes());
        self.commit(img)
    }

    /// Disk label: up to 10 bytes, cleaned like a name, zero-padded (may be
    /// empty).
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        let mut img = self.image.clone();
        img[LABEL_AT..LABEL_AT + LABEL_LEN].copy_from_slice(&clean(label));
        self.commit(img)
    }
}

/// The two "random" bytes MDOS writes at format time to tell disks with
/// the same name apart (from the clock; no new dependencies).
fn random_id() -> [u8; 2] {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED);
    let x = t ^ (t >> 17) ^ (t >> 33);
    [x as u8, (x >> 8) as u8]
}
