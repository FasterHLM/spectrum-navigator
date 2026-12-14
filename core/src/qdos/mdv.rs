//! Sinclair QL Microdrive cartridges in the QLay `.mdv` form (also MAME,
//! sQLux, Q-emuLator): 255 records of 686 bytes, one per sector, in tape
//! order. A record (MAME `microdrv.cpp` offsets):
//!
//! - 0: sector preamble, 10 × 00 and FF FF (no FF FF: an unformatted record);
//! - 12: header flag FF, 13 sector number, 14 cartridge name (10, space
//!   padded), 24 random word, 26 header checksum;
//! - 28: block preamble, 10 × 00 and FF FF; 40 file number, 41 block number,
//!   42 block header checksum;
//! - 44: data preamble, 6 × 00 and FF FF; 52 the 512 data bytes, 564 their
//!   checksum; 566 filler to 686.
//!
//! Checksums are 0x0F0F plus the byte sum, little-endian (every block and
//! data checksum of the user's 19 cartridges; header checksums of some
//! were made for another sector number, so they are not checked).
//!
//! Sector 0 is the map (file 0x80 block 0 in its block header, 0xF8 in the
//! map): 2 bytes per sector, file and block — 0xF8 the map, 0xFD free,
//! 0xFE/0xFF bad or missing; the last pair (255) keeps the last sector
//! given out in its low byte. The directory is file 0: a 64-byte header
//! whose first long is the directory length, then entry `n` for file `n`,
//! the same 64-byte entries as on a QL floppy. A file is its blocks in
//! block order; its first 64 bytes are its header. QDOS deletes a file by
//! zeroing the entry's length and name length and freeing the map; block
//! headers of freed sectors keep their old file numbers, so the map, not
//! the block headers, says where a file is (every block is checked against
//! it).

use super::write::{entry_bytes, sanitize_label, sanitize_name, trim};
use super::{be16, be32, QdosEntry, QdosFile, ENTRY_LEN, HEADER_LEN, LABEL_LEN, NAME_LEN, TYPE_DIR};
use crate::{Error, Result};

/// Bytes per record.
pub const REC_LEN: usize = 686;
/// Records in an image.
pub const SECTORS: usize = 255;
/// 174930 bytes.
pub const MDV_LEN: usize = SECTORS * REC_LEN;
/// Data bytes per sector.
pub const BLOCK: usize = 512;

const NAME_AT: usize = 14;
const HDR: usize = 12;
const HDR_CSUM: usize = 26;
const FNO: usize = 40;
const BLK_CSUM: usize = 42;
const DATA: usize = 52;
const DATA_CSUM: usize = 564;

const MAP_FILE: u8 = 0xF8;
/// The map's file number in its block header.
const MAP_BLOCK_FILE: u8 = 0x80;
const FREE: u8 = 0xFD;
/// File numbers from here up are not files.
const FIRST_SPECIAL: u8 = 0xF8;
/// New files get numbers below this (0x80 marks the map's block).
const NEW_FILE_LIMIT: usize = 0x80;

fn bad(msg: &str) -> Error {
    Error::Format(format!("Microdrive: {msg}"))
}

/// 0x0F0F plus the sum of `b`, modulo 65536.
pub fn checksum(b: &[u8]) -> u16 {
    b.iter().fold(0x0F0Fu16, |s, &x| s.wrapping_add(x as u16))
}

fn csum_ok(r: &[u8], from: usize, to: usize) -> bool {
    checksum(&r[from..to]).to_le_bytes() == r[to..to + 2]
}

fn set_csum(r: &mut [u8], from: usize, to: usize) {
    let c = checksum(&r[from..to]);
    r[to..to + 2].copy_from_slice(&c.to_le_bytes());
}

fn preamble(r: &[u8], at: usize, zeros: usize) -> bool {
    r[at..at + zeros].iter().all(|&b| b == 0) && r[at + zeros] == 0xFF && r[at + zeros + 1] == 0xFF
}

/// A record with a sector header (FF FF after the preamble).
fn formatted(r: &[u8]) -> bool {
    r[10] == 0xFF && r[11] == 0xFF
}

/// A QLay cartridge image: exactly 174930 bytes and at least one record with
/// its sector and block preambles. `parse` checks the rest, so a damaged
/// cartridge is still taken for one and reports why.
pub fn is_mdv(bytes: &[u8]) -> bool {
    bytes.len() == MDV_LEN && is_mdv_head(bytes)
}

/// The first record looks like a cartridge's (for a file's head only).
pub fn is_mdv_head(head: &[u8]) -> bool {
    head.len() >= DATA && preamble(head, 0, 10) && preamble(head, 28, 10)
        || head.as_chunks::<REC_LEN>().0.iter().any(|r| preamble(r, 0, 10) && preamble(r, 28, 10))
}

/// A Microdrive cartridge held in memory.
#[derive(Debug, Clone)]
pub struct Mdv {
    image: Vec<u8>,
    /// Record of each sector number (0–254).
    rec: Vec<Option<usize>>,
    /// (file, block) per sector.
    map: Vec<(u8, u8)>,
    /// The map's 256th pair.
    last: (u8, u8),
    /// Directory sectors by block.
    dir: Vec<u8>,
    /// Directory length (its header included).
    eod: usize,
    entries: Vec<QdosEntry>,
}

impl Mdv {
    /// Reads the records, the map (sector 0) and the directory. Refuses a
    /// wrong size, a sector number twice or past 254, a map sector that is
    /// missing or fails its checksums, a directory with missing or doubled
    /// blocks, a damaged directory sector, a bad directory length. Files
    /// are checked only by `read`, so one broken file does not hide others.
    pub fn parse(bytes: &[u8]) -> Result<Mdv> {
        if bytes.len() != MDV_LEN {
            return Err(bad("not a cartridge image (174930 bytes)"));
        }
        let mut rec = vec![None; SECTORS];
        for (r, x) in bytes.as_chunks::<REC_LEN>().0.iter().enumerate() {
            if !formatted(x) {
                continue;
            }
            let s = x[13] as usize;
            if s >= SECTORS {
                return Err(bad("bad sector number"));
            }
            if rec[s].replace(r).is_some() {
                return Err(bad("a sector number twice"));
            }
        }
        let mut m = Mdv { image: bytes.to_vec(), rec, map: Vec::new(), last: (0, 0), dir: Vec::new(), eod: 0, entries: Vec::new() };
        let md = m.block(0, MAP_BLOCK_FILE, 0).map_err(|_| bad("map sector missing or damaged"))?.to_vec();
        m.map = (0..SECTORS).map(|s| (md[2 * s], md[2 * s + 1])).collect();
        m.last = (md[510], md[511]);
        if m.map[0] != (MAP_FILE, 0) {
            return Err(bad("map sector not marked in the map"));
        }
        let mut dir: Vec<(u8, u8)> =
            m.map.iter().enumerate().filter(|(_, &(f, _))| f == 0).map(|(s, &(_, b))| (b, s as u8)).collect();
        dir.sort_unstable();
        if dir.is_empty() || dir.iter().enumerate().any(|(i, &(b, _))| b as usize != i) {
            return Err(bad("directory blocks missing or doubled"));
        }
        m.dir = dir.into_iter().map(|(_, s)| s).collect();
        let mut d = Vec::with_capacity(m.dir.len() * BLOCK);
        for (b, &s) in m.dir.iter().enumerate() {
            d.extend_from_slice(m.block(s, 0, b as u8).map_err(|_| bad("directory sector damaged"))?);
        }
        let eod = be32(&d, 0) as usize;
        if eod < ENTRY_LEN || !eod.is_multiple_of(ENTRY_LEN) || eod > d.len() {
            return Err(bad("bad directory length"));
        }
        if eod / ENTRY_LEN > FIRST_SPECIAL as usize {
            return Err(bad("directory too long"));
        }
        m.eod = eod;
        let disk_bytes = SECTORS * BLOCK;
        m.entries = (1..eod / ENTRY_LEN)
            .filter_map(|n| QdosEntry::parse(n as u16, &d[n * ENTRY_LEN..(n + 1) * ENTRY_LEN], disk_bytes))
            .collect();
        Ok(m)
    }

    fn record(&self, s: u8) -> Option<&[u8]> {
        let r = (*self.rec.get(s as usize)?)?;
        Some(&self.image[r * REC_LEN..(r + 1) * REC_LEN])
    }

    /// The data of sector `s`, which must hold block `bno` of file `fno`
    /// with both checksums right.
    fn block(&self, s: u8, fno: u8, bno: u8) -> Result<&[u8]> {
        let r = self.record(s).ok_or_else(|| bad(&format!("sector {s} missing")))?;
        if !preamble(r, 28, 10) || !csum_ok(r, FNO, BLK_CSUM) {
            return Err(bad(&format!("sector {s}: bad block header")));
        }
        if (r[FNO], r[FNO + 1]) != (fno, bno) {
            return Err(bad(&format!("sector {s}: block header does not match the map")));
        }
        if !csum_ok(r, DATA, DATA_CSUM) {
            return Err(bad(&format!("sector {s}: data checksum error")));
        }
        Ok(&r[DATA..DATA + BLOCK])
    }

    /// Used entries, in file-number order.
    pub fn entries(&self) -> Vec<QdosEntry> {
        self.entries.clone()
    }

    fn entry(&self, idx: usize) -> Result<&QdosEntry> {
        self.entries.get(idx).ok_or_else(|| bad("no such file"))
    }

    /// Cartridge name of sector 0, trailing spaces dropped.
    pub fn label(&self) -> Vec<u8> {
        self.record(0).map_or_else(Vec::new, |r| trim(&r[NAME_AT..NAME_AT + LABEL_LEN]).to_vec())
    }

    /// True when a level-2 directory is listed (never on a real cartridge):
    /// nothing is written then, as on a floppy.
    pub fn read_only(&self) -> bool {
        self.entries.iter().any(|e| e.typ == TYPE_DIR)
    }

    /// Sectors of file `n` by block, `need` blocks, each once.
    fn file_sectors(&self, n: u16, need: usize) -> Result<Vec<u8>> {
        if n == 0 || n >= FIRST_SPECIAL as u16 {
            return Err(bad("file number of a special owner"));
        }
        let mut out = vec![None; need];
        for (s, &(f, b)) in self.map.iter().enumerate() {
            if f as u16 == n && (b as usize) < need && out[b as usize].replace(s as u8).is_some() {
                return Err(bad("a block of the file is in the map twice"));
            }
        }
        out.into_iter().collect::<Option<Vec<u8>>>().ok_or_else(|| bad("file longer than its sectors"))
    }

    fn stored(&self, e: &QdosEntry) -> Result<Vec<u8>> {
        let len = e.length as usize + HEADER_LEN;
        let need = len.div_ceil(BLOCK);
        let mut out = Vec::with_capacity(need * BLOCK);
        for (b, s) in self.file_sectors(e.file, need)?.into_iter().enumerate() {
            out.extend_from_slice(self.block(s, e.file as u8, b as u8)?);
        }
        out.truncate(len);
        Ok(out)
    }

    /// Data of entry `idx` without the 64-byte header. Errors on an odd
    /// entry, a block missing or doubled in the map, a missing sector, a
    /// block header that is not the map's, a checksum.
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        let mut d = self.stored(e)?;
        d.drain(..HEADER_LEN);
        Ok(d)
    }

    /// Entry `idx` as a file to save elsewhere.
    pub fn load(&self, idx: usize) -> Result<QdosFile> {
        let data = self.read(idx)?;
        let e = self.entry(idx)?;
        Ok(QdosFile {
            name: e.name.clone(),
            access: e.access,
            typ: e.typ,
            data_space: e.data_space,
            extra: e.extra,
            update: e.update,
            version: e.version,
            backup: e.backup,
            data,
        })
    }

    /// Free sectors that exist, lowest first.
    fn free_sectors(&self) -> Vec<u8> {
        (1..SECTORS as u8).filter(|&s| self.map[s as usize].0 == FREE && self.record(s).is_some()).collect()
    }

    /// Sectors on the cartridge (formatted records).
    pub fn sectors(&self) -> usize {
        self.rec.iter().filter(|r| r.is_some()).count()
    }

    /// Free sectors × 512.
    pub fn free_bytes(&self) -> u64 {
        (self.free_sectors().len() * BLOCK) as u64
    }

    /// The whole image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.image.clone()
    }

    /// A freshly formatted cartridge as QLay holds one: sectors 0–254 in
    /// record order, the map in sector 0, the directory (its header only)
    /// in sector 1, the rest free (block header FD 00, zero data); filler
    /// 0x5A; the random word from the clock.
    pub fn blank(label: &[u8]) -> Mdv {
        let name = sanitize_label(label);
        let rand = (super::write::ql_now() as u16 | 1).to_be_bytes();
        let mut b = vec![0u8; MDV_LEN];
        for (s, r) in b.as_chunks_mut::<REC_LEN>().0.iter_mut().enumerate() {
            r[10..13].fill(0xFF);
            r[13] = s as u8;
            r[NAME_AT..NAME_AT + LABEL_LEN].copy_from_slice(&name);
            r[24..26].copy_from_slice(&rand);
            set_csum(r, HDR, HDR_CSUM);
            r[38] = 0xFF;
            r[39] = 0xFF;
            r[FNO] = FREE;
            set_csum(r, FNO, BLK_CSUM);
            r[50] = 0xFF;
            r[51] = 0xFF;
            set_csum(r, DATA, DATA_CSUM);
            r[566..].fill(0x5A);
        }
        let mut map = vec![0u8; BLOCK];
        for s in 0..SECTORS {
            map[2 * s] = FREE;
        }
        map[0] = MAP_FILE;
        map[2] = 0;
        put_block(&mut b[..REC_LEN], MAP_BLOCK_FILE, 0, &map);
        let mut dir = [0u8; ENTRY_LEN];
        dir[0..4].copy_from_slice(&(ENTRY_LEN as u32).to_be_bytes());
        put_block(&mut b[REC_LEN..2 * REC_LEN], 0, 0, &dir);
        Mdv::parse(&b).expect("blank cartridge parses")
    }

    fn writable(&self) -> Result<()> {
        if self.read_only() {
            return Err(bad("level-2 directories: read-only"));
        }
        Ok(())
    }

    fn live(&self, idx: usize) -> Result<&QdosEntry> {
        self.writable()?;
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        Ok(e)
    }

    fn clash(&self, name: &[u8], except: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, e)| Some(i) != except && e.name.eq_ignore_ascii_case(name))
    }

    fn dir_bytes(&self) -> Vec<u8> {
        let mut d: Vec<u8> = self.dir.iter().flat_map(|&s| self.record(s).map_or(&[0u8; BLOCK][..], |r| &r[DATA..DATA + BLOCK]).to_vec()).collect();
        d.truncate(self.eod);
        d
    }

    /// Empty directory slots below the new-file limit whose number owns no
    /// sector, lowest first.
    fn holes(&self) -> Vec<usize> {
        let d = self.dir_bytes();
        let mut owned = [false; 256];
        for &(f, _) in &self.map {
            owned[f as usize] = true;
        }
        (1..(self.eod / ENTRY_LEN).min(NEW_FILE_LIMIT))
            .filter(|&n| {
                let e = &d[n * ENTRY_LEN..(n + 1) * ENTRY_LEN];
                be32(e, 0) == 0 && be16(e, 0x0E) == 0 && !owned[n]
            })
            .collect()
    }

    fn sectors_for(f: &QdosFile) -> usize {
        (f.data.len() + HEADER_LEN).div_ceil(BLOCK)
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit.
    pub fn check_room(&self, files: &[&QdosFile]) -> Result<()> {
        self.writable()?;
        let appended = files.len().saturating_sub(self.holes().len());
        if appended > 0 && self.eod / ENTRY_LEN + appended > NEW_FILE_LIMIT {
            return Err(Error::DirFull);
        }
        let grow = (self.eod + appended * ENTRY_LEN).div_ceil(BLOCK).saturating_sub(self.dir.len());
        let need: usize = files.iter().map(|f| Mdv::sectors_for(f)).sum::<usize>() + grow;
        if need > self.free_sectors().len() {
            return Err(Error::DiskFull);
        }
        Ok(())
    }

    /// Saves `f` as the lowest empty file number (or a new slot at the end
    /// of the directory, which takes a new sector when its last is full) in
    /// the lowest free sectors; its first 64 bytes are its entry. Free
    /// sectors whose old block header names the new file number get a free
    /// header (FD 00). `File exists`, `TooLarge`, `DiskFull`, `DirFull`.
    pub fn save(&mut self, f: &QdosFile) -> Result<()> {
        self.writable()?;
        if f.typ == TYPE_DIR {
            return Err(bad("directories are not written"));
        }
        if f.data.len() > SECTORS * BLOCK {
            return Err(Error::DiskFull);
        }
        let name = sanitize_name(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        self.check_room(&[f])?;
        let mut free = self.free_sectors().into_iter();
        let mut ed = Edit::new(self);
        let n = match self.holes().first() {
            Some(&n) => n,
            None => {
                let n = ed.eod / ENTRY_LEN;
                ed.eod += ENTRY_LEN;
                if ed.eod > ed.dir.len() * BLOCK {
                    let s = free.next().ok_or(Error::DiskFull)?;
                    ed.map[s as usize] = (0, ed.dir.len() as u8);
                    ed.put(s, 0, ed.dir.len() as u8, &[]);
                    ed.dir.push(s);
                    ed.last.1 = s;
                }
                ed.put_dir(0, &(ed.eod as u32).to_be_bytes());
                n
            }
        };
        let e = entry_bytes(f, &name, n as u16);
        let mut stored = e.to_vec();
        stored.extend_from_slice(&f.data);
        for (k, chunk) in stored.chunks(BLOCK).enumerate() {
            let s = free.next().ok_or(Error::DiskFull)?;
            ed.map[s as usize] = (n as u8, k as u8);
            ed.put(s, n as u8, k as u8, chunk);
            ed.last.1 = s;
        }
        for s in 1..SECTORS as u8 {
            if ed.map[s as usize].0 == FREE && ed.record(s).is_some_and(|r| r[FNO] == n as u8) {
                ed.put_header(s, FREE, 0);
            }
        }
        ed.put_dir(n * ENTRY_LEN, &e);
        *self = ed.finish()?;
        Ok(())
    }

    /// Deletes the files as QDOS does (entry length, type and name length
    /// zeroed, map FD 00); their block headers become free ones too (FD 00).
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        let mut files = Vec::with_capacity(idxs.len());
        for &i in idxs {
            files.push(self.live(i)?.file);
        }
        let mut ed = Edit::new(self);
        for &n in &files {
            for s in 1..SECTORS as u8 {
                if ed.map[s as usize].0 as u16 == n {
                    ed.map[s as usize] = (FREE, 0);
                    if ed.record(s).is_some() {
                        ed.put_header(s, FREE, 0);
                    }
                }
            }
            let at = n as usize * ENTRY_LEN;
            ed.put_dir(at, &[0; 4]);
            ed.put_dir(at + 5, &[0]);
            ed.put_dir(at + 0x0E, &[0; 2]);
        }
        *self = ed.finish()?;
        Ok(())
    }

    /// Changes `field` at `at` of entry `e` and of the file's header when
    /// that matches the entry.
    fn patch_entry(&mut self, e: &QdosEntry, at: usize, field: &[u8]) -> Result<()> {
        let first = self.file_sectors(e.file, 1)?[0];
        let header = self.block(first, e.file as u8, 0)?[..ENTRY_LEN] == e.raw;
        let mut ed = Edit::new(self);
        ed.put_dir(e.file as usize * ENTRY_LEN + at, field);
        if header {
            ed.put_sector_bytes(first, at, field);
        }
        *self = ed.finish()?;
        Ok(())
    }

    /// New name (see [`sanitize_name`]); `File exists` if another file has
    /// it; the same name writes nothing.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let e = self.live(idx)?.clone();
        let name = sanitize_name(name);
        if name == e.name {
            return Ok(());
        }
        if self.clash(&name, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let mut field = [0u8; 2 + NAME_LEN];
        field[..2].copy_from_slice(&(name.len() as u16).to_be_bytes());
        field[2..2 + name.len()].copy_from_slice(&name);
        self.patch_entry(&e, 0x0E, &field)
    }

    /// Type and data space, as `Qdos::set_params`.
    pub fn set_params(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        let e = self.live(idx)?.clone();
        if typ > 2 || e.typ > 2 {
            return Err(bad("only data, executable and relocatable files have parameters"));
        }
        let data_space = if typ == 1 { data_space } else { 0 };
        if (e.typ, e.data_space) == (typ, data_space) {
            return Ok(());
        }
        let mut field = [0u8; 5];
        field[0] = typ;
        field[1..].copy_from_slice(&data_space.to_be_bytes());
        self.patch_entry(&e, 5, &field)
    }

    /// New cartridge name in every sector header (checksums made anew);
    /// the same name writes nothing.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        self.writable()?;
        let l = sanitize_label(label);
        if self.record(0).is_some_and(|r| r[NAME_AT..NAME_AT + LABEL_LEN] == l) {
            return Ok(());
        }
        let mut ed = Edit::new(self);
        for r in ed.img.as_chunks_mut::<REC_LEN>().0.iter_mut().filter(|r| formatted(&r[..])) {
            r[NAME_AT..NAME_AT + LABEL_LEN].copy_from_slice(&l);
            set_csum(r, HDR, HDR_CSUM);
        }
        *self = ed.finish()?;
        Ok(())
    }
}

/// Block header and data of a record.
fn put_block(r: &mut [u8], fno: u8, bno: u8, data: &[u8]) {
    r[FNO] = fno;
    r[FNO + 1] = bno;
    set_csum(r, FNO, BLK_CSUM);
    r[DATA..DATA + BLOCK].fill(0);
    r[DATA..DATA + data.len()].copy_from_slice(data);
    set_csum(r, DATA, DATA_CSUM);
}

/// A copy being changed; the map goes back into sector 0 in `finish`.
struct Edit {
    img: Vec<u8>,
    rec: Vec<Option<usize>>,
    map: Vec<(u8, u8)>,
    last: (u8, u8),
    dir: Vec<u8>,
    eod: usize,
}

impl Edit {
    fn new(m: &Mdv) -> Edit {
        Edit { img: m.image.clone(), rec: m.rec.clone(), map: m.map.clone(), last: m.last, dir: m.dir.clone(), eod: m.eod }
    }

    fn record(&self, s: u8) -> Option<&[u8]> {
        let r = (*self.rec.get(s as usize)?)?;
        Some(&self.img[r * REC_LEN..(r + 1) * REC_LEN])
    }

    fn rec_mut(&mut self, s: u8) -> &mut [u8] {
        // Only sectors that exist are written (free ones, the map, the
        // directory's, the file's): parse made sure of each.
        let r = self.rec[s as usize].expect("sector exists");
        &mut self.img[r * REC_LEN..(r + 1) * REC_LEN]
    }

    fn put(&mut self, s: u8, fno: u8, bno: u8, data: &[u8]) {
        put_block(self.rec_mut(s), fno, bno, data);
    }

    fn put_header(&mut self, s: u8, fno: u8, bno: u8) {
        let r = self.rec_mut(s);
        r[FNO] = fno;
        r[FNO + 1] = bno;
        set_csum(r, FNO, BLK_CSUM);
    }

    fn put_sector_bytes(&mut self, s: u8, at: usize, bytes: &[u8]) {
        let r = self.rec_mut(s);
        r[DATA + at..DATA + at + bytes.len()].copy_from_slice(bytes);
        set_csum(r, DATA, DATA_CSUM);
    }

    /// `bytes` at byte `at` of the directory (file 0).
    fn put_dir(&mut self, at: usize, bytes: &[u8]) {
        for (k, &b) in bytes.iter().enumerate() {
            let p = at + k;
            let s = self.dir[p / BLOCK];
            self.put_sector_bytes(s, p % BLOCK, &[b]);
        }
    }

    fn finish(mut self) -> Result<Mdv> {
        let mut m = vec![0u8; BLOCK];
        for (s, &(f, b)) in self.map.iter().enumerate() {
            m[2 * s] = f;
            m[2 * s + 1] = b;
        }
        m[510] = self.last.0;
        m[511] = self.last.1;
        self.put(0, MAP_BLOCK_FILE, 0, &m);
        Mdv::parse(&self.img)
    }
}
