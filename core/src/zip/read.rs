//! Central directory parser and entry reader.
//!
//! The archive itself is never loaded whole: `open` reads the end of the file and the central
//! directory, `read_entry` reads one local header and that entry's data.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;

use crate::image::MAX_IMAGE_BYTES;
use crate::{cp866_to_char, Error, Result};

pub(super) const SIG_LOCAL: &[u8; 4] = b"PK\x03\x04";
const SIG_CENTRAL: &[u8; 4] = b"PK\x01\x02";
const SIG_EOCD: &[u8; 4] = b"PK\x05\x06";
const SIG_ZIP64_EOCD: &[u8; 4] = b"PK\x06\x06";
const SIG_ZIP64_LOCATOR: &[u8; 4] = b"PK\x06\x07";

pub(super) const EOCD_LEN: usize = 22;
const ZIP64_EOCD_LEN: usize = 56;
const ZIP64_LOCATOR_LEN: usize = 20;
pub(super) const CENTRAL_LEN: usize = 46;
pub(super) const LOCAL_LEN: usize = 30;
const MAX_COMMENT: usize = 0xFFFF;

pub(super) const FLAG_ENCRYPTED: u16 = 0x0001;
pub(super) const FLAG_UTF8: u16 = 0x0800;

/// One central directory record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    /// Position in the central directory (and in [`ZipArchive::entries`]).
    pub index: usize,
    /// Name bytes exactly as stored.
    pub raw_name: Vec<u8>,
    /// Decoded name (UTF-8 if flag bit 11, else CP866), `\` replaced with `/`.
    pub name: String,
    pub is_dir: bool,
    pub method: u16,
    pub flags: u16,
    pub crc: u32,
    pub comp_size: u64,
    pub size: u64,
    pub dos_time: u16,
    pub dos_date: u16,
    /// Local header offset as stored (without [`ZipArchive`]'s prefix).
    pub local_offset: u64,
}

impl ZipEntry {
    /// The name read as CP437 (`\` as `/`), as other zip tools read one that does
    /// not say it is UTF-8; `None` when it does.
    pub fn name_cp437(&self) -> Option<String> {
        (self.flags & FLAG_UTF8 == 0).then(|| self.raw_name.iter().map(|&b| crate::cp437_to_char(b)).collect::<String>().replace('\\', "/"))
    }

    /// The name read as CP850 (`impressÆo` in CP437 is `impressão`), as a zip from
    /// a Western European DOS has it; `None` when it says it is UTF-8.
    pub fn name_cp850(&self) -> Option<String> {
        (self.flags & FLAG_UTF8 == 0).then(|| self.raw_name.iter().map(|&b| crate::cp850_to_char(b)).collect::<String>().replace('\\', "/"))
    }
}

/// One line of a directory listing inside the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipListItem {
    /// One path component.
    pub name: String,
    pub is_dir: bool,
    /// Entry index; `None` for a directory known only from file paths.
    pub entry: Option<usize>,
    pub size: u64,
    pub dos_time: u16,
    pub dos_date: u16,
}

#[derive(Debug, Clone)]
pub struct ZipArchive {
    pub path: PathBuf,
    pub entries: Vec<ZipEntry>,
    /// Archive comment from the end record.
    pub comment: Vec<u8>,
    /// Central directory offset as stored (add `prefix_len` for the file position).
    pub(crate) cd_offset: u64,
    /// Central directory size as stored (the writer rebuilds the directory from `records`).
    #[allow(dead_code)] // checked by the layout test only
    pub(crate) cd_size: u64,
    /// File position of the end record (`PK\x05\x06`).
    pub(crate) eocd_offset: u64,
    /// File position of the zip64 end record (`PK\x06\x06`), if any.
    pub(crate) zip64_eocd_offset: Option<u64>,
    /// Bytes before the archive that its stored offsets do not count (self-extractor stub etc.).
    pub(crate) prefix_len: u64,
    /// The archive has a zip64 end record or a zip64 extra field.
    pub(crate) zip64: bool,
    /// Central directory bytes as read; `records[i]` is entry i's whole record in it.
    pub(crate) central: Vec<u8>,
    pub(crate) records: Vec<Range<usize>>,
    /// A tar archive: each entry's `local_offset` is the position of its data
    /// (no local header, no CRC); never written.
    pub(crate) tar: bool,
    /// Read from its local headers, one after another (the central directory at
    /// the end did not match them): never written.
    pub(crate) walked: bool,
    /// A 7z or RAR archive: the entries are unpacked by their library; never written.
    pub(crate) other: Option<super::other::Other>,
}

fn bad(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

pub(super) fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// `len` bytes at `pos`; callers bound `len` before calling.
pub(super) fn read_at(f: &mut File, pos: u64, len: usize) -> Result<Vec<u8>> {
    f.seek(SeekFrom::Start(pos))?;
    let mut v = vec![0; len];
    f.read_exact(&mut v)?;
    Ok(v)
}

/// End record position in `tail`: the last one whose comment ends exactly at the end of the file,
/// else the last one whose comment fits (trailing junk after the archive).
fn find_eocd(tail: &[u8]) -> Option<usize> {
    if tail.len() < EOCD_LEN {
        return None;
    }
    let mut loose = None;
    for pos in (0..=tail.len() - EOCD_LEN).rev() {
        if &tail[pos..pos + 4] != SIG_EOCD {
            continue;
        }
        let end = pos + EOCD_LEN + u16_at(tail, pos + 20) as usize;
        if end == tail.len() {
            return Some(pos);
        }
        if end < tail.len() && loose.is_none() {
            loose = Some(pos);
        }
    }
    loose
}

pub(crate) fn decode_name(raw: &[u8], flags: u16) -> String {
    let s: String = if flags & FLAG_UTF8 != 0 {
        String::from_utf8_lossy(raw).into_owned()
    } else if let Some(s) = unflagged_utf8(raw) {
        s
    } else {
        raw.iter().map(|&b| cp866_to_char(b)).collect()
    };
    s.replace('\\', "/")
}

/// A name in UTF-8 that does not say so (7-Zip and Windows' own zip write
/// `ДЕКОВИДИЗАТОР3000.trd` so): valid UTF-8 whose other than ASCII letters
/// are all Cyrillic or Latin with accents. CP866 bytes seldom make valid
/// UTF-8, and then letters of other alphabets (`рап` is U+082F).
fn unflagged_utf8(raw: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(raw).ok()?;
    let ours = |c: char| c.is_ascii() || ('\u{00C0}'..='\u{024F}').contains(&c) || ('\u{0400}'..='\u{04FF}').contains(&c);
    (!s.is_ascii() && s.chars().all(ours)).then(|| s.to_string())
}

/// Values from the zip64 extra field (0x0001) for the fields that hold the 0xFFFF.. marker.
fn zip64_extra(extra: &[u8], size: &mut u64, comp: &mut u64, offset: &mut u64, disk_marked: bool) -> Result<()> {
    let mut p = 0;
    while p + 4 <= extra.len() {
        let id = u16_at(extra, p);
        let len = u16_at(extra, p + 2) as usize;
        let data = extra.get(p + 4..p + 4 + len).ok_or_else(|| bad("bad extra field"))?;
        if id == 0x0001 {
            let mut q = 0;
            for v in [size, comp, offset] {
                if *v == 0xFFFF_FFFF {
                    if q + 8 > data.len() {
                        return Err(bad("bad zip64 extra field"));
                    }
                    *v = u64_at(data, q);
                    q += 8;
                }
            }
            if disk_marked && q + 4 > data.len() {
                return Err(bad("bad zip64 extra field"));
            }
            return Ok(());
        }
        p += 4 + len;
    }
    Err(bad("zip64 extra field missing"))
}

struct End {
    entries: u64,
    cd_size: u64,
    cd_offset: u64,
    /// Where the central directory should end, counting the prefix.
    cd_end_pos: u64,
    zip64_pos: Option<u64>,
}

impl ZipArchive {
    /// Read the end record and the central directory of `path`.
    pub fn open(path: &Path) -> Result<ZipArchive> {
        Self::read_from(path, &mut File::open(path)?)
    }

    /// [`ZipArchive::open`] through the already open `f` of `path`. When the
    /// central directory at the end does not match the local headers (a broken
    /// archive glued after a whole one: zxart has such), the archive is read
    /// from its local headers at the start, as 7-Zip reads it.
    pub(crate) fn read_from(path: &Path, f: &mut File) -> Result<ZipArchive> {
        let len = f.metadata()?.len();
        if let Some(kind) = super::other::sniff(&read_at(f, 0, len.min(8) as usize)?) {
            return super::other::read_other(path, f, kind);
        }
        if len >= super::tar::BLOCK as u64 && super::tar::is_tar_head(&read_at(f, 0, super::tar::BLOCK)?) {
            return super::tar::read_tar(path, f);
        }
        let starts_local = len >= LOCAL_LEN as u64 && read_at(f, 0, 4)? == SIG_LOCAL;
        match Self::read_central(path, f, len) {
            Ok(z) if !starts_local || z.locals_match(f) => Ok(z),
            Ok(z) => Ok(Self::walk_locals(path, f, len)?.unwrap_or(z)),
            Err(e) if starts_local => Self::walk_locals(path, f, len)?.ok_or(e),
            Err(e) => Err(e),
        }
    }

    /// Whether the first entries' local headers are where the central
    /// directory says, with the same names.
    fn locals_match(&self, f: &mut File) -> bool {
        self.entries.iter().take(4).all(|e| {
            let Some(pos) = self.prefix_len.checked_add(e.local_offset) else { return false };
            match read_at(f, pos, LOCAL_LEN + e.raw_name.len()) {
                Ok(h) => &h[..4] == SIG_LOCAL && h[LOCAL_LEN..] == e.raw_name[..],
                Err(_) => false,
            }
        })
    }

    /// The entries from the local headers at the start, one after another, up
    /// to the first that is not one (or whose sizes come after its data);
    /// `None` when there is none.
    fn walk_locals(path: &Path, f: &mut File, len: u64) -> Result<Option<ZipArchive>> {
        let mut entries = Vec::new();
        let mut pos = 0u64;
        while let Ok(h) = read_at(f, pos, LOCAL_LEN) {
            let flags = u16_at(&h, 6);
            if &h[..4] != SIG_LOCAL || flags & 0x0008 != 0 {
                break;
            }
            let (comp_size, size) = (u32_at(&h, 18) as u64, u32_at(&h, 22) as u64);
            let (name_len, extra_len) = (u16_at(&h, 26) as usize, u16_at(&h, 28) as usize);
            let data = pos + (LOCAL_LEN + name_len + extra_len) as u64;
            if data + comp_size > len {
                break;
            }
            let raw_name = read_at(f, pos + LOCAL_LEN as u64, name_len)?;
            let name = decode_name(&raw_name, flags);
            entries.push(ZipEntry {
                index: entries.len(),
                raw_name,
                is_dir: name.ends_with('/'),
                name,
                method: u16_at(&h, 8),
                flags,
                crc: u32_at(&h, 14),
                comp_size,
                size,
                dos_time: u16_at(&h, 10),
                dos_date: u16_at(&h, 12),
                local_offset: pos,
            });
            pos = data + comp_size;
        }
        if entries.is_empty() {
            return Ok(None);
        }
        let mut z = ZipArchive::tar(path, entries, pos);
        (z.tar, z.walked) = (false, true);
        Ok(Some(z))
    }

    /// The archive as its end record and central directory say.
    fn read_central(path: &Path, f: &mut File, len: u64) -> Result<ZipArchive> {
        let tail_len = len.min((EOCD_LEN + MAX_COMMENT) as u64) as usize;
        let tail_start = len - tail_len as u64;
        let tail = read_at(f, tail_start, tail_len)?;
        let pos = find_eocd(&tail).ok_or_else(|| bad("not a zip archive"))?;
        let eocd_offset = tail_start + pos as u64;
        let e = &tail[pos..];
        let comment = e[EOCD_LEN..EOCD_LEN + u16_at(e, 20) as usize].to_vec();

        let end = Self::end_info(f, e, eocd_offset)?;
        let cd_stored_end = end.cd_offset.checked_add(end.cd_size).ok_or_else(|| bad("central directory out of range"))?;
        let prefix_len = end
            .cd_end_pos
            .checked_sub(cd_stored_end)
            .ok_or_else(|| bad("central directory out of range"))?;
        if end.cd_size > MAX_IMAGE_BYTES {
            return Err(Error::TooLarge);
        }
        let central = read_at(f, prefix_len + end.cd_offset, end.cd_size as usize)?;

        let cap = end.entries.min((central.len() / CENTRAL_LEN) as u64) as usize;
        let mut entries = Vec::with_capacity(cap);
        let mut records = Vec::with_capacity(cap);
        let mut zip64 = end.zip64_pos.is_some();
        let mut p = 0usize;
        for index in 0..end.entries {
            let r = central.get(p..p + CENTRAL_LEN).ok_or_else(|| bad("truncated central directory"))?;
            if &r[..4] != SIG_CENTRAL {
                return Err(bad("bad central directory record"));
            }
            let flags = u16_at(r, 8);
            let method = u16_at(r, 10);
            let dos_time = u16_at(r, 12);
            let dos_date = u16_at(r, 14);
            let crc = u32_at(r, 16);
            let mut comp_size = u32_at(r, 20) as u64;
            let mut size = u32_at(r, 24) as u64;
            let name_len = u16_at(r, 28) as usize;
            let extra_len = u16_at(r, 30) as usize;
            let comment_len = u16_at(r, 32) as usize;
            let disk = u16_at(r, 34);
            let mut local_offset = u32_at(r, 42) as u64;
            let rec_end = p + CENTRAL_LEN + name_len + extra_len + comment_len;
            if rec_end > central.len() {
                return Err(bad("truncated central directory"));
            }
            let name_at = p + CENTRAL_LEN;
            let raw_name = central[name_at..name_at + name_len].to_vec();
            let extra = &central[name_at + name_len..name_at + name_len + extra_len];
            if [size, comp_size, local_offset].contains(&0xFFFF_FFFF) || disk == 0xFFFF {
                zip64_extra(extra, &mut size, &mut comp_size, &mut local_offset, disk == 0xFFFF)?;
                zip64 = true;
            }
            let name = decode_name(&raw_name, flags);
            entries.push(ZipEntry {
                index: index as usize,
                raw_name,
                is_dir: name.ends_with('/'),
                name,
                method,
                flags,
                crc,
                comp_size,
                size,
                dos_time,
                dos_date,
                local_offset,
            });
            records.push(p..rec_end);
            p = rec_end;
        }

        Ok(ZipArchive {
            path: path.to_path_buf(),
            entries,
            comment,
            cd_offset: end.cd_offset,
            cd_size: end.cd_size,
            eocd_offset,
            zip64_eocd_offset: end.zip64_pos,
            prefix_len,
            zip64,
            central,
            records,
            tar: false,
            walked: false,
            other: None,
        })
    }

    /// A tar archive `path` of `len` bytes with `entries` (see [`ZipArchive::tar`]).
    pub(super) fn tar(path: &Path, entries: Vec<ZipEntry>, len: u64) -> ZipArchive {
        ZipArchive {
            path: path.to_path_buf(),
            entries,
            comment: Vec::new(),
            cd_offset: len,
            cd_size: 0,
            eocd_offset: len,
            zip64_eocd_offset: None,
            prefix_len: 0,
            zip64: false,
            central: Vec::new(),
            records: Vec::new(),
            tar: true,
            walked: false,
            other: None,
        }
    }

    /// A 7z or RAR archive `path` of `len` bytes with `entries`.
    pub(super) fn foreign(path: &Path, entries: Vec<ZipEntry>, len: u64, kind: super::other::Other) -> ZipArchive {
        let mut z = ZipArchive::tar(path, entries, len);
        (z.tar, z.other) = (false, Some(kind));
        z
    }

    /// The kind of archive, as the panel's info names it.
    pub fn kind_name(&self) -> &'static str {
        match self.other {
            Some(super::other::Other::SevenZ) => "7z archive",
            Some(super::other::Other::Rar) => "RAR archive",
            None if self.tar => "Tar archive",
            None => "Zip archive",
        }
    }

    /// The file position of entry `e`'s data, checked to end before the central
    /// directory (a tar's data has no local header and may run to the file's end).
    fn data_pos(&self, f: &mut File, e: &ZipEntry) -> Result<u64> {
        let cd_pos = self.prefix_len + self.cd_offset;
        let data_pos = if self.tar {
            e.local_offset
        } else {
            let pos = self.prefix_len.checked_add(e.local_offset).ok_or_else(|| bad("bad local header offset"))?;
            if pos.checked_add(LOCAL_LEN as u64).is_none_or(|end| end > cd_pos) {
                return Err(bad("bad local header offset"));
            }
            let h = read_at(f, pos, LOCAL_LEN)?;
            if &h[..4] != SIG_LOCAL {
                return Err(bad("bad local header"));
            }
            pos + (LOCAL_LEN + u16_at(&h, 26) as usize + u16_at(&h, 28) as usize) as u64
        };
        if data_pos.checked_add(e.comp_size).is_none_or(|end| end > cd_pos) {
            return Err(bad("entry data out of range"));
        }
        Ok(data_pos)
    }

    /// Entry count and central directory placement from the end record, or from the zip64
    /// end record when a locator precedes the end record.
    fn end_info(f: &mut File, e: &[u8], eocd_offset: u64) -> Result<End> {
        let disk = u16_at(e, 4);
        let cd_disk = u16_at(e, 6);
        let n_disk = u16_at(e, 8);
        let n = u16_at(e, 10);
        let cd_size = u32_at(e, 12);
        let cd_offset = u32_at(e, 16);
        let marked = n == 0xFFFF || n_disk == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF;

        let locator = match eocd_offset.checked_sub(ZIP64_LOCATOR_LEN as u64) {
            Some(lp) => {
                let l = read_at(f, lp, ZIP64_LOCATOR_LEN)?;
                (&l[..4] == SIG_ZIP64_LOCATOR).then_some((lp, l))
            }
            None => None,
        };
        let Some((loc_pos, l)) = locator else {
            if marked {
                return Err(bad("zip64 end record missing"));
            }
            if disk != 0 || cd_disk != 0 || n_disk != n {
                return Err(bad("multi-disk archives are not supported"));
            }
            return Ok(End {
                entries: n as u64,
                cd_size: cd_size as u64,
                cd_offset: cd_offset as u64,
                cd_end_pos: eocd_offset,
                zip64_pos: None,
            });
        };

        if u32_at(&l, 16) > 1 {
            return Err(bad("multi-disk archives are not supported"));
        }
        // Usually right before the locator; the stored offset does not count a prefix.
        let stored = u64_at(&l, 8);
        let mut rec = None;
        for cand in [loc_pos.checked_sub(ZIP64_EOCD_LEN as u64), Some(stored)].into_iter().flatten() {
            if cand.checked_add(ZIP64_EOCD_LEN as u64).is_none_or(|end| end > loc_pos) {
                continue;
            }
            let r = read_at(f, cand, ZIP64_EOCD_LEN)?;
            let fits = (cand + 12).checked_add(u64_at(&r, 4)).is_some_and(|end| end <= loc_pos);
            if &r[..4] == SIG_ZIP64_EOCD && fits {
                rec = Some((cand, r));
                break;
            }
        }
        let (rec_pos, r) = rec.ok_or_else(|| bad("bad zip64 end record"))?;
        let entries = u64_at(&r, 32);
        if u32_at(&r, 16) != 0 || u32_at(&r, 20) != 0 || u64_at(&r, 24) != entries {
            return Err(bad("multi-disk archives are not supported"));
        }
        Ok(End {
            entries,
            cd_size: u64_at(&r, 40),
            cd_offset: u64_at(&r, 48),
            cd_end_pos: rec_pos,
            zip64_pos: Some(rec_pos),
        })
    }

    /// Unpack entry `idx`, checking method, size limits and CRC.
    pub fn read_entry(&self, idx: usize) -> Result<Vec<u8>> {
        self.read_entry_max(idx, MAX_IMAGE_BYTES)
    }

    /// [`read_entry`](Self::read_entry) with a size limit of its own (a file
    /// copied out, not an image opened: a 32 MB SD card image in a release).
    pub fn read_entry_max(&self, idx: usize, max: u64) -> Result<Vec<u8>> {
        self.read_entry_as(idx, max, false).map(|(data, _)| data)
    }

    /// [`read_entry_max`](Self::read_entry_max) that keeps an entry whose data
    /// unpacked whole but does not match its size or CRC (the archive was put
    /// together badly: 7-Zip unpacks it too, with a CRC error): `true` then.
    pub fn read_entry_lenient(&self, idx: usize, max: u64) -> Result<(Vec<u8>, bool)> {
        self.read_entry_as(idx, max, true)
    }

    fn read_entry_as(&self, idx: usize, max: u64, lenient: bool) -> Result<(Vec<u8>, bool)> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such entry"))?;
        if let Some(kind) = self.other {
            return super::other::read_entry(self, e, kind, max).map(|d| (d, false));
        }
        if e.flags & FLAG_ENCRYPTED != 0 {
            return Err(bad("encrypted entries are not supported"));
        }
        if e.method != 0 && e.method != 8 {
            return Err(Error::Format(format!("compression method {} not supported", e.method)));
        }
        if e.size > max {
            return Err(Error::TooLarge);
        }
        let mut f = File::open(&self.path)?;
        let data_pos = self.data_pos(&mut f, e)?;
        let stored_size = if e.method == 0 && e.comp_size != e.size {
            if !lenient || e.comp_size > max {
                return Err(bad("size mismatch"));
            }
            e.comp_size
        } else {
            e.size
        };
        f.seek(SeekFrom::Start(data_pos))?;
        let src = (&mut f).take(e.comp_size);
        let mut out;
        if e.method == 0 {
            // `size` is at most `max` and the data fits before the central directory.
            out = Vec::with_capacity(stored_size as usize);
            src.take(stored_size).read_to_end(&mut out)?;
        } else {
            // Declared sizes are not trusted for the allocation; `read_to_end` grows it.
            let cap = e.size.min(e.comp_size.saturating_mul(16)).min(1 << 20);
            out = Vec::with_capacity(cap as usize);
            DeflateDecoder::new(src).take(max.saturating_add(1)).read_to_end(&mut out)?;
            if out.len() as u64 > max {
                return Err(Error::TooLarge);
            }
        }
        let damaged = if out.len() as u64 != e.size {
            Some("size mismatch")
        } else if !self.tar && crc32fast::hash(&out) != e.crc {
            Some("CRC mismatch")
        } else {
            None
        };
        match damaged {
            Some(why) if !lenient => Err(bad(why)),
            d => Ok((out, d.is_some())),
        }
    }

    /// Entry `idx` as a stream of its unpacked bytes (a very large entry is not
    /// held in memory). Method and flags are checked as in [`read_entry`](Self::read_entry);
    /// the CRC is not (the caller sees a damaged entry as a read error or a short stream).
    pub fn entry_reader(&self, idx: usize) -> Result<Box<dyn Read>> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such entry"))?;
        if let Some(kind) = self.other {
            return Ok(Box::new(std::io::Cursor::new(super::other::read_entry(self, e, kind, u64::MAX)?)));
        }
        if e.flags & FLAG_ENCRYPTED != 0 {
            return Err(bad("encrypted entries are not supported"));
        }
        if e.method != 0 && e.method != 8 {
            return Err(Error::Format(format!("compression method {} not supported", e.method)));
        }
        let mut f = File::open(&self.path)?;
        let data_pos = self.data_pos(&mut f, e)?;
        f.seek(SeekFrom::Start(data_pos))?;
        let src = std::io::BufReader::new(f).take(e.comp_size);
        if e.method == 0 {
            Ok(Box::new(src))
        } else {
            Ok(Box::new(DeflateDecoder::new(src).take(e.size)))
        }
    }

    /// Contents of `dir` (`""` or `"a/b/"`): files and subdirectories in archive order.
    /// Directories also come from file paths; repeated directories merge, and of two files
    /// with one path the first is shown.
    pub fn list(&self, dir: &str) -> Vec<ZipListItem> {
        let mut out: Vec<ZipListItem> = Vec::new();
        let mut dirs: HashMap<&str, usize> = HashMap::new();
        let mut files: HashSet<&str> = HashSet::new();
        for e in &self.entries {
            let Some(rest) = e.name.strip_prefix(dir) else { continue };
            match rest.find('/') {
                Some(i) => {
                    let part = &rest[..i];
                    if part.is_empty() {
                        continue;
                    }
                    let explicit = e.is_dir && rest.len() == i + 1;
                    if let Some(&k) = dirs.get(part) {
                        let item = &mut out[k];
                        if explicit && item.entry.is_none() {
                            item.entry = Some(e.index);
                            item.dos_time = e.dos_time;
                            item.dos_date = e.dos_date;
                        }
                        continue;
                    }
                    dirs.insert(part, out.len());
                    out.push(ZipListItem {
                        name: part.to_string(),
                        is_dir: true,
                        entry: explicit.then_some(e.index),
                        size: 0,
                        dos_time: if explicit { e.dos_time } else { 0 },
                        dos_date: if explicit { e.dos_date } else { 0 },
                    });
                }
                None => {
                    if rest.is_empty() || !files.insert(rest) {
                        continue;
                    }
                    out.push(ZipListItem {
                        name: rest.to_string(),
                        is_dir: false,
                        entry: Some(e.index),
                        size: e.size,
                        dos_time: e.dos_time,
                        dos_date: e.dos_date,
                    });
                }
            }
        }
        out
    }

    /// First entry whose stored name bytes are `raw_name`.
    pub fn find_entry(&self, raw_name: &[u8]) -> Option<&ZipEntry> {
        self.entries.iter().find(|e| e.raw_name == raw_name)
    }
}

// Declared outside `mod tests` so the path is relative to this file's folder,
// which exists on every OS (inside an inline module it goes through `read/tests/`,
// which only Windows resolves without the folders being there).
#[cfg(test)]
#[path = "../../tests/common/zipgen.rs"]
mod zipgen;

#[cfg(test)]
mod tests {
    #[test]
    fn utf8_names_without_the_flag() {
        let utf8 = "ДЕКОВИДИЗАТОР3000.trd".as_bytes();
        assert_eq!(super::decode_name(utf8, 0), "ДЕКОВИДИЗАТОР3000.trd");
        assert_eq!(super::decode_name("Frutolín.tap".as_bytes(), 0), "Frutolín.tap");
        // CP866 `рап.trd` is valid UTF-8 (U+082F): read as CP866.
        assert_eq!(super::decode_name(&[0xE0, 0xA0, 0xAF, b'.', b't', b'r', b'd'], 0), "рап.trd");
        // CP866 `ПРОГА` is not UTF-8.
        assert_eq!(super::decode_name(&[0x8F, 0x90, 0x8E, 0x83, 0x80], 0), "ПРОГА");
        assert_eq!(super::decode_name(b"a\\b.tap", 0), "a/b.tap");
    }

    use super::*;
    use super::zipgen::{ZEntry, ZipGen};

    fn open(g: &ZipGen) -> (tempfile::TempDir, ZipArchive) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("t.zip");
        g.write(&p);
        let z = ZipArchive::open(&p).unwrap();
        (d, z)
    }

    #[test]
    fn a_broken_archive_glued_after_a_whole_one_reads_as_the_first() {
        // Dropout.tap.zip of zxart.ee: a whole zip, then the central directory and
        // end record of another, whose entry is said to be at offset 0.
        let first = ZipGen::new().add(ZEntry::deflate(b"DropOut.tap", &[5; 1350])).build();
        let other = ZipGen::new().add(ZEntry::deflate(b"Dropout.TAP", &[6; 4390])).build();
        let cd = u32_at(&other, other.len() - 6) as usize;
        let mut bytes = first.clone();
        bytes.extend_from_slice(&other[cd..]);
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("glued.zip");
        std::fs::write(&p, &bytes).unwrap();
        let z = ZipArchive::open(&p).unwrap();
        let names: Vec<&str> = z.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["DropOut.tap"]);
        assert_eq!(z.read_entry(0).unwrap(), vec![5; 1350]);
        assert!(z.check_writable().is_err());
        // A whole archive is read from its central directory as before.
        assert!(!open(&two()).1.walked);
    }

    fn two() -> ZipGen {
        ZipGen::new().add(ZEntry::stored(b"a.trd", b"aaaa")).add(ZEntry::deflate(b"b/c.scl", &[7; 900]))
    }

    #[test]
    fn a_damaged_entry_is_kept_only_when_asked_and_only_whole() {
        // qlmag12.zip of zxart.ee: JGLOGO.jpg unpacks whole to 29,387 bytes, its
        // header says 29,354 and another CRC.
        let data: Vec<u8> = (0..3000u32).map(|i| (i * 7 % 251) as u8).collect();
        let g = ZipGen::new()
            .add(ZEntry::deflate(b"bad.jpg", &data).size(2967).crc(0xef6b_6bd9))
            .add(ZEntry::stored(b"short.txt", b"abcdef").size(4))
            .add(ZEntry::deflate(b"cut.bin", &data).raw(8, &super::zipgen::deflate(&data)[..40]));
        let (_d, z) = open(&g);
        assert!(z.read_entry_max(0, 1 << 20).is_err());
        assert_eq!(z.read_entry_lenient(0, 1 << 20).unwrap(), (data.clone(), true));
        // Stored, its sizes differ: what is stored.
        assert_eq!(z.read_entry_lenient(1, 1 << 20).unwrap(), (b"abcdef".to_vec(), true));
        // Cut short: not whole, not kept.
        assert!(z.read_entry_lenient(2, 1 << 20).is_err());
        // A sound one is not damaged.
        let (_d2, ok) = open(&two());
        assert!(!ok.read_entry_lenient(1, 1 << 20).unwrap().1);
    }

    #[test]
    fn layout_plain_prefix_zip64() {
        for (prefix, z64) in [(0usize, false), (100, false), (0, true), (37, true)] {
            let mut g = two().prefix(&vec![0xAB; prefix]).comment(b"note");
            if z64 {
                g = g.zip64();
            }
            let bytes = g.build();
            let (_d, z) = open(&g);
            assert_eq!(z.prefix_len, prefix as u64);
            assert_eq!(z.zip64, z64);
            assert_eq!(z.eocd_offset as usize, bytes.len() - EOCD_LEN - 4);
            assert_eq!(z.zip64_eocd_offset.is_some(), z64);
            let cd_pos = (z.prefix_len + z.cd_offset) as usize;
            assert_eq!(&bytes[cd_pos..cd_pos + z.cd_size as usize], &z.central[..]);
            assert_eq!(z.records.len(), 2);
            assert_eq!(z.records[0].start, 0);
            assert_eq!(z.records[1].end, z.central.len());
            for (r, e) in z.records.iter().zip(&z.entries) {
                assert_eq!(&z.central[r.start..r.start + 4], SIG_CENTRAL);
                assert_eq!(&z.central[r.start + CENTRAL_LEN..r.start + CENTRAL_LEN + e.raw_name.len()], &e.raw_name[..]);
            }
            assert_eq!(z.entries[1].local_offset, if z64 { 4 + 30 + 20 } else { 4 + 30 } + 5);
        }
    }
}
