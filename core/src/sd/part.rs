//! A partition window over an image file, with a one-block cache.
//!
//! fatfs does many small reads and writes (32-byte directory entries, 2..4-byte FAT
//! entries, 512-byte zero runs when formatting). `PartIo` serves them from one cached
//! block of [`BLOCK`] bytes (write-back), and passes whole aligned blocks straight to the
//! file. Nothing outside `start..start + len` is ever read or written.

use std::cell::Cell;
use std::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::rc::Rc;

pub(crate) const BLOCK: usize = 4096;

thread_local! {
    static BYTES_READ: Cell<u64> = const { Cell::new(0) };
}

/// Bytes this thread's `PartIo`s have read from their files.
pub(crate) fn bytes_read() -> u64 {
    BYTES_READ.with(Cell::get)
}

pub(crate) fn reset_bytes_read() {
    BYTES_READ.with(|c| c.set(0));
}

fn count_read(n: usize) {
    BYTES_READ.with(|c| c.set(c.get() + n as u64));
}

pub(crate) struct PartIo<F: Read + Write + Seek> {
    file: F,
    start: u64,
    len: u64,
    pos: u64,
    writable: bool,
    buf: Vec<u8>,
    /// Index of the block held in `buf` and its valid length.
    cached: Option<(u64, usize)>,
    dirty: bool,
    /// Block loads from the file left before reads fail (a loop in corrupt metadata);
    /// `None`: no limit. Only loads count, not the small reads the cached block serves.
    /// Shared, so an owner that keeps the `PartIo` inside fatfs can refill it per operation.
    loads_left: Option<Rc<Cell<u64>>>,
    /// Reads served from the cached block since the last load (with a budget, more than
    /// [`MAX_HITS_IN_ROW`] is a loop that never leaves that block).
    hits_in_row: u64,
    dots: Option<Rc<DotFix>>,
}

const DOT: &[u8; 11] = b".          ";
const DOTDOT: &[u8; 11] = b"..         ";
const ENTRY: usize = 32;

/// fatfs =0.3.6 writes a long-name entry before the `.` and `..` entries of a new folder,
/// so they are not its first two entries, where fsck and FAT drivers expect them.
/// `PartIo` notes where it writes those two names; once armed (the folder is made), its
/// next access puts them in the first two slots and drops the long-name entries. It
/// also points `..` of a folder in a FAT32 root at cluster 0, as the FAT spec says
/// (fatfs writes the root's cluster there).
#[derive(Default)]
pub(crate) struct DotFix {
    /// Partition offsets of written `.` (`false`) and `..` (`true`) names.
    seen: std::cell::RefCell<Vec<(u64, bool)>>,
    armed: Cell<bool>,
    /// The root folder's cluster on FAT32.
    pub(crate) root: Cell<Option<u32>>,
}

impl DotFix {
    pub(crate) fn arm(&self) {
        self.armed.set(true);
    }
}

/// The first cluster of 32-byte entry `e` (FAT32 high half included).
pub(crate) fn entry_cluster(e: &[u8]) -> u32 {
    u32::from(u16::from_le_bytes([e[20], e[21]])) << 16 | u32::from(u16::from_le_bytes([e[26], e[27]]))
}

/// Whether the 4 entries `e` are what fatfs =0.3.6 writes at the start of a new folder:
/// a long-name entry "." (one part), the `.` entry, a long-name entry "..", the `..` entry.
pub(crate) fn is_fatfs_dots(e: &[u8]) -> bool {
    let lfn = |s: &[u8], name: &[u8]| {
        s[0] == 0x41 && s[11] == 0x0F && s[1..1 + 2 * name.len()].chunks(2).map(|c| c[0]).eq(name.iter().copied())
    };
    let dir = |s: &[u8], name: &[u8; 11]| &s[..11] == name && s[11] & 0x10 != 0;
    e.len() >= 4 * ENTRY
        && lfn(&e[..ENTRY], b".")
        && dir(&e[ENTRY..], DOT)
        && lfn(&e[2 * ENTRY..], b"..")
        && dir(&e[3 * ENTRY..], DOTDOT)
}

/// Reads one cached block may serve in a row. A legitimate scan moves on to another
/// block after at most a few thousand (4096 bytes, entries of 2 bytes and up).
pub(crate) const MAX_HITS_IN_ROW: u64 = 1 << 20;

fn too_many_reads() -> Error {
    Error::other("SD image is corrupt (too many reads)")
}

impl<F: Read + Write + Seek> PartIo<F> {
    /// `len` bytes of `file` from `start`. A read-only `PartIo` refuses every write, so
    /// fatfs's unmount bookkeeping can never touch the image.
    pub(crate) fn new(file: F, start: u64, len: u64, writable: bool) -> Self {
        PartIo {
            file,
            start,
            len,
            pos: 0,
            writable,
            buf: vec![0; BLOCK],
            cached: None,
            dirty: false,
            loads_left: None,
            hits_in_row: 0,
            dots: None,
        }
    }

    /// Puts the `.` and `..` entries of new folders first (see [`DotFix`]).
    pub(crate) fn with_dot_fix(mut self, fix: Rc<DotFix>) -> Self {
        self.dots = Some(fix);
        self
    }

    /// The armed [`DotFix`]: each new folder's `.` and `..`, written after a long-name
    /// entry each (at 32 and 96 of the folder), move to 0 and 32; the two slots after
    /// them become free.
    fn apply_dots(&mut self) -> io::Result<()> {
        let Some(fix) = self.dots.clone() else { return Ok(()) };
        if !fix.armed.replace(false) {
            return Ok(());
        }
        let seen = std::mem::take(&mut *fix.seen.borrow_mut());
        let pos = self.pos;
        let e = ENTRY as u64;
        let r = seen.windows(2).try_for_each(|w| match *w {
            [(dot, false), (dotdot, true)] if dot >= e && dotdot == dot + 2 * e => {
                self.fix_dots_at(dot - e, fix.root.get()).map(drop)
            }
            _ => Ok(()),
        });
        self.pos = pos;
        r
    }

    /// Puts `.` and `..` first in the folder whose first cluster is at `at` if fatfs
    /// =0.3.6 made it (see [`is_fatfs_dots`]), and points its `..` at cluster 0 when it
    /// names `root` (the FAT32 root folder's cluster); whether anything changed.
    pub(crate) fn fix_dots_at(&mut self, at: u64, root: Option<u32>) -> io::Result<bool> {
        if at + 5 * ENTRY as u64 > self.len {
            return Ok(false);
        }
        let mut e = [0u8; 5 * ENTRY];
        self.pos = at;
        self.read_exact(&mut e)?;
        let mut out = [0u8; 4 * ENTRY];
        out.copy_from_slice(&e[..4 * ENTRY]);
        let reorder = is_fatfs_dots(&out);
        if reorder {
            out[..ENTRY].copy_from_slice(&e[ENTRY..2 * ENTRY]);
            out[ENTRY..2 * ENTRY].copy_from_slice(&e[3 * ENTRY..4 * ENTRY]);
            // Free slots: the end mark when nothing follows, else deleted entries.
            out[2 * ENTRY..].fill(0);
            if e[4 * ENTRY] != 0 {
                out[2 * ENTRY] = 0xE5;
                out[3 * ENTRY] = 0xE5;
            }
        }
        let dotdot = &mut out[ENTRY..2 * ENTRY];
        let to_root = &dotdot[..11] == DOTDOT && root.is_some_and(|r| r != 0 && entry_cluster(dotdot) == r);
        if to_root {
            dotdot[20..22].fill(0);
            dotdot[26..28].fill(0);
        }
        if !(reorder || to_root) {
            return Ok(false);
        }
        self.pos = at;
        self.write_all(&out)?;
        Ok(true)
    }

    /// Fails reads after `n` block loads from the file.
    #[cfg(test)]
    pub(crate) fn with_read_budget(self, n: u64) -> Self {
        self.with_shared_budget(Rc::new(Cell::new(n)))
    }

    /// Fails reads when `left` block loads are used up; the caller may refill it.
    pub(crate) fn with_shared_budget(mut self, left: Rc<Cell<u64>>) -> Self {
        self.loads_left = Some(left);
        self
    }

    /// One block load from the file is about to happen: takes it from the budget.
    fn take_load(&mut self) -> io::Result<()> {
        self.hits_in_row = 0;
        if let Some(left) = &self.loads_left {
            if left.get() == 0 {
                return Err(too_many_reads());
            }
            left.set(left.get() - 1);
        }
        Ok(())
    }

    /// A read the cached block serves.
    fn take_hit(&mut self) -> io::Result<()> {
        if self.loads_left.is_some() {
            self.hits_in_row += 1;
            if self.hits_in_row > MAX_HITS_IN_ROW {
                return Err(too_many_reads());
            }
        }
        Ok(())
    }

    fn block_len(&self, blk: u64) -> usize {
        (self.len - blk * BLOCK as u64).min(BLOCK as u64) as usize
    }

    fn flush_block(&mut self) -> io::Result<()> {
        if let (true, Some((blk, n))) = (self.dirty, self.cached) {
            self.file.seek(SeekFrom::Start(self.start + blk * BLOCK as u64))?;
            self.file.write_all(&self.buf[..n])?;
            self.dirty = false;
        }
        Ok(())
    }

    fn load(&mut self, blk: u64) -> io::Result<()> {
        if matches!(self.cached, Some((b, _)) if b == blk) {
            return self.take_hit();
        }
        self.take_load()?;
        self.flush_block()?;
        self.cached = None;
        let n = self.block_len(blk);
        self.file.seek(SeekFrom::Start(self.start + blk * BLOCK as u64))?;
        read_full(&mut self.file, &mut self.buf[..n])?;
        self.cached = Some((blk, n));
        Ok(())
    }

    /// Drops the cached block if it lies in `from..to` (partition offsets); flushes first.
    fn forget_range(&mut self, from: u64, to: u64) -> io::Result<()> {
        if let Some((blk, _)) = self.cached {
            let at = blk * BLOCK as u64;
            if at < to && at + BLOCK as u64 > from {
                self.flush_block()?;
                self.cached = None;
            }
        }
        Ok(())
    }

    /// Whole blocks from `pos` that `want` bytes cover, when `pos` is block-aligned.
    fn direct_len(&self, want: usize) -> usize {
        if !self.pos.is_multiple_of(BLOCK as u64) || want < BLOCK {
            return 0;
        }
        let room = self.len - self.pos;
        let n = (want as u64).min(room) / BLOCK as u64 * BLOCK as u64;
        n as usize
    }
}

fn read_full(f: &mut impl Read, buf: &mut [u8]) -> io::Result<()> {
    let mut done = 0;
    while done < buf.len() {
        match f.read(&mut buf[done..]) {
            Ok(0) => return Err(Error::new(ErrorKind::UnexpectedEof, "image is shorter than its partition")),
            Ok(n) => {
                count_read(n);
                done += n;
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

impl<F: Read + Write + Seek> Read for PartIo<F> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || out.is_empty() {
            return Ok(0);
        }
        self.apply_dots()?;
        let direct = self.direct_len(out.len());
        if direct > 0 {
            self.take_load()?;
            self.forget_range(self.pos, self.pos + direct as u64)?;
            self.file.seek(SeekFrom::Start(self.start + self.pos))?;
            read_full(&mut self.file, &mut out[..direct])?;
            self.pos += direct as u64;
            return Ok(direct);
        }
        let blk = self.pos / BLOCK as u64;
        self.load(blk)?;
        let off = (self.pos % BLOCK as u64) as usize;
        let n = (self.block_len(blk) - off).min(out.len());
        out[..n].copy_from_slice(&self.buf[off..off + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl<F: Read + Write + Seek> Write for PartIo<F> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if !self.writable {
            return Err(Error::new(ErrorKind::PermissionDenied, "SD image is open read-only"));
        }
        if data.is_empty() {
            return Ok(0);
        }
        if self.pos >= self.len {
            return Err(Error::new(ErrorKind::WriteZero, "write past the end of the partition"));
        }
        self.apply_dots()?;
        if let Some(fix) = &self.dots {
            if data == DOT || data == DOTDOT {
                fix.seen.borrow_mut().push((self.pos, data == DOTDOT));
            }
        }
        let direct = self.direct_len(data.len());
        if direct > 0 {
            self.forget_range(self.pos, self.pos + direct as u64)?;
            self.file.seek(SeekFrom::Start(self.start + self.pos))?;
            self.file.write_all(&data[..direct])?;
            self.pos += direct as u64;
            return Ok(direct);
        }
        let blk = self.pos / BLOCK as u64;
        self.load(blk)?;
        let off = (self.pos % BLOCK as u64) as usize;
        let n = (self.block_len(blk) - off).min(data.len());
        self.buf[off..off + n].copy_from_slice(&data[..n]);
        self.dirty = true;
        self.pos += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.apply_dots()?;
        self.flush_block()?;
        if self.writable {
            self.file.flush()?;
        }
        Ok(())
    }
}

impl<F: Read + Write + Seek> Seek for PartIo<F> {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        let (base, d) = match p {
            SeekFrom::Start(n) => {
                self.pos = n;
                return Ok(n);
            }
            SeekFrom::Current(d) => (self.pos, d),
            SeekFrom::End(d) => (self.len, d),
        };
        self.pos = base
            .checked_add_signed(d)
            .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "seek outside the partition"))?;
        Ok(self.pos)
    }
}

impl<F: Read + Write + Seek> Drop for PartIo<F> {
    fn drop(&mut self) {
        let _ = self.apply_dots();
        let _ = self.flush_block();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn part(bytes: Vec<u8>, start: u64, len: u64) -> PartIo<Cursor<Vec<u8>>> {
        PartIo::new(Cursor::new(bytes), start, len, true)
    }

    #[test]
    fn reads_stay_inside_the_window() {
        let data: Vec<u8> = (0..20_000u32).map(|i| i as u8).collect();
        let mut p = part(data.clone(), 1000, 10_000);
        let mut all = Vec::new();
        p.read_to_end(&mut all).unwrap();
        assert_eq!(all, &data[1000..11_000]);
        p.seek(SeekFrom::Start(4090)).unwrap();
        let mut b = [0u8; 12];
        p.read_exact(&mut b).unwrap();
        assert_eq!(b, data[5090..5102]);
        assert_eq!(p.seek(SeekFrom::End(-1)).unwrap(), 9999);
        assert!(p.seek(SeekFrom::Current(-20_000)).is_err());
    }

    #[test]
    fn small_and_block_writes_land_in_place() {
        let mut p = part(vec![0; 3 * BLOCK + 512], 512, 3 * BLOCK as u64);
        p.seek(SeekFrom::Start(10)).unwrap();
        p.write_all(b"abc").unwrap();
        p.seek(SeekFrom::Start(BLOCK as u64)).unwrap();
        p.write_all(&vec![7u8; BLOCK + 5]).unwrap();
        p.seek(SeekFrom::Start(11)).unwrap();
        let mut b = [0u8; 2];
        p.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"bc");
        assert!(p.seek(SeekFrom::Start(3 * BLOCK as u64)).is_ok() && p.write(b"x").is_err());
        p.flush().unwrap();
        let inner = std::mem::replace(&mut p.file, Cursor::new(Vec::new())).into_inner();
        assert_eq!(&inner[522..525], b"abc");
        assert!(inner[512 + BLOCK..512 + 2 * BLOCK + 5].iter().all(|&x| x == 7));
        assert_eq!(inner[512 + 2 * BLOCK + 5], 0);
    }

    #[test]
    fn read_only_refuses_writes() {
        let mut p = PartIo::new(Cursor::new(vec![0u8; 8192]), 0, 8192, false);
        assert_eq!(p.write(b"x").unwrap_err().kind(), ErrorKind::PermissionDenied);
    }

    #[test]
    fn read_budget_counts_block_loads() {
        let mut p = part(vec![0; 3 * BLOCK], 0, 3 * BLOCK as u64).with_read_budget(3);
        let mut b = [0u8; 4];
        // Many small reads of the cached block cost nothing.
        for _ in 0..10_000 {
            p.seek(SeekFrom::Start(8)).unwrap();
            p.read_exact(&mut b).unwrap();
        }
        // Block 1, a direct read of block 2: the 3 loads are used up.
        p.seek(SeekFrom::Start(BLOCK as u64)).unwrap();
        p.read_exact(&mut b).unwrap();
        p.seek(SeekFrom::Start(2 * BLOCK as u64)).unwrap();
        p.read_exact(&mut vec![0u8; BLOCK]).unwrap();
        p.seek(SeekFrom::Start(0)).unwrap();
        assert_eq!(p.read(&mut b).unwrap_err().to_string(), "SD image is corrupt (too many reads)");
    }

    #[test]
    fn endless_reads_of_one_cached_block_stop() {
        let mut p = part(vec![0; BLOCK], 0, BLOCK as u64).with_read_budget(10);
        let mut b = [0u8; 4];
        let mut n = 0u64;
        let err = loop {
            p.seek(SeekFrom::Start(0)).unwrap();
            match p.read_exact(&mut b) {
                Ok(()) => n += 1,
                Err(e) => break e,
            }
        };
        assert_eq!(n, MAX_HITS_IN_ROW + 1);
        assert_eq!(err.to_string(), "SD image is corrupt (too many reads)");
        // Without a budget there is no limit.
        let mut p = part(vec![0; BLOCK], 0, BLOCK as u64);
        for _ in 0..MAX_HITS_IN_ROW + 10 {
            p.seek(SeekFrom::Start(0)).unwrap();
            p.read_exact(&mut b).unwrap();
        }
    }

    #[test]
    fn short_file_is_an_error() {
        let mut p = part(vec![1; 100], 0, 8192);
        let mut b = [0u8; 10];
        assert_eq!(p.read(&mut b).unwrap_err().kind(), ErrorKind::UnexpectedEof);
    }
}
