//! A BS-DOS image as a panel works with it: the folder it is in (on a hard
//! disk, `None` is the list of its disks), and every listing and change made
//! in that folder.
//!
//! A hard-disk image file larger than the image limit is never read whole:
//! [`BsdosView::open_file`] reads the boot sector of each 2 MiB slot, then
//! one disk at a time (its 2 MiB) when a folder of it is shown, and
//! [`BsdosView::commit_file`] writes that disk back in place, only the
//! sectors that differ, after checking the file did not change meanwhile.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::{bad, boot, Bsdos, BsdosEntry, BsdosFile, Loc, LABEL_LEN, SECTOR, SLOT_BYTES};
use crate::sd::{self, SdStamp};
use crate::{Error, Result};

/// Where a BS-DOS panel is: a folder, or `None` for the disk list of a hard disk.
pub type Folder = Option<Loc>;

/// Folders deeper than this are taken for a loop (the tree has none, but a
/// path is never walked unbounded).
const MAX_DEPTH: usize = 256;

#[derive(Debug, Clone)]
enum Store {
    Mem(Bsdos),
    File(SlotFile),
}

/// A hard-disk image file worked on one disk at a time.
#[derive(Debug, Clone)]
struct SlotFile {
    path: PathBuf,
    /// The file as it was when opened: a write refuses if it changed.
    stamp: SdStamp,
    /// Slots holding a disk, with the disk name from their boot sector.
    disks: Vec<(usize, [u8; LABEL_LEN])>,
    /// The disk read into memory: its slot and its 2 MiB.
    cur: Option<(usize, Bsdos)>,
}

#[derive(Debug, Clone)]
pub struct BsdosView {
    store: Store,
    at: Folder,
}

fn not_for_disk() -> Error {
    bad("not available for a whole disk")
}

fn read_at(f: &mut File, at: u64, buf: &mut [u8]) -> Result<()> {
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(buf)?;
    Ok(())
}

impl BsdosView {
    /// A view of an image held in memory: a floppy opens in its root, a
    /// hard disk in its list of disks.
    pub fn new(fs: Bsdos) -> BsdosView {
        let at = if fs.is_hdd() { None } else { Some(Loc { disk: 0, dir: 0 }) };
        BsdosView { store: Store::Mem(fs), at }
    }

    /// True if `path` is a hard-disk image [`open_file`](Self::open_file)
    /// takes: whole 2 MiB slots, the first one holding a disk.
    pub fn probe_file(path: &Path) -> bool {
        let Ok(mut f) = File::open(path) else { return false };
        let Ok(len) = f.metadata().map(|m| m.len()) else { return false };
        let mut b = [0u8; SECTOR];
        len > 0 && len.is_multiple_of(SLOT_BYTES as u64) && read_at(&mut f, 0, &mut b).is_ok() && boot::check(&b, SLOT_BYTES).is_some()
    }

    /// A hard-disk image file of whole 2 MiB slots, read slot by slot (see
    /// the module notes). Refused when no slot holds a disk.
    pub fn open_file(path: &Path) -> Result<BsdosView> {
        let stamp = sd::stamp(path)?;
        let mut f = File::open(path)?;
        let len = f.metadata()?.len();
        if len == 0 || !len.is_multiple_of(SLOT_BYTES as u64) {
            return Err(bad("not a BS-DOS hard disk"));
        }
        let mut disks = Vec::new();
        let mut b = [0u8; SECTOR];
        for k in 0..(len / SLOT_BYTES as u64) as usize {
            read_at(&mut f, (k * SLOT_BYTES) as u64, &mut b)?;
            if boot::check(&b, SLOT_BYTES).is_some() {
                let mut label = [0u8; LABEL_LEN];
                label.copy_from_slice(&b[boot::LABEL_AT..boot::LABEL_AT + LABEL_LEN]);
                disks.push((k, label));
            }
        }
        if disks.is_empty() {
            return Err(bad("not a BS-DOS hard disk"));
        }
        let file = SlotFile { path: path.to_path_buf(), stamp, disks, cur: None };
        Ok(BsdosView { store: Store::File(file), at: None })
    }

    /// True when the image is held in memory whole (anything but a large
    /// hard-disk file): `to_bytes` is then the whole image.
    pub fn in_memory(&self) -> bool {
        matches!(self.store, Store::Mem(_))
    }

    /// A hard disk: several disks, shown as folders at the top.
    pub fn is_hdd(&self) -> bool {
        match &self.store {
            Store::Mem(fs) => fs.is_hdd(),
            Store::File(_) => true,
        }
    }

    pub fn folder(&self) -> Folder {
        self.at
    }

    /// Slot numbers and names of the disks.
    fn disk_list(&self) -> Vec<(usize, [u8; LABEL_LEN])> {
        match &self.store {
            Store::Mem(fs) => fs.disks().into_iter().map(|d| (d.index, d.label)).collect(),
            Store::File(sf) => sf.disks.clone(),
        }
    }

    /// The image holding disk `loc.disk` and `loc` inside it.
    fn fs_at(&self, loc: Loc) -> Result<(&Bsdos, Loc)> {
        match &self.store {
            Store::Mem(fs) => Ok((fs, loc)),
            Store::File(sf) => match &sf.cur {
                Some((slot, fs)) if *slot == loc.disk => Ok((fs, Loc { disk: 0, dir: loc.dir })),
                _ => Err(bad("disk not read")),
            },
        }
    }

    /// The image and the folder the view is in; `not_for_disk` at the top.
    fn fs(&self) -> Result<(&Bsdos, Loc)> {
        let at = self.at.ok_or_else(not_for_disk)?;
        self.fs_at(at)
    }

    fn fs_mut(&mut self) -> Result<(&mut Bsdos, Loc)> {
        let at = self.at.ok_or_else(not_for_disk)?;
        match &mut self.store {
            Store::Mem(fs) => Ok((fs, at)),
            Store::File(sf) => match &mut sf.cur {
                Some((slot, fs)) if *slot == at.disk => Ok((fs, Loc { disk: 0, dir: at.dir })),
                _ => Err(bad("disk not read")),
            },
        }
    }

    /// Goes to folder `f` (`None`: the top, which is the root of a floppy).
    /// On a large hard-disk file the disk is read first. An unknown or
    /// unreadable folder is an error and the view stays where it was.
    pub fn set_folder(&mut self, f: Folder) -> Result<()> {
        let Some(loc) = f else {
            self.at = if self.is_hdd() { None } else { Some(Loc { disk: 0, dir: 0 }) };
            return Ok(());
        };
        if let Store::File(sf) = &mut self.store {
            if !sf.disks.iter().any(|d| d.0 == loc.disk) {
                return Err(bad("no such disk"));
            }
            if sf.cur.as_ref().is_none_or(|c| c.0 != loc.disk) {
                let mut buf = vec![0u8; SLOT_BYTES];
                let mut file = File::open(&sf.path)?;
                if sd::stamp(&sf.path)? != sf.stamp {
                    return Err(Error::Changed);
                }
                read_at(&mut file, (loc.disk * SLOT_BYTES) as u64, &mut buf)?;
                // The disk read replaces the one held only once the folder
                // lists, so a refused folder leaves the view as it was.
                let fs = Bsdos::parse(&buf)?;
                fs.list(Loc { disk: 0, dir: loc.dir })?;
                sf.cur = Some((loc.disk, fs));
                self.at = Some(loc);
                return Ok(());
            }
        }
        let (fs, inner) = self.fs_at(loc)?;
        fs.list(inner)?;
        self.at = Some(loc);
        Ok(())
    }

    /// The rows of the folder: subfolders, then files (see [`Bsdos::list`]).
    /// At the top of a hard disk each row is a disk: `is_dir`, `dir` its slot
    /// number, `name` its 26-byte name.
    pub fn rows(&self) -> Result<Vec<BsdosEntry>> {
        if self.at.is_none() {
            return Ok(self
                .disk_list()
                .into_iter()
                .map(|(slot, label)| {
                    let mut raw = [0u8; 32];
                    raw[0] = 0x80;
                    raw[6..6 + LABEL_LEN].copy_from_slice(&label);
                    super::dir::dir_entry(slot as u16, &raw)
                })
                .collect());
        }
        let (fs, loc) = self.fs()?;
        fs.list(loc)
    }

    /// The folder row `idx` opens, `None` for a file.
    pub fn sub_folder(&self, idx: usize) -> Option<Loc> {
        let e = self.rows().ok()?.into_iter().nth(idx).filter(|e| e.is_dir)?;
        Some(match self.at {
            None => Loc { disk: e.dir as usize, dir: 0 },
            Some(at) => Loc { disk: at.disk, dir: e.dir },
        })
    }

    /// Opens folder row `idx`; false (nothing changes) for a file.
    pub fn enter(&mut self, idx: usize) -> Result<bool> {
        match self.sub_folder(idx) {
            Some(loc) => self.set_folder(Some(loc)).map(|_| true),
            None => Ok(false),
        }
    }

    /// The folder one level up; `None` at the top.
    pub fn up_folder(&self) -> Option<Folder> {
        let at = self.at?;
        if at.dir == 0 {
            return self.is_hdd().then_some(None);
        }
        let (fs, inner) = self.fs_at(at).ok()?;
        let p = fs.parent(inner)?;
        Some(Some(Loc { disk: at.disk, dir: p.dir }))
    }

    /// Path of the folder for titles: `disk 3/` on a hard disk, then the
    /// folder names, each ending in `/`; `""` at the top.
    pub fn path_text(&self) -> String {
        let Some(at) = self.at else { return String::new() };
        let mut names = Vec::new();
        if let Ok((fs, mut loc)) = self.fs_at(at) {
            for _ in 0..MAX_DEPTH {
                if loc.dir == 0 {
                    break;
                }
                let name = fs.dir_name(loc).map(|n| shown(&n)).unwrap_or_else(|_| "?".into());
                names.push(name);
                match fs.parent(loc) {
                    Some(p) => loc = p,
                    None => break,
                }
            }
        }
        names.reverse();
        let mut s = if self.is_hdd() { format!("disk {}/", at.disk) } else { String::new() };
        for n in names {
            s.push_str(&n);
            s.push('/');
        }
        s
    }

    /// Name of the disk the view is in (the first disk at the top).
    pub fn label(&self) -> [u8; LABEL_LEN] {
        let list = self.disk_list();
        let slot = self.at.map(|a| a.disk);
        list.iter().find(|d| Some(d.0) == slot).or(list.first()).map(|d| d.1).unwrap_or([0; LABEL_LEN])
    }

    /// Free bytes of the disk the view is in; at the top the sum over the
    /// disks of an image in memory, `None` for a large hard-disk file.
    pub fn free_bytes(&self) -> Option<u64> {
        match (&self.store, self.at) {
            (Store::Mem(fs), None) => Some(fs.free_bytes()),
            (_, Some(at)) => {
                let (fs, loc) = self.fs_at(at).ok()?;
                fs.disks().into_iter().find(|d| d.index == loc.disk).map(|d| d.free_bytes)
            }
            (Store::File(_), None) => None,
        }
    }

    /// Geometry text `tracks x sides x sectors` of the disk the view is in.
    pub fn geometry(&self) -> Option<boot::Geometry> {
        let (fs, loc) = self.fs().ok()?;
        fs.geometry(loc.disk)
    }

    pub fn load(&self, idx: usize) -> Result<BsdosFile> {
        let (fs, loc) = self.fs()?;
        fs.load(loc, idx)
    }

    pub fn check_room(&self, files: &[&BsdosFile]) -> Result<()> {
        let (fs, loc) = self.fs()?;
        fs.check_room(loc, files)
    }

    pub fn save(&mut self, f: &BsdosFile) -> Result<()> {
        let (fs, loc) = self.fs_mut()?;
        fs.save(loc, f)
    }

    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        let (fs, loc) = self.fs_mut()?;
        fs.delete(loc, idxs)
    }

    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        let (fs, loc) = self.fs_mut()?;
        fs.rename(loc, idx, name)
    }

    pub fn set_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        let (fs, loc) = self.fs_mut()?;
        fs.set_params(loc, idx, typ, param1, param2)
    }

    /// Names the disk the view is in.
    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        let (fs, loc) = self.fs_mut()?;
        fs.set_label(loc.disk, label)
    }

    /// A new folder in the current one; the view stays where it is.
    pub fn mkdir(&mut self, name: &[u8]) -> Result<Loc> {
        let disk = self.at.ok_or_else(not_for_disk)?.disk;
        let (fs, loc) = self.fs_mut()?;
        fs.mkdir(loc, name).map(|l| Loc { disk, dir: l.dir })
    }

    /// The whole image in memory; for a large hard-disk file the 2 MiB of
    /// the disk read (empty when none is).
    pub fn to_bytes(&self) -> Vec<u8> {
        match &self.store {
            Store::Mem(fs) => fs.to_bytes(),
            Store::File(sf) => sf.cur.as_ref().map(|c| c.1.to_bytes()).unwrap_or_default(),
        }
    }

    /// For a large hard-disk file: writes the disk read back into the file
    /// at `path`, in place, only the sectors that differ. `Changed` if the
    /// file is not as it was when opened, or `path` is another file. An
    /// image in memory is not written here (`false`: the caller writes
    /// `to_bytes` whole).
    pub fn commit_file(&self, path: &Path) -> Result<bool> {
        let Store::File(sf) = &self.store else { return Ok(false) };
        let Some((slot, fs)) = &sf.cur else { return Ok(true) };
        let same = sf.path == path
            || matches!((std::fs::canonicalize(&sf.path), std::fs::canonicalize(path)), (Ok(a), Ok(b)) if a == b);
        if !same || sd::stamp(path)? != sf.stamp {
            return Err(Error::Changed);
        }
        let new = fs.to_bytes();
        if new.len() != SLOT_BYTES {
            return Err(bad("disk is not 2 MiB"));
        }
        let mut f = OpenOptions::new().read(true).write(true).open(path)?;
        let base = (slot * SLOT_BYTES) as u64;
        let mut old = vec![0u8; SLOT_BYTES];
        read_at(&mut f, base, &mut old)?;
        for (k, (a, b)) in old.chunks(SECTOR).zip(new.chunks(SECTOR)).enumerate() {
            if a != b {
                f.seek(SeekFrom::Start(base + (k * SECTOR) as u64))?;
                f.write_all(b)?;
            }
        }
        f.sync_all()?;
        Ok(true)
    }
}

/// A 26- or 10-byte name as text: zeros as spaces, trailing spaces dropped.
pub fn shown(name: &[u8]) -> String {
    let n: Vec<u8> = name.iter().map(|&c| if c == 0 { b' ' } else { c }).collect();
    crate::zx_name_display(&n).trim_end().to_string()
}
