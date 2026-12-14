//! Rebuilding an archive with one entry replaced.
//!
//! The other entries' local records are copied byte for byte; the archive is streamed
//! through a bounded buffer into a temp file next to it, which then replaces it.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::write::DeflateEncoder;
use flate2::Compression;

use super::read::{
    read_at, u16_at, ZipArchive, CENTRAL_LEN, EOCD_LEN, FLAG_ENCRYPTED, FLAG_UTF8, LOCAL_LEN, SIG_LOCAL,
};
use crate::image::atomic_write_with;
use crate::loc::changed_on_disk;
use crate::{Error, Result};

/// Offsets and sizes must stay below the 0xFFFFFFFF zip64 marker.
const MAX_U32: u64 = 0xFFFF_FFFE;

fn not_writable() -> Error {
    Error::Format("archive format not supported for writing".into())
}

fn bad_layout() -> Error {
    Error::Format("archive layout not supported for writing".into())
}

impl ZipArchive {
    /// Refuses zip64 archives, archives with a prefix (counted by the stored offsets or not)
    /// and archives with encrypted entries.
    pub fn check_writable(&self) -> Result<()> {
        // Where the first record (or the directory of an empty archive) starts; anything
        // before it would not be copied.
        let first = self.entries.iter().map(|e| e.local_offset).min().unwrap_or(self.cd_offset);
        if self.tar || self.other.is_some() {
            return Err(Error::ReadOnly);
        }
        if self.walked {
            return Err(not_writable());
        }
        if self.zip64
            || self.zip64_eocd_offset.is_some()
            || self.prefix_len != 0
            || first != 0
            || self.entries.iter().any(|e| e.flags & FLAG_ENCRYPTED != 0)
        {
            return Err(not_writable());
        }
        Ok(())
    }

    /// `(entry index, start, end)` of each local record in file order: from its offset to
    /// the next entry's offset, the last one to the central directory. Offsets must be
    /// strictly increasing and below the central directory, and each region must start with
    /// a local header whose name, extra and data fit in it (a data descriptor may follow in
    /// the remaining bytes), so no record is cut by copying.
    fn local_regions(&self, f: &mut File) -> Result<Vec<(usize, u64, u64)>> {
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by_key(|&i| self.entries[i].local_offset);
        let mut out = Vec::with_capacity(order.len());
        for (k, &i) in order.iter().enumerate() {
            let e = &self.entries[i];
            let start = e.local_offset;
            let end = order.get(k + 1).map_or(self.cd_offset, |&j| self.entries[j].local_offset);
            if end <= start || end - start < LOCAL_LEN as u64 {
                return Err(bad_layout());
            }
            let h = read_at(f, start, LOCAL_LEN)?;
            if &h[..4] != SIG_LOCAL {
                return Err(bad_layout());
            }
            let data_pos = start + (LOCAL_LEN + u16_at(&h, 26) as usize + u16_at(&h, 28) as usize) as u64;
            if data_pos.checked_add(e.comp_size).is_none_or(|data_end| data_end > end) {
                return Err(bad_layout());
            }
            out.push((i, start, end));
        }
        Ok(out)
    }
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// DOS `(time, date)` of `secs` since the Unix epoch (UTC), clamped to 1980..=2107.
pub(super) fn dos_datetime(secs: u64) -> (u16, u16) {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    if y < 1980 {
        return (0, (1 << 5) | 1);
    }
    if y > 2107 {
        return ((23 << 11) | (59 << 5) | 29, (127 << 9) | (12 << 5) | 31);
    }
    let rem = secs % 86_400;
    let time = ((rem / 3600) << 11) | (((rem / 60) % 60) << 5) | ((rem % 60) / 2);
    let date = (((y - 1980) as u32) << 9) | (m << 5) | d;
    (time as u16, date as u16)
}

/// DOS `(time, date)` now (UTC).
pub(crate) fn dos_now() -> (u16, u16) {
    dos_datetime(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
    e.write_all(data)?;
    Ok(e.finish()?)
}

/// Rebuilds `zip` with entry `raw_name` holding `data` (deflated). The entry must still have
/// `expect_crc` and `expect_size`, else `"Image changed on disk"`. Other entries' local
/// records are copied as they are; the archive comment is kept. On any error `zip` is left
/// untouched.
pub fn replace_entry(zip: &Path, raw_name: &[u8], expect_crc: u32, expect_size: u64, data: &[u8]) -> Result<()> {
    // One handle for the directory and the records, so both come from the same file.
    let mut src = File::open(zip)?;
    let z = ZipArchive::read_from(zip, &mut src)?;
    let target = z.find_entry(raw_name).ok_or_else(changed_on_disk)?;
    if target.crc != expect_crc || target.size != expect_size {
        return Err(changed_on_disk());
    }
    z.check_writable()?;
    let regions = z.local_regions(&mut src)?;
    let target = target.index;

    let comp = deflate(data)?;
    if data.len() as u64 > MAX_U32 || comp.len() as u64 > MAX_U32 {
        return Err(not_writable());
    }
    let crc = crc32fast::hash(data);
    let flags = z.entries[target].flags & FLAG_UTF8;
    let (time, date) = dos_now();

    // Fields shared by the new local header and central record, at local header offsets 4..26.
    let mut common = [0u8; 22];
    put16(&mut common, 0, 20); // version needed
    put16(&mut common, 2, flags);
    put16(&mut common, 4, 8); // deflate
    put16(&mut common, 6, time);
    put16(&mut common, 8, date);
    put32(&mut common, 10, crc as u64);
    put32(&mut common, 14, comp.len() as u64);
    put32(&mut common, 18, data.len() as u64);

    let eocd = read_at(&mut src, z.eocd_offset, EOCD_LEN + z.comment.len())?;

    // `move`: the source handle closes before the temp file is renamed over it.
    atomic_write_with(zip, move |out| {
        let mut w = BufWriter::new(out);
        let mut pos = 0u64;
        let mut offsets = vec![0u64; z.entries.len()];
        for &(i, start, end) in &regions {
            offsets[i] = pos;
            if i == target {
                let mut h = Vec::with_capacity(30 + raw_name.len());
                h.extend_from_slice(SIG_LOCAL);
                h.extend_from_slice(&common);
                h.extend_from_slice(&(raw_name.len() as u16).to_le_bytes());
                h.extend_from_slice(&0u16.to_le_bytes()); // extra length
                h.extend_from_slice(raw_name);
                w.write_all(&h)?;
                w.write_all(&comp)?;
                pos += (h.len() + comp.len()) as u64;
            } else {
                src.seek(SeekFrom::Start(start))?;
                let n = std::io::copy(&mut (&mut src).take(end - start), &mut w)?;
                if n != end - start {
                    return Err(Error::Format("truncated archive".into()));
                }
                pos += n;
            }
        }

        let cd_offset = pos;
        for (i, r) in z.records.iter().enumerate() {
            let old = &z.central[r.clone()];
            let mut rec = if i == target {
                let name_len = u16_at(old, 28) as usize;
                let extra_len = u16_at(old, 30) as usize;
                let comment_at = CENTRAL_LEN + name_len + extra_len;
                let mut rec = old[..CENTRAL_LEN + name_len].to_vec();
                rec.extend_from_slice(&old[comment_at..]);
                rec[6..28].copy_from_slice(&common);
                put16(&mut rec, 30, 0); // extra length
                rec
            } else {
                old.to_vec()
            };
            put32(&mut rec, 42, offsets[i]);
            w.write_all(&rec)?;
            pos += rec.len() as u64;
        }
        if pos > MAX_U32 {
            return Err(not_writable());
        }

        let mut end = eocd;
        put32(&mut end, 12, pos - cd_offset);
        put32(&mut end, 16, cd_offset);
        w.write_all(&end)?;
        w.flush()?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dos_datetime_utc() {
        // 2000-03-01 13:14:31 UTC.
        let (t, d) = dos_datetime(951_868_800 + 13 * 3600 + 14 * 60 + 31);
        assert_eq!(t, (13 << 11) | (14 << 5) | 15);
        assert_eq!(d, (20 << 9) | (3 << 5) | 1);
        // 2024-02-29 00:00:00 UTC.
        assert_eq!(dos_datetime(1_709_164_800), (0, (44 << 9) | (2 << 5) | 29));
        assert_eq!(dos_datetime(0), (0, (1 << 5) | 1));
    }
}
