//! Opus Discovery writes: blank disks, save, delete, rename, parameters,
//! label, compact. The directory is kept dense and in block order (disk
//! record, files by first block, one end marker, free `E5` records); a new
//! file goes to the start of the largest gap between files, as the ROM does.

use super::{bad, word, Opus, OpusEntry, OpusFile, HEADER, MAX_ZX_BODY, RECORD, SECTOR, SECTORS_PER_TRACK};
use crate::tap::basic_line;
use crate::{Error, Result, ZxFile};

/// Sectors of the directory of a fresh disk.
const DIR_SECTORS: usize = 7;
/// Boot code after the id bytes: reads the geometry (copied from real disks).
const BOOT_CODE: [u8; 24] = [
    0x7E, 0xDD, 0x77, 0x00, 0x23, 0x7E, 0xDD, 0x77, 0x01, 0xDD, 0x7E, 0x02, 0xE6, 0x2F, 0x57, 0x23, 0x7E, 0xE6, 0xD0, 0xB2, 0xDD, 0x77,
    0x02, 0xC9,
];

/// A name or label as 10 bytes: control bytes `_`, space padded; an empty name `_`.
pub(crate) fn name10(s: &[u8]) -> [u8; 10] {
    let mut s: Vec<u8> = s.iter().take(10).map(|&c| if c < 0x20 { b'_' } else { c }).collect();
    while s.last() == Some(&b' ') {
        s.pop();
    }
    if s.is_empty() {
        s.push(b'_');
    }
    let mut n = [b' '; 10];
    n[..s.len()].copy_from_slice(&s);
    n
}

fn same_name(a: &[u8], b: &[u8]) -> bool {
    let t = |s: &[u8]| s.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1);
    a[..t(a)].eq_ignore_ascii_case(&b[..t(b)])
}

impl OpusFile {
    /// From a TR-DOS/tape file: `B` becomes a program (parameter 1 the
    /// autostart line, `0x8000` for none; parameter 2 the program length),
    /// `D` with an array name byte an array, `#` a file without a header,
    /// the rest code at its start. The data is the first `data_len` bytes of
    /// the body.
    pub fn from_zx(f: &ZxFile) -> OpusFile {
        let data = f.data().to_vec();
        let (kind, param1, param2) = match f.typ {
            b'#' => (255, 0, 0),
            b'B' => (0, basic_line(f), f.prog_len() as u16),
            b'D' if f.start & 0x8000 != 0 => (if f.start & 0x4000 != 0 { 2 } else { 1 }, f.start, 0),
            _ => (3, f.start, 0),
        };
        OpusFile { name: name10(&f.name), kind, param1, param2, data }
    }

    /// The bytes on the disk: the header (if any) and the data.
    fn stored(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.data.len() + HEADER);
        if self.kind <= 3 {
            v.push(self.kind);
            v.extend_from_slice(&(self.data.len().min(0xFFFF) as u16).to_le_bytes());
            v.extend_from_slice(&self.param1.to_le_bytes());
            v.extend_from_slice(&self.param2.to_le_bytes());
        }
        v.extend_from_slice(&self.data);
        v
    }
}

impl Opus {
    /// A blank disk of `tracks` (40 or 80) per side and `sides` (1 or 2),
    /// formatted with `E5`, a directory of 7 sectors and `label`.
    pub fn blank(tracks: usize, sides: usize, label: &[u8]) -> Result<Opus> {
        if !matches!(tracks, 40 | 80) || !matches!(sides, 1 | 2) {
            return Err(bad("tracks must be 40 or 80, sides 1 or 2"));
        }
        let mut b = vec![0xE5u8; tracks * sides * SECTORS_PER_TRACK * SECTOR];
        let (id, flags) = (new_id(), 0x40 | if sides == 2 { 0x10 } else { 0 });
        b[..SECTOR].fill(0xFF);
        b[..7].copy_from_slice(&[0x18, 0x05, tracks as u8, SECTORS_PER_TRACK as u8, flags, id[0], id[1]]);
        b[7..7 + BOOT_CODE.len()].copy_from_slice(&BOOT_CODE);
        b[SECTOR..SECTOR + 6].copy_from_slice(&[0xFF, 0, 0, 0, (DIR_SECTORS - 1) as u8, 0]);
        b[SECTOR + 6..SECTOR + 16].copy_from_slice(&name10(label));
        let mut d = Opus::parse(b)?;
        d.write_directory(Vec::new());
        Ok(d)
    }

    /// The records after the last file are records (else the directory is not rewritten).
    fn writable(&self) -> Result<()> {
        if self.junk || self.lost_first {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// Records the directory holds besides the disk record.
    fn slots(&self) -> usize {
        self.dir_sectors * SECTOR / RECORD - 1
    }

    fn put_sector(&mut self, n: usize, data: &[u8]) {
        let at = self.offset(n);
        self.bytes[at..at + SECTOR].fill(0);
        self.bytes[at..at + data.len()].copy_from_slice(data);
    }

    /// Rewrites the directory: the disk record as it is, `raws` sorted by
    /// first sector, the end marker, free records; reads it again.
    fn write_directory(&mut self, mut raws: Vec<[u8; RECORD]>) {
        raws.sort_by_key(|r| word(r, 2));
        let mut marker = [0u8; RECORD];
        marker[..2].copy_from_slice(&0xFFu16.to_le_bytes());
        marker[2..4].copy_from_slice(&(self.total_sectors() as u16).to_le_bytes());
        marker[4..6].copy_from_slice(&0xFFFFu16.to_le_bytes());
        marker[6..].copy_from_slice(&self.bytes[SECTOR + 6..SECTOR + 16]);
        for i in 0..self.slots() {
            let r = raws.get(i).copied().or((i == raws.len()).then_some(marker)).unwrap_or([0xE5; RECORD]);
            let at = SECTOR + (i + 1) * RECORD;
            self.bytes[at..at + RECORD].copy_from_slice(&r);
        }
        self.read_directory();
    }

    /// The gaps between the directory and the files: `(first sector, sectors)`.
    fn gaps(&self) -> Vec<(usize, usize)> {
        let mut ext: Vec<(usize, usize)> =
            self.entries.iter().filter(|e| e.ok && e.total > 0).map(|e| (e.first.into(), e.last.into())).collect();
        ext.sort_unstable();
        let (mut at, mut gaps) = (self.dir_sectors, Vec::new());
        for (f, l) in ext {
            if f > at {
                gaps.push((at, f - at));
            }
            at = at.max(l + 1);
        }
        if self.total_sectors() > at {
            gaps.push((at, self.total_sectors() - at));
        }
        gaps
    }

    fn clash(&self, name: &[u8], except: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, e)| Some(i) != except && same_name(&e.name, name))
    }

    /// Stores `f` at the start of the largest gap: `DiskFull` if it does not
    /// fit there, `DirFull` without a free record, `File exists` for a name
    /// in use, `TooLarge` past 65280 bytes.
    pub fn save(&mut self, f: &OpusFile) -> Result<()> {
        self.writable()?;
        let body = f.stored();
        if body.is_empty() {
            return Err(bad("empty file"));
        }
        if f.data.len() > MAX_ZX_BODY {
            return Err(Error::TooLarge);
        }
        let name = name10(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        if self.entries.len() >= self.slots() {
            return Err(Error::DirFull);
        }
        let need = body.len().div_ceil(SECTOR);
        let mut best: Option<(usize, usize)> = None;
        for g in self.gaps() {
            if best.is_none_or(|b| g.1 > b.1) {
                best = Some(g);
            }
        }
        let first = match best {
            Some((s, len)) if len >= need => s,
            _ => return Err(Error::DiskFull),
        };
        for (k, chunk) in body.chunks(SECTOR).enumerate() {
            self.put_sector(first + k, chunk);
        }
        let mut r = [0u8; RECORD];
        r[..2].copy_from_slice(&(((body.len() - 1) & 0xFF) as u16).to_le_bytes());
        r[2..4].copy_from_slice(&(first as u16).to_le_bytes());
        r[4..6].copy_from_slice(&((first + need - 1) as u16).to_le_bytes());
        r[6..].copy_from_slice(&name);
        let mut raws = self.raws.clone();
        raws.push(r);
        self.write_directory(raws);
        Ok(())
    }

    /// Refuses with `DiskFull` / `DirFull` if `files`, saved one after the
    /// other, would not all fit.
    pub fn check_room(&self, files: &[&OpusFile]) -> Result<()> {
        self.writable()?;
        let mut t = self.clone();
        for (i, f) in files.iter().enumerate() {
            // A name in use is the save's own refusal, not the room's: unique names here.
            let mut f = (*f).clone();
            f.name = name10(format!("~room{i}").as_bytes());
            t.save(&f)?;
        }
        Ok(())
    }

    /// Removes the rows `idxs`; the directory closes up.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        if idxs.iter().any(|&i| i >= self.raws.len()) {
            return Err(bad("no such file"));
        }
        let raws = self.raws.iter().enumerate().filter(|(i, _)| !idxs.contains(i)).map(|(_, r)| *r).collect();
        self.write_directory(raws);
        Ok(())
    }

    /// Renames row `idx` (10 bytes; the same name writes nothing).
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.writable()?;
        let n = name10(name);
        let cur = self.raws.get(idx).ok_or_else(|| bad("no such file"))?;
        if cur[6..] == n {
            return Ok(());
        }
        if self.clash(&n, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let mut raws = self.raws.clone();
        raws[idx][6..].copy_from_slice(&n);
        self.write_directory(raws);
        Ok(())
    }

    /// Sets the disk label (10 bytes) in the disk record and the end markers.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        self.writable()?;
        let n = name10(label);
        let old = self.label;
        self.bytes[SECTOR + 6..SECTOR + 16].copy_from_slice(&n);
        for i in 1..=self.slots() {
            let at = SECTOR + i * RECORD;
            if word(&self.bytes, at + 4) == 0xFFFF && self.bytes[at + 6..at + 16] == old {
                self.bytes[at + 6..at + 16].copy_from_slice(&n);
            }
        }
        self.read_directory();
        Ok(())
    }

    /// Changes the header of row `idx`: type (0-3) and the two parameters;
    /// a file without a header has none to change.
    pub fn set_params(&mut self, idx: usize, kind: u8, param1: u16, param2: u16) -> Result<()> {
        self.writable()?;
        let e: &OpusEntry = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if !e.known() || kind > 3 {
            return Err(bad("the file has no header"));
        }
        let first = usize::from(e.first);
        let mut h = self.read(first, HEADER);
        h[0] = kind;
        h[3..5].copy_from_slice(&param1.to_le_bytes());
        h[5..7].copy_from_slice(&param2.to_le_bytes());
        let at = self.offset(first);
        self.bytes[at..at + HEADER].copy_from_slice(&h);
        self.read_directory();
        Ok(())
    }

    /// A gap lies before a file (compact would move something).
    pub fn fragmented(&self) -> bool {
        self.gaps().iter().any(|g| g.0 + g.1 != self.total_sectors())
    }

    /// Moves the files down so that no gap is left between them.
    pub fn compact(&mut self) -> Result<()> {
        self.writable()?;
        let mut order: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].ok && self.entries[i].total > 0).collect();
        order.sort_by_key(|&i| self.entries[i].first);
        let mut raws = self.raws.clone();
        let mut at = self.dir_sectors;
        for i in order {
            let (f, l) = (usize::from(self.entries[i].first), usize::from(self.entries[i].last));
            let n = l - f + 1;
            if f != at {
                for k in 0..n {
                    let s = self.read(f + k, SECTOR);
                    self.put_sector(at + k, &s);
                }
                raws[i][2..4].copy_from_slice(&(at as u16).to_le_bytes());
                raws[i][4..6].copy_from_slice(&((at + n - 1) as u16).to_le_bytes());
            }
            at += n;
        }
        self.write_directory(raws);
        Ok(())
    }
}

/// Two bytes to tell disks apart: from the clock.
fn new_id() -> [u8; 2] {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x1234);
    let h = t ^ (t >> 17) ^ (t >> 33);
    [h as u8, (h >> 8) as u8]
}
