//! ZX Spectrum Microdrive cartridges (ZX Interface 1) in the `.mdr` form of
//! FUSE, Spectaculator, ZXSpin and others: up to 254 sectors of 543 bytes in
//! tape order, then one write-protect byte (non-zero: protected). FUSE takes
//! 10 to 254 whole sectors with or without that byte. A sector:
//!
//! - 0: header block, 15 bytes: HDFLAG (bit 0 set), HDNUMB (the sector
//!   number, 254 down to 1 after FORMAT), 2 unused, HDNAME (the cartridge
//!   name, 10), HDCHK;
//! - 15: record descriptor, 15 bytes: RECFLG (bit 0 clear; bit 1 the last
//!   record of a file, "EOF"; bit 2 clear for a PRINT file), RECNUM (the
//!   record's number in its file), RECLEN (bytes used, little-endian, at
//!   most 512), RECNAM (the file name, 10), DESCHK;
//! - 30: 512 data bytes, 542: DCHK.
//!
//! Checksums are the byte sum modulo 255 (the ROM's `ADD A,(HL)` / `ADC A,1`
//! loop); a sector with RECLEN 0 has no data checksum to check.
//!
//! A record is free when bit 1 of RECFLG and bit 1 of RECLEN's high byte are
//! both clear (the ROM's CAT and ERASE): every record of a file but its last
//! holds 512 bytes. RECFLG bit 1 with RECLEN 0 is a sector FORMAT found bad.
//! A file is its records 0 to the EOF one, found by name. The first record
//! of a file saved with `SAVE *` (not a PRINT file) starts with a 9-byte
//! header: type (0 program, 1 number array, 2 character array, 3 code),
//! length, start, program length (without variables), autostart line
//! (0xFFFF for none), as the tape header but in this order.
//!
//! FORMAT writes each sector with data 0xFC and, for a sector that reads
//! back, RECFLG and RECLEN 0 (a free record); the rest of the descriptor and
//! the data are left. ERASE frees a file's records the same way.

use crate::tap::basic_line;
use crate::zxfile::catalog_fields;
use crate::{Error, Result, ZxFile};

/// Bytes per sector.
pub const SECTOR_LEN: usize = 543;
/// Most sectors a cartridge holds.
pub const MAX_SECTORS: usize = 254;
/// Fewest sectors FUSE takes.
pub const MIN_SECTORS: usize = 10;
/// A full cartridge: 254 sectors and the write-protect byte (137923).
pub const MDR_LEN: usize = MAX_SECTORS * SECTOR_LEN + 1;
/// Data bytes per record.
pub const BLOCK: usize = 512;
/// Bytes of a name or label.
pub const NAME_LEN: usize = 10;
/// The header of a `SAVE *` file.
pub const HEADER_LEN: usize = 9;

const REC: usize = 15;
const DATA: usize = 30;
const DCHK: usize = 542;
const NAME_AT: usize = 4;
const EOF: u8 = 2;
const NOT_PRINT: u8 = 4;
/// Largest data a TR-DOS file holds (255 sectors).
const MAX_ZX_BODY: usize = 65280;
/// Autostart line of a program without one.
const NO_LINE: u16 = 0xFFFF;
/// Where a program sits in a standard Spectrum (PROG).
const PROG: u16 = 23755;

fn bad(msg: &str) -> Error {
    Error::Format(format!("Microdrive: {msg}"))
}

/// The sum of `b` modulo 255.
pub fn checksum(b: &[u8]) -> u8 {
    (b.iter().map(|&x| u32::from(x)).sum::<u32>() % 255) as u8
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// What a sector holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sector {
    /// No header block (HDFLAG bit 0 clear): never formatted, not counted.
    Gap,
    /// A header block or record descriptor that fails its checksum.
    Damaged,
    /// EOF with RECLEN 0: marked bad by FORMAT, or the empty last record
    /// CLOSE writes when a file's data ends on a record boundary (then it
    /// belongs to the file of its name).
    Bad,
    /// A free record.
    Free,
    /// A record of a file; `false` when its data fails the checksum.
    Used(bool),
}

fn sector_kind(s: &[u8]) -> Sector {
    // HDFLAG bit 0 clear, or a header block of 0xFF (a FUSE cartridge never formatted)
    if s[0] & 1 == 0 || s[..REC].iter().all(|&b| b == 0xFF) {
        return Sector::Gap;
    }
    if checksum(&s[..14]) != s[14] || checksum(&s[REC..REC + 14]) != s[REC + 14] {
        return Sector::Damaged;
    }
    let (flg, len) = (s[REC], le16(s, REC + 2));
    if flg & EOF != 0 && len == 0 {
        return Sector::Bad;
    }
    if flg & EOF == 0 && (len >> 8) & 2 == 0 {
        return Sector::Free;
    }
    Sector::Used(len == 0 || checksum(&s[DATA..DCHK]) == s[DCHK])
}

/// The number of whole sectors and whether a write-protect byte follows, for
/// a file of `len` bytes FUSE would take.
fn layout(len: usize) -> Option<(usize, bool)> {
    let (n, rest) = (len / SECTOR_LEN, len % SECTOR_LEN);
    ((MIN_SECTORS..=MAX_SECTORS).contains(&n) && rest <= 1).then_some((n, rest == 1))
}

/// A cartridge: a size FUSE takes (10–254 sectors of 543 bytes, a
/// write-protect byte or not) and at least 3 sectors, a quarter of them,
/// with a header block and record descriptor whose checksums are right.
pub fn is_mdr(bytes: &[u8]) -> bool {
    let Some((n, _)) = layout(bytes.len()) else { return false };
    let good = bytes[..n * SECTOR_LEN]
        .as_chunks::<SECTOR_LEN>().0.iter()
        .filter(|s| !matches!(sector_kind(*s), Sector::Gap | Sector::Damaged))
        .count();
    good >= 3 && good * 4 >= n
}

/// The head of a file (its whole sectors) has a sector with a sound header
/// block and record descriptor.
pub fn is_mdr_head(head: &[u8]) -> bool {
    head.as_chunks::<SECTOR_LEN>().0.iter().any(|s| !matches!(sector_kind(s), Sector::Gap | Sector::Damaged))
}

/// The 9-byte header of a `SAVE *` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MdrHeader {
    /// 0 program, 1 number array, 2 character array, 3 code (others are kept).
    pub typ: u8,
    pub length: u16,
    pub start: u16,
    /// A program without its variables.
    pub prog: u16,
    /// Autostart line (0xFFFF none).
    pub line: u16,
}

impl MdrHeader {
    fn parse(b: &[u8]) -> MdrHeader {
        MdrHeader { typ: b[0], length: le16(b, 1), start: le16(b, 3), prog: le16(b, 5), line: le16(b, 7) }
    }

    fn bytes(&self) -> [u8; HEADER_LEN] {
        let mut h = [0u8; HEADER_LEN];
        h[0] = self.typ;
        h[1..3].copy_from_slice(&self.length.to_le_bytes());
        h[3..5].copy_from_slice(&self.start.to_le_bytes());
        h[5..7].copy_from_slice(&self.prog.to_le_bytes());
        h[7..9].copy_from_slice(&self.line.to_le_bytes());
        h
    }
}

/// A file on the cartridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdrEntry {
    /// RECNAM as stored (10 bytes).
    pub name: [u8; NAME_LEN],
    /// `None`: a PRINT file (data written through a stream, no header).
    pub header: Option<MdrHeader>,
    /// Bytes of data (without the header).
    pub length: u32,
    /// Sector index (in the image) of each record, by record number.
    pub records: Vec<usize>,
    /// Why the file cannot be read (records missing or doubled, a checksum).
    pub damage: Option<String>,
}

impl MdrEntry {
    /// Type letter as on tape (`P`, `N`, `C`, `B`), `#` a PRINT file, `*` an
    /// unknown type, `?` a damaged file.
    pub fn letter(&self) -> char {
        if self.damage.is_some() {
            return '?';
        }
        match self.header {
            None => '#',
            Some(h) => ['P', 'N', 'C', 'B'].get(h.typ as usize).copied().unwrap_or('*'),
        }
    }
}

/// A file to write: name, header (`None` for a PRINT file) and data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdrFile {
    pub name: Vec<u8>,
    pub header: Option<MdrHeader>,
    pub data: Vec<u8>,
}

impl MdrFile {
    /// From a TR-DOS/tape file: `B` a program (whole length, program length
    /// and autostart line kept; start 23755, PROG of a standard Spectrum, as
    /// the TR-DOS form holds no address), `#` a PRINT file, `D` an array by
    /// its name byte (else code), the rest code at its start. The name loses trailing spaces.
    pub fn from_zx(f: &ZxFile) -> MdrFile {
        let data = f.data().to_vec();
        let len = data.len().min(u16::MAX as usize) as u16;
        let header = match f.typ {
            b'#' => None,
            b'B' => {
                let line = basic_line(f);
                let line = if line > 9999 { NO_LINE } else { line };
                Some(MdrHeader { typ: 0, length: len, start: PROG, prog: f.prog_len() as u16, line })
            }
            // An array: the name byte (high byte of the start, bit 7 set) says
            // which (bit 6: character array), as in a tape header.
            b'D' if f.start & 0x8000 != 0 => {
                let typ = if f.start & 0x4000 != 0 { 2 } else { 1 };
                Some(MdrHeader { typ, length: len, start: f.start, prog: NO_LINE, line: NO_LINE })
            }
            _ => Some(MdrHeader { typ: 3, length: len, start: f.start, prog: NO_LINE, line: NO_LINE }),
        };
        MdrFile { name: trim(&f.name).to_vec(), header, data }
    }

    fn payload(&self) -> Vec<u8> {
        let mut p = Vec::with_capacity(self.data.len() + HEADER_LEN);
        if let Some(h) = self.header {
            p.extend_from_slice(&h.bytes());
        }
        p.extend_from_slice(&self.data);
        p
    }

    fn records(&self) -> usize {
        (self.data.len() + if self.header.is_some() { HEADER_LEN } else { 0 }).div_ceil(BLOCK).max(1)
    }
}

/// `s` without trailing spaces and zeros.
fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

/// A name or label: cut to 10 bytes, padded with spaces; an empty name `_`.
pub fn sanitize_name(name: &[u8]) -> [u8; NAME_LEN] {
    let t = trim(&name[..name.len().min(NAME_LEN)]);
    let mut n = [b' '; NAME_LEN];
    n[..t.len()].copy_from_slice(t);
    if t.is_empty() {
        n[0] = b'_';
    }
    n
}

/// A Microdrive cartridge held in memory.
#[derive(Debug, Clone)]
pub struct Mdr {
    /// The whole sectors.
    image: Vec<u8>,
    /// The write-protect byte, when the file has one.
    wp: Option<u8>,
    kinds: Vec<Sector>,
    entries: Vec<MdrEntry>,
}

impl Mdr {
    /// Reads every sector and gathers the files by name. Refuses only a size
    /// FUSE would not take or a cartridge whose sectors are all damaged (one
    /// never formatted, all gaps, is an empty read-only cartridge); a
    /// damaged file is listed with its [`MdrEntry::damage`].
    pub fn parse(bytes: &[u8]) -> Result<Mdr> {
        let (n, has_wp) = layout(bytes.len()).ok_or_else(|| bad("not a cartridge image (10-254 sectors of 543 bytes)"))?;
        let image = bytes[..n * SECTOR_LEN].to_vec();
        let kinds: Vec<Sector> = image.as_chunks::<SECTOR_LEN>().0.iter().map(|s| sector_kind(s)).collect();
        if kinds.iter().all(|k| matches!(k, Sector::Gap | Sector::Damaged)) && kinds.contains(&Sector::Damaged) {
            return Err(bad("no readable sector"));
        }
        let mut m = Mdr { image, wp: has_wp.then(|| bytes[bytes.len() - 1]), kinds, entries: Vec::new() };
        m.entries = m.gather();
        Ok(m)
    }

    fn sector(&self, i: usize) -> &[u8] {
        &self.image[i * SECTOR_LEN..(i + 1) * SECTOR_LEN]
    }

    fn gather(&self) -> Vec<MdrEntry> {
        let mut names: Vec<[u8; NAME_LEN]> = Vec::new();
        for (i, k) in self.kinds.iter().enumerate() {
            if let Sector::Used(_) = k {
                let mut n = [0u8; NAME_LEN];
                n.copy_from_slice(&self.sector(i)[REC + NAME_AT..REC + NAME_AT + NAME_LEN]);
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        names.sort_unstable();
        names.into_iter().map(|n| self.file(n)).collect()
    }

    /// The records named `name` (an empty EOF record of the name, which reads
    /// as a bad sector, among them): complete when records 0 to the first EOF one
    /// are each there once (a copy with the same bytes is let be), all but
    /// the last full, every checksum right and a header no longer than them.
    fn file(&self, name: [u8; NAME_LEN]) -> MdrEntry {
        let mut by_num: Vec<Option<usize>> = vec![None; 256];
        let mut damage: Option<String> = None;
        fn fail(d: &mut Option<String>, s: String) {
            d.get_or_insert(s);
        }
        let mut last: Option<usize> = None;
        for (i, k) in self.kinds.iter().enumerate() {
            let data_ok = match *k {
                Sector::Used(ok) => ok,
                Sector::Bad => true,
                _ => continue,
            };
            let s = self.sector(i);
            if s[REC + NAME_AT..REC + NAME_AT + NAME_LEN] != name {
                continue;
            }
            let num = s[REC + 1] as usize;
            if !data_ok {
                fail(&mut damage, format!("record {num}: data checksum error"));
            }
            if s[REC] & EOF != 0 {
                last = Some(last.map_or(num, |l| l.min(num)));
            }
            match by_num[num] {
                Some(j) if self.record_bytes(j) != self.record_bytes(i) => {
                    fail(&mut damage, format!("record {num} twice"));
                }
                Some(_) => {}
                None => by_num[num] = Some(i),
            }
        }
        let mut records = Vec::new();
        let mut header = None;
        let mut total = 0usize;
        match last {
            None => fail(&mut damage, "no last record".into()),
            Some(l) => {
                for (num, slot) in by_num.iter().enumerate().take(l + 1) {
                    let Some(i) = *slot else {
                        fail(&mut damage, format!("record {num} missing"));
                        continue;
                    };
                    let s = self.sector(i);
                    let len = le16(s, REC + 2) as usize;
                    if len > BLOCK || (num < l && len != BLOCK) || (num == l && s[REC] & EOF == 0) {
                        fail(&mut damage, format!("record {num}: bad length"));
                    }
                    total += len.min(BLOCK);
                    records.push(i);
                }
                if let Some(&first) = records.first() {
                    let s = self.sector(first);
                    if s[REC] & NOT_PRINT != 0 {
                        if total < HEADER_LEN || le16(s, REC + 2) < HEADER_LEN as u16 {
                            fail(&mut damage, "no file header".into());
                        } else {
                            let h = MdrHeader::parse(&s[DATA..DATA + HEADER_LEN]);
                            if h.length as usize > total - HEADER_LEN {
                                fail(&mut damage, "shorter than its header says".into());
                            }
                            header = Some(h);
                        }
                    }
                }
            }
        }
        let length = match header {
            Some(h) => u32::from(h.length),
            None => total as u32,
        };
        MdrEntry { name, header, length, records, damage }
    }

    /// RECLEN and the used data of sector `i`.
    fn record_bytes(&self, i: usize) -> &[u8] {
        let s = self.sector(i);
        let len = (le16(s, REC + 2) as usize).min(BLOCK);
        &s[REC + 2..DATA + len]
    }

    /// The files, sorted by name as CAT lists them.
    pub fn entries(&self) -> &[MdrEntry] {
        &self.entries
    }

    fn entry(&self, idx: usize) -> Result<&MdrEntry> {
        self.entries.get(idx).ok_or_else(|| bad("no such file"))
    }

    /// The cartridge name: HDNAME of the first sound sector, trailing spaces
    /// dropped.
    pub fn label(&self) -> Vec<u8> {
        self.kinds
            .iter()
            .position(|k| !matches!(k, Sector::Gap | Sector::Damaged))
            .map_or_else(Vec::new, |i| trim(&self.sector(i)[NAME_AT..NAME_AT + NAME_LEN]).to_vec())
    }

    /// Sectors with a header block (formatted ones).
    pub fn sectors(&self) -> usize {
        self.kinds.iter().filter(|k| **k != Sector::Gap).count()
    }

    /// Sectors whose header block, record descriptor or (in a file) data
    /// fails its checksum.
    pub fn damaged_sectors(&self) -> usize {
        self.kinds.iter().filter(|k| matches!(k, Sector::Damaged | Sector::Used(false))).count()
    }

    /// Sectors FORMAT marked bad (an empty EOF record of a file is not one).
    pub fn bad_sectors(&self) -> usize {
        let claimed: Vec<usize> = self.entries.iter().flat_map(|e| self.name_sectors(&e.name)).collect();
        (0..self.kinds.len()).filter(|&i| self.kinds[i] == Sector::Bad && !claimed.contains(&i)).count()
    }

    /// Every record named `name`, as ERASE finds them: the file's, copies of
    /// them, records past its end, its empty EOF record.
    fn name_sectors(&self, name: &[u8; NAME_LEN]) -> Vec<usize> {
        (0..self.kinds.len())
            .filter(|&i| matches!(self.kinds[i], Sector::Used(_) | Sector::Bad))
            .filter(|&i| &self.sector(i)[REC + NAME_AT..REC + NAME_AT + NAME_LEN] == name)
            .collect()
    }

    /// At least one sector has a sound header block and descriptor (a
    /// cartridge never formatted has none, and nothing is written to it).
    pub fn formatted(&self) -> bool {
        self.kinds.iter().any(|k| !matches!(k, Sector::Gap | Sector::Damaged))
    }

    fn free_list(&self) -> Vec<usize> {
        (0..self.kinds.len()).filter(|&i| self.kinds[i] == Sector::Free).collect()
    }

    /// Free records × 512.
    pub fn free_bytes(&self) -> u64 {
        (self.free_list().len() * BLOCK) as u64
    }

    /// The write-protect tab is in (the byte after the sectors is not 0).
    pub fn write_protected(&self) -> bool {
        self.wp.is_some_and(|b| b != 0)
    }

    /// A damaged file is listed (records missing or doubled, a checksum
    /// error in a file): nothing is written then. Damage outside the files
    /// (free or unreadable sectors) does not stop writes, which never touch
    /// an unreadable sector.
    pub fn damaged(&self) -> bool {
        self.entries.iter().any(|e| e.damage.is_some())
    }

    /// Nothing is written: write-protected, damaged or not formatted.
    pub fn read_only(&self) -> bool {
        self.write_protected() || self.damaged() || !self.formatted()
    }

    fn writable(&self) -> Result<()> {
        if self.write_protected() {
            return Err(bad("cartridge is write-protected"));
        }
        if self.damaged() {
            return Err(bad("damaged cartridge: read-only"));
        }
        if !self.formatted() {
            return Err(bad("cartridge not formatted: read-only"));
        }
        Ok(())
    }

    /// The bytes of file `idx` as stored (header first). Errors on a damaged one.
    fn stored(&self, e: &MdrEntry) -> Result<Vec<u8>> {
        if let Some(d) = &e.damage {
            return Err(bad(&format!("damaged file ({d})")));
        }
        let mut out = Vec::new();
        for &i in &e.records {
            let s = self.sector(i);
            out.extend_from_slice(&s[DATA..DATA + (le16(s, REC + 2) as usize).min(BLOCK)]);
        }
        if let Some(h) = e.header {
            out.truncate(HEADER_LEN + h.length as usize);
        }
        Ok(out)
    }

    /// Data of file `idx` without its header.
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entry(idx)?;
        let mut d = self.stored(e)?;
        if e.header.is_some() {
            d.drain(..HEADER_LEN);
        }
        Ok(d)
    }

    /// File `idx` as a TR-DOS file: a program as `B` (whole length, program
    /// length, the `80 AA line` tail), arrays as `D`, a PRINT file as `#`,
    /// code and other types as `C` at their start. `TooLarge` past 65280 bytes.
    pub fn load_zx(&self, idx: usize) -> Result<ZxFile> {
        let e = self.entry(idx)?.clone();
        let data = self.read(idx)?;
        let (typ, param, line) = match e.header {
            None => (b'#', 0, None),
            Some(h) if h.typ == 0 => (b'B', h.prog.min(h.length), Some(h.line)),
            Some(h) if h.typ == 1 || h.typ == 2 => (b'D', h.start, None),
            Some(h) => (b'C', h.start, None),
        };
        let mut body = data.clone();
        if let Some(l) = line {
            body.extend_from_slice(&[0x80, 0xAA]);
            body.extend_from_slice(&l.to_le_bytes());
        }
        if body.len() > MAX_ZX_BODY {
            return Err(Error::TooLarge);
        }
        let sectors = body.len().div_ceil(256);
        body.resize(sectors * 256, 0);
        let mut name = trim(&e.name).to_vec();
        name.resize(NAME_LEN, b' ');
        let (start, length) = catalog_fields(typ, param, data.len());
        Ok(ZxFile { name, typ, start, length, sectors: sectors as u8, line, body })
    }

    /// The whole image (with the write-protect byte when it had one).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = self.image.clone();
        b.extend(self.wp);
        b
    }

    /// A cartridge as Interface 1 FORMAT leaves it: 254 sectors numbered
    /// 254 down to 1, each a free record (descriptor zeros, data 0xFC), and
    /// the write-protect byte 0.
    pub fn blank(label: &[u8]) -> Mdr {
        let name = sanitize_name(label);
        let mut b = vec![0u8; MDR_LEN];
        for (i, s) in b.as_chunks_mut::<SECTOR_LEN>().0.iter_mut().enumerate() {
            s[0] = 1;
            s[1] = (MAX_SECTORS - i) as u8;
            s[NAME_AT..NAME_AT + NAME_LEN].copy_from_slice(&name);
            s[14] = checksum(&s[..14]);
            s[REC + 14] = checksum(&s[REC..REC + 14]);
            s[DATA..DCHK].fill(0xFC);
            s[DCHK] = checksum(&s[DATA..DCHK]);
        }
        let mut m = Mdr { image: b[..MDR_LEN - 1].to_vec(), wp: Some(0), kinds: Vec::new(), entries: Vec::new() };
        m.kinds = m.image.as_chunks::<SECTOR_LEN>().0.iter().map(|s| sector_kind(s)).collect();
        m
    }

    fn clash(&self, name: &[u8; NAME_LEN], except: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, e)| Some(i) != except && &e.name == name)
    }

    /// Refuses before anything is written if `files` would not all go in:
    /// `File exists` for a name on the cartridge or twice among them,
    /// `TooLarge`, an empty PRINT file, `DiskFull` (the cartridge being
    /// write-protected, damaged or not formatted: an error saying so).
    pub fn check_room(&self, files: &[&MdrFile]) -> Result<()> {
        self.writable()?;
        let mut names: Vec<[u8; NAME_LEN]> = Vec::with_capacity(files.len());
        for f in files {
            let name = sanitize_name(&f.name);
            if self.clash(&name, None) || names.contains(&name) {
                return Err(Error::Format("File exists".into()));
            }
            names.push(name);
            if f.data.len() > u16::MAX as usize {
                return Err(Error::TooLarge);
            }
            if f.header.is_none() && f.data.is_empty() {
                return Err(bad("an empty PRINT file is not written"));
            }
        }
        let need: usize = files.iter().map(|f| f.records()).sum();
        if need > self.free_list().len() {
            return Err(Error::DiskFull);
        }
        Ok(())
    }

    /// Writes `f` into the first free records: `File exists` for a name in
    /// use, `DiskFull`; an empty PRINT file is refused (its one record would
    /// read as a bad sector).
    pub fn save(&mut self, f: &MdrFile) -> Result<()> {
        self.writable()?;
        let name = sanitize_name(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        if f.header.is_none() && f.data.is_empty() {
            return Err(bad("an empty PRINT file is not written"));
        }
        if f.data.len() > u16::MAX as usize {
            return Err(Error::TooLarge);
        }
        self.check_room(&[f])?;
        let payload = f.payload();
        let chunks: Vec<&[u8]> = if payload.is_empty() { vec![&[][..]] } else { payload.chunks(BLOCK).collect() };
        let free = self.free_list();
        let mut img = self.image.clone();
        let flag = if f.header.is_some() { NOT_PRINT } else { 0 };
        for (k, (chunk, &i)) in chunks.iter().zip(&free).enumerate() {
            let s = &mut img[i * SECTOR_LEN..(i + 1) * SECTOR_LEN];
            s[REC] = flag | if k + 1 == chunks.len() { EOF } else { 0 };
            s[REC + 1] = k as u8;
            s[REC + 2..REC + 4].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
            s[REC + NAME_AT..REC + NAME_AT + NAME_LEN].copy_from_slice(&name);
            s[DATA..DCHK].fill(0);
            s[DATA..DATA + chunk.len()].copy_from_slice(chunk);
            seal(s);
        }
        self.replace(img)
    }

    /// Frees the files' records as ERASE does (RECFLG and RECLEN 0): every
    /// record of the name, copies and records past the end too.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        let mut img = self.image.clone();
        for &idx in idxs {
            for i in self.name_sectors(&self.entry(idx)?.name) {
                let s = &mut img[i * SECTOR_LEN..(i + 1) * SECTOR_LEN];
                s[REC] = 0;
                s[REC + 2..REC + 4].fill(0);
                seal(s);
            }
        }
        self.replace(img)
    }

    /// New name in every record of file `idx` (all of its name, as for
    /// [`Mdr::delete`]; see [`sanitize_name`]);
    /// `File exists` if another file has it; the same name writes nothing.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        self.writable()?;
        let e = self.entry(idx)?;
        let name = sanitize_name(name);
        if name == e.name {
            return Ok(());
        }
        if self.clash(&name, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let mut img = self.image.clone();
        for i in self.name_sectors(&e.name) {
            let s = &mut img[i * SECTOR_LEN..(i + 1) * SECTOR_LEN];
            s[REC + NAME_AT..REC + NAME_AT + NAME_LEN].copy_from_slice(&name);
            seal(s);
        }
        self.replace(img)
    }

    /// Type (0 program, 1 / 2 number / character array, 3 code) and the two
    /// parameters of file `idx`: for a program the autostart line (above
    /// 9999: none) and the program length (at most the length), else the
    /// start address and the second parameter (HDPROG, kept as given; the
    /// line field stays). The length stays; a PRINT file has no parameters.
    pub fn set_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        self.writable()?;
        let e = self.entry(idx)?;
        let Some(old) = e.header else { return Err(bad("a PRINT file has no header")) };
        if typ > 3 {
            return Err(bad("type must be 0-3"));
        }
        let h = match typ {
            0 => MdrHeader {
                typ,
                length: old.length,
                start: if old.typ == 0 { old.start } else { PROG },
                prog: param2.min(old.length),
                line: if param1 > 9999 { NO_LINE } else { param1 },
            },
            _ => MdrHeader {
                typ,
                length: old.length,
                start: param1,
                prog: param2,
                line: if old.typ == 0 { NO_LINE } else { old.line },
            },
        };
        if h == old {
            return Ok(());
        }
        let mut img = self.image.clone();
        // record 0 and its copies (a copy that differed would be damage)
        for i in self.name_sectors(&e.name).into_iter().filter(|&i| self.sector(i)[REC + 1] == 0) {
            let s = &mut img[i * SECTOR_LEN..(i + 1) * SECTOR_LEN];
            s[DATA..DATA + HEADER_LEN].copy_from_slice(&h.bytes());
            seal(s);
        }
        self.replace(img)
    }

    /// New cartridge name in every sound header block (checksums made anew);
    /// the same name writes nothing.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        self.writable()?;
        let l = sanitize_name(label);
        let mut img = self.image.clone();
        let mut changed = false;
        for (s, k) in img.as_chunks_mut::<SECTOR_LEN>().0.iter_mut().zip(&self.kinds) {
            if !matches!(k, Sector::Gap | Sector::Damaged) && s[NAME_AT..NAME_AT + NAME_LEN] != l {
                s[NAME_AT..NAME_AT + NAME_LEN].copy_from_slice(&l);
                s[14] = checksum(&s[..14]);
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        self.replace(img)
    }

    /// Takes `img` after parsing it again (with the same write-protect byte).
    fn replace(&mut self, img: Vec<u8>) -> Result<()> {
        let mut b = img;
        b.extend(self.wp);
        *self = Mdr::parse(&b)?;
        Ok(())
    }
}

/// Descriptor and data checksums of sector `s` made anew.
fn seal(s: &mut [u8]) {
    s[REC + 14] = checksum(&s[REC..REC + 14]);
    s[DCHK] = checksum(&s[DATA..DCHK]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(name: &str, start: u16, data: Vec<u8>) -> MdrFile {
        MdrFile {
            name: name.as_bytes().to_vec(),
            header: Some(MdrHeader { typ: 3, length: data.len() as u16, start, prog: NO_LINE, line: NO_LINE }),
            data,
        }
    }

    #[test]
    fn checksum_is_mod_255() {
        assert_eq!(checksum(&[0xFF]), 0);
        assert_eq!(checksum(&[0xFE, 1]), 0);
        assert_eq!(checksum(&[0xFE, 2]), 1);
        assert_eq!(checksum(&[0x80, 0x80]), 1);
    }

    #[test]
    fn blank_is_formatted() {
        let m = Mdr::blank(b"GAMES");
        let b = m.to_bytes();
        assert_eq!(b.len(), MDR_LEN);
        assert!(is_mdr(&b));
        let m = Mdr::parse(&b).unwrap();
        assert_eq!(m.label(), b"GAMES");
        assert_eq!((m.sectors(), m.entries().len(), m.free_bytes()), (254, 0, 254 * 512));
        assert_eq!((b[0], b[1], b[SECTOR_LEN + 1], b[253 * SECTOR_LEN + 1]), (1, 254, 253, 1));
        assert!(b[DATA..DCHK].iter().all(|&x| x == 0xFC));
        assert!(!m.read_only());
    }

    #[test]
    fn save_read_delete() {
        let mut m = Mdr::blank(b"T");
        let data: Vec<u8> = (0..1500u32).map(|i| (i * 7) as u8).collect();
        m.save(&code("prog", 32768, data.clone())).unwrap();
        assert_eq!(m.entries().len(), 1);
        let e = &m.entries()[0];
        assert_eq!((e.letter(), e.length, e.records.len()), ('B', 1500, 3));
        assert_eq!(m.read(0).unwrap(), data);
        assert_eq!(m.free_bytes(), 251 * 512);
        assert!(matches!(m.save(&code("prog", 0, vec![1])), Err(Error::Format(s)) if s == "File exists"));
        m.rename(0, b"other").unwrap();
        assert_eq!(trim(&m.entries()[0].name), b"other");
        m.set_params(0, 3, 40000, 0).unwrap();
        assert_eq!(m.entries()[0].header.unwrap().start, 40000);
        assert_eq!(m.read(0).unwrap(), data);
        m.set_label(b"NEWNAME").unwrap();
        assert_eq!(m.label(), b"NEWNAME");
        m.delete(&[0]).unwrap();
        assert!(m.entries().is_empty());
        assert_eq!(m.free_bytes(), 254 * 512);
    }

    #[test]
    fn exact_block_and_full() {
        let mut m = Mdr::blank(b"T");
        m.save(&code("a", 0, vec![5; 512 - HEADER_LEN])).unwrap();
        assert_eq!(m.entries()[0].records.len(), 1);
        assert_eq!(m.read(0).unwrap(), vec![5; 503]);
        let big = code("big", 0, vec![1; 65535]);
        assert_eq!(big.records(), 129);
        m.save(&big).unwrap();
        assert!(matches!(m.save(&code("big2", 0, vec![1; 65535])), Err(Error::DiskFull)));
    }

    #[test]
    fn write_protect_refuses() {
        let mut b = Mdr::blank(b"T").to_bytes();
        *b.last_mut().unwrap() = 1;
        let mut m = Mdr::parse(&b).unwrap();
        assert!(m.write_protected() && m.read_only());
        let e = m.save(&code("a", 0, vec![1])).unwrap_err();
        assert!(e.to_string().contains("write-protected"));
        assert!(m.set_label(b"X").is_err());
        assert_eq!(m.to_bytes(), b);
    }

    #[test]
    fn damage_is_reported() {
        let mut m = Mdr::blank(b"T");
        m.save(&code("a", 0, vec![9; 2000])).unwrap();
        m.save(&code("b", 0, vec![8; 100])).unwrap();
        let mut b = m.to_bytes();
        let i = m.entries()[0].records[1];
        b[i * SECTOR_LEN + DATA + 7] ^= 0x55;
        let m = Mdr::parse(&b).unwrap();
        assert_eq!(m.entries()[0].letter(), '?');
        assert!(m.read(0).is_err());
        assert_eq!(m.read(1).unwrap(), vec![8; 100]);
        assert!(m.read_only() && m.damaged());
        // damage in a free sector only: still writable
        let mut b = Mdr::blank(b"T").to_bytes();
        b[5 * SECTOR_LEN + DATA] ^= 1;
        b[6 * SECTOR_LEN + 3] ^= 1;
        let mut m = Mdr::parse(&b).unwrap();
        assert!(!m.read_only());
        assert_eq!(m.damaged_sectors(), 1);
        m.save(&code("a", 0, vec![1; 3000])).unwrap();
        assert_eq!(m.read(0).unwrap(), vec![1; 3000]);
        assert!(!m.entries()[0].records.contains(&6));
    }

    #[test]
    fn arbitrary_bytes_do_not_panic() {
        let mut seed = 0x1234_5678u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let base = {
            let mut m = Mdr::blank(b"T");
            m.save(&code("a", 0, vec![3; 4000])).unwrap();
            m.to_bytes()
        };
        for _ in 0..300 {
            let mut b = base.clone();
            for _ in 0..(next() % 400) {
                let p = next() as usize % b.len();
                b[p] = next() as u8;
            }
            if let Ok(mut m) = Mdr::parse(&b) {
                for i in 0..m.entries().len() {
                    let _ = m.read(i);
                    let _ = m.load_zx(i);
                }
                let _ = m.save(&code("zz", 0, vec![1; 700]));
                let _ = m.delete(&[0]);
            }
        }
        for len in [0, 543, 5430, 5431, MDR_LEN, MDR_LEN + 1] {
            let _ = Mdr::parse(&vec![0xFF; len]);
            assert!(!is_mdr(&vec![0; len]));
        }
    }

    #[test]
    fn zx_round_trip() {
        // a program of 20 bytes with 10 bytes of variables, autostart 10
        let mut body: Vec<u8> = (0..30).collect();
        body.extend_from_slice(&[0x80, 0xAA, 10, 0]);
        body.resize(256, 0);
        let f = ZxFile { name: b"boot    ".to_vec(), typ: b'B', start: 30, length: 20, sectors: 1, line: Some(10), body };
        let mut m = Mdr::blank(b"T");
        m.save(&MdrFile::from_zx(&f)).unwrap();
        let h = m.entries()[0].header.unwrap();
        assert_eq!((h.typ, h.length, h.prog, h.line, h.start), (0, 30, 20, 10, PROG));
        let back = m.load_zx(0).unwrap();
        assert_eq!((back.typ, back.start, back.length, back.line), (b'B', 30, 20, Some(10)));
        assert_eq!(back.data(), f.data());
        assert_eq!(basic_line(&back), 10);
    }
}
