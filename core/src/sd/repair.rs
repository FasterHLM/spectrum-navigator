//! Repair of folders made by earlier versions: fatfs =0.3.6 wrote a long-name entry
//! before the `.` and `..` entries of every new folder, so they were not its first two
//! entries (fsck.vfat complains about each such folder; FAT drivers may look for `..`
//! in the second slot). The repair walks the folder tree on the disk itself (fatfs does
//! not tell where a folder lies) and moves the two entries where they belong.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::part::PartIo;
use super::{corrupt, load_budget, open_rw, SdLayout, SdStamp, MAX_DIR_ENTRIES};
use crate::Result;

/// The volume geometry from the boot sector.
struct Geometry {
    cluster: u64,
    fat_at: u64,
    data_at: u64,
    clusters: u32,
    fat: Fat,
    /// FAT12/16: the fixed root folder (offset, entries); FAT32: `None`.
    fixed_root: Option<(u64, u64)>,
    root_cluster: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fat {
    F12,
    F16,
    F32,
}

fn le16(b: &[u8], at: usize) -> u64 {
    u64::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn le32(b: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]))
}

fn geometry(b: &[u8; 512], len: u64) -> Option<Geometry> {
    let bps = le16(b, 11);
    let spc = u64::from(b[13]);
    let reserved = le16(b, 14);
    let fats = u64::from(b[16]);
    let root_entries = le16(b, 17);
    let total = if le16(b, 19) != 0 { le16(b, 19) } else { le32(b, 32) };
    let fat_sectors = if le16(b, 22) != 0 { le16(b, 22) } else { le32(b, 36) };
    if !matches!(bps, 512 | 1024 | 2048 | 4096) || spc == 0 || fats == 0 || fat_sectors == 0 || total * bps > len {
        return None;
    }
    let root_sectors = (root_entries * 32).div_ceil(bps);
    let data_sector = reserved + fats * fat_sectors + root_sectors;
    let clusters = u32::try_from(total.checked_sub(data_sector)? / spc).ok()?;
    let fat = match clusters {
        0..4085 => Fat::F12,
        4085..65525 => Fat::F16,
        _ => Fat::F32,
    };
    let fixed_root = (fat != Fat::F32).then(|| ((reserved + fats * fat_sectors) * bps, root_entries));
    Some(Geometry {
        cluster: spc * bps,
        fat_at: reserved * bps,
        data_at: data_sector * bps,
        clusters,
        fat,
        fixed_root,
        root_cluster: le32(b, 44) as u32,
    })
}

impl Geometry {
    fn valid(&self, c: u32) -> bool {
        c >= 2 && c < self.clusters + 2
    }

    fn cluster_at(&self, c: u32) -> u64 {
        self.data_at + u64::from(c - 2) * self.cluster
    }

    /// The cluster after `c` in its chain, `None` at the end (or a bad link).
    fn next(&self, io: &mut PartIo<std::fs::File>, c: u32) -> Result<Option<u32>> {
        let n = match self.fat {
            Fat::F12 => {
                let mut b = [0u8; 2];
                io.seek(SeekFrom::Start(self.fat_at + u64::from(c) * 3 / 2))?;
                io.read_exact(&mut b)?;
                let v = u16::from_le_bytes(b);
                u32::from(if c & 1 == 1 { v >> 4 } else { v & 0xFFF })
            }
            Fat::F16 => {
                let mut b = [0u8; 2];
                io.seek(SeekFrom::Start(self.fat_at + u64::from(c) * 2))?;
                io.read_exact(&mut b)?;
                u32::from(u16::from_le_bytes(b))
            }
            Fat::F32 => {
                let mut b = [0u8; 4];
                io.seek(SeekFrom::Start(self.fat_at + u64::from(c) * 4))?;
                io.read_exact(&mut b)?;
                u32::from_le_bytes(b) & 0x0FFF_FFFF
            }
        };
        Ok(self.valid(n).then_some(n))
    }
}

/// Subfolders (first clusters) listed in the 32-byte entries of `raw`; `false` once the
/// end mark is seen.
fn subfolders(raw: &[u8], fat32: bool, out: &mut Vec<u32>) -> bool {
    for e in raw.as_chunks::<32>().0 {
        match e[0] {
            0 => return false,
            0xE5 | b'.' => continue,
            _ => {}
        }
        // Long-name parts and the volume label are no folders.
        if e[11] & 0x0F == 0x0F || e[11] & 0x08 != 0 || e[11] & 0x10 == 0 {
            continue;
        }
        let hi = if fat32 { le16(e, 20) << 16 } else { 0 };
        out.push((hi | le16(e, 26)) as u32);
    }
    true
}

/// Puts `.` and `..` back as the first two entries of every folder of SD image `img`
/// that fatfs =0.3.6 made (see the module); the number of folders repaired. Other
/// folders are left as they are. `expect` as for [`super::SdWriter::open`].
pub fn repair_dots(img: &Path, expect: Option<&SdStamp>) -> Result<usize> {
    let (file, SdLayout { start, len }) = open_rw(img, expect)?;
    let budget = std::rc::Rc::new(std::cell::Cell::new(load_budget(len, 0)));
    let mut io = PartIo::new(file, start, len, true).with_shared_budget(budget.clone());
    let mut boot = [0u8; 512];
    io.read_exact(&mut boot)?;
    let g = geometry(&boot, len).ok_or_else(corrupt)?;
    let fat32 = g.fat == Fat::F32;
    let mut todo: Vec<u32> = Vec::new();
    match g.fixed_root {
        Some((at, entries)) => {
            let mut raw = vec![0u8; (entries * 32) as usize];
            io.seek(SeekFrom::Start(at))?;
            io.read_exact(&mut raw)?;
            subfolders(&raw, false, &mut todo);
        }
        None => todo.push(g.root_cluster),
    }
    let root = if fat32 { Some(g.root_cluster) } else { None };
    let mut seen: HashSet<u32> = HashSet::new();
    let mut fixed = 0;
    let mut raw = vec![0u8; g.cluster as usize];
    while let Some(first) = todo.pop() {
        if !g.valid(first) || !seen.insert(first) {
            continue;
        }
        // Each folder gets the budget anew; a loop between folders ends at `seen`.
        budget.set(load_budget(len, g.cluster as u32));
        if Some(first) != root && io.fix_dots_at(g.cluster_at(first), root)? {
            fixed += 1;
        }
        let (mut c, mut entries) = (Some(first), 0usize);
        let mut chain = HashSet::new();
        while let Some(n) = c {
            if !chain.insert(n) || entries > MAX_DIR_ENTRIES {
                break;
            }
            io.seek(SeekFrom::Start(g.cluster_at(n)))?;
            io.read_exact(&mut raw)?;
            entries += raw.len() / 32;
            if !subfolders(&raw, fat32, &mut todo) {
                break;
            }
            c = g.next(&mut io, n)?;
        }
    }
    std::io::Write::flush(&mut io)?;
    drop(io);
    Ok(fixed)
}
