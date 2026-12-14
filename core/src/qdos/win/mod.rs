//! Sinclair QL hard-disk images with the QLWA ("QL WinAccess") file system:
//! `QXL.WIN` of QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx.
//!
//! The image is groups of `spg` sectors of 512 bytes, group `g` at byte
//! `g × spg × 512` (no partition offset on the images seen). Sector 0
//! (big-endian; qxltool `qxltool.h` `HEADER`, sQLux `QDisk.c`):
//! 0 `QLWA`, 4 name length (word), 6 name (20, space padded), 0x1A spare,
//! 0x1C format random, 0x1E update count, 0x20 interleave, 0x22 sectors per
//! group, 0x24 sectors per track, 0x26 tracks per cylinder, 0x28 cylinders,
//! 0x2A groups, 0x2C free groups, 0x2E sectors per map, 0x30 maps, 0x32 first
//! free group, 0x34 root directory group, 0x36 root directory length (long,
//! its 64-byte header slot included), 0x3A first sector of the partition
//! (long), 0x3E park cylinder; from 0x40 the map, a word per group: the next
//! group of the chain the group is in, 0 at its end (group 0 is the header
//! and map, chained through as many groups as the map needs; free groups
//! are chained from 0x32).
//!
//! A file (a directory too) is a chain of groups from its first group, which
//! is the "file number" word (0x3A) of its directory entry; its first 64
//! bytes are a header slot, then its data. Directory entries are the 64-byte
//! QDOS entries of a floppy (length with the header, access, type, data
//! space, extra, name 2 + 36, dates, version, first group); length 0 is a
//! deleted entry. A type 255 entry is a subdirectory, whose entries carry the
//! whole name, the directory's own name and `_` in front (`dd_file`): the
//! rows show the name without that prefix.
//!
//! An image up to the image limit is held in memory; a larger file is read
//! where it lies (the map and the directory tree when opened, a file's
//! groups when it is read), refusing (`Changed`) once the file changed.
//! Every chain is followed only as far as its length needs, each group
//! checked to be inside the disk and met once.
//!
//! Writes (see the `write` module) are allowed when the opening check found
//! the disk whole: every directory listed, no damaged entry, no group in two
//! chains, the free chain as long as its count says. Otherwise the disk is
//! read only and [`QlWin::read_only_why`] says why.

mod write;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::{be16, be32, write::trim, QdosEntry, QdosFile, ENTRY_LEN, HEADER_LEN, TYPE_DIR};
use crate::bsdos::{Folder, Loc};
use crate::sd::{self, SdStamp};
use crate::{Error, Result};

pub use write::{sanitize_volume, BLANK_SIZES_MB, BLANK_SIZE_DEFAULT};

pub const SIGNATURE: &[u8; 4] = b"QLWA";
pub const SECTOR: usize = 512;
/// The header before the map.
pub const HEADER_BYTES: usize = 0x40;
/// Bytes of the volume name.
pub const VOLUME_NAME_LEN: usize = 20;

/// Folders deeper than this are not followed.
const MAX_DEPTH: usize = 64;
/// A directory longer than this is taken for a damaged one.
const MAX_DIR_BYTES: usize = 16 * 1024 * 1024;
/// At most this many directories are indexed, at most this many of their
/// bytes read, when an image is opened (damaged metadata stays bounded).
const MAX_DIRS: usize = 65536;
const MAX_TREE_BYTES: usize = 64 * 1024 * 1024;

fn bad(msg: &str) -> Error {
    Error::Format(format!("QXL.WIN: {msg}"))
}

/// A QLWA image by its signature (`QLWA` and a whole header); `parse`
/// checks the rest, so a damaged one still says why.
pub fn is_win(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER_BYTES && bytes.starts_with(SIGNATURE)
}

/// True if the file at `path` starts with `QLWA`.
pub fn probe_file(path: &Path) -> bool {
    let mut b = [0u8; 4];
    File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == SIGNATURE
}

#[derive(Debug, Clone)]
enum Store {
    Mem(Vec<u8>),
    /// A file read where it lies; `stamp` as it was when opened. Groups
    /// written since are in `dirty` (whole groups) until a commit; the map
    /// and header as they are on disk are kept to write only what changed.
    File {
        path: PathBuf,
        stamp: SdStamp,
        dirty: BTreeMap<usize, Vec<u8>>,
        /// Groups in the order they were written (a group again: its last place counts).
        order: Vec<usize>,
        disk_map: Vec<u16>,
        disk_head: Box<[u8; HEADER_BYTES]>,
    },
}

/// Where bytes come from while one call reads.
enum Src<'a> {
    Mem(&'a [u8]),
    /// The file, with the groups changed in memory over it (`gb` bytes each).
    File { f: File, dirty: &'a BTreeMap<usize, Vec<u8>>, gb: usize },
}

fn file_read(f: &mut File, at: u64, out: &mut [u8]) -> Result<()> {
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(out).map_err(|e| match e.kind() {
        std::io::ErrorKind::UnexpectedEof => bad("past the end of the image"),
        _ => e.into(),
    })
}

impl Src<'_> {
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Result<()> {
        match self {
            Src::Mem(b) => {
                let from = usize::try_from(at).map_err(|_| bad("past the end of the image"))?;
                let s = from.checked_add(out.len()).and_then(|to| b.get(from..to)).ok_or_else(|| bad("past the end of the image"))?;
                out.copy_from_slice(s);
                Ok(())
            }
            Src::File { f, dirty, gb } => {
                if dirty.is_empty() {
                    return file_read(f, at, out);
                }
                // Piece by piece: a changed group from memory, the rest from the file.
                let gb = *gb as u64;
                let mut done = 0usize;
                while done < out.len() {
                    let pos = at + done as u64;
                    let g = (pos / gb) as usize;
                    let off = (pos % gb) as usize;
                    let n = (out.len() - done).min(gb as usize - off);
                    match dirty.get(&g) {
                        Some(d) => out[done..done + n].copy_from_slice(&d[off..off + n]),
                        None => file_read(f, pos, &mut out[done..done + n])?,
                    }
                    done += n;
                }
                Ok(())
            }
        }
    }
}

/// What a row of a directory is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    File,
    /// A directory of the tree.
    Dir(usize),
    /// A directory the tree stopped short of (depth or count limits).
    Unindexed,
}

const NOT_INDEXED_WHY: &str = "folder not indexed (nested too deep or too many folders)";

/// One directory of the tree.
#[derive(Debug, Clone)]
struct Dir {
    first: u16,
    /// Bytes, the header slot included.
    len: usize,
    /// Index of the directory holding it (the root: itself).
    parent: usize,
    /// Its entry's slot in the parent (0 for the root).
    slot: usize,
    /// The name as stored (the whole path, `_` between levels); empty for the root.
    full: Vec<u8>,
    /// The name shown (without the parent's prefix).
    short: Vec<u8>,
    /// Its entries were read when the tree was built (its subdirectories are in it).
    listed: bool,
}

/// The fields of sector 0 the reader uses.
#[derive(Debug, Clone)]
struct Header {
    label: Vec<u8>,
    spg: usize,
    groups: usize,
    /// Free groups, as recorded (may exceed `groups` on a damaged disk).
    free: usize,
    first_free: u16,
    /// Sectors of the map (0: not given).
    spm: usize,
    root: u16,
    root_len: usize,
    update: u16,
    random: u16,
}

impl Header {
    fn read(h: &[u8], file_len: u64) -> Result<Header> {
        if !is_win(h) {
            return Err(bad("no QLWA signature"));
        }
        let nl = (be16(h, 4) as usize).min(VOLUME_NAME_LEN);
        let spg = be16(h, 0x22) as usize;
        let groups = be16(h, 0x2A) as usize;
        let root = be16(h, 0x34);
        let root_len = be32(h, 0x36) as usize;
        if spg == 0 {
            return Err(bad("no sectors per group"));
        }
        if groups < 2 || ((HEADER_BYTES + 2 * groups) as u64) > file_len {
            return Err(bad("map larger than the image"));
        }
        // The map fits the sectors given to it (when given: qxltool and SMSQ/E do).
        let spm = be16(h, 0x2E) as usize;
        if spm != 0 && HEADER_BYTES + 2 * groups > spm * SECTOR {
            return Err(bad("map larger than its sectors"));
        }
        if root == 0 || root as usize >= groups {
            return Err(bad("root directory outside the disk"));
        }
        if !(ENTRY_LEN..=MAX_DIR_BYTES).contains(&root_len) {
            return Err(bad("bad root directory length"));
        }
        Ok(Header {
            label: trim(&h[6..6 + nl]).to_vec(),
            spg,
            groups,
            free: be16(h, 0x2C) as usize,
            first_free: be16(h, 0x32),
            spm,
            root,
            root_len,
            update: be16(h, 0x1E),
            random: be16(h, 0x1C),
        })
    }

    /// Groups the header and map take, from group 0 (sectors of the map
    /// as recorded, or as many as the map needs).
    fn map_groups(&self) -> usize {
        let spm = if self.spm != 0 { self.spm } else { (HEADER_BYTES + 2 * self.groups).div_ceil(SECTOR) };
        spm.div_ceil(self.spg).max(1)
    }
}

/// A QLWA hard-disk image, with the directory the panel is in.
#[derive(Debug, Clone)]
pub struct QlWin {
    store: Store,
    len: u64,
    /// Sector 0's first 64 bytes as they are now.
    raw: Box<[u8; HEADER_BYTES]>,
    head: Box<Header>,
    map: Vec<u16>,
    /// The tree; `dirs[0]` is the root.
    dirs: Vec<Dir>,
    /// The directory shown.
    at: usize,
    entries: Vec<QdosEntry>,
    /// What each row is.
    rows: Vec<Row>,
    /// The directory slot of each row.
    slots: Vec<usize>,
    /// Why nothing may be written (`None`: the disk checked whole).
    block: Option<&'static str>,
    /// While a write runs: each group written, as it was before (`None`: not
    /// there), to undo the call if it fails part way.
    undo: Option<Vec<(usize, Option<Vec<u8>>)>>,
    /// Entries the last rename moved into the renamed folder or another one.
    moved: usize,
}

/// Groups of a disk by use ([`QlWin::group_use`]); they add up to all groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupUse {
    /// The header and map.
    pub map: usize,
    /// Files and directories.
    pub used: usize,
    /// In the free chain.
    pub free: usize,
    /// In no chain (lost to the disk until a check finds them).
    pub lost: usize,
}

/// The layout of an image read from borrowed bytes, before they are kept.
pub struct Layout {
    raw: Box<[u8; HEADER_BYTES]>,
    head: Header,
    map: Vec<u16>,
    dirs: Vec<Dir>,
    entries: Vec<QdosEntry>,
    rows: Vec<Row>,
    slots: Vec<usize>,
    block: Option<&'static str>,
}

/// `name` without `prefix_` in front (ASCII case ignored, as QDOS finds
/// names); as it is when it has no such prefix.
fn short_name(name: &[u8], prefix: &[u8]) -> Vec<u8> {
    if has_prefix(name, prefix) {
        name[prefix.len() + 1..].to_vec()
    } else {
        name.to_vec()
    }
}

/// `name` starts with `prefix_` and has more after it (ASCII case ignored).
fn has_prefix(name: &[u8], prefix: &[u8]) -> bool {
    let p = prefix.len();
    p > 0 && name.len() > p + 1 && name[..p].eq_ignore_ascii_case(prefix) && name[p] == b'_'
}

/// Entries of a directory: slot and entry, names as stored.
type Listing = Vec<(usize, QdosEntry)>;

/// A set of groups.
struct Groups(Vec<u64>);

impl Groups {
    fn new(n: usize) -> Groups {
        Groups(vec![0; n.div_ceil(64)])
    }

    fn has(&self, g: usize) -> bool {
        self.0[g / 64] & (1 << (g % 64)) != 0
    }

    fn put(&mut self, g: usize) {
        self.0[g / 64] |= 1 << (g % 64);
    }
}

struct Meta<'a> {
    head: &'a Header,
    map: &'a [u16],
    len: u64,
}

/// What the tree walk found besides the directories.
struct Found {
    /// Every chain met: (first group, bytes).
    chains: Vec<(u16, usize)>,
    /// Something could not be read or checked (a damaged entry or
    /// directory, the walk's limits).
    incomplete: bool,
}

impl Meta<'_> {
    fn group_bytes(&self) -> usize {
        self.head.spg * SECTOR
    }

    /// Bytes the disk can hold, at most the image's.
    fn disk_bytes(&self) -> usize {
        let groups = (self.head.groups as u64).saturating_mul(self.group_bytes() as u64);
        groups.min(self.len).min(u32::MAX as u64) as usize
    }

    /// The groups holding `len` bytes from group `first`: each inside the
    /// disk, none twice, the chain long enough.
    fn chain(&self, first: u16, len: usize) -> Result<Vec<usize>> {
        let need = len.div_ceil(self.group_bytes());
        if need > self.head.groups {
            return Err(bad("file longer than the disk"));
        }
        let mut seen = Groups::new(self.head.groups);
        let mut out = Vec::with_capacity(need);
        let mut g = first as usize;
        for i in 0..need {
            if g == 0 || g >= self.head.groups {
                return Err(bad(if i == 0 { "first group outside the disk" } else { "file longer than its groups" }));
            }
            if seen.has(g) {
                return Err(bad("group chain loops"));
            }
            seen.put(g);
            out.push(g);
            g = self.map[g] as usize;
        }
        Ok(out)
    }

    /// `len` bytes from group `first` on (runs of adjacent groups in one read).
    fn read_chain(&self, src: &mut Src, first: u16, len: usize) -> Result<Vec<u8>> {
        let groups = self.chain(first, len)?;
        let gb = self.group_bytes();
        let mut out = vec![0u8; len];
        let mut i = 0;
        while i < groups.len() {
            let mut j = i + 1;
            while j < groups.len() && groups[j] == groups[j - 1] + 1 {
                j += 1;
            }
            let from = i * gb;
            let to = (j * gb).min(len);
            src.read_at(groups[i] as u64 * gb as u64, &mut out[from..to])?;
            i = j;
        }
        Ok(out)
    }

    /// A directory entry; `None` for a deleted or never used slot. Odd: a
    /// name longer than 36, a length below the header or past the disk, a
    /// first group outside the disk (or 0 for a directory or a file with data).
    fn entry(&self, raw: &[u8]) -> Option<QdosEntry> {
        if be32(raw, 0) == 0 {
            return None;
        }
        let first = be16(raw, 0x3A);
        let mut e = QdosEntry::parse(first, raw, self.disk_bytes())?;
        if first as usize >= self.head.groups || (first == 0 && (e.length > 0 || e.typ == TYPE_DIR))
            || (e.typ == TYPE_DIR && e.length as usize + HEADER_LEN > MAX_DIR_BYTES)
        {
            e.odd = true;
        }
        Some(e)
    }

    /// Entries of directory bytes `bytes` (names as stored).
    fn list_bytes(&self, bytes: &[u8]) -> Listing {
        bytes.as_chunks::<ENTRY_LEN>().0.iter().enumerate().skip(1).filter_map(|(i, raw)| Some((i, self.entry(raw)?))).collect()
    }

    /// Entries of directory `d` of `dirs` (names as stored).
    fn list_raw(&self, src: &mut Src, d: &Dir) -> Result<Listing> {
        Ok(self.list_bytes(&self.read_chain(src, d.first, d.len)?))
    }

    /// The tree below the root, breadth first, bounded (see `MAX_*`), and the
    /// root's entries (read once). A subdirectory that cannot be read is kept
    /// (entering it says why); one whose first group another directory has is
    /// left out (its row is odd); one past the limits is left out too (its
    /// row is "not indexed"). `Found` gets every chain met and whether
    /// anything was left out.
    fn tree(&self, src: &mut Src) -> Result<(Vec<Dir>, Listing, Found)> {
        let root = Dir { first: self.head.root, len: self.head.root_len, parent: 0, slot: 0, full: Vec::new(), short: Vec::new(), listed: true };
        // The root must list; deeper damage only hides what is below it.
        let root_list = self.list_raw(src, &root)?;
        let mut found = Found { chains: vec![(self.head.root, self.head.root_len)], incomplete: false };
        let mut dirs = vec![root];
        let mut depth = vec![0usize];
        let mut seen = vec![false; self.head.groups];
        seen[0] = true;
        seen[self.head.root as usize] = true;
        let mut read = self.head.root_len;
        let mut k = 0;
        while k < dirs.len() {
            let list = if k == 0 {
                root_list.clone()
            } else {
                if depth[k] >= MAX_DEPTH || read > MAX_TREE_BYTES {
                    found.incomplete = true;
                    k += 1;
                    continue;
                }
                read += dirs[k].len;
                let Ok(list) = self.list_raw(src, &dirs[k]) else {
                    found.incomplete = true;
                    k += 1;
                    continue;
                };
                dirs[k].listed = true;
                list
            };
            for (slot, e) in &list {
                if e.odd {
                    found.incomplete = true;
                    continue;
                }
                let len = e.length as usize + HEADER_LEN;
                if e.typ != TYPE_DIR {
                    if e.file != 0 {
                        found.chains.push((e.file, len));
                    }
                    continue;
                }
                if dirs.len() >= MAX_DIRS || seen[e.file as usize] {
                    found.incomplete = true;
                    continue;
                }
                seen[e.file as usize] = true;
                found.chains.push((e.file, len));
                let short = short_name(&e.name, &dirs[k].full);
                dirs.push(Dir { first: e.file, len, parent: k, slot: *slot, full: e.name.clone(), short, listed: false });
                depth.push(depth[k] + 1);
            }
            k += 1;
        }
        Ok((dirs, root_list, found))
    }

    /// Why the disk may not be written, `None` when it checks whole: the
    /// tree complete, the map's own chain, every chain and the free chain
    /// inside the disk and disjoint, the free chain as long as its count.
    fn check(&self, found: &Found) -> Option<&'static str> {
        if found.incomplete {
            return Some("damaged or unindexed entries");
        }
        let groups = self.head.groups;
        let mut used = Groups::new(groups);
        // The map's groups: 0 and on as long as the map is.
        let mut g = 0usize;
        for _ in 0..self.head.map_groups() {
            if g >= groups || used.has(g) {
                return Some("damaged map chain");
            }
            used.put(g);
            g = self.map[g] as usize;
        }
        for &(first, len) in &found.chains {
            let Ok(gs) = self.chain(first, len) else { return Some("damaged chains") };
            for g in gs {
                if used.has(g) {
                    return Some("a group in two chains");
                }
                used.put(g);
            }
        }
        if self.head.free > groups {
            return Some("bad free count");
        }
        let mut g = self.head.first_free as usize;
        for _ in 0..self.head.free {
            if g == 0 || g >= groups || used.has(g) {
                return Some("damaged free chain");
            }
            used.put(g);
            g = self.map[g] as usize;
        }
        if self.head.free > 0 && g != 0 {
            return Some("free chain longer than its count");
        }
        None
    }

    /// Rows of directory `d`, listed as `list`: names without the prefix, what
    /// each row is, its slot. A subdirectory not in the tree is odd, unless the
    /// tree stopped short of it (`d` not listed, or the directory limit reached).
    fn rows_of(list: Listing, dirs: &[Dir], d: usize) -> (Vec<QdosEntry>, Vec<Row>, Vec<usize>) {
        // Directories by first group (each first group is one directory's).
        let mut by_first: Vec<(u16, usize)> = (1..dirs.len()).filter(|&k| dirs[k].parent == d).map(|k| (dirs[k].first, k)).collect();
        by_first.sort_unstable();
        let cut = !dirs[d].listed || dirs.len() >= MAX_DIRS;
        let mut rows = Vec::with_capacity(list.len());
        let mut entries = Vec::with_capacity(list.len());
        let mut slots = Vec::with_capacity(list.len());
        for (slot, mut e) in list {
            let full = std::mem::take(&mut e.name);
            e.name = short_name(&full, &dirs[d].full);
            let row = if e.typ == TYPE_DIR && !e.odd {
                let found = by_first
                    .binary_search_by_key(&e.file, |&(f, _)| f)
                    .ok()
                    .map(|i| by_first[i].1)
                    .filter(|&k| dirs[k].full == full);
                match found {
                    Some(k) => Row::Dir(k),
                    None if cut => Row::Unindexed,
                    None => {
                        e.odd = true;
                        Row::File
                    }
                }
            } else {
                Row::File
            };
            rows.push(row);
            entries.push(e);
            slots.push(slot);
        }
        (entries, rows, slots)
    }

    /// [`Meta::rows_of`] directory `d`, read now.
    fn rows(&self, src: &mut Src, dirs: &[Dir], d: usize) -> Result<(Vec<QdosEntry>, Vec<Row>, Vec<usize>)> {
        let list = self.list_raw(src, &dirs[d])?;
        Ok(Meta::rows_of(list, dirs, d))
    }
}

fn read_map(src: &mut Src, groups: usize) -> Result<Vec<u16>> {
    let mut raw = vec![0u8; 2 * groups];
    src.read_at(HEADER_BYTES as u64, &mut raw)?;
    Ok(raw.as_chunks::<2>().0.iter().map(|&w| u16::from_be_bytes(w)).collect())
}

/// Why a header keeps the disk read only: writes put group g at g × group
/// bytes from the start of the file, so a partition offset (0x3A) or other
/// than one map (0x30) is not written.
fn header_block(raw: &[u8]) -> Option<&'static str> {
    if be32(raw, 0x3A) != 0 {
        Some("partition offset")
    } else if be16(raw, 0x30) != 1 {
        Some("not one map")
    } else {
        None
    }
}

fn layout(src: &mut Src, len: u64) -> Result<Layout> {
    let mut raw = [0u8; HEADER_BYTES];
    if len < HEADER_BYTES as u64 {
        return Err(bad("shorter than its header"));
    }
    src.read_at(0, &mut raw)?;
    let head = Header::read(&raw, len)?;
    let map = read_map(src, head.groups)?;
    let meta = Meta { head: &head, map: &map, len };
    let (dirs, root_list, found) = meta.tree(src)?;
    let block = header_block(&raw).or_else(|| meta.check(&found));
    let (entries, rows, slots) = Meta::rows_of(root_list, &dirs, 0);
    Ok(Layout { raw: Box::new(raw), head, map, dirs, entries, rows, slots, block })
}

impl QlWin {
    /// Reads the header, the map and the directory tree from `bytes`, which
    /// are not kept (see [`QlWin::with_bytes`]). Refuses a bad header or a
    /// root directory that cannot be read; a damaged subdirectory or file
    /// is found only when it is entered or read (and makes the disk read only).
    pub fn layout(bytes: &[u8]) -> Result<Layout> {
        layout(&mut Src::Mem(bytes), bytes.len() as u64)
    }

    /// The image of `bytes`, whose layout `l` is ([`QlWin::layout`]).
    pub fn with_bytes(l: Layout, bytes: Vec<u8>) -> QlWin {
        let len = bytes.len() as u64;
        QlWin::from_layout(l, Store::Mem(bytes), len)
    }

    /// [`QlWin::layout`] and [`QlWin::with_bytes`] in one.
    pub fn parse(bytes: Vec<u8>) -> Result<QlWin> {
        let l = QlWin::layout(&bytes)?;
        Ok(QlWin::with_bytes(l, bytes))
    }

    /// A QLWA file read where it lies (any size): the header, map and tree
    /// now, files when they are read; writes are kept in memory until
    /// [`QlWin::commit_file`] puts them into the file.
    pub fn open_file(path: &Path) -> Result<QlWin> {
        let stamp = sd::stamp(path)?;
        let f = File::open(path)?;
        let len = f.metadata()?.len();
        let none = BTreeMap::new();
        let l = layout(&mut Src::File { f, dirty: &none, gb: SECTOR }, len)?;
        let (disk_map, disk_head) = (l.map.clone(), l.raw.clone());
        let store = Store::File { path: path.to_path_buf(), stamp, dirty: BTreeMap::new(), order: Vec::new(), disk_map, disk_head };
        let w = QlWin::from_layout(l, store, len);
        w.unchanged()?;
        Ok(w)
    }

    fn from_layout(l: Layout, store: Store, len: u64) -> QlWin {
        QlWin {
            store,
            len,
            raw: l.raw,
            head: Box::new(l.head),
            map: l.map,
            dirs: l.dirs,
            at: 0,
            entries: l.entries,
            rows: l.rows,
            slots: l.slots,
            block: l.block,
            undo: None,
            moved: 0,
        }
    }

    fn meta(&self) -> Meta<'_> {
        Meta { head: &self.head, map: &self.map, len: self.len }
    }

    /// `Changed` if the file read in place is not as it was when opened.
    fn unchanged(&self) -> Result<()> {
        match &self.store {
            Store::File { path, stamp, .. } if sd::stamp(path)? != *stamp => Err(Error::Changed),
            _ => Ok(()),
        }
    }

    fn src(&self) -> Result<Src<'_>> {
        match &self.store {
            Store::Mem(b) => Ok(Src::Mem(b)),
            Store::File { path, stamp, dirty, .. } => {
                if sd::stamp(path)? != *stamp {
                    return Err(Error::Changed);
                }
                Ok(Src::File { f: File::open(path)?, dirty, gb: self.group_bytes() })
            }
        }
    }

    /// True when the image is held in memory (not read from its file).
    pub fn in_memory(&self) -> bool {
        matches!(self.store, Store::Mem(_))
    }

    /// True when nothing may be written (see [`QlWin::read_only_why`]).
    pub fn read_only(&self) -> bool {
        self.block.is_some()
    }

    /// Why the disk is read only: what the opening check found damaged.
    pub fn read_only_why(&self) -> Option<&'static str> {
        self.block
    }

    /// Rows of the directory shown, names without the directory's prefix.
    pub fn entries(&self) -> Vec<QdosEntry> {
        self.entries.clone()
    }

    fn entry(&self, idx: usize) -> Result<&QdosEntry> {
        self.entries.get(idx).ok_or_else(|| bad("no such file"))
    }

    /// Data of row `idx` without its 64-byte header. Errors on an odd entry,
    /// a directory, a chain that leaves the disk, loops or ends early.
    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        if e.typ == TYPE_DIR {
            return Err(bad("a directory"));
        }
        if e.length == 0 {
            return Ok(Vec::new());
        }
        let mut d = self.meta().read_chain(&mut self.src()?, e.file, e.length as usize + HEADER_LEN)?;
        self.unchanged()?;
        d.drain(..HEADER_LEN);
        Ok(d)
    }

    /// Row `idx` as a file to save elsewhere (its short name).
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

    /// The volume name, trailing spaces dropped.
    pub fn label(&self) -> Vec<u8> {
        self.head.label.clone()
    }

    /// Free groups (as sector 0 records them) × group bytes.
    pub fn free_bytes(&self) -> u64 {
        self.head.free.min(self.head.groups) as u64 * self.group_bytes() as u64
    }

    /// Free groups as sector 0 records them.
    pub fn free_groups(&self) -> usize {
        self.head.free
    }

    pub fn group_bytes(&self) -> usize {
        self.head.spg * SECTOR
    }

    /// Sectors per group.
    pub fn sectors_per_group(&self) -> usize {
        self.head.spg
    }

    pub fn groups(&self) -> usize {
        self.head.groups
    }

    /// Bytes the disk holds (groups × group bytes).
    pub fn disk_bytes(&self) -> u64 {
        self.head.groups as u64 * self.group_bytes() as u64
    }

    /// The image file's length.
    pub fn image_len(&self) -> u64 {
        self.len
    }

    /// Update counter and format random word of sector 0.
    pub fn update_count(&self) -> u16 {
        self.head.update
    }

    pub fn random(&self) -> u16 {
        self.head.random
    }

    /// Directories in the tree, the root included.
    pub fn dir_count(&self) -> usize {
        self.dirs.len()
    }

    /// The disk checked again now, as when it was opened (the tree read
    /// anew, every chain and the free chain followed): the groups by use,
    /// or why it is not whole.
    pub fn group_use(&self) -> Result<GroupUse> {
        let meta = self.meta();
        let (_, _, found) = meta.tree(&mut self.src()?)?;
        if let Some(why) = meta.check(&found) {
            return Err(bad(why));
        }
        let gb = self.group_bytes();
        let map = self.head.map_groups();
        let used: usize = found.chains.iter().map(|&(_, len)| len.div_ceil(gb)).sum();
        let free = self.head.free;
        Ok(GroupUse { map, used, free, lost: self.head.groups.saturating_sub(map + used + free) })
    }

    /// The image bytes: held ones, or the file read whole with the changes
    /// made since over it: `Changed` if it is not the file opened (stamp or
    /// length), any read error as it is.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        match &self.store {
            Store::Mem(b) => Ok(b.clone()),
            Store::File { path, stamp, dirty, .. } => {
                let mut b = std::fs::read(path)?;
                if sd::stamp(path)? != *stamp {
                    return Err(Error::Changed);
                }
                let gb = self.group_bytes();
                for (&g, d) in dirty {
                    let at = g * gb;
                    if b.len() < at + gb {
                        b.resize(at + gb, 0);
                    }
                    b[at..at + gb].copy_from_slice(d);
                }
                write::put_meta(&mut b, &self.raw, &self.map);
                Ok(b)
            }
        }
    }

    fn loc_of(&self, d: usize) -> Folder {
        (d != 0).then(|| Loc { disk: 0, dir: self.dirs[d].first })
    }

    /// The directory shown: `None` for the root, else its first group as
    /// `dir` of a [`Loc`] (`disk` 0).
    pub fn folder(&self) -> Folder {
        self.loc_of(self.at)
    }

    fn show(&mut self, d: usize) -> Result<()> {
        let (entries, rows, slots) = self.meta().rows(&mut self.src()?, &self.dirs, d)?;
        self.unchanged()?;
        (self.at, self.entries, self.rows, self.slots) = (d, entries, rows, slots);
        Ok(())
    }

    /// The directory of `f` in the tree.
    fn dir_of(&self, f: Folder) -> Result<usize> {
        match f {
            None => Ok(0),
            Some(l) => (1..self.dirs.len())
                .find(|&d| l.disk == 0 && self.dirs[d].first == l.dir)
                .ok_or_else(|| bad("no such directory")),
        }
    }

    /// Goes to directory `f` (`None` the root); an unknown or unreadable
    /// one is an error and the view stays where it was.
    pub fn set_folder(&mut self, f: Folder) -> Result<()> {
        let d = self.dir_of(f)?;
        self.show(d)
    }

    /// Why a copy leaves row `idx` out: a damaged entry, or a folder the tree
    /// stopped short of (`"not indexed"`).
    pub fn copy_skip(&self, idx: usize) -> Option<&'static str> {
        match (self.entries.get(idx)?, self.rows.get(idx)?) {
            (e, _) if e.odd => Some("damaged"),
            (_, Row::Unindexed) => Some("not indexed"),
            _ => None,
        }
    }

    /// The directory row `idx` opens, `None` for a file.
    pub fn sub_folder(&self, idx: usize) -> Option<Loc> {
        let Row::Dir(d) = *self.rows.get(idx)? else { return None };
        self.loc_of(d)
    }

    /// Opens directory row `idx`; false (nothing changes) for a file.
    pub fn enter(&mut self, idx: usize) -> Result<bool> {
        match self.rows.get(idx) {
            Some(&Row::Dir(d)) => self.show(d).map(|_| true),
            Some(Row::Unindexed) => Err(bad(NOT_INDEXED_WHY)),
            _ => Ok(false),
        }
    }

    /// The directory one level up; `None` at the root.
    pub fn up_folder(&self) -> Option<Folder> {
        (self.at != 0).then(|| self.loc_of(self.dirs[self.at].parent))
    }

    /// Path of the directory shown for titles: short names, each ending in
    /// `/`; `""` at the root.
    pub fn path_text(&self) -> String {
        let mut names = Vec::new();
        let mut d = self.at;
        for _ in 0..=MAX_DEPTH {
            if d == 0 {
                break;
            }
            names.push(super::name_text(&self.dirs[d].short));
            d = self.dirs[d].parent;
        }
        names.reverse();
        names.iter().map(|n| format!("{n}/")).collect()
    }
}
