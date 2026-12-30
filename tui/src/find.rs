//! Masks (`*`, `?`) and the recursive file search (`GlobalFind`).

use std::fs;
use std::path::{Path, PathBuf};

use zxsn_core::image::{Image, MAX_IMAGE_BYTES};

use crate::panel::{zx_mask_name, Item, ItemKind};
use crate::progress::ProgressCtx;

/// Most results a global search collects.
pub const MAX_FOUND: usize = 1000;

/// The row of `items` (an image's folder as the panel lists it) that `inner`
/// names: its row number when the name still agrees, else the first row by
/// that name that is not deleted.
pub fn inner_item(items: &[Item], inner: &Inner) -> Option<usize> {
    let at = |i: &Item| matches!(&i.kind, ItemKind::Zx { idx, .. } if *idx == inner.idx);
    let live = |i: &Item| !matches!(&i.kind, ItemKind::Zx { entry, .. } if entry.deleted);
    items
        .iter()
        .position(|i| at(i) && i.mask_name() == inner.name)
        .or_else(|| items.iter().position(|i| !i.is_parent() && live(i) && i.mask_name() == inner.name))
}

/// The mask a search uses for what was typed: as it is when it has `*` or `?`,
/// else `*text*` (names containing the text, as people expect from "find").
/// Several masks separated by `,` or `;` are not supported: the text is one mask.
pub fn search_mask(text: &str) -> String {
    let t = text.trim();
    if t.contains(['*', '?']) {
        t.to_string()
    } else {
        format!("*{t}*")
    }
}

/// Case-insensitive DOS-style match: `*` any run, `?` one character. A name
/// without a dot matches masks with a dot as if it ended in `.` (`*.*` matches all).
pub fn wild_match(name: &str, mask: &str) -> bool {
    let mut n: Vec<char> = name.to_lowercase().chars().collect();
    let m: Vec<char> = mask.to_lowercase().chars().collect();
    if m.contains(&'.') && !n.contains(&'.') {
        n.push('.');
    }
    matches(&n, &m)
}

fn matches(n: &[char], m: &[char]) -> bool {
    // Iterative matcher with single-star backtracking.
    let (mut i, mut j) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while i < n.len() {
        if j < m.len() && (m[j] == '?' || m[j] == n[i]) {
            i += 1;
            j += 1;
        } else if j < m.len() && m[j] == '*' {
            star = Some((j, i));
            j += 1;
        } else if let Some((sj, si)) = star {
            j = sj + 1;
            i = si + 1;
            star = Some((sj, si + 1));
        } else {
            return false;
        }
    }
    m[j..].iter().all(|&c| c == '*')
}

/// Where a result lies inside an image: the folders (row names, outermost
/// first; only BS-DOS, IS-DOS and QLWA images have them) and the entry's search name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inner {
    pub dir: Vec<String>,
    /// The folders' row numbers, with `dir`.
    pub at: Vec<usize>,
    pub name: String,
    /// The entry's row number in its folder: several entries may share a
    /// name (`noname` blocks, a deleted older copy); the name is the check.
    pub idx: usize,
}

impl Inner {
    /// `GAMES/ELITE.B`: the entry with its folders, for the row text.
    pub fn shown(&self) -> String {
        let mut s = String::new();
        for d in &self.dir {
            s.push_str(d.trim_end());
            s.push('/');
        }
        s.push_str(&self.name);
        s
    }
}

/// One result: a file or folder (`inner` is `None`), or an entry of the image `path`
/// (`size` is then the entry's length).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: PathBuf,
    pub inner: Option<Inner>,
    pub size: u64,
}

impl Hit {
    pub fn pc(path: PathBuf) -> Hit {
        Hit { path, inner: None, size: 0 }
    }
}

/// What a search found: at most [`MAX_FOUND`] hits, depth first.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// Stopped by the user (Esc in the progress window): `hits` is what came so far.
    pub cancelled: bool,
    /// Stopped at [`MAX_FOUND`] with more left to look at.
    pub full: bool,
}

/// Extensions of the files a search opens as images (`in_images`).
const IMAGE_EXTS: &[&str] = &[
    "trd", "scl", "fdi", "fdd", "tap", "tzx", "dsk", "d80", "d40", "mbd", "mbh", "mgt", "sad", "img", "mdv", "win", "mdr", "opd", "kdi", "udi", "td0", "hdf", "pzx", "csw", "wav", "sp", "slt",
];

/// Folders inside an image the search goes down (cycles are cut by a visited list too).
const MAX_INNER_DEPTH: usize = 8;

/// A file that may be an image by its name.
fn image_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| IMAGE_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The image at `path` opened with its folders `inner.dir` entered (the way to an
/// entry found in it).
pub fn load_inner(path: &Path, inner: &Inner) -> Result<Image, String> {
    let mut img = Image::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    for (k, name) in inner.dir.iter().enumerate() {
        let rows = img.entries();
        let at = inner.at.get(k).copied().filter(|&i| rows.get(i).is_some_and(|e| e.is_dir && e.name == *name));
        let idx = at
            .or_else(|| rows.iter().position(|e| e.is_dir && e.name == *name))
            .ok_or_else(|| format!("No folder {} in {}", name.trim_end(), path.display()))?;
        img.enter_dir(idx).map_err(|e| e.to_string())?;
    }
    Ok(img)
}

/// Files and folders below `root` whose names match `mask`, depth first,
/// at most [`MAX_FOUND`]; with `in_images` also the entries of the disk and tape
/// images among the files. Unreadable folders and images and symlinked folders are
/// skipped. It reports to `pg` (the `Find` window: each folder, the count found) and
/// asks it between directory entries (and image entries) whether to stop.
pub fn global_find(root: &Path, mask: &str, in_images: bool, pg: &ProgressCtx) -> Found {
    let mut out = Found::default();
    walk(root, mask, in_images, pg, &mut out);
    out
}

/// True when the walk is over: cancelled, or [`MAX_FOUND`] found.
fn stop(pg: &ProgressCtx, out: &mut Found) -> bool {
    if !out.cancelled && !out.full {
        if out.hits.len() >= MAX_FOUND {
            out.full = true;
        } else if pg.cancelled() {
            out.cancelled = true;
        }
    }
    out.cancelled || out.full
}

fn walk(dir: &Path, mask: &str, in_images: bool, pg: &ProgressCtx, out: &mut Found) {
    if stop(pg, out) {
        return;
    }
    pg.file(&dir.display().to_string(), 0);
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries = Vec::new();
    for e in rd.flatten() {
        if stop(pg, out) {
            return;
        }
        entries.push(e);
    }
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if stop(pg, out) {
            return;
        }
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if wild_match(&name, mask) {
            out.hits.push(Hit::pc(path.clone()));
            pg.set_completed(out.hits.len());
        }
        let is_real_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
        if is_real_dir {
            walk(&path, mask, in_images, pg, out);
        } else if in_images && image_name(&name) {
            let len = e.metadata().map_or(0, |m| m.len());
            if len > 0 && len <= MAX_IMAGE_BYTES {
                scan_image(&path, mask, pg, out);
            }
        }
    }
}

/// The entries of the image at `path` that match `mask`.
fn scan_image(path: &Path, mask: &str, pg: &ProgressCtx, out: &mut Found) {
    // An SD card image is not a disk: its files are not read here.
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("img") || e.eq_ignore_ascii_case("hdf")) && zxsn_core::sd::probe(path).is_some() {
        return;
    }
    // The window shows the image being read (its folder is the line above).
    pg.image(&path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()));
    let Ok(mut img) = Image::open(path) else { return };
    scan_rows(&mut img, path, mask, &mut (Vec::new(), Vec::new()), &mut Vec::new(), pg, out);
}

/// `dir`: the folders' names and row numbers on the way down.
fn scan_rows(
    img: &mut Image,
    path: &Path,
    mask: &str,
    dir: &mut (Vec<String>, Vec<usize>),
    seen: &mut Vec<zxsn_core::bsdos::Loc>,
    pg: &ProgressCtx,
    out: &mut Found,
) {
    let plus3 = matches!(img, Image::Qdos(_) | Image::Dsk(_));
    let rows = img.entries();
    for (idx, e) in rows.iter().enumerate() {
        if stop(pg, out) {
            return;
        }
        if e.deleted || e.name == ".." || e.name == "<<" {
            continue;
        }
        let name = zx_mask_name(e, plus3);
        if wild_match(&name, mask) {
            let size = if e.is_dir { 0 } else { u64::from(e.length) };
            let inner = Inner { dir: dir.0.clone(), at: dir.1.clone(), name, idx };
            out.hits.push(Hit { path: path.to_path_buf(), inner: Some(inner), size });
            pg.set_completed(out.hits.len());
        }
        if !e.is_dir || dir.0.len() >= MAX_INNER_DEPTH {
            continue;
        }
        let Some(loc) = img.sub_folder(idx) else { continue };
        if seen.contains(&loc) {
            continue;
        }
        seen.push(loc);
        let here = img.folder();
        if img.set_folder(Some(loc)).is_ok() {
            dir.0.push(e.name.clone());
            dir.1.push(idx);
            scan_rows(img, path, mask, dir, seen, pg, out);
            dir.0.pop();
            dir.1.pop();
            let _ = img.set_folder(here);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{search_mask, wild_match};

    #[test]
    fn typed_text_without_wildcards_finds_names_containing_it() {
        assert_eq!(search_mask("Satisf"), "*Satisf*");
        assert_eq!(search_mask(" *.trd "), "*.trd");
        assert_eq!(search_mask("a?c"), "a?c");
        assert!(wild_match("Satisfaction (1989).tap", &search_mask("satisf")));
        assert!(!wild_match("Other.tap", &search_mask("satisf")));
    }

    #[test]
    fn masks() {
        assert!(wild_match("README", "*.*"));
        assert!(wild_match("a.txt", "*.TXT"));
        assert!(wild_match("a.txt", "?.t*"));
        assert!(!wild_match("ab.txt", "?.t*"));
        assert!(wild_match("hello.C", "*.c"));
        assert!(!wild_match("hello.B", "*.c"));
        assert!(wild_match("abcabd", "*abd"));
        assert!(wild_match("x", "*"));
    }
}
