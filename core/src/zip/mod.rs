//! Zip archives holding images: reading the central directory and single entries, and
//! rebuilding an archive with one entry replaced. Tar archives are read through the
//! same [`ZipArchive`] (read only).
//!
//! Only what zxsn needs: methods 0 (stored) and 8 (deflate), no encryption, no multi-disk.

mod other;
mod read;
pub mod remote;
mod tar;
mod write;

pub use tar::is_tar_head;

pub use read::{ZipArchive, ZipEntry, ZipListItem};
pub use write::replace_entry;
pub(crate) use write::dos_now;

/// `head` starts like a zip archive: a local file header (`PK 03 04`) or,
/// for an empty one, the end record (`PK 05 06`). zxart has zips named `.dsk`.
pub fn is_zip_head(head: &[u8]) -> bool {
    head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06")
}

/// `head` starts like an archive sn opens as a folder: zip, tar, 7z or RAR.
pub fn is_archive_head(head: &[u8]) -> bool {
    is_zip_head(head) || is_tar_head(head) || other::sniff(head).is_some()
}

/// `path` is a zip, tar, 7z or RAR archive by its name or its first bytes.
pub fn is_zip_file(path: &std::path::Path) -> bool {
    use std::io::Read;
    if path.file_name().is_some_and(|n| is_zip_name(&n.to_string_lossy())) {
        return true;
    }
    let mut head = Vec::with_capacity(tar::BLOCK);
    std::fs::File::open(path).and_then(|f| f.take(tar::BLOCK as u64).read_to_end(&mut head)).is_ok()
        && is_archive_head(&head)
}

/// `name` has the `zip`, `tar`, `7z` or `rar` extension (any case): an
/// archive sn opens as a folder.
pub fn is_zip_name(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|e| ["zip", "tar", "7z", "rar"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}
