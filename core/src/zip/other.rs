//! 7z and RAR archives read as a [`ZipArchive`] (read only): the listing comes
//! from the archive's headers, an entry is unpacked when read (`sevenz-rust2`
//! for 7z, the UnRAR library for RAR). An entry's `local_offset` is its index
//! in the archive's own list; its `raw_name` the name as the library gives it.

use std::fs::File;
use std::path::Path;

use super::read::{ZipArchive, ZipEntry, FLAG_UTF8};
use super::write::dos_datetime;
use crate::{Error, Result};

/// An archive of another kind than zip and tar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    SevenZ,
    Rar,
}

const SIG_7Z: &[u8] = b"7z\xBC\xAF\x27\x1C";
/// RAR 1.5-4.x (`...\x00`) and RAR 5 (`...\x01\x00`).
const SIG_RAR: &[u8] = b"Rar!\x1A\x07";

/// The kind `head` (the first bytes of a file) starts like.
pub fn sniff(head: &[u8]) -> Option<Other> {
    if head.starts_with(SIG_7Z) {
        Some(Other::SevenZ)
    } else if head.starts_with(SIG_RAR) && matches!(head.get(6), Some(0) | Some(1)) {
        Some(Other::Rar)
    } else {
        None
    }
}

fn bad(what: &str, e: impl std::fmt::Display) -> Error {
    Error::Format(format!("{what}: {e}"))
}

/// The entry as sn lists it: `/` between folders, a folder ending in `/`.
fn entry(index: usize, name: &str, is_dir: bool, size: u64, secs: Option<u64>, dos: Option<(u16, u16)>) -> ZipEntry {
    let mut shown = name.replace('\\', "/").trim_start_matches('/').to_string();
    if is_dir && !shown.ends_with('/') {
        shown.push('/');
    }
    let (dos_time, dos_date) = dos.unwrap_or_else(|| dos_datetime(secs.unwrap_or(0)));
    ZipEntry {
        index,
        raw_name: name.as_bytes().to_vec(),
        name: shown,
        is_dir,
        method: 0,
        flags: FLAG_UTF8,
        crc: 0,
        comp_size: size,
        size: if is_dir { 0 } else { size },
        dos_time,
        dos_date,
        local_offset: index as u64,
    }
}

/// Reads the listing of `path` (open as `f`), a `kind` archive.
pub(super) fn read_other(path: &Path, f: &mut File, kind: Other) -> Result<ZipArchive> {
    let len = f.metadata()?.len();
    let entries = match kind {
        Other::SevenZ => list_7z(path)?,
        Other::Rar => list_rar(path)?,
    };
    // The entries in their order; a name met again (a 7z anti-item, a RAR file
    // in two volumes) keeps the first.
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<ZipEntry> = entries.into_iter().filter(|e| seen.insert(e.name.clone())).collect();
    for (i, e) in out.iter_mut().enumerate() {
        e.index = i;
    }
    Ok(ZipArchive::foreign(path, out, len, kind))
}

fn list_7z(path: &Path) -> Result<Vec<ZipEntry>> {
    let r = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty()).map_err(|e| bad("7z", e))?;
    Ok(r.archive()
        .files
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.is_anti_item)
        .map(|(i, f)| {
            let secs = f.has_last_modified_date.then(|| {
                std::time::SystemTime::from(f.last_modified_date).duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
            });
            entry(i, &f.name, f.is_directory, f.size, secs, None)
        })
        .collect())
}

fn list_rar(path: &Path) -> Result<Vec<ZipEntry>> {
    let mut a = unrar::Archive::new(path).open_for_listing().map_err(|e| bad("RAR", e))?;
    let mut out = Vec::new();
    while let Some(h) = a.read_header().map_err(|e| bad("RAR", e))? {
        let e = h.entry();
        let name = e.filename.to_string_lossy().into_owned();
        // RAR keeps a DOS date and time: the date in the high word.
        let dos = ((e.file_time & 0xFFFF) as u16, (e.file_time >> 16) as u16);
        out.push(entry(out.len(), &name, e.is_directory(), e.unpacked_size, None, Some(dos)));
        a = h.skip().map_err(|e| bad("RAR", e))?;
    }
    Ok(out)
}

/// The unpacked data of entry `e` of `z`, at most `max` bytes (more: `TooLarge`).
pub(super) fn read_entry(z: &ZipArchive, e: &ZipEntry, kind: Other, max: u64) -> Result<Vec<u8>> {
    if e.is_dir {
        return Ok(Vec::new());
    }
    if e.size > max {
        return Err(Error::TooLarge);
    }
    let name = String::from_utf8_lossy(&e.raw_name).into_owned();
    let data = match kind {
        Other::SevenZ => {
            let mut r = sevenz_rust2::ArchiveReader::open(&z.path, sevenz_rust2::Password::empty()).map_err(|e| bad("7z", e))?;
            r.read_file(&name).map_err(|e| bad("7z", e))?
        }
        Other::Rar => {
            let mut a = unrar::Archive::new(&z.path).open_for_processing().map_err(|e| bad("RAR", e))?;
            loop {
                let Some(h) = a.read_header().map_err(|e| bad("RAR", e))? else {
                    return Err(Error::Format("Image changed on disk".into()));
                };
                if h.entry().filename.to_string_lossy() == name && h.entry().is_file() {
                    break h.read().map_err(|e| bad("RAR", e))?.0;
                }
                a = h.skip().map_err(|e| bad("RAR", e))?;
            }
        }
    };
    if data.len() as u64 > max {
        return Err(Error::TooLarge);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_their_first_bytes() {
        assert_eq!(sniff(b"7z\xBC\xAF\x27\x1C\x00\x04"), Some(Other::SevenZ));
        assert_eq!(sniff(b"Rar!\x1A\x07\x00\xCF"), Some(Other::Rar));
        assert_eq!(sniff(b"Rar!\x1A\x07\x01\x00"), Some(Other::Rar));
        assert_eq!(sniff(b"Rar!\x1A\x07\x05"), None);
        assert_eq!(sniff(b"PK\x03\x04"), None);
    }

    #[test]
    fn names_as_sn_lists_them() {
        let e = entry(3, "GAMES\\A\\elite.tap", false, 100, Some(0), None);
        assert_eq!((e.name.as_str(), e.is_dir, e.size, e.local_offset), ("GAMES/A/elite.tap", false, 100, 3));
        assert_eq!(e.raw_name, b"GAMES\\A\\elite.tap");
        let d = entry(0, "GAMES", true, 0, None, None);
        assert_eq!((d.name.as_str(), d.is_dir), ("GAMES/", true));
    }
}
