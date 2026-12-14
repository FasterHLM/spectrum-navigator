//! Where an open image lives: a file on disk, an entry of a zip archive or a file
//! inside an SD card image.

use std::path::{Path, PathBuf};

use crate::sd::{self, SdStamp};
use crate::zip::{ZipArchive, ZipEntry};
use crate::{Error, Result};

pub(crate) fn changed_on_disk() -> Error {
    Error::Format("Image changed on disk".into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageLoc {
    File(PathBuf),
    /// Entry `raw_name` of `zip`, as it was when opened (`crc`, `size`), so that a
    /// save can tell whether the archive changed meanwhile.
    Zip { zip: PathBuf, raw_name: Vec<u8>, name: String, crc: u32, size: u64 },
    /// File `path` (`"games/x.trd"`) inside SD image `img`, which had `stamp` when
    /// opened; a save refuses (`Changed`) if the image file changed meanwhile.
    Sd { img: PathBuf, path: String, stamp: SdStamp },
}

impl ImageLoc {
    pub fn zip_entry(zip: &Path, e: &ZipEntry) -> ImageLoc {
        ImageLoc::Zip {
            zip: zip.to_path_buf(),
            raw_name: e.raw_name.clone(),
            name: e.name.clone(),
            crc: e.crc,
            size: e.size,
        }
    }

    /// An entry of a tar, 7z or RAR archive: read only (sn writes only zip).
    pub fn in_tar(&self) -> bool {
        use std::io::Read;
        let ImageLoc::Zip { zip, .. } = self else { return false };
        let mut head = Vec::new();
        std::fs::File::open(zip).and_then(|f| f.take(512).read_to_end(&mut head)).is_ok()
            && crate::zip::is_archive_head(&head)
            && !crate::zip::is_zip_head(&head)
    }

    /// The file path, `<zip path>/<entry name>` or `<sd image>/<path>`.
    pub fn display(&self) -> String {
        match self {
            ImageLoc::File(p) => p.display().to_string(),
            ImageLoc::Zip { zip, name, .. } => format!("{}/{}", zip.display(), name),
            ImageLoc::Sd { img, path, .. } => format!("{}/{}", img.display(), path),
        }
    }

    /// Extension of the file name (for a zip entry or an SD file, of the last part of
    /// its name).
    pub fn ext_hint(&self) -> String {
        let name = match self {
            ImageLoc::File(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            ImageLoc::Zip { name: n, .. } | ImageLoc::Sd { path: n, .. } => n.rsplit('/').next().unwrap_or("").to_string(),
        };
        Path::new(&name).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Folder holding the file, the archive or the SD image.
    pub fn folder(&self) -> PathBuf {
        let p = match self {
            ImageLoc::File(p) => p,
            ImageLoc::Zip { zip: p, .. } | ImageLoc::Sd { img: p, .. } => p,
        };
        p.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    /// For a zip entry, the same entry with `crc` and `size` as they are on disk now
    /// (`"Image changed on disk"` if it is gone); for an SD file, the same file with the
    /// image's stamp as it is now (call it after a commit, which changes the image); a
    /// file location is returned as is.
    pub fn refreshed(&self) -> Result<ImageLoc> {
        match self {
            ImageLoc::File(_) => Ok(self.clone()),
            ImageLoc::Zip { zip, raw_name, .. } => {
                let z = ZipArchive::open(zip)?;
                let e = z.find_entry(raw_name).ok_or_else(changed_on_disk)?;
                Ok(ImageLoc::zip_entry(zip, e))
            }
            ImageLoc::Sd { img, path, .. } => Ok(ImageLoc::Sd { img: img.clone(), path: path.clone(), stamp: sd::stamp(img)? }),
        }
    }
}
