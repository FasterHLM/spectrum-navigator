//! A QL volume: a floppy (`Qdos`), a Microdrive cartridge (`Mdv`) or a
//! QLWA hard disk (`QlWin`). All hold the same directory
//! entries and file headers, so the panel, the viewer and copying treat
//! them alike through these calls; a hard disk also has directories (see
//! [`QlMedium::win`]).

use super::mdv::{self, Mdv};
use super::win::{self, QlWin};
use super::{Qdos, QdosEntry, QdosFile};
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub enum QlMedium {
    Disk(Qdos),
    Mdv(Mdv),
    /// A `QXL.WIN` hard disk.
    Win(QlWin),
}

impl From<Qdos> for QlMedium {
    fn from(q: Qdos) -> QlMedium {
        QlMedium::Disk(q)
    }
}

impl From<Mdv> for QlMedium {
    fn from(m: Mdv) -> QlMedium {
        QlMedium::Mdv(m)
    }
}

impl From<QlWin> for QlMedium {
    fn from(w: QlWin) -> QlMedium {
        QlMedium::Win(w)
    }
}

/// `$e` on any volume but a hard disk the opening check did not find whole
/// (`ReadOnly`).
macro_rules! each_rw {
    ($self:expr, $q:ident => $e:expr) => {
        match $self {
            QlMedium::Disk($q) => $e,
            QlMedium::Mdv($q) => $e,
            QlMedium::Win(w) if w.read_only() => Err(Error::ReadOnly),
            QlMedium::Win($q) => $e,
        }
    };
}

macro_rules! each {
    ($self:expr, $q:ident => $e:expr) => {
        match $self {
            QlMedium::Disk($q) => $e,
            QlMedium::Mdv($q) => $e,
            QlMedium::Win($q) => $e,
        }
    };
}

impl QlMedium {
    /// A QL floppy, cartridge or hard disk by content (see `is_qdos`,
    /// `mdv::is_mdv`, `win::is_win`).
    pub fn detect(bytes: &[u8]) -> bool {
        super::is_qdos(bytes) || win::is_win(bytes) || mdv::is_mdv(bytes)
    }

    /// A floppy for `QL5A`/`QL5B` bytes, a hard disk for `QLWA`, else a cartridge.
    pub fn parse(bytes: &[u8]) -> Result<QlMedium> {
        if super::is_qdos(bytes) {
            Qdos::parse(bytes).map(QlMedium::Disk)
        } else if win::is_win(bytes) {
            QlWin::parse(bytes.to_vec()).map(QlMedium::Win)
        } else {
            Mdv::parse(bytes).map(QlMedium::Mdv)
        }
    }

    pub fn disk(&self) -> Option<&Qdos> {
        match self {
            QlMedium::Disk(q) => Some(q),
            _ => None,
        }
    }

    pub fn mdv(&self) -> Option<&Mdv> {
        match self {
            QlMedium::Mdv(m) => Some(m),
            _ => None,
        }
    }

    pub fn win(&self) -> Option<&QlWin> {
        match self {
            QlMedium::Win(w) => Some(w),
            _ => None,
        }
    }

    pub fn win_mut(&mut self) -> Option<&mut QlWin> {
        match self {
            QlMedium::Win(w) => Some(w),
            _ => None,
        }
    }

    pub fn is_mdv(&self) -> bool {
        matches!(self, QlMedium::Mdv(_))
    }

    /// A QLWA hard disk.
    pub fn is_win(&self) -> bool {
        matches!(self, QlMedium::Win(_))
    }

    /// An HD floppy.
    pub fn is_hd(&self) -> bool {
        self.disk().is_some_and(Qdos::is_hd)
    }

    pub fn entries(&self) -> Vec<QdosEntry> {
        each!(self, q => q.entries())
    }

    pub fn read(&self, idx: usize) -> Result<Vec<u8>> {
        each!(self, q => q.read(idx))
    }

    pub fn load(&self, idx: usize) -> Result<QdosFile> {
        each!(self, q => q.load(idx))
    }

    pub fn label(&self) -> Vec<u8> {
        each!(self, q => q.label())
    }

    pub fn free_bytes(&self) -> u64 {
        each!(self, q => q.free_bytes())
    }

    /// True for a hard disk the opening check did not find whole, and a
    /// floppy or cartridge with a level-2 directory.
    pub fn read_only(&self) -> bool {
        match self {
            QlMedium::Disk(q) => q.read_only(),
            QlMedium::Mdv(m) => m.read_only(),
            QlMedium::Win(w) => w.read_only(),
        }
    }

    /// The whole image (a hard disk read in place: read now, `Changed` if its
    /// file changed).
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        match self {
            QlMedium::Disk(q) => Ok(q.to_bytes()),
            QlMedium::Mdv(m) => Ok(m.to_bytes()),
            QlMedium::Win(w) => w.to_bytes(),
        }
    }

    pub fn check_room(&self, files: &[&QdosFile]) -> Result<()> {
        each_rw!(self, q => q.check_room(files))
    }

    pub fn save(&mut self, f: &QdosFile) -> Result<()> {
        each_rw!(self, q => q.save(f))
    }

    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        each_rw!(self, q => q.delete(idxs))
    }

    pub fn rename(&mut self, idx: usize, name: &[u8]) -> Result<()> {
        each_rw!(self, q => q.rename(idx, name))
    }

    pub fn set_params(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        each_rw!(self, q => q.set_params(idx, typ, data_space))
    }

    pub fn set_label(&mut self, label: &[u8]) -> Result<()> {
        each_rw!(self, q => q.set_label(label))
    }

    /// A new folder in the directory a hard disk shows (`ReadOnly` for a
    /// damaged one; floppies and cartridges have no folders to make).
    pub fn mkdir(&mut self, name: &[u8]) -> Result<crate::bsdos::Loc> {
        match self {
            QlMedium::Win(w) if w.read_only() => Err(Error::ReadOnly),
            QlMedium::Win(w) => w.mkdir(name),
            _ => Err(Error::Format("not supported for this image".into())),
        }
    }
}
