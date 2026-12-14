//! MGT files as BS-DOS, TR-DOS/tape, MDOS and +3DOS files and back. The
//! tape-type files (BASIC, arrays, code, SCREEN$) carry a tape header, so
//! they go through `BsdosFile`, the tape model the other formats already
//! convert to: a program stays a program (autostart line, length without
//! variables), code stays code (start), SCREEN$ becomes code (16384, 6912).
//! Snapshots and the other types (Microdrive, special, opentype, execute,
//! UNI-DOS, SAM) have no tape form and refuse; on a PC or another MGT disk
//! they are copied as they are (`load` / `read`, `save`).

use super::write::trim;
use super::{bad, dir, Mgt, MgtFile};
use crate::bsdos::BsdosFile;
use crate::mdos::MdosFile;
use crate::plus3::Plus3File;
use crate::{Result, ZxFile};

impl Mgt {
    /// Entry `idx` with its data and directory bytes 210–255; the name
    /// without its padding. A SAM BASIC, array, CODE or SCREEN$ file keeps
    /// its 9-byte SAM header (as stored, cut to its length). Saving it on
    /// an MGT disk gives the same file.
    pub fn load(&self, idx: usize) -> Result<MgtFile> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        let data = match dir::sam_body(e.typ, &e.tail, e.sectors) {
            Some(len) if !e.odd => {
                let mut d = self.stored(e)?;
                d.truncate(dir::HEADER_LEN + len as usize);
                d
            }
            _ => self.read(idx)?,
        };
        Ok(MgtFile { name: trim(&e.name).to_vec(), typ: e.raw_type, tail: e.tail, data })
    }
}

impl MgtFile {
    /// As a BS-DOS (tape-model) file; other types refuse, naming the type.
    pub fn to_bsdos(&self) -> Result<BsdosFile> {
        let typ = self
            .tape_type()
            .ok_or_else(|| bad(&format!("{} file has no tape form", dir::type_name(self.typ))))?;
        Ok(BsdosFile {
            typ,
            name: trim(&self.name).to_vec(),
            param1: self.param1(),
            param2: self.param2(),
            has_header: true,
            data: self.data.clone(),
        })
    }

    /// From a BS-DOS file: its tape header as it is; a headerless block
    /// becomes code at `hobeta_start_addr`.
    pub fn from_bsdos(b: &BsdosFile, hobeta_start_addr: u16) -> MgtFile {
        let name = trim(&b.name);
        if !b.has_header {
            return MgtFile::code(name, hobeta_start_addr, b.data.clone());
        }
        MgtFile::tape(b.typ.min(3), name, b.param1, b.param2, b.data.clone())
            .unwrap_or_else(|_| MgtFile::code(name, b.param1, b.data.clone()))
    }

    /// As a TR-DOS/tape file (see `BsdosFile::to_zx`).
    pub fn to_zx(&self) -> Result<ZxFile> {
        self.to_bsdos()?.to_zx(0)
    }

    /// From a TR-DOS/tape file: `B` → program, anything else → code.
    pub fn from_zx(f: &ZxFile) -> MgtFile {
        MgtFile::from_bsdos(&BsdosFile::from_zx(f), 0)
    }

    /// As an MDOS file: `P`, `N`, `C`, or `B` for code and SCREEN$.
    pub fn to_mdos(&self) -> Result<MdosFile> {
        Ok(self.to_bsdos()?.to_mdos(0))
    }

    /// From an MDOS file: `P` → program, `N` / `C` → arrays, the rest code.
    pub fn from_mdos(m: &MdosFile) -> MgtFile {
        MgtFile::from_bsdos(&BsdosFile::from_mdos(m), 0)
    }

    /// As a +3 file with a `PLUS3DOS` header (see `BsdosFile::to_plus3`).
    pub fn to_plus3(&self) -> Result<Plus3File> {
        Ok(self.to_bsdos()?.to_plus3())
    }

    /// From a +3 file; one without a header becomes code at
    /// `hobeta_start_addr`.
    pub fn from_plus3(p: &Plus3File, hobeta_start_addr: u16) -> MgtFile {
        MgtFile::from_bsdos(&BsdosFile::from_plus3(p, hobeta_start_addr), hobeta_start_addr)
    }
}
