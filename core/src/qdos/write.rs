//! QL disk writes: blank disks, save, delete, rename, label. Every change
//! is made on a copy of the image, which is parsed again before it
//! replaces the old one, so a failed call leaves `self` as it was. Only
//! free clusters, the new file's, the directory's and the map's are
//! written; each write adds one to the update counter and sets the free
//! sector count from the map.

use super::{
    bad, be16, be32, is_free, Geometry, Qdos, QdosEntry, DD_LEN, ENTRY_LEN, FIRST_SPECIAL, HEADER_LEN, LABEL_LEN,
    MAP_AT, NAME_LEN, OWNER_DIR, OWNER_MAP, SECTOR, TYPE_DIR,
};
use crate::{Error, Result};

/// Seconds from 1961-01-01 (the QL clock's epoch) to 1970-01-01.
const QL_EPOCH: u64 = 283_996_800;

/// Now on the QL clock (0 if the host clock is before 1970).
pub fn ql_now() -> u32 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    (unix + QL_EPOCH).min(u32::MAX as u64) as u32
}

/// A file to store on a QL disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QdosFile {
    /// Up to 36 bytes are used; see [`sanitize_name`].
    pub name: Vec<u8>,
    pub access: u8,
    /// 0 data, 1 executable, 2 relocatable (255, a directory, refuses).
    pub typ: u8,
    pub data_space: u32,
    pub extra: u32,
    pub update: u32,
    pub version: u16,
    pub backup: u32,
    /// Contents without the 64-byte header.
    pub data: Vec<u8>,
}

impl QdosFile {
    /// Data file (type 0), dated now.
    pub fn data(name: &[u8], data: Vec<u8>) -> QdosFile {
        QdosFile { name: name.to_vec(), access: 0, typ: 0, data_space: 0, extra: 0, update: ql_now(), version: 0, backup: 0, data }
    }

    /// Executable (type 1) with its data space, dated now.
    pub fn exec(name: &[u8], data_space: u32, data: Vec<u8>) -> QdosFile {
        QdosFile { typ: 1, data_space, ..QdosFile::data(name, data) }
    }
}

/// `s` without trailing zeros and spaces.
pub(crate) fn trim(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
    &s[..end]
}

fn printable(c: u8) -> u8 {
    if (0x20..=0x7E).contains(&c) {
        c
    } else {
        b'_'
    }
}

/// File name: cut to 36 bytes, trailing zeros and spaces dropped, control
/// and non-ASCII bytes become `_`; an empty name becomes `_`.
pub fn sanitize_name(name: &[u8]) -> Vec<u8> {
    let s = trim(&name[..name.len().min(NAME_LEN)]);
    if s.is_empty() {
        return b"_".to_vec();
    }
    s.iter().map(|&c| printable(c)).collect()
}

/// Disk label: cut to 10 bytes, control and non-ASCII bytes become `_`,
/// padded with spaces.
pub fn sanitize_label(label: &[u8]) -> [u8; LABEL_LEN] {
    let s = trim(&label[..label.len().min(LABEL_LEN)]);
    let mut out = [b' '; LABEL_LEN];
    for (d, &c) in out.iter_mut().zip(s) {
        *d = printable(c);
    }
    out
}

/// The 64-byte entry for `f` as file `n`, `name` already sanitized.
pub(super) fn entry_bytes(f: &QdosFile, name: &[u8], n: u16) -> [u8; ENTRY_LEN] {
    let mut e = [0u8; ENTRY_LEN];
    e[0..4].copy_from_slice(&((f.data.len() + HEADER_LEN) as u32).to_be_bytes());
    e[4] = f.access;
    e[5] = f.typ;
    e[6..10].copy_from_slice(&f.data_space.to_be_bytes());
    e[0x0A..0x0E].copy_from_slice(&f.extra.to_be_bytes());
    e[0x0E..0x10].copy_from_slice(&(name.len() as u16).to_be_bytes());
    e[0x10..0x10 + name.len()].copy_from_slice(name);
    e[0x34..0x38].copy_from_slice(&f.update.to_be_bytes());
    e[0x38..0x3A].copy_from_slice(&f.version.to_be_bytes());
    e[0x3A..0x3C].copy_from_slice(&n.to_be_bytes());
    e[0x3C..0x40].copy_from_slice(&f.backup.to_be_bytes());
    e
}

/// A copy of the image being changed: sector writes through the sector
/// table, the header and map kept apart until `finish`.
struct Edit<'a> {
    geo: &'a Geometry,
    img: Vec<u8>,
    map: Vec<(u16, u16)>,
    dir: Vec<usize>,
    eod: usize,
}

impl Edit<'_> {
    fn new(q: &Qdos) -> Edit<'_> {
        Edit { geo: q.geo(), img: q.image().to_vec(), map: q.map().to_vec(), dir: q.dir_clusters().to_vec(), eod: q.eod() }
    }

    /// Writes `data` (≤ one cluster) to cluster `c`, the rest zero.
    fn put_cluster(&mut self, c: usize, data: &[u8]) {
        for i in 0..self.geo.allc {
            let o = self.geo.sector_off(c * self.geo.allc + i);
            let s = &mut self.img[o..o + SECTOR];
            s.fill(0);
            let chunk = data.get(i * SECTOR..data.len().min((i + 1) * SECTOR)).unwrap_or(&[]);
            s[..chunk.len()].copy_from_slice(chunk);
        }
    }

    /// Writes `bytes` at byte `at` of the file made of `clusters`.
    fn put_file_bytes(&mut self, clusters: &[usize], at: usize, bytes: &[u8]) {
        for (k, &b) in bytes.iter().enumerate() {
            let p = at + k;
            let cb = self.geo.cluster_bytes();
            let ls = clusters[p / cb] * self.geo.allc + (p % cb) / SECTOR;
            self.img[self.geo.sector_off(ls) + p % SECTOR] = b;
        }
    }

    fn put_dir(&mut self, n: usize, at: usize, bytes: &[u8]) {
        let dir = self.dir.clone();
        self.put_file_bytes(&dir, n * ENTRY_LEN + at, bytes);
    }

    /// Header and map back into the first clusters: free sectors from the
    /// map, update count + 1, end of directory.
    fn finish(mut self) -> Result<Qdos> {
        let g = self.geo;
        let map_ls = g.map_clusters * g.allc;
        let mut meta = Vec::with_capacity(map_ls * SECTOR);
        for ls in 0..map_ls {
            let o = g.sector_off(ls);
            meta.extend_from_slice(&self.img[o..o + SECTOR]);
        }
        for (c, &(o, b)) in self.map.iter().enumerate() {
            meta[MAP_AT + 3 * c] = (o >> 4) as u8;
            meta[MAP_AT + 3 * c + 1] = (((o & 0xF) << 4) as u8) | (b >> 8) as u8;
            meta[MAP_AT + 3 * c + 2] = b as u8;
        }
        let free = self.map.iter().filter(|m| is_free(m.0)).count() * g.allc;
        meta[0x14..0x16].copy_from_slice(&(free as u16).to_be_bytes());
        let upd = be32(&meta, 0x10).wrapping_add(1);
        meta[0x10..0x14].copy_from_slice(&upd.to_be_bytes());
        meta[0x22..0x24].copy_from_slice(&((self.eod / SECTOR) as u16).to_be_bytes());
        meta[0x24..0x26].copy_from_slice(&((self.eod % SECTOR) as u16).to_be_bytes());
        for ls in 0..map_ls {
            let o = g.sector_off(ls);
            self.img[o..o + SECTOR].copy_from_slice(&meta[ls * SECTOR..(ls + 1) * SECTOR]);
        }
        Qdos::parse(&self.img)
    }
}

impl Qdos {
    /// A freshly formatted 720K disk as qltools formats one: map in
    /// cluster 0, directory in cluster 1 (only its header slot), the rest
    /// free (0xFDF, block 0xFFF); skew 5, sector table 0 3 6 / side 1 …;
    /// 1434 free sectors. The spare bytes 0x4C–0x5F are 0xFF as on the
    /// sample; the random word comes from the clock.
    pub fn blank(label: &[u8]) -> Qdos {
        let mut b = vec![0u8; DD_LEN];
        b[0..4].copy_from_slice(b"QL5A");
        b[4..14].copy_from_slice(&sanitize_label(label));
        b[0x0E..0x10].copy_from_slice(&(ql_now() as u16 | 1).to_be_bytes());
        let words: [u16; 10] = [1434, 1440, 1440, 9, 18, 80, 3, 0, 64, 5];
        for (i, w) in words.iter().enumerate() {
            b[0x14 + 2 * i..0x16 + 2 * i].copy_from_slice(&w.to_be_bytes());
        }
        b[0x28..0x3A].copy_from_slice(&[0, 3, 6, 0x80, 0x83, 0x86, 1, 4, 7, 0x81, 0x84, 0x87, 2, 5, 8, 0x82, 0x85, 0x88]);
        b[0x3A..0x4C].copy_from_slice(&[0, 6, 12, 1, 7, 13, 2, 8, 14, 3, 9, 15, 4, 10, 16, 5, 11, 17]);
        b[0x4C..0x60].fill(0xFF);
        // The map (cluster 0 = logical sectors 0–2 through the table).
        let mut meta = b[..SECTOR].to_vec();
        meta.resize(3 * SECTOR, 0);
        let mut set = |c: usize, o: u16, k: u16| {
            meta[MAP_AT + 3 * c] = (o >> 4) as u8;
            meta[MAP_AT + 3 * c + 1] = (((o & 0xF) << 4) as u8) | (k >> 8) as u8;
            meta[MAP_AT + 3 * c + 2] = k as u8;
        };
        set(0, OWNER_MAP, 0);
        set(1, OWNER_DIR, 0);
        for c in 2..480 {
            set(c, 0xFDF, 0xFFF);
        }
        let geo = Geometry::read(&b).expect("blank geometry");
        for ls in 0..3 {
            let o = geo.sector_off(ls);
            b[o..o + SECTOR].copy_from_slice(&meta[ls * SECTOR..(ls + 1) * SECTOR]);
        }
        Qdos::parse(&b).expect("blank disk parses")
    }

    fn writable(&self) -> Result<()> {
        if self.read_only() {
            return Err(bad("level-2 directories: read-only"));
        }
        Ok(())
    }

    /// Entry `idx` if it may be changed.
    fn live(&self, idx: usize) -> Result<&QdosEntry> {
        self.writable()?;
        let e = self.entry(idx)?;
        if e.odd {
            return Err(bad("damaged directory entry"));
        }
        Ok(e)
    }

    /// True if another used entry (not `except`) has this name, ignoring
    /// ASCII case (QDOS finds files by name that way).
    fn clash(&self, name: &[u8], except: Option<usize>) -> bool {
        self.entries().iter().enumerate().any(|(i, e)| Some(i) != except && e.name.eq_ignore_ascii_case(name))
    }

    /// Empty directory slots (inside the directory's end) whose file
    /// number owns no cluster, lowest first.
    fn holes(&self) -> Vec<usize> {
        let dir = self.dir_bytes();
        let mut owned = vec![false; FIRST_SPECIAL as usize];
        for &(o, _) in self.map() {
            if o < FIRST_SPECIAL {
                owned[o as usize] = true;
            }
        }
        (1..self.eod() / ENTRY_LEN)
            .filter(|&n| {
                let e = &dir[n * ENTRY_LEN..(n + 1) * ENTRY_LEN];
                be32(e, 0) == 0 && be16(e, 0x0E) == 0 && !owned[n]
            })
            .collect()
    }

    fn clusters_for(&self, f: &QdosFile) -> usize {
        (f.data.len() + HEADER_LEN).div_ceil(self.geo().cluster_bytes())
    }

    /// Refuses with `DiskFull` / `DirFull` if `files` would not all fit
    /// (new directory clusters included).
    pub fn check_room(&self, files: &[&QdosFile]) -> Result<()> {
        let appended = files.len().saturating_sub(self.holes().len());
        let last = self.eod() / ENTRY_LEN + appended;
        if appended > 0 && last > FIRST_SPECIAL as usize {
            return Err(Error::DirFull);
        }
        let cb = self.geo().cluster_bytes();
        let grow = (self.eod() + appended * ENTRY_LEN).div_ceil(cb).saturating_sub(self.dir_clusters().len());
        let need: usize = files.iter().map(|f| self.clusters_for(f)).sum::<usize>() + grow;
        if need > self.free_clusters().len() {
            return Err(Error::DiskFull);
        }
        Ok(())
    }

    /// Saves `f` as the lowest empty file number (or a new one at the end
    /// of the directory, which takes a new cluster when its last is full)
    /// in the lowest free clusters; its first 64 bytes are a copy of the
    /// entry. `File exists` for a used name, `TooLarge` past 4 GB,
    /// `DiskFull`, `DirFull`; a directory (type 255) refuses.
    pub fn save(&mut self, f: &QdosFile) -> Result<()> {
        self.writable()?;
        if f.typ == TYPE_DIR {
            return Err(bad("directories are not written"));
        }
        if f.data.len() > (u32::MAX as usize) - HEADER_LEN {
            return Err(Error::TooLarge);
        }
        let name = sanitize_name(&f.name);
        if self.clash(&name, None) {
            return Err(Error::Format("File exists".into()));
        }
        self.check_room(&[f])?;
        let mut free = self.free_clusters().into_iter();
        let mut ed = Edit::new(self);
        let n = match self.holes().first() {
            Some(&n) => n,
            None => {
                let n = ed.eod / ENTRY_LEN;
                ed.eod += ENTRY_LEN;
                if ed.eod > ed.dir.len() * ed.geo.cluster_bytes() {
                    let c = free.next().ok_or(Error::DiskFull)?;
                    ed.map[c] = (OWNER_DIR, ed.dir.len() as u16);
                    ed.dir.push(c);
                    ed.put_cluster(c, &[]);
                }
                n
            }
        };
        let e = entry_bytes(f, &name, n as u16);
        let mut stored = e.to_vec();
        stored.extend_from_slice(&f.data);
        let cb = ed.geo.cluster_bytes();
        for (k, chunk) in stored.chunks(cb).enumerate() {
            let c = free.next().ok_or(Error::DiskFull)?;
            ed.map[c] = (n as u16, k as u16);
            ed.put_cluster(c, chunk);
        }
        ed.put_dir(n, 0, &e);
        *self = ed.finish()?;
        Ok(())
    }

    /// Deletes the files as qltools does: their clusters become free
    /// (owner 0xFD0 + the low nibble of the file number, block kept) and
    /// the entry's length, type and name length are zeroed; only clusters
    /// the file owns change. An odd entry or a bad index refuses the call.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        let mut files = Vec::with_capacity(idxs.len());
        for &i in idxs {
            files.push(self.live(i)?.file);
        }
        let mut ed = Edit::new(self);
        for &n in &files {
            for m in ed.map.iter_mut() {
                if m.0 == n {
                    m.0 = 0xFD0 | (n & 0xF);
                }
            }
            ed.put_dir(n as usize, 0, &[0; 4]);
            ed.put_dir(n as usize, 5, &[0]);
            ed.put_dir(n as usize, 0x0E, &[0; 2]);
        }
        *self = ed.finish()?;
        Ok(())
    }

    /// New name (see [`sanitize_name`]); `File exists` if another file has
    /// it. The header copy at the start of the file changes too when it
    /// matches the entry. The same name writes nothing.
    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let e = self.live(idx)?.clone();
        let name = sanitize_name(name);
        if name == e.name {
            return Ok(());
        }
        if self.clash(&name, Some(idx)) {
            return Err(Error::Format("File exists".into()));
        }
        let first = self.file_clusters(e.file, 1)?;
        let mut field = [0u8; 2 + NAME_LEN];
        field[..2].copy_from_slice(&(name.len() as u16).to_be_bytes());
        field[2..2 + name.len()].copy_from_slice(&name);
        let copy = self.cluster(first[0]);
        let mut ed = Edit::new(self);
        ed.put_dir(e.file as usize, 0x0E, &field);
        if copy[..ENTRY_LEN] == e.raw {
            ed.put_file_bytes(&first, 0x0E, &field);
        }
        *self = ed.finish()?;
        Ok(())
    }

    /// Type (0 data, 1 executable, 2 relocatable) and data space of entry
    /// `idx`; only an executable keeps a data space (0 for the others).
    /// The header copy at the start of the file changes too when it matches
    /// the entry. The same values write nothing; other types refuse.
    pub fn set_params(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        let e = self.live(idx)?.clone();
        if typ > 2 || e.typ > 2 {
            return Err(bad("only data, executable and relocatable files have parameters"));
        }
        let data_space = if typ == 1 { data_space } else { 0 };
        if (e.typ, e.data_space) == (typ, data_space) {
            return Ok(());
        }
        let first = self.file_clusters(e.file, 1)?;
        let mut field = [0u8; 5];
        field[0] = typ;
        field[1..].copy_from_slice(&data_space.to_be_bytes());
        let copy = self.cluster(first[0]);
        let mut ed = Edit::new(self);
        ed.put_dir(e.file as usize, 5, &field);
        if copy[..ENTRY_LEN] == e.raw {
            ed.put_file_bytes(&first, 5, &field);
        }
        *self = ed.finish()?;
        Ok(())
    }

    /// New label (see [`sanitize_label`]); the same label writes nothing.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        let l = sanitize_label(label);
        if self.image()[4..4 + LABEL_LEN] == l {
            return Ok(());
        }
        let mut ed = Edit::new(self);
        ed.img[4..4 + LABEL_LEN].copy_from_slice(&l);
        *self = ed.finish()?;
        Ok(())
    }

    /// Entry `idx` as a file to save elsewhere (dates, access, type, data
    /// space kept).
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
}
