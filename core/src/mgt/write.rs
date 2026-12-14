//! MGT writes: blank disks, save, delete, rename, parameters. Every change
//! is made on a copy of the image, which is parsed again before it
//! replaces the old one, so a failed call leaves `self` as it was.

use super::dir::{self, known_type, tape_type, ENTRY_LEN, HEADER_LEN, MAP_AT, NAME_LEN, SLOTS, TAIL_AT, TAIL_LEN};
use super::{bad, data_index, index_addr, index_off, slot_off, Mgt, MgtEntry, DATA_PER_SECTOR, IMAGE_LEN};
use crate::{Error, Result};

/// Start address G+DOS records for a BASIC program.
const PROG_START: u16 = 23755;

/// A file to store on an MGT disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MgtFile {
    /// Up to 10 bytes are used; see [`sanitize_name`].
    pub name: Vec<u8>,
    /// Directory type byte as stored (type bits 0–4, flags 6–7).
    pub typ: u8,
    /// Directory bytes 210–255 (file header, snapshot registers, SAM data).
    /// For BASIC, arrays, code and SCREEN$ `save` sets the tape type (211)
    /// from `typ` and the length (212–213) from `data`.
    pub tail: [u8; TAIL_LEN],
    /// Contents as `Mgt::read` gives them (+D tape types without their 9-byte
    /// header), except that a SAM BASIC, array, CODE or SCREEN$ file keeps
    /// its 9-byte SAM header (`Mgt::load`; see [`body`](Self::body)): SAM
    /// files are stored as they are.
    pub data: Vec<u8>,
}

fn put_word(tail: &mut [u8; TAIL_LEN], at: usize, v: u16) {
    tail[at - TAIL_AT..at - TAIL_AT + 2].copy_from_slice(&v.to_le_bytes());
}

impl MgtFile {
    /// CODE file loading at `start` (216–217 0xFFFF and no autorun address,
    /// as G+DOS writes them).
    pub fn code(name: &[u8], start: u16, data: Vec<u8>) -> MgtFile {
        let mut tail = [0u8; TAIL_LEN];
        tail[1] = 3;
        put_word(&mut tail, 212, data.len().min(u16::MAX as usize) as u16);
        put_word(&mut tail, 214, start);
        put_word(&mut tail, 216, 0xFFFF);
        MgtFile { name: name.to_vec(), typ: dir::CODE, tail, data }
    }

    /// BASIC program: autostart `line` (32768 or more for none) and the
    /// length without variables.
    pub fn program(name: &[u8], line: u16, prog_len: u16, data: Vec<u8>) -> MgtFile {
        let mut tail = [0u8; TAIL_LEN];
        put_word(&mut tail, 212, data.len().min(u16::MAX as usize) as u16);
        put_word(&mut tail, 214, PROG_START);
        put_word(&mut tail, 216, prog_len);
        put_word(&mut tail, 218, line);
        MgtFile { name: name.to_vec(), typ: dir::BASIC, tail, data }
    }

    /// From a tape header: type 0 program (param 1 line, param 2 length
    /// without variables), 1 / 2 number / character array (param 1 the
    /// array name word), 3 code (param 1 start). Other types refuse.
    pub fn tape(tape: u8, name: &[u8], param1: u16, param2: u16, data: Vec<u8>) -> Result<MgtFile> {
        match tape {
            0 => Ok(MgtFile::program(name, param1, param2, data)),
            1 | 2 => {
                let mut tail = [0u8; TAIL_LEN];
                tail[1] = tape;
                put_word(&mut tail, 212, data.len().min(u16::MAX as usize) as u16);
                put_word(&mut tail, 216, param1);
                Ok(MgtFile { name: name.to_vec(), typ: tape + 1, tail, data })
            }
            3 => Ok(MgtFile::code(name, param1, data)),
            _ => Err(bad("bad tape type")),
        }
    }

    /// Tape type for BASIC, arrays, code and SCREEN$.
    pub fn tape_type(&self) -> Option<u8> {
        tape_type(self.typ)
    }

    /// The data without the 9-byte SAM header of a SAM BASIC, array, CODE
    /// or SCREEN$ file whose length (bytes 239–241) matches it: what
    /// `Mgt::read` gives and the PC gets. Other files: all of `data`.
    pub fn body(&self) -> &[u8] {
        match dir::sam_len(self.typ, &self.tail) {
            Some(l) if l as usize + HEADER_LEN == self.data.len() => &self.data[HEADER_LEN..],
            _ => &self.data,
        }
    }

    /// A SAM BASIC program: its data without the 9-byte SAM header (also
    /// when the length in the directory is wrong but the header is there)
    /// and its autostart line (bytes 243–244; none when 242, the SAMDOS
    /// execution page, is 0xFF or the line is 0xFFFF — SAM Technical Manual,
    /// directory entry; samfile `SAMBASICStartLine`).
    pub fn sam_basic(&self) -> Option<(&[u8], Option<u16>)> {
        if dir::base_type(self.typ) != dir::SAM_BASIC {
            return None;
        }
        let t = |at: usize| self.tail[at - TAIL_AT];
        let line = Some(u16::from_le_bytes([t(243), t(244)])).filter(|&l| t(242) != 0xFF && l != 0xFFFF);
        let body = self.body();
        let body = match body.len() == self.data.len() && self.data.first() == Some(&dir::SAM_BASIC) {
            true => self.data.get(HEADER_LEN..).unwrap_or_default(),
            false => body,
        };
        Some((body, line))
    }

    /// As `MgtEntry::param1`.
    pub fn param1(&self) -> u16 {
        dir::params(self.typ, &self.tail).0
    }

    /// As `MgtEntry::param2`.
    pub fn param2(&self) -> u16 {
        dir::params(self.typ, &self.tail).1
    }
}

/// `s` without trailing zeros and spaces.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

/// File name: cut to 10 bytes, trailing zeros and spaces dropped, control,
/// non-ASCII bytes and `"` become `_`, padded with spaces; an empty name
/// becomes `_`.
pub fn sanitize_name(name: &[u8]) -> [u8; NAME_LEN] {
    let s = trim(&name[..name.len().min(NAME_LEN)]);
    let mut out = [b' '; NAME_LEN];
    for (d, &c) in out.iter_mut().zip(s) {
        *d = if (0x20..=0x7E).contains(&c) && c != b'"' { c } else { b'_' };
    }
    if s.is_empty() {
        out[0] = b'_';
    }
    out
}

/// Bytes a file takes in its chain (with the header for tape types).
fn stored_len(f: &MgtFile) -> usize {
    f.data.len() + if dir::has_header(f.typ) { HEADER_LEN } else { 0 }
}

fn sectors_for(len: usize) -> usize {
    len.div_ceil(DATA_PER_SECTOR).max(1)
}

impl Mgt {
    /// A freshly formatted disk: all zero (empty directory, empty data
    /// sectors, as on the sample).
    pub fn blank() -> Mgt {
        Mgt { image: vec![0; IMAGE_LEN], entries: Vec::new(), extra_dir_tracks: 0, holder: super::sam::Holder::Plain }
    }

    fn writable(&self) -> Result<()> {
        if self.holder.read_only() {
            return Err(bad("Extended DSK without the whole 80x2x10x512 layout: read-only"));
        }
        if self.read_only() {
            return Err(bad("extended directory: read-only"));
        }
        Ok(())
    }

    /// Data sectors a new file may take, lowest first.
    fn free_sectors(&self) -> Vec<usize> {
        let claimed = self.claimed(&[]);
        (0..claimed.len()).filter(|&i| !claimed[i]).collect()
    }

    fn free_slots(&self) -> impl Iterator<Item = usize> + '_ {
        (0..SLOTS).filter(|&s| self.image[slot_off(s)] == 0)
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit.
    pub fn check_room(&self, files: &[&MgtFile]) -> Result<()> {
        let need: usize = files.iter().map(|f| sectors_for(stored_len(f))).sum();
        if need > self.free_sectors().len() {
            return Err(Error::DiskFull);
        }
        if files.len() > self.free_slots().count() {
            return Err(Error::DirFull);
        }
        Ok(())
    }

    /// True if another used entry (not `except`) has this name, ignoring
    /// case and padding (G+DOS finds files by name alone).
    fn clash(&self, name: &[u8], except: Option<usize>) -> bool {
        self.entries
            .iter()
            .enumerate()
            .any(|(i, e)| Some(i) != except && trim(&e.name).eq_ignore_ascii_case(trim(name)))
    }

    /// Entry `idx` if it may be changed (not odd, disk not read-only).
    fn live(&self, idx: usize) -> Result<&MgtEntry> {
        self.writable()?;
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        Ok(e)
    }

    /// Takes `img` as the new image; the file it is saved in stays the same.
    fn commit(&mut self, img: Vec<u8>) -> Result<()> {
        let mut m = Mgt::parse(&img)?;
        m.holder = std::mem::take(&mut self.holder);
        *self = m;
        Ok(())
    }

    /// Saves `f` in the first free slot and the lowest free data sectors
    /// (side 0 from track 4, then side 1). `File exists` for a used name,
    /// `TooLarge` for a tape-type file past 65535 bytes, `DiskFull`,
    /// `DirFull`; a type no DOS writes refuses.
    pub fn save(&mut self, f: &MgtFile) -> Result<()> {
        self.writable()?;
        if !known_type(f.typ) {
            return Err(bad("bad file type"));
        }
        let mut tail = f.tail;
        let mut stored = Vec::with_capacity(stored_len(f));
        if let Some(t) = f.tape_type() {
            let len = u16::try_from(f.data.len()).map_err(|_| Error::TooLarge)?;
            tail[1] = t;
            put_word(&mut tail, 212, len);
            stored.extend_from_slice(&tail[1..1 + HEADER_LEN]);
        }
        stored.extend_from_slice(&f.data);
        let name = sanitize_name(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        self.check_room(&[f])?;
        let slot = self.free_slots().next().ok_or(Error::DirFull)?;
        let n = sectors_for(stored.len());
        let sectors: Vec<usize> = self.free_sectors().into_iter().take(n).collect();
        let mut img = self.image.clone();
        let mut e = [0u8; ENTRY_LEN];
        e[0] = f.typ;
        e[1..11].copy_from_slice(&name);
        e[11..13].copy_from_slice(&(n as u16).to_be_bytes());
        (e[13], e[14]) = index_addr(sectors[0]);
        for (k, &i) in sectors.iter().enumerate() {
            e[MAP_AT + i / 8] |= 1 << (i % 8);
            let o = index_off(i);
            let chunk = stored.get(k * DATA_PER_SECTOR..stored.len().min((k + 1) * DATA_PER_SECTOR)).unwrap_or(&[]);
            img[o..o + 512].fill(0);
            img[o..o + chunk.len()].copy_from_slice(chunk);
            (img[o + 510], img[o + 511]) = sectors.get(k + 1).map_or((0, 0), |&j| index_addr(j));
        }
        e[TAIL_AT..].copy_from_slice(&tail);
        let o = slot_off(slot);
        img[o..o + ENTRY_LEN].copy_from_slice(&e);
        self.commit(img)
    }

    /// Erases the files: type byte 0, as G+DOS does; their sectors are
    /// free once no other entry's map or chain claims them (cross-linked
    /// sectors stay with the other file). An odd entry or a bad index
    /// refuses the whole call.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        for &i in idxs {
            self.live(i)?;
        }
        let mut img = self.image.clone();
        for &i in idxs {
            img[slot_off(self.entries[i].slot as usize)] = 0;
        }
        self.commit(img)
    }

    /// New name (see [`sanitize_name`]); `File exists` if another file has
    /// it. The same bytes write nothing.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let e = self.live(idx)?;
        let name = sanitize_name(name);
        if name == e.name {
            return Ok(());
        }
        if self.clash(&name, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let o = slot_off(e.slot as usize);
        let mut img = self.image.clone();
        img[o + 1..o + 11].copy_from_slice(&name);
        self.commit(img)
    }

    /// New type (BASIC, number / character array, code, SCREEN$; the flags
    /// stay) and tape parameters for a file of one of those types: BASIC
    /// param 1 = autostart line (218–219), param 2 = length without
    /// variables (216–217); arrays param 1 = array name word (216–217);
    /// code and SCREEN$ param 1 = start (214–215). Unused parameters are
    /// ignored. The header copy in the first sector changes too; length
    /// and data stay.
    pub fn set_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        let e = self.live(idx)?;
        let (Some(_), Some(t)) = (tape_type(e.typ), tape_type(typ)) else {
            return Err(bad("no parameters for this file type"));
        };
        if typ != dir::base_type(typ) {
            return Err(bad("bad file type"));
        }
        let first = data_index(e.first_track, e.first_sector).ok_or_else(|| bad("first sector outside the data area"))?;
        let mut tail = e.tail;
        // A new tape type: the start and both parameters as a new file of that type
        // has them, so no word of the old type is left (an old autostart line would
        // read as an autorun address of a CODE file).
        if tail[1] != t {
            tail[214 - TAIL_AT..220 - TAIL_AT].fill(0);
            match t {
                0 => put_word(&mut tail, 214, PROG_START),
                3 => put_word(&mut tail, 216, 0xFFFF),
                _ => {}
            }
        }
        tail[1] = t;
        match t {
            0 => {
                put_word(&mut tail, 218, param1);
                put_word(&mut tail, 216, param2);
            }
            1 | 2 => put_word(&mut tail, 216, param1),
            _ => put_word(&mut tail, 214, param1),
        }
        let o = slot_off(e.slot as usize);
        let mut img = self.image.clone();
        img[o] = (e.raw_type & 0xE0) | typ;
        img[o + TAIL_AT..o + ENTRY_LEN].copy_from_slice(&tail);
        let d = index_off(first);
        img[d..d + HEADER_LEN].copy_from_slice(&tail[1..1 + HEADER_LEN]);
        self.commit(img)
    }
}
