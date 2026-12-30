//! File operations behind F5-F8, F2, Alt+L, Alt+C/P/R and the parameter editor. Each
//! command either does its work at once or opens a dialog; the dialog's
//! answer comes back through [`run`].

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zxsn_core::copy::{self, CopyCfg};
use zxsn_core::disk::{DskImage, SectorDisk};
use zxsn_core::hobeta;
use zxsn_core::image::{Entry, Image, MAX_IMAGE_BYTES};
use zxsn_core::loc::ImageLoc;
use zxsn_core::bsdos::{Bsdos, BsdosView, Folder, Loc as BsLoc};
use zxsn_core::mdos::Mdos;
use zxsn_core::kdi::Kdi;
use zxsn_core::opus::Opus;
use zxsn_core::mdr::Mdr;
use zxsn_core::mgt::Mgt;
use zxsn_core::pcname;
use zxsn_core::plus3::{name83, Plus3Header};
use zxsn_core::qdos::{self, mdv::Mdv, Qdos, QlWin};
use zxsn_core::sd::{self, SdStamp, SdWriter};
use zxsn_core::transfer::Transfer;
use zxsn_core::trdos::{new_trd as make_trd, DirEntry};
use zxsn_core::scl::Scl;
use zxsn_core::tap::Tap;
use zxsn_core::pzx::Pzx;
use zxsn_core::tzx::Tzx;
use zxsn_core::zip::ZipArchive;
use zxsn_core::{char_to_cp866, Error, ZxFile};

use crate::app::{App, AppResult, Mode, Side};
use crate::dialog::{self, Dialog, Field};
use crate::panel::{Item, ItemKind, Panel, PanelSource};
use crate::progress::ProgressCtx;

/// What a dialog's answer is used for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Alt+F12: the row picked among these places.
    History { places: Vec<crate::app::HistEntry> },
    /// `keep`: the source panel keeps its marks afterwards (a drag); `mv`: a move (F6),
    /// what was copied whole is then removed from the source.
    CopyBlock { raw: bool, source: CopySource, to: Side, keep: bool, mv: bool },
    /// F6 between different kinds of storage: `source` into the panel on side `to`.
    Move { source: CopySource, to: Side },
    Delete,
    /// `name`, `typ` are the entry's own bytes; `shown_name`/`shown_ext` its panel text.
    RenameImage { idx: usize, name: Vec<u8>, typ: u8, shown_name: String, shown_ext: String },
    /// F6 from a PC folder into another: the target folder is the field.
    MovePc,
    /// F6 between folders of one SD image: the target folder is the field.
    MoveSd,
    /// F9 on a PC panel: row `name` of the panel's folder.
    RenameOnlyPc { name: String },
    /// F9 in an SD image: row `name` of the panel's folder.
    RenameOnlySd { name: String },
    Compact,
    Label,
    /// `line` is the autostart line as it was shown.
    EditParams { idx: usize, line: String },
    /// F4 on a DSK file: the `PLUS3DOS` header fields.
    EditPlus3 { idx: usize },
    /// F4 on an MDOS file: type and the two parameters.
    EditMdos { idx: usize },
    EditOpus { idx: usize },
    /// F4 on a BS-DOS file: tape type and the two parameters.
    EditBsdos { idx: usize },
    EditMdr { idx: usize },
    /// F4 on an MGT file: type and the two parameters.
    EditMgt { idx: usize },
    /// F4 on a QL file: type and data space.
    EditQdos { idx: usize },
    /// F2, the first window: the index of the format row.
    /// `formats` as the rows of the window: `None` for a group header.
    NewImageFormat { formats: Vec<Option<ImageFormat>> },
    /// F2, the name window of a new image of `format`.
    NewImageName { format: ImageFormat },
    /// The second window of a new TRD (label, tracks); `name` ends in `.trd`.
    NewImageTrd { name: String },
    /// The size window of a new SD image `name`.
    NewImageImg { name: String },
    /// The size window of a new HDF `name`.
    NewImageHdf { name: String },
    /// The label window of a new QL disk `name`.
    NewImageQl { name: String },
    /// The label window of a new QL Microdrive cartridge `name`.
    NewImageMdv { name: String },
    /// The size window of a new Opus Discovery disk `name`.
    NewImageOpus { name: String },
    /// The disk count window of a new MB-02 hard disk `name`.
    NewImageMbh { name: String },
    /// The volume name window of a new QL hard disk `name`.
    NewImageWin { name: String },
    /// The size window of a new QL hard disk `name` named `label`.
    NewImageWinSize { name: String, label: String },
    NewImageOverwrite { path: PathBuf, kind: NewKind },
    /// In an SD image: `path` (whole, inside the image) is there already.
    NewImageOverwriteSd { path: String, kind: NewKind },
    TrdClean { loc: ImageLoc },
    TrdPack { loc: ImageLoc },
    ToggleHobeta { path: PathBuf },
    MkDir,
    /// Options > Copy settings: auto-move, Hobeta naming, Hobeta start address (until the program ends).
    CopySettings,
    /// The About window: nothing to do.
    About,
    /// F5 of folders of the zxart.ee panel (`picks` of panel `from`), confirmed:
    /// every program in them downloaded and copied into panel `to`.
    ZxArtCopy { from: Side, picks: Vec<PanelPick>, to: Side, keep: bool },
    /// The ZXDB database is downloaded (or updated), confirmed: panel `side` then shows it.
    ZxdbDatabase { side: Side },
    /// F5 into an SD image: file `plan.files[at]` is there already; the answer is asked.
    SdOverwrite { plan: SdPlan, at: usize },
}

/// Largest file a Hobeta header can describe (255 sectors).
const MAX_HOBETA: u64 = 65280;

/// Error text for the status line (`Disk full`, `Directory full`, format messages as they are).
fn ce(e: Error) -> String {
    match e {
        Error::DiskFull => "Disk full".into(),
        Error::DirFull => "Directory full".into(),
        Error::TooLarge => "File too large".into(),
        Error::ReadOnly => "Image is read-only".into(),
        Error::Format(s) => s,
        e => e.to_string(),
    }
}

fn io(e: std::io::Error) -> String {
    ce(e.into())
}

fn open_image(loc: &ImageLoc) -> Result<Image, String> {
    Image::open_loc(loc).map_err(ce)
}

/// [`open_image`], in folder `dir` (BS-DOS; one that is gone is an error).
fn open_image_in(loc: &ImageLoc, dir: Folder) -> Result<Image, String> {
    let mut img = open_image(loc)?;
    img.set_folder(dir).map_err(ce)?;
    Ok(img)
}

fn open_dialog(app: &mut App, d: Dialog) -> AppResult {
    app.mode = Mode::Dialog(d);
    Ok(())
}

/// Marked rows, or the row under the cursor when nothing is marked (`..` never counts).
fn selection(p: &Panel) -> Vec<Item> {
    if p.marked.is_empty() {
        p.current().filter(|i| !i.is_parent()).cloned().into_iter().collect()
    } else {
        p.marked.iter().filter_map(|&i| p.items.get(i)).filter(|i| !i.is_parent()).cloned().collect()
    }
}

/// A panel row to copy, kept so it can be found again after a dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelPick {
    /// A file of a PC folder, by name.
    PcFile(String),
    /// A file of a zip folder: archive entry `entry` of `size` bytes, named `name` in the folder.
    ZipFile { entry: usize, size: u64, name: String },
    /// Catalog entry `idx` of an image, as the panel showed it (checked by `ensure_fresh`).
    Zx { idx: usize, entry: Entry },
    /// A file of an SD image folder, by name, of `size` bytes as listed.
    SdFile { name: String, size: u64 },
    /// A folder of an SD image folder, by name.
    SdDir(String),
    /// A row of the zxart.ee panel (a program, release, folder or file), by its name.
    ZxArt { name: String, row: Box<crate::zxart::Row> },
    /// A row that is not copied (a folder, a find result).
    Other(String),
}

impl PanelPick {
    pub fn of(item: &Item) -> PanelPick {
        match &item.kind {
            ItemKind::File { .. } => PanelPick::PcFile(item.name.clone()),
            ItemKind::ZipFile { entry, size, .. } => {
                PanelPick::ZipFile { entry: *entry, size: *size, name: item.name.clone() }
            }
            ItemKind::Zx { idx, entry, .. } => PanelPick::Zx { idx: *idx, entry: entry.clone() },
            ItemKind::SdFile { size, .. } => PanelPick::SdFile { name: item.name.clone(), size: *size },
            ItemKind::SdDir { .. } => PanelPick::SdDir(item.name.clone()),
            ItemKind::ZxArt(row) => PanelPick::ZxArt { name: item.name.clone(), row: row.clone() },
            _ => PanelPick::Other(item.name.clone()),
        }
    }
}

/// What a copy takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopySource {
    /// Rows of the panel on `side`.
    Panel { side: Side, items: Vec<PanelPick> },
    /// PC files from anywhere (dropped from outside); missing paths are skipped, and
    /// folders too, except into an SD image (copied with all they hold).
    PcFiles(Vec<PathBuf>),
}

/// The rows `copy` (F5) takes from panel `p`.
pub(crate) fn picks(p: &Panel) -> Vec<PanelPick> {
    selection(p).iter().map(PanelPick::of).collect()
}

/// Refusal for anything that would change a zip archive shown as a folder.
pub const READ_ONLY: &str = "Archive is read-only";

/// An image shown in `src` that is not written: a QL hard disk (QXL.WIN) that is
/// damaged (the opening check failed) or inside a zip archive, a CSW tape, or any
/// image inside a tar archive. Changes are refused before any question.
fn never_written(src: &PanelSource) -> bool {
    match src {
        PanelSource::Image { img: Image::Qdos(q), loc } if q.is_win() => q.read_only() || matches!(loc, ImageLoc::Zip { .. }),
        PanelSource::Image { img: Image::Tzx(t), .. } if t.read_only() => true,
        PanelSource::Image { loc, .. } => loc.in_tar(),
        _ => false,
    }
}

/// A QL hard disk (QXL.WIN) shown in `src`.
fn ql_hard_disk(src: &PanelSource) -> bool {
    matches!(src, PanelSource::Image { img: Image::Qdos(q), .. } if q.is_win())
}

/// `ReadOnly` for an image in `src` that is not written (see [`never_written`]).
fn refuse_never_written(src: &PanelSource) -> AppResult {
    if never_written(src) {
        return Err(ce(Error::ReadOnly));
    }
    Ok(())
}

/// Refusal for an operation an SD image panel does not do (yet).
pub const SD_NOT_AVAILABLE: &str = "Not available in an SD image";

enum Loc {
    Pc(PathBuf),
    /// An image, and the folder inside it the panel is in (BS-DOS).
    Image(ImageLoc, Folder),
    Zip { zip: PathBuf, dir: String },
    /// Folder `dir` (`""` or `"a/b/"`) of SD image `img`, as listed at `stamp`.
    Sd { img: PathBuf, dir: String, stamp: SdStamp },
}

fn loc(p: &Panel) -> Result<Loc, String> {
    match &p.source {
        PanelSource::Pc { dir } => Ok(Loc::Pc(dir.clone())),
        PanelSource::Image { loc, img } => Ok(Loc::Image(loc.clone(), img.folder())),
        PanelSource::Zip { zip, dir } => Ok(Loc::Zip { zip: zip.clone(), dir: dir.clone() }),
        PanelSource::Found { .. } => Err("Not available in find results".into()),
        PanelSource::ZxArt { .. } => Err(crate::zxart::read_only(&p.source).into()),
        PanelSource::Sd { img, dir, stamp } => Ok(Loc::Sd { img: img.clone(), dir: dir.clone(), stamp: stamp.clone() }),
    }
}

/// The archive on disk and, for each file row among `items` (folders left
/// out), its entry index and PC name: the last segment of the entry name, so
/// nothing in the name can point outside the target folder. Refuses rows the
/// archive no longer has at that index.
fn zip_files(zip: &Path, dir: &str, items: &[PanelPick]) -> Result<(ZipArchive, Vec<(usize, String)>), String> {
    let z = ZipArchive::open(zip).map_err(|e| format!("Cannot read {}: {}", zip.display(), ce(e)))?;
    let mut out = Vec::new();
    for it in items {
        let &PanelPick::ZipFile { entry, size, ref name } = it else { continue };
        let e = z.entries.get(entry).filter(|e| !e.is_dir && e.size == size && e.name == format!("{dir}{name}"));
        let Some(e) = e else { return Err("Archive changed on disk".into()) };
        out.push((entry, e.name.rsplit('/').next().unwrap_or_default().to_string()));
    }
    Ok((z, out))
}

/// Contents of the zip file row `item` of folder `dir` in `zip` (for the viewer).
pub(crate) fn zip_entry(zip: &Path, dir: &str, item: &Item) -> Result<Vec<u8>, String> {
    let (z, files) = zip_files(zip, dir, &[PanelPick::of(item)])?;
    let (idx, _) = files.first().ok_or("Not a file")?;
    z.read_entry(*idx).map_err(ce)
}

/// The zip file row `item` of folder `dir` in `zip` opened as an image, or
/// `None` when it cannot be read or is not an image. A row the archive no
/// longer has is an error.
pub(crate) fn zip_image(zip: &Path, dir: &str, item: &Item) -> Result<Option<(ImageLoc, Image)>, String> {
    let (z, files) = zip_files(zip, dir, &[PanelPick::of(item)])?;
    let Some(&(idx, _)) = files.first() else { return Ok(None) };
    // Of two entries with one name the first opens, as a save replaces that one.
    let e = z.find_entry(&z.entries[idx].raw_name).unwrap_or(&z.entries[idx]);
    let loc = ImageLoc::zip_entry(zip, e);
    // An entry that cannot be unpacked (encrypted, unknown method, damaged, too large) says
    // why; one that unpacks but is not an image is left alone.
    let bytes = z.read_entry(e.index).map_err(ce)?;
    Ok(Image::from_bytes(bytes, &loc.ext_hint()).ok().map(|img| (loc, img)))
}

/// Entry `idx` unpacked, or `None` with the reason noted (too large, unsupported, damaged).
fn read_zip(z: &ZipArchive, idx: usize, name: &str, skipped: &mut Skipped) -> Result<Option<Vec<u8>>, String> {
    match z.read_entry(idx) {
        Ok(d) => Ok(Some(d)),
        Err(Error::TooLarge) => {
            skipped.add(name, TOO_LARGE);
            Ok(None)
        }
        Err(Error::Format(s)) => {
            skipped.add(name, &s);
            Ok(None)
        }
        Err(e) => Err(ce(e)),
    }
}

/// Writes `data` as a new PC file `dir/name` (made unique, never overwriting);
/// a partly written file is removed.
fn write_new_pc(dir: &Path, name: &str, data: &[u8]) -> AppResult {
    use std::io::Write;
    let path = pcname::unique(dir, name);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(io)?;
    if let Err(e) = f.write_all(data).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(&path);
        return Err(io(e));
    }
    Ok(())
}

/// True if a zip file among `items` going into a non-DSK image is not Hobeta
/// (a TZX file into a TZX is not asked about either), so the block size is needed.
fn zip_needs_block(zip: &Path, dir: &str, items: &[PanelPick], tape_sig: Option<&[u8]>, unpack: bool) -> Result<bool, String> {
    let (z, files) = zip_files(zip, dir, items)?;
    for (idx, name) in files {
        // An image file gives its own files: nothing to cut.
        if unpack && z.read_entry(idx).is_ok_and(|d| copy::image_in_file(&name, &d).is_some()) {
            continue;
        }
        if tape_sig.is_none() && z.entries[idx].size > MAX_HOBETA + 17 {
            return Ok(true);
        }
        let data = match z.read_entry(idx) {
            Ok(d) => d,
            Err(Error::TooLarge) => return Ok(true),
            // Damaged or unsupported: the copy skips it with the reason.
            Err(Error::Format(_)) => continue,
            Err(e) => return Err(ce(e)),
        };
        if tape_sig.is_some_and(|sig| data.starts_with(sig)) {
            continue;
        }
        if data.len() as u64 > MAX_HOBETA + 17 || hobeta::parse(&data).is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn other(app: &App) -> &Panel {
    match app.focus {
        Side::Left => &app.right,
        Side::Right => &app.left,
    }
}

/// Re-reads both panels from disk (both may show the same file or folder).
fn refresh(app: &mut App) -> AppResult {
    let a = app.left.reload();
    let b = app.right.reload();
    a.and(b)
}

/// [`refresh`] that keeps the marks of both panels, on the same names.
fn refresh_marked(app: &mut App) -> AppResult {
    let (l, r) = (marks_of(&app.left), marks_of(&app.right));
    let res = refresh(app);
    remark(&mut app.left, l);
    remark(&mut app.right, r);
    res
}

/// Where the image the active panel shows lives, and the folder inside it it shows.
fn image_loc(app: &App) -> Result<(ImageLoc, Folder), String> {
    match &app.active().source {
        PanelSource::Image { loc, img } => Ok((loc.clone(), img.folder())),
        _ => Err("Not available on a PC panel".into()),
    }
}

fn pc_dir(app: &App) -> Result<PathBuf, String> {
    match &app.active().source {
        PanelSource::Pc { dir } => Ok(dir.clone()),
        _ => Err("Not available in an image".into()),
    }
}

/// A new PC file or folder name: not empty, no path parts, nothing Windows rejects.
fn valid_name(name: &str) -> Result<(), String> {
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    let reserved = matches!(stem.as_str(), "con" | "nul" | "prn" | "aux")
        || ["com", "lpt"].iter().any(|p| {
            stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
        });
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || reserved
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c));
    if bad {
        Err("Invalid file name".into())
    } else {
        Ok(())
    }
}

/// `text` as TR-DOS name bytes (CP866).
fn zx_bytes(text: &str) -> Result<Vec<u8>, String> {
    text.chars()
        .map(|c| match char_to_cp866(c) {
            b'?' if c != '?' => Err(format!("Character '{c}' is not available in ZX names")),
            b => Ok(b),
        })
        .collect()
}

/// `text` padded with spaces (or cut) to `N` bytes (8 for a name, 11 for a TRD label).
fn zx_name<const N: usize>(text: &str) -> Result<[u8; N], String> {
    let mut n = [b' '; N];
    for (d, s) in n.iter_mut().zip(zx_bytes(text)?) {
        *d = s;
    }
    Ok(n)
}

fn dos_entry(img: &Image, idx: usize) -> Option<DirEntry> {
    match img {
        Image::Trd(t) => t.dir.get(idx).copied(),
        Image::Fdi(t) => t.dir.get(idx).copied(),
        Image::Fdd(t) => t.dir.get(idx).copied(),
        Image::Sec(t) => t.dir.get(idx).copied(),
        _ => None,
    }
}

/// The autostart line stored as `0x80 0xAA lo hi` after a BASIC file's data
/// (program and variables).
fn basic_line(f: &ZxFile) -> Option<u16> {
    let at = f.data_len();
    match f.body.get(at..at + 4) {
        Some([0x80, 0xAA, lo, hi]) if f.typ == b'B' => Some(u16::from_le_bytes([*lo, *hi])),
        _ => None,
    }
}

// ---------------------------------------------------------------- copy (F5)

/// F5 / Alt+F5: the active panel's selection into the other panel.
pub fn copy(app: &mut App, raw: bool) -> AppResult {
    let (from, to) = match app.focus {
        Side::Left => (Side::Left, Side::Right),
        Side::Right => (Side::Right, Side::Left),
    };
    let items = picks(app.active());
    copy_from(app, CopySource::Panel { side: from, items }, to, raw)
}

/// Copies `source` into the panel on side `to`, as F5 does. Asks for the
/// block size first when plain PC files go into an image.
pub fn copy_from(app: &mut App, source: CopySource, to: Side, raw: bool) -> AppResult {
    copy_with(app, source, to, raw, false)
}

/// [`copy_from`]; with `keep` the source panel keeps its marks (a drag).
pub(crate) fn copy_with(app: &mut App, source: CopySource, to: Side, raw: bool, keep: bool) -> AppResult {
    copy_or_move(app, source, to, raw, keep, false)
}

/// [`copy_with`]; with `mv` a move (F6): once copied, the source loses what was copied
/// whole (asked questions carry `mv` on).
fn copy_or_move(app: &mut App, source: CopySource, to: Side, raw: bool, keep: bool, mv: bool) -> AppResult {
    // From the zxart.ee panel: downloaded, then copied as PC files (never moved).
    if let CopySource::Panel { side, items } = &source {
        if matches!(app.panel(*side).source, PanelSource::ZxArt { .. }) {
            if mv {
                return Err(crate::zxart::read_only(&app.panel(*side).source).into());
            }
            return crate::zxart::copy(app, *side, items, to, raw, keep);
        }
    }
    let target = app.panel(to);
    if matches!(target.source, PanelSource::ZxArt { .. }) {
        return Err(crate::zxart::read_only(&target.source).into());
    }
    if crate::zxart::cache_copy(target) {
        return Err(crate::zxart::CACHE_COPY.into());
    }
    if matches!(target.source, PanelSource::Zip { .. }) {
        return Err(READ_ONLY.into());
    }
    // A NEX or SPG file, a cartridge, an IS-DOS disk or a QL hard disk takes nothing: refused before any question.
    if matches!(target.source, PanelSource::Image { img: Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_), .. }) || never_written(&target.source) {
        return Err(ce(Error::ReadOnly));
    }
    let empty = match &source {
        CopySource::Panel { items, .. } => items.is_empty(),
        CopySource::PcFiles(paths) => paths.is_empty(),
    };
    if empty {
        return Ok(());
    }
    // A DSK, MDOS, BS-DOS, MGT or QL disk takes every PC file whole: no block size to ask.
    let target_dsk = matches!(
        target.source,
        PanelSource::Image { img: Image::Dsk(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Qdos(_), .. }
    );
    // A tape container file (TZX into a TZX, PZX into a PZX) goes in block by block.
    let tape_sig: Option<&[u8]> = match target.source {
        PanelSource::Image { img: Image::Tzx(_), .. } => Some(TZX_SIG),
        PanelSource::Image { img: Image::Pzx(_), .. } => Some(PZX_SIG),
        _ => None,
    };
    let to_loc = loc(target)?;
    let src = resolve(app, &source)?;
    if let Src::Sd { img, stamp, .. } = &src {
        if let Err(e) = sd_fresh(img, stamp) {
            // The SD image changed behind its panel: show what is on disk now.
            let _ = refresh_marked(app);
            return Err(e);
        }
    }
    if let Loc::Sd { img, dir, stamp } = &to_loc {
        return match sd_plan(app, &src, &source, raw, img, dir, stamp) {
            Ok(mut plan) => {
                plan.mv = mv.then(|| source.clone());
                plan.keep = keep;
                plan.source = Some(source.clone());
                keeping_marks(app, &source, keep, |app| sd_next(app, plan, 0))
            }
            Err(e) => {
                // In use, changed, unreadable: show what is on disk now.
                let _ = refresh_marked(app);
                Err(e)
            }
        };
    }
    let ask = match (src, to_loc, target_dsk) {
        (Src::Zip { zip, dir, items }, Loc::Image(..), false) => match zip_needs_block(&zip, &dir, items, tape_sig, !raw) {
            Ok(b) => b,
            Err(e) => {
                // The panel may show an older archive: show what is on disk now.
                let _ = refresh_marked(app);
                return Err(e);
            }
        },
        (Src::Sd { img, dir, items, .. }, Loc::Image(..), false) => match sd_needs_block(&img, &dir, items, tape_sig, !raw) {
            Ok(b) => b,
            Err(e) => {
                // The panel may show files the SD image no longer has: show what is on disk now.
                let _ = refresh_marked(app);
                return Err(e);
            }
        },
        (Src::Pc(paths), Loc::Image(..), false) => pc_needs_block(&paths, tape_sig, !raw)?,
        _ => false,
    };
    if ask {
        let f = Field::new("Block size (sectors)", "255", 3);
        return open_dialog(app, dialog::input("Copy", vec![f], Op::CopyBlock { raw, source, to, keep, mv }));
    }
    keeping_marks(app, &source, keep, |app| run_copy(app, &source, to, raw, 255, mv, keep))
}

/// True if a PC file among `paths` going into a non-DSK image is not Hobeta
/// (a TZX file into a TZX is not asked about either), so the block size is needed.
fn pc_needs_block(paths: &[PathBuf], tape_sig: Option<&[u8]>, unpack: bool) -> Result<bool, String> {
    for path in paths {
        // A TZX file goes into a TZX block by block.
        if tape_sig.is_some_and(|sig| starts_with_file(path, sig)) {
            continue;
        }
        let size = fs::metadata(path).map_err(io)?.len();
        // An image file gives its own files: nothing to cut.
        if unpack
            && size <= MAX_IMAGE_BYTES
            && copy::image_in_file(&file_name(path), &fs::read(path).map_err(io)?).is_some()
        {
            continue;
        }
        // Anything larger than a Hobeta file cannot be one.
        let small = size <= MAX_HOBETA + 17;
        if !small || hobeta::parse(&fs::read(path).map_err(io)?).is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// True if an SD file among `items` of folder `dir` in `img` going into a non-DSK
/// image is not Hobeta (a TZX file into a TZX is not asked about either), so the
/// block size is needed. Folders are skipped by the copy.
fn sd_needs_block(img: &Path, dir: &str, items: &[PanelPick], tape_sig: Option<&[u8]>, unpack: bool) -> Result<bool, String> {
    for name in sd_file_names(items) {
        // An image file gives its own files: nothing to cut.
        if unpack
            && sd::read_file(img, &format!("{dir}{name}"), MAX_IMAGE_BYTES)
                .is_ok_and(|d| copy::image_in_file(name, &d).is_some())
        {
            continue;
        }
        // Only the head is read: anything larger than a Hobeta file cannot be one.
        let (head, size) = sd::read_head(img, &format!("{dir}{name}"), MAX_HOBETA + 17).map_err(ce)?;
        if tape_sig.is_some_and(|sig| head.starts_with(sig)) {
            continue;
        }
        if size > MAX_HOBETA + 17 || hobeta::parse(&head).is_none() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Names of the SD file rows among `items`.
fn sd_file_names(items: &[PanelPick]) -> impl Iterator<Item = &str> {
    items.iter().filter_map(|i| match i {
        PanelPick::SdFile { name, .. } => Some(name.as_str()),
        _ => None,
    })
}

/// Refuses to read SD image `img` when it is no longer as it was listed at `stamp`.
fn sd_fresh(img: &Path, stamp: &SdStamp) -> AppResult {
    match sd::stamp(img) {
        Ok(now) if now == *stamp => Ok(()),
        Ok(_) => Err(ce(Error::Changed)),
        Err(e) => Err(ce(e)),
    }
}

/// Runs `f`; with `keep` the source panel of `source` gets its marks back
/// afterwards (the refresh clears them), on the same names.
fn keeping_marks(app: &mut App, source: &CopySource, keep: bool, f: impl FnOnce(&mut App) -> AppResult) -> AppResult {
    let side = match source {
        CopySource::Panel { side, .. } if keep => *side,
        _ => return f(app),
    };
    let marked = marks_of(app.panel(side));
    let r = f(app);
    remark(app.panel_mut(side), marked);
    r
}

/// The marked rows of `p` as (row, name).
fn marks_of(p: &Panel) -> Vec<(usize, String)> {
    p.marked.iter().filter_map(|&i| p.items.get(i).map(|it| (i, it.name.clone()))).collect()
}

/// Marks again, after a refresh, the rows `marked` had, on the same names.
fn remark(p: &mut Panel, marked: Vec<(usize, String)>) {
    let image = matches!(p.source, PanelSource::Image { .. });
    for (i, name) in marked {
        // The same row if it still has the name; in a folder the row of that name.
        let at = match p.items.get(i) {
            Some(it) if it.name == name => Some(i),
            _ if image => None,
            _ => p.items.iter().position(|it| it.name == name),
        };
        if let Some(at) = at {
            p.marked.insert(at);
        }
    }
}

/// The marks of the source panel of `source` that stay after a copy: those of rows that
/// were not copied whole (as FAR does, a copied row loses its mark, the rest keep it).
/// With `keep` (a drag) all stay.
fn marks_left(app: &App, source: &CopySource, keep: bool, done: &Done) -> Vec<(usize, String)> {
    let CopySource::Panel { side, .. } = source else { return Vec::new() };
    let p = app.panel(*side);
    let marks = marks_of(p);
    let Ok(l) = loc(p) else { return marks };
    if keep {
        return marks;
    }
    let mut img: Option<Option<Image>> = None;
    marks
        .into_iter()
        .filter(|(i, _)| !p.items.get(*i).is_some_and(|it| pick_copied(&l, &PanelPick::of(it), done, &mut img)))
        .collect()
}

/// Whether the copy put the row `pick` of the panel at `l` at the target whole.
/// `img` caches the source image, opened only when a tape row needs it.
fn pick_copied(l: &Loc, pick: &PanelPick, done: &Done, img: &mut Option<Option<Image>>) -> bool {
    match (l, pick) {
        (Loc::Pc(dir), PanelPick::PcFile(n) | PanelPick::Other(n)) => pc_whole(&dir.join(n), done, 0),
        (Loc::Image(loc, folder), PanelPick::Zx { idx, .. }) => {
            if done.contains(&Origin::Zx(*idx)) {
                return true;
            }
            if !done.contains(&Origin::Zx(idx + 1)) {
                return false;
            }
            // A tape header was copied as the data block after it.
            let loc = match loc {
                ImageLoc::Sd { img, path, stamp } => {
                    ImageLoc::Sd { img: img.clone(), path: path.clone(), stamp: done.sd_stamp(img, stamp) }
                }
                loc => loc.clone(),
            };
            let im = img.get_or_insert_with(|| open_image_in(&loc, *folder).ok());
            im.as_ref().is_some_and(|im| tape_header_of_next(im, &im.entries(), *idx))
        }
        (Loc::Sd { dir, .. }, PanelPick::SdFile { name, .. }) => done.contains(&Origin::Sd(format!("{dir}{name}"))),
        (Loc::Sd { img, dir, .. }, PanelPick::SdDir(name)) => {
            sd_moved_dir(img, &format!("{dir}{name}"), done, &mut Vec::new(), 0).unwrap_or(false)
        }
        (Loc::Zip { .. }, PanelPick::ZipFile { entry, .. }) => done.contains(&Origin::Zip(*entry)),
        _ => false,
    }
}

/// Whether PC file or folder `path` was copied whole: the file itself, a folder and
/// everything in it.
fn pc_whole(path: &Path, done: &Done, depth: usize) -> bool {
    if !done.contains(&Origin::Pc(path.to_path_buf())) {
        return false;
    }
    if !path.is_dir() {
        return true;
    }
    if depth >= MAX_SD_DEPTH {
        return false;
    }
    match fs::read_dir(path) {
        Ok(rd) => rd.filter_map(Result::ok).all(|e| pc_whole(&e.path(), done, depth + 1)),
        Err(_) => false,
    }
}

/// Copies `source` into the panel on side `to`; with `mv` the source then loses what was
/// copied whole (also when the copy stopped part way). Re-reads both panels.
fn run_copy(app: &mut App, source: &CopySource, to: Side, raw: bool, block: u8, mv: bool, keep: bool) -> AppResult {
    let mut done = Done::new();
    let title = if mv { "Move" } else { "Copy" };
    let r = do_copy(app, source, to, raw, block, title, &mut done);
    let left = marks_left(app, source, keep, &done);
    let m = if mv { remove_moved(app, source, &done) } else { Ok(()) };
    let rf = refresh(app);
    if let CopySource::Panel { side, .. } = source {
        remark(app.panel_mut(*side), left);
    }
    both(r, m).and(rf)
}

/// A source item a copy put at the target whole, so that a move (F6) may remove it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// A PC file, or a PC folder whose folder at the target was made or is there.
    Pc(PathBuf),
    /// Catalog entry `idx` of the source image.
    Zx(usize),
    /// A file or folder (`"a/b"`, no slash at the end) of the source SD image.
    Sd(String),
    /// Entry `idx` of the source zip (a move never removes it).
    Zip(usize),
    /// Nothing a move removes.
    None,
}

/// The source items a copy put at the target whole, and the change the copy itself made
/// to an SD image file (so a source inside that same file is not refused as changed).
#[derive(Default)]
struct Done {
    items: BTreeSet<Origin>,
    /// SD image file, its stamp before the copy wrote into it, its stamp right after.
    sd_written: Option<(PathBuf, SdStamp, SdStamp)>,
}

impl Done {
    fn new() -> Done {
        Done::default()
    }

    fn insert(&mut self, o: Origin) {
        self.items.insert(o);
    }

    fn remove(&mut self, o: &Origin) {
        self.items.remove(o);
    }

    fn contains(&self, o: &Origin) -> bool {
        self.items.contains(o)
    }

    fn extend(&mut self, it: impl IntoIterator<Item = Origin>) {
        self.items.extend(it);
    }

    /// The copy wrote into SD image file `img`, which had `before` (checked by the write).
    fn wrote_sd(&mut self, img: &Path, before: &SdStamp) {
        if let Ok(now) = sd::stamp(img) {
            self.sd_written = Some((img.to_path_buf(), before.clone(), now));
        }
    }

    /// The copy committed image `loc`: inside an SD image, that file changed.
    fn wrote_image(&mut self, loc: &ImageLoc) {
        if let ImageLoc::Sd { img, stamp, .. } = loc {
            self.wrote_sd(img, stamp);
        }
    }

    /// `stamp`, as a source panel knew SD image file `img`: the stamp after the copy when
    /// only the copy changed the file since, else `stamp` itself (so any other change is
    /// still refused as `Image changed on disk`).
    fn sd_stamp(&self, img: &Path, stamp: &SdStamp) -> SdStamp {
        match &self.sd_written {
            Some((at, before, now)) if before == stamp && (at == img || same_file(at, img)) => now.clone(),
            _ => stamp.clone(),
        }
    }
}

/// `a`, then `b`; both messages when both failed.
fn both(a: AppResult, b: AppResult) -> AppResult {
    match (a, b) {
        (Err(a), Err(b)) => Err(format!("{a}; {b}")),
        (a, b) => a.and(b),
    }
}

/// The move's second half: removes from `source` what `done` says was copied whole. A
/// folder goes only when everything in it went; an image is committed once.
fn remove_moved(app: &App, source: &CopySource, done: &Done) -> AppResult {
    let CopySource::Panel { side, items } = source else { return Ok(()) };
    match loc(app.panel(*side))? {
        Loc::Pc(dir) => {
            // Each item on its own: one that cannot be removed does not keep the rest.
            let mut errors = Vec::new();
            for it in items {
                if let PanelPick::PcFile(n) | PanelPick::Other(n) = it {
                    remove_moved_pc(&dir.join(n), done, 0, &mut errors);
                }
            }
            if errors.is_empty() {
                Ok(())
            } else {
                Err(errors.join("; "))
            }
        }
        Loc::Image(loc, dir) => {
            let loc = match loc {
                ImageLoc::Sd { img, path, stamp } => {
                    let stamp = done.sd_stamp(&img, &stamp);
                    ImageLoc::Sd { img, path, stamp }
                }
                loc => loc,
            };
            let mut img = open_image_in(&loc, dir)?;
            let entries = img.entries();
            // A tape header was copied as the data block after it: both go.
            let copied = |i: usize| {
                done.contains(&Origin::Zx(i))
                    || (tape_header_of_next(&img, &entries, i) && done.contains(&Origin::Zx(i + 1)))
            };
            let rows: Vec<(usize, &Entry)> = zx_rows(items).filter(|(i, _)| copied(*i)).collect();
            if rows.is_empty() {
                return Ok(());
            }
            ensure_fresh(&img, rows.iter().copied())?;
            let mut idxs: Vec<usize> = rows.iter().map(|r| r.0).collect();
            for &(i, _) in &rows {
                if tape_header_of_next(&img, &entries, i) && done.contains(&Origin::Zx(i + 1)) && !idxs.contains(&(i + 1)) {
                    idxs.push(i + 1);
                }
            }
            img.delete(&idxs, &app.cfg.copy).map_err(ce)?;
            img.commit_loc(&loc).map_err(ce)
        }
        Loc::Sd { img, dir, stamp } => {
            // Worked out first, from the image as the panel listed it (the writer checks
            // the stamp again, so nothing can have come in between).
            let stamp = done.sd_stamp(&img, &stamp);
            sd_fresh(&img, &stamp)?;
            let mut gone = Vec::new();
            for it in items {
                match it {
                    PanelPick::SdFile { name, .. } => {
                        let p = format!("{dir}{name}");
                        if done.contains(&Origin::Sd(p.clone())) {
                            gone.push(p);
                        }
                    }
                    PanelPick::SdDir(name) => {
                        sd_moved_dir(&img, &format!("{dir}{name}"), done, &mut gone, 0)?;
                    }
                    _ => {}
                }
            }
            if gone.is_empty() {
                return Ok(());
            }
            let mut w = SdWriter::open(&img, Some(&stamp)).map_err(ce)?;
            let r = gone.iter().try_for_each(|p| w.remove_all(p).map_err(ce));
            let c = w.close().map_err(ce);
            r.and(c)
        }
        Loc::Zip { .. } => Err(READ_ONLY.into()),
    }
}

/// Removes PC file or folder `path` if it was copied whole; of a folder, what in it was,
/// and the folder itself only when nothing is left in it. A link to a folder stays.
/// What cannot be removed is noted in `errors` and the rest goes on.
fn remove_moved_pc(path: &Path, done: &Done, depth: usize, errors: &mut Vec<String>) {
    if !done.contains(&Origin::Pc(path.to_path_buf())) {
        return;
    }
    let mut fail = |e: std::io::Error| errors.push(format!("{}: {}", file_name(path), io(e)));
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    if meta.is_dir() {
        if depth >= MAX_SD_DEPTH {
            return;
        }
        let kids = fs::read_dir(path).and_then(|r| r.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>, _>>());
        let kids = match kids {
            Ok(k) => k,
            Err(e) => return fail(e),
        };
        for k in &kids {
            remove_moved_pc(k, done, depth + 1, errors);
        }
        let mut fail = |e: std::io::Error| errors.push(format!("{}: {}", file_name(path), io(e)));
        match fs::read_dir(path).map(|mut r| r.next().is_none()) {
            Ok(true) => {
                if let Err(e) = fs::remove_dir(path) {
                    fail(e);
                }
            }
            Ok(false) => {}
            Err(e) => fail(e),
        }
    } else if !(meta.file_type().is_symlink() && path.is_dir()) {
        if let Err(e) = fs::remove_file(path) {
            fail(e);
        }
    }
}

/// Adds to `gone` what of SD folder `path` (`"a/b"`) of `img` a move removes: the folder
/// itself when it and everything in it was copied whole (then true), else the parts that were.
fn sd_moved_dir(img: &Path, path: &str, done: &Done, gone: &mut Vec<String>, depth: usize) -> Result<bool, String> {
    if !done.contains(&Origin::Sd(path.to_string())) {
        return Ok(false);
    }
    if depth >= MAX_SD_DEPTH {
        return Err("SD image is corrupt".into());
    }
    let mut parts = Vec::new();
    let mut whole = true;
    for e in sd::list(img, &format!("{path}/")).map_err(ce)? {
        let p = format!("{path}/{}", e.name);
        whole &= if e.is_dir {
            sd_moved_dir(img, &p, done, &mut parts, depth + 1)?
        } else if done.contains(&Origin::Sd(p.clone())) {
            parts.push(p);
            true
        } else {
            false
        };
    }
    if whole {
        gone.push(path.to_string());
    } else {
        gone.extend(parts);
    }
    Ok(whole)
}

/// Where the files of a copy come from.
enum Src<'a> {
    /// PC files (folders left out).
    Pc(Vec<PathBuf>),
    Image { loc: ImageLoc, dir: Folder, items: &'a [PanelPick] },
    Zip { zip: PathBuf, dir: String, items: &'a [PanelPick] },
    /// Rows of folder `dir` of SD image `img`, listed at `stamp` (checked before reading).
    Sd { img: PathBuf, dir: String, stamp: SdStamp, items: &'a [PanelPick] },
}

fn resolve<'a>(app: &App, source: &'a CopySource) -> Result<Src<'a>, String> {
    match source {
        CopySource::PcFiles(paths) => Ok(Src::Pc(paths.iter().filter(|p| p.is_file()).cloned().collect())),
        CopySource::Panel { side, items } => Ok(match loc(app.panel(*side))? {
            Loc::Pc(dir) => Src::Pc(
                items
                    .iter()
                    .filter_map(|p| match p {
                        PanelPick::PcFile(name) => Some(dir.join(name)),
                        _ => None,
                    })
                    .collect(),
            ),
            Loc::Image(loc, dir) => Src::Image { loc, dir, items },
            Loc::Zip { zip, dir } => Src::Zip { zip, dir, items },
            Loc::Sd { img, dir, stamp } => Src::Sd { img, dir, stamp, items },
        }),
    }
}

/// The last part of `path`, for messages and new names.
fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

const TZX_SIG: &[u8; 8] = b"ZXTape!\x1A";
const PZX_SIG: &[u8; 4] = b"PZXT";

/// True if the file starts with `sig`.
fn starts_with_file(path: &Path, sig: &[u8]) -> bool {
    use std::io::Read;
    let mut buf = vec![0u8; sig.len()];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut buf)).is_ok() && buf == sig
}

/// Files a copy left out, with the reason, for the status line.
#[derive(Default)]
struct Skipped(Vec<String>);

impl Skipped {
    fn add(&mut self, name: &str, why: &str) {
        self.0.push(format!("{name} ({why})"));
    }

    /// `Err("Copied {n}, skipped {k}: ...")` when anything was left out.
    fn report(self, copied: usize) -> AppResult {
        if self.0.is_empty() {
            return Ok(());
        }
        Err(format!("Copied {copied}, skipped {}: {}", self.0.len(), self.0.join(", ")))
    }
}

const NOT_HERE: &str = "not for this image";
/// A QL file offered to a Spectrum image.
const QL_NOT_HERE: &str = "QL file: not for this image";
const TOO_LARGE: &str = "too large";

/// `t` in `img`'s own form, or `None` with the reason noted. Other errors stop the copy.
fn accept(img: &Image, t: Transfer, cfg: &CopyCfg, skipped: &mut Skipped) -> Result<Option<Transfer>, String> {
    let name = t.display_name();
    let why = if matches!(t, Transfer::Qdos(_)) { QL_NOT_HERE } else { NOT_HERE };
    match img.accept(t, cfg) {
        Ok(Some(t)) => Ok(Some(t)),
        Ok(None) => {
            skipped.add(&name, why);
            Ok(None)
        }
        Err(Error::TooLarge) => {
            skipped.add(&name, TOO_LARGE);
            Ok(None)
        }
        Err(e) => Err(ce(e)),
    }
}

/// Every copy goes through [`Transfer`]: load in the source's form, convert
/// for the target (files too large or meaningless there are skipped and named
/// afterwards), check room for all, save, commit once.
///
/// `done` gets the source items put at the target whole (an item partly taken, or
/// written into an image whose save failed, is not), also when the copy stops part way.
fn do_copy(app: &mut App, source: &CopySource, to: Side, raw: bool, block: u8, title: &str, done: &mut Done) -> AppResult {
    let cfg: CopyCfg = app.cfg.copy;
    let mut skipped = Skipped::default();
    let mut copied = 0;
    // Into an image: what is done once the image is saved.
    let mut saved = Vec::new();
    let pg = app.progress.clone();
    let (from_text, to_text) = route(app, source, to);
    let start = |app: &App, files: usize, bytes: u64| app.progress_start(title, &from_text, &to_text, files, bytes);
    match (resolve(app, source)?, loc(app.panel(to))?) {
        (Src::Pc(from), Loc::Pc(to)) => {
            // Folders are not copied.
            start(app, from.len(), from.iter().map(|p| pc_size(p)).sum());
            for path in &from {
                check(&pg)?;
                pg.file(&file_name(path), pc_size(path));
                copy_pc_file(path, &pcname::unique(&to, &file_name(path)), &pg).map_err(|e| or_cancelled(&pg, io(e)))?;
                pg.completed();
                done.insert(Origin::Pc(path.clone()));
            }
            Ok(())
        }
        (Src::Pc(from), Loc::Image(to, dir)) => {
            let mut img = open_image_in(&to, dir)?;
            let mut ts = Vec::new();
            // A BS-DOS image takes PC folders with all they hold.
            let dirs = if has_folders(&img) { pc_dirs(app, source) } else { Vec::new() };
            let (mut files, mut bytes) = (from.len(), from.iter().map(|p| pc_size(p)).sum::<u64>());
            for d in &dirs {
                let (f, b) = pc_totals(d, 0);
                files += f;
                bytes += b;
            }
            start(app, files, bytes);
            for path in &from {
                check(&pg)?;
                pg.file(&file_name(path), pc_size(path));
                let parts = match copy::import_pc_unpacking(path, &img, block, &cfg, !raw) {
                    Ok(p) => p,
                    Err(Error::TooLarge) => {
                        skipped.add(&file_name(path), TOO_LARGE);
                        continue;
                    }
                    Err(e) => return Err(ce(e)),
                };
                let (before, n) = (ts.len(), parts.len());
                for t in parts {
                    ts.extend(accept(&img, t, &cfg, &mut skipped)?);
                }
                copied += usize::from(ts.len() > before);
                if n > 0 && ts.len() - before == n {
                    saved.push(Origin::Pc(path.clone()));
                }
                pg.advance(pc_size(path));
            }
            // Cancelled before the save: the image is not touched at all.
            check(&pg)?;
            save_into(&mut img, &ts)?;
            let w = Walk { cfg: &cfg, raw, block, pg: &pg };
            for d in &dirs {
                copied += pc_dir_into(&mut img, d, 0, &w, &mut skipped, &mut saved)?;
            }
            check(&pg)?;
            if !ts.is_empty() || !dirs.is_empty() {
                img.commit_loc(&to).map_err(ce)?;
            }
            pg.set_completed(copied);
            done.wrote_image(&to);
            done.extend(saved);
            skipped.report(copied)
        }
        (Src::Image { loc: from, dir, items }, Loc::Pc(to)) => {
            let mut img = open_image_in(&from, dir)?;
            ensure_fresh(&img, zx_rows(items))?;
            let idxs = load_items(&img, items);
            for (name, why) in copy_skips(&img, items) {
                skipped.add(&name, why);
            }
            let entries = img.entries();
            let size = |i: usize| entries.get(i).map_or(0, |e| u64::from(e.length));
            // BS-DOS folders go with all they hold.
            let dirs = zx_dirs(&img, items);
            let (mut files, mut bytes) = (idxs.len(), idxs.iter().map(|&i| size(i)).sum::<u64>());
            for (_, _, d) in &dirs {
                let (f, b) = img_totals(&mut img, *d, 0);
                files += f;
                bytes += b;
            }
            start(app, files, bytes);
            let w = Walk { cfg: &cfg, raw, block, pg: &pg };
            for (i, name, d) in &dirs {
                let (c, whole) = img_dir_to_pc(&mut img, *d, &to, name, 0, &w, &mut skipped)?;
                copied += c;
                if whole {
                    done.insert(Origin::Zx(*i));
                }
            }
            for idx in idxs {
                check(&pg)?;
                pg.file(&entries.get(idx).map(entry_text).unwrap_or_default(), size(idx));
                let t = img.load_transfer(idx, &cfg).map_err(ce)?;
                match copy::export_transfer(&t, &to, raw, &cfg) {
                    Ok(Some(_)) => {
                        copied += 1;
                        pg.completed();
                        done.insert(Origin::Zx(idx));
                    }
                    Ok(None) => skipped.add(&t.display_name(), NOT_HERE),
                    Err(Error::TooLarge) => skipped.add(&t.display_name(), TOO_LARGE),
                    Err(e) => return Err(ce(e)),
                }
                pg.advance(size(idx));
            }
            skipped.report(copied)
        }
        (Src::Image { loc: from, dir: from_dir, items }, Loc::Image(to, dir)) => {
            let mut src = open_image_in(&from, from_dir)?;
            ensure_fresh(&src, zx_rows(items))?;
            let mut img = open_image_in(&to, dir)?;
            let mut ts = Vec::new();
            // TZX into TZX copies blocks one by one, byte for byte; elsewhere a tape
            // header row stands for its file.
            let picks: Vec<usize> = if matches!((&src, &img), (Image::Tzx(_), Image::Tzx(_)) | (Image::Pzx(_), Image::Pzx(_))) {
                zx_items(items).collect()
            } else {
                load_items(&src, items)
            };
            for (name, why) in copy_skips(&src, items) {
                skipped.add(&name, why);
            }
            let entries = src.entries();
            let size = |i: usize| entries.get(i).map_or(0, |e| u64::from(e.length));
            // Folders (BS-DOS, QL hard disk) go with all they hold into a BS-DOS image
            // (not QL ones: QL files go into no Spectrum image) and into a QL hard disk;
            // elsewhere they are left out.
            let dirs = zx_dirs(&src, items);
            let into_dirs = (matches!(img, Image::Bsdos(_)) && !matches!(src, Image::Qdos(_))) || matches!(img, Image::Qdos(ref q) if q.is_win());
            let (mut files, mut bytes) = (picks.len(), picks.iter().map(|&i| size(i)).sum::<u64>());
            for (_, name, d) in &dirs {
                if into_dirs {
                    let (f, b) = img_totals(&mut src, *d, 0);
                    files += f;
                    bytes += b;
                } else {
                    skipped.add(name, "folder");
                }
            }
            start(app, files, bytes);
            for idx in picks {
                check(&pg)?;
                pg.file(&entries.get(idx).map(entry_text).unwrap_or_default(), size(idx));
                let t = src.load_transfer_to(idx, &img, &cfg).map_err(ce)?;
                if let Some(t) = accept(&img, t, &cfg, &mut skipped)? {
                    ts.push(t);
                    saved.push(Origin::Zx(idx));
                }
                pg.advance(size(idx));
            }
            copied = ts.len();
            check(&pg)?;
            save_into(&mut img, &ts)?;
            let w = Walk { cfg: &cfg, raw, block, pg: &pg };
            let mut made = false;
            for (i, name, d) in dirs.iter().filter(|_| into_dirs) {
                let (c, whole) = img_dir_into(&mut src, *d, &mut img, name, 0, &w, &mut skipped)?;
                copied += c;
                made = true;
                if whole {
                    saved.push(Origin::Zx(*i));
                }
            }
            check(&pg)?;
            if !ts.is_empty() || made {
                img.commit_loc(&to).map_err(ce)?;
            }
            pg.set_completed(copied);
            done.wrote_image(&to);
            done.extend(saved);
            skipped.report(copied)
        }
        (Src::Zip { zip, dir, items }, Loc::Pc(to)) => {
            let (z, files) = zip_files(&zip, &dir, items)?;
            let size = |i: usize| z.entries.get(i).map_or(0, |e| e.size);
            start(app, files.len(), files.iter().map(|f| size(f.0)).sum());
            for (idx, name) in files {
                check(&pg)?;
                pg.file(&name, size(idx));
                if valid_name(&name).is_err() {
                    skipped.add(&name, "invalid name");
                    continue;
                }
                if let Some(data) = read_zip(&z, idx, &name, &mut skipped)? {
                    write_new_pc(&to, &name, &data)?;
                    copied += 1;
                    pg.completed();
                    done.insert(Origin::Zip(idx));
                }
                pg.advance(size(idx));
            }
            skipped.report(copied)
        }
        (Src::Zip { zip, dir, items }, Loc::Image(to, to_dir)) => {
            let (z, files) = zip_files(&zip, &dir, items)?;
            let mut img = open_image_in(&to, to_dir)?;
            let mut ts = Vec::new();
            let size = |i: usize| z.entries.get(i).map_or(0, |e| e.size);
            start(app, files.len(), files.iter().map(|f| size(f.0)).sum());
            for (idx, name) in files {
                check(&pg)?;
                pg.file(&name, size(idx));
                pg.advance(size(idx));
                let Some(data) = read_zip(&z, idx, &name, &mut skipped)? else { continue };
                let parts = match copy::import_bytes_unpacking(&name, &data, &img, block, &cfg, !raw) {
                    Ok(p) => p,
                    Err(Error::TooLarge) => {
                        skipped.add(&name, TOO_LARGE);
                        continue;
                    }
                    Err(e) => return Err(ce(e)),
                };
                let (before, n) = (ts.len(), parts.len());
                for t in parts {
                    ts.extend(accept(&img, t, &cfg, &mut skipped)?);
                }
                copied += usize::from(ts.len() > before);
                if n > 0 && ts.len() - before == n {
                    saved.push(Origin::Zip(idx));
                }
            }
            check(&pg)?;
            save_all(&mut img, &to, &ts)?;
            pg.set_completed(copied);
            done.wrote_image(&to);
            done.extend(saved);
            skipped.report(copied)
        }
        (Src::Sd { img, dir, stamp, items }, Loc::Pc(to)) => {
            sd_fresh(&img, &stamp)?;
            // Folders go with all they hold: counted first.
            let (mut files, mut bytes) = (0, 0);
            for it in items {
                match it {
                    PanelPick::SdFile { size, .. } => {
                        files += 1;
                        bytes += size;
                    }
                    PanelPick::SdDir(name) => sd_totals(&img, &format!("{dir}{name}/"), 0, &mut files, &mut bytes),
                    _ => {}
                }
            }
            start(app, files, bytes);
            for it in items {
                copied += match it {
                    PanelPick::SdFile { name, size } => {
                        sd_file_to_pc(&img, &format!("{dir}{name}"), *size, &to, name, &mut skipped, done, &pg)?
                    }
                    PanelPick::SdDir(name) => {
                        sd_dir_to_pc(&img, &format!("{dir}{name}/"), &to, name, 0, &mut skipped, done, &pg)?
                    }
                    _ => 0,
                };
            }
            skipped.report(copied)
        }
        (Src::Sd { img: sd_img, dir, stamp, items }, Loc::Image(to, to_dir)) => {
            sd_fresh(&sd_img, &stamp)?;
            let mut img = open_image_in(&to, to_dir)?;
            let mut ts = Vec::new();
            let sizes = items.iter().filter_map(|i| match i {
                PanelPick::SdFile { size, .. } => Some(*size),
                _ => None,
            });
            start(app, sizes.clone().count(), sizes.sum());
            for it in items {
                let (name, size) = match it {
                    PanelPick::SdFile { name, size } => (name, *size),
                    PanelPick::SdDir(name) => {
                        skipped.add(name, "folder");
                        continue;
                    }
                    _ => continue,
                };
                check(&pg)?;
                pg.file(name, size);
                pg.advance(size);
                let path = format!("{dir}{name}");
                let mut limit = sd_import_limit(&sd_img, &path, &img, block)?;
                // An image file is read whole so its own files can be taken out.
                if !raw && copy::is_unpack_name(name) {
                    limit = MAX_IMAGE_BYTES;
                }
                let data = match sd::read_file(&sd_img, &path, limit) {
                    Ok(d) => d,
                    Err(Error::TooLarge) => {
                        skipped.add(name, TOO_LARGE);
                        continue;
                    }
                    Err(Error::Format(s)) => {
                        skipped.add(name, &s);
                        continue;
                    }
                    Err(e) => return Err(ce(e)),
                };
                let parts = match copy::import_bytes_unpacking(name, &data, &img, block, &cfg, !raw) {
                    Ok(p) => p,
                    Err(Error::TooLarge) => {
                        skipped.add(name, TOO_LARGE);
                        continue;
                    }
                    Err(e) => return Err(ce(e)),
                };
                let (before, n) = (ts.len(), parts.len());
                for t in parts {
                    ts.extend(accept(&img, t, &cfg, &mut skipped)?);
                }
                copied += usize::from(ts.len() > before);
                if n > 0 && ts.len() - before == n {
                    saved.push(Origin::Sd(path));
                }
            }
            check(&pg)?;
            save_all(&mut img, &to, &ts)?;
            pg.set_completed(copied);
            done.wrote_image(&to);
            done.extend(saved);
            skipped.report(copied)
        }
        (_, Loc::Zip { .. }) => Err(READ_ONLY.into()),
        // Planned and asked about in `copy_with`, written by `sd_run`.
        (_, Loc::Sd { .. }) => Err(SD_NOT_AVAILABLE.into()),
    }
}

// ---------------------------------------------------------------- folders of a BS-DOS image

/// Settings a folder copy carries down.
struct Walk<'a> {
    cfg: &'a CopyCfg,
    raw: bool,
    block: u8,
    pg: &'a ProgressCtx,
}

/// PC folders among the source rows (they go only into an image with folders, and
/// into an SD image, which plans its own).
fn pc_dirs(app: &App, source: &CopySource) -> Vec<PathBuf> {
    match source {
        CopySource::PcFiles(paths) => paths.iter().filter(|p| p.is_dir()).cloned().collect(),
        CopySource::Panel { side, items } => {
            let PanelSource::Pc { dir } = &app.panel(*side).source else { return Vec::new() };
            items
                .iter()
                .filter_map(|i| match i {
                    PanelPick::Other(n) if dir.join(n).is_dir() => Some(dir.join(n)),
                    _ => None,
                })
                .collect()
        }
    }
}

/// Folder rows among `items` (BS-DOS folders and disks), with the folder each opens in `img`.
fn zx_dirs(img: &Image, items: &[PanelPick]) -> Vec<(usize, String, BsLoc)> {
    items
        .iter()
        .filter_map(|i| match i {
            PanelPick::Zx { idx, entry } if entry.is_dir => img.sub_folder(*idx).map(|l| (*idx, entry.name.clone(), l)),
            _ => None,
        })
        .collect()
}

/// The QL hard disk `img` is, if it is one.
fn img_win(img: &Image) -> Option<&QlWin> {
    match img {
        Image::Qdos(q) => q.win(),
        _ => None,
    }
}

/// An image whose folders a copy makes and fills: BS-DOS, a QL hard disk.
fn has_folders(img: &Image) -> bool {
    matches!(img, Image::Bsdos(_)) || matches!(img, Image::Qdos(q) if q.is_win())
}

/// `name` as the bytes of a folder name in `img` (QL: ASCII, the rest `_`).
fn folder_bytes(img: &Image, name: &str) -> Vec<u8> {
    match img {
        Image::Qdos(_) => ql_bytes(name),
        _ => name.as_bytes().to_vec(),
    }
}

/// Goes into the folder `name` of the current folder of BS-DOS image or QL hard
/// disk `img`, made there unless one of that name is (then it is merged into; a QL
/// name in any case). Returns the folder to come back to.
fn enter_new_folder(img: &mut Image, name: &str) -> Result<Folder, String> {
    let back = img.folder();
    let wanted = img.folder_name_shown(&String::from_utf8_lossy(&folder_bytes(img, name)));
    let ql = matches!(img, Image::Qdos(_));
    let same = |e: &zxsn_core::image::Entry| if ql { e.name.eq_ignore_ascii_case(&wanted) } else { e.name == wanted };
    let find = |img: &Image| img.entries().iter().position(|e| e.is_dir && same(e));
    let sub = match find(img) {
        Some(i) => img.sub_folder(i).ok_or("Folder not made")?,
        // A QL folder may be in a subfolder its name starts with (where mkdir puts
        // it): merged into there; else the one made (its name may be cut to 36).
        None if ql => {
            let bytes = folder_bytes(img, name);
            match img_win(img).and_then(|w| w.folder_named(&bytes)) {
                Some(l) => l,
                None => img.mkdir(&bytes).map_err(ce)?,
            }
        }
        None => {
            img.mkdir(&folder_bytes(img, name)).map_err(ce)?;
            let i = find(img).ok_or("Folder not made")?;
            img.sub_folder(i).ok_or("Folder not made")?
        }
    };
    img.set_folder(Some(sub)).map_err(ce)?;
    Ok(back)
}

/// Saves `ts` (already in `img`'s form) into the in-memory `img`, room checked first.
fn save_into(img: &mut Image, ts: &[Transfer]) -> AppResult {
    if ts.is_empty() {
        return Ok(());
    }
    img.check_room(ts).map_err(ce)?;
    ts.iter().try_for_each(|t| img.save_transfer(t).map_err(ce))
}

/// Files and bytes under PC folder `path`, all the way down (for the progress).
fn pc_totals(path: &Path, depth: usize) -> (usize, u64) {
    if depth >= MAX_SD_DEPTH {
        return (0, 0);
    }
    let mut t = (0, 0);
    for e in fs::read_dir(path).into_iter().flatten().flatten() {
        let p = e.path();
        let (f, b) = if p.is_dir() { pc_totals(&p, depth + 1) } else { (1, pc_size(&p)) };
        t = (t.0 + f, t.1 + b);
    }
    t
}

/// Files and bytes in folder `sub` of `img`, all the way down; the folder is left as it was.
fn img_totals(img: &mut Image, sub: BsLoc, depth: usize) -> (usize, u64) {
    let back = img.folder();
    let mut t = (0, 0);
    if depth < MAX_SD_DEPTH && img.set_folder(Some(sub)).is_ok() {
        for (i, e) in img.entries().iter().enumerate() {
            let (f, b) = match img.sub_folder(i) {
                Some(s) => img_totals(img, s, depth + 1),
                None if e.deleted => (0, 0),
                None => (1, u64::from(e.length)),
            };
            t = (t.0 + f, t.1 + b);
        }
    }
    let _ = img.set_folder(back);
    t
}

/// Copies PC folder `path` with all it holds into the current folder of BS-DOS
/// image `img` (in memory; the caller commits). `saved` gets every PC file and folder
/// that went whole. Returns the files copied.
fn pc_dir_into(img: &mut Image, path: &Path, depth: usize, w: &Walk, skipped: &mut Skipped, saved: &mut Vec<Origin>) -> Result<usize, String> {
    if depth >= MAX_SD_DEPTH {
        return Err("Folders nested too deep".into());
    }
    let back = enter_new_folder(img, &file_name(path))?;
    let kids = fs::read_dir(path).map_err(io)?.map(|e| e.map(|e| e.path()));
    let mut kids: Vec<PathBuf> = kids.collect::<Result<_, _>>().map_err(io)?;
    kids.sort();
    let (mut copied, mut whole) = (0, true);
    for k in &kids {
        if k.is_dir() {
            copied += pc_dir_into(img, k, depth + 1, w, skipped, saved)?;
            whole &= saved.last() == Some(&Origin::Pc(k.clone()));
            continue;
        }
        check(w.pg)?;
        w.pg.file(&file_name(k), pc_size(k));
        let parts = match copy::import_pc_unpacking(k, img, w.block, w.cfg, !w.raw) {
            Ok(p) => p,
            Err(Error::TooLarge) => {
                skipped.add(&file_name(k), TOO_LARGE);
                whole = false;
                continue;
            }
            Err(e) => return Err(ce(e)),
        };
        let mut ts = Vec::new();
        let n = parts.len();
        for t in parts {
            ts.extend(accept(img, t, w.cfg, skipped)?);
        }
        save_into(img, &ts)?;
        copied += usize::from(!ts.is_empty());
        if n > 0 && ts.len() == n {
            saved.push(Origin::Pc(k.clone()));
            w.pg.completed();
        } else {
            whole = false;
        }
        w.pg.advance(pc_size(k));
    }
    img.set_folder(back).map_err(ce)?;
    if whole {
        saved.push(Origin::Pc(path.to_path_buf()));
    }
    Ok(copied)
}

/// A BS-DOS folder name as a PC folder name: characters Windows refuses become `_`.
fn pc_folder_name(name: &str) -> String {
    let pc: String = name.trim().chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    pc.trim_end_matches(['.', ' ']).to_string()
}

/// Copies folder `sub` (named `name`) of BS-DOS image `src` with all it holds into
/// PC folder `to/name` (an existing folder of that name is used). Returns the files
/// copied and whether everything went; `src` is left in the folder it was in.
fn img_dir_to_pc(src: &mut Image, sub: BsLoc, to: &Path, name: &str, depth: usize, w: &Walk, skipped: &mut Skipped) -> Result<(usize, bool), String> {
    if depth >= MAX_SD_DEPTH {
        return Err("Folders nested too deep".into());
    }
    let pc = pc_folder_name(name);
    if valid_name(&pc).is_err() {
        skipped.add(name, "invalid name");
        return Ok((0, false));
    }
    let back = src.folder();
    src.set_folder(Some(sub)).map_err(ce)?;
    let r = img_dir_to_pc_in(src, to, &pc, depth, w, skipped);
    let b = src.set_folder(back).map_err(ce);
    let out = r?;
    b?;
    Ok(out)
}

/// [`img_dir_to_pc`] with `src` already in the folder.
fn img_dir_to_pc_in(src: &mut Image, to: &Path, pc: &str, depth: usize, w: &Walk, skipped: &mut Skipped) -> Result<(usize, bool), String> {
    let mut dest = to.join(pc);
    if !dest.is_dir() {
        dest = pcname::unique(to, pc);
        fs::create_dir(&dest).map_err(io)?;
    }
    let (mut copied, mut whole) = (0, true);
    for (i, e) in src.entries().iter().enumerate() {
        if let Some(why) = src.copy_skip(i) {
            skipped.add(&e.name, why);
            whole = false;
            continue;
        }
        if let Some(s) = src.sub_folder(i) {
            let (c, all) = img_dir_to_pc(src, s, &dest, &e.name, depth + 1, w, skipped)?;
            copied += c;
            whole &= all;
            continue;
        }
        if e.deleted {
            continue;
        }
        check(w.pg)?;
        w.pg.file(&entry_text(e), e.length.into());
        let t = src.load_transfer(i, w.cfg).map_err(ce)?;
        match copy::export_transfer(&t, &dest, w.raw, w.cfg) {
            Ok(Some(_)) => {
                copied += 1;
                w.pg.completed();
            }
            Ok(None) => {
                skipped.add(&t.display_name(), NOT_HERE);
                whole = false;
            }
            Err(Error::TooLarge) => {
                skipped.add(&t.display_name(), TOO_LARGE);
                whole = false;
            }
            Err(e) => return Err(ce(e)),
        }
        w.pg.advance(e.length.into());
    }
    Ok((copied, whole))
}

/// Copies folder `sub` (named `name`) of BS-DOS image `src` with all it holds into the
/// current folder of BS-DOS image `dst` (in memory; the caller commits). Returns the
/// files copied and whether everything went; both are left in their folders.
fn img_dir_into(src: &mut Image, sub: BsLoc, dst: &mut Image, name: &str, depth: usize, w: &Walk, skipped: &mut Skipped) -> Result<(usize, bool), String> {
    if depth >= MAX_SD_DEPTH {
        return Err("Folders nested too deep".into());
    }
    let src_back = src.folder();
    src.set_folder(Some(sub)).map_err(ce)?;
    let r = img_dir_into_in(src, dst, name, depth, w, skipped);
    let b = src.set_folder(src_back).map_err(ce);
    let out = r?;
    b?;
    Ok(out)
}

/// [`img_dir_into`] with `src` already in the folder.
fn img_dir_into_in(src: &mut Image, dst: &mut Image, name: &str, depth: usize, w: &Walk, skipped: &mut Skipped) -> Result<(usize, bool), String> {
    let dst_back = enter_new_folder(dst, name)?;
    let (mut copied, mut whole) = (0, true);
    let mut ts = Vec::new();
    for (i, e) in src.entries().iter().enumerate() {
        if let Some(why) = src.copy_skip(i) {
            skipped.add(&e.name, why);
            whole = false;
            continue;
        }
        if let Some(s) = src.sub_folder(i) {
            let (c, all) = img_dir_into(src, s, dst, &e.name, depth + 1, w, skipped)?;
            copied += c;
            whole &= all;
            continue;
        }
        if e.deleted {
            continue;
        }
        check(w.pg)?;
        w.pg.file(&entry_text(e), e.length.into());
        let t = src.load_transfer_to(i, dst, w.cfg).map_err(ce)?;
        match accept(dst, t, w.cfg, skipped)? {
            Some(t) => ts.push(t),
            None => whole = false,
        }
        w.pg.advance(e.length.into());
    }
    save_into(dst, &ts)?;
    copied += ts.len();
    dst.set_folder(dst_back).map_err(ce)?;
    Ok((copied, whole))
}

/// Folders deeper than this in an SD image are taken for a loop in corrupt metadata.
const MAX_SD_DEPTH: usize = 64;

/// Copies SD file `path` of `img` (`size` bytes) as a new PC file `to/name` (made
/// unique), streamed so a file of any size goes. Returns 1 (`done` gets it), or 0 when
/// it was skipped (named in `skipped`). Cancelled part way: the partial file is removed.
#[allow(clippy::too_many_arguments)]
fn sd_file_to_pc(
    img: &Path,
    path: &str,
    size: u64,
    to: &Path,
    name: &str,
    skipped: &mut Skipped,
    done: &mut Done,
    pg: &ProgressCtx,
) -> Result<usize, String> {
    check(pg)?;
    pg.file(name, size);
    if valid_name(name).is_err() {
        skipped.add(name, "invalid name");
        return Ok(0);
    }
    let dest = pcname::unique(to, name);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&dest).map_err(io)?;
    let r = sd::read_to(img, path, &mut pg.writer(&mut f)).and_then(|_| f.sync_all().map_err(Error::from));
    drop(f);
    match r {
        Ok(()) => {
            pg.completed();
            done.insert(Origin::Sd(path.to_string()));
            Ok(1)
        }
        Err(e) => {
            // A partly written file is removed.
            let _ = fs::remove_file(&dest);
            match e {
                _ if pg.is_cancelled() => Err(pg.cancel_message()),
                Error::Format(s) => {
                    skipped.add(name, &s);
                    Ok(0)
                }
                e => Err(ce(e)),
            }
        }
    }
}

/// Copies SD folder `path` (`"a/b/"`) of `img` with all it holds into PC folder
/// `to/name`: an existing folder of that name is used, files in it get unique names.
/// Returns the number of files copied; `done` gets the folder once it is there at the target.
#[allow(clippy::too_many_arguments)]
fn sd_dir_to_pc(
    img: &Path,
    path: &str,
    to: &Path,
    name: &str,
    depth: usize,
    skipped: &mut Skipped,
    done: &mut Done,
    pg: &ProgressCtx,
) -> Result<usize, String> {
    if valid_name(name).is_err() {
        skipped.add(name, "invalid name");
        return Ok(0);
    }
    if depth >= MAX_SD_DEPTH {
        return Err("SD image is corrupt".into());
    }
    check(pg)?;
    let entries = sd::list(img, path).map_err(ce)?;
    let mut dest = to.join(name);
    if !dest.is_dir() {
        dest = pcname::unique(to, name);
        fs::create_dir(&dest).map_err(io)?;
    }
    done.insert(Origin::Sd(path.trim_end_matches('/').to_string()));
    let mut copied = 0;
    for e in entries {
        copied += if e.is_dir {
            sd_dir_to_pc(img, &format!("{path}{}/", e.name), &dest, &e.name, depth + 1, skipped, done, pg)?
        } else {
            sd_file_to_pc(img, &format!("{path}{}", e.name), e.size, &dest, &e.name, skipped, done, pg)?
        };
    }
    Ok(copied)
}

/// Adds the files and bytes in SD folder `path` (`"a/b/"`) of `img`, all the way down, to
/// `files` and `bytes` (for the progress; what cannot be read counts nothing).
fn sd_totals(img: &Path, path: &str, depth: usize, files: &mut usize, bytes: &mut u64) {
    if depth >= MAX_SD_DEPTH {
        return;
    }
    for e in sd::list(img, path).unwrap_or_default() {
        if e.is_dir {
            sd_totals(img, &format!("{path}{}/", e.name), depth + 1, files, bytes);
        } else {
            *files += 1;
            *bytes += e.size;
        }
    }
}

/// Size of PC file `path` (0 when it cannot be read: the copy says why).
fn pc_size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

/// A catalog row as the progress names it: `NAME.T`.
fn entry_text(e: &Entry) -> String {
    match e.ext.trim() {
        "" => e.name.trim_end().to_string(),
        ext => format!("{}.{ext}", e.name.trim_end()),
    }
}

/// The progress's `from` and `to` of a copy of `source` into the panel on side `to`.
fn route(app: &App, source: &CopySource, to: Side) -> (String, String) {
    let from = match source {
        CopySource::Panel { side, .. } => crate::layout::title(&app.panel(*side).source),
        CopySource::PcFiles(paths) => paths.first().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default(),
    };
    (from, crate::layout::title(&app.panel(to).source))
}

/// `Err` with the cancel message once the operation is cancelled (waits while the
/// question is shown): the safe point between files.
fn check(pg: &ProgressCtx) -> AppResult {
    if pg.cancelled() {
        Err(pg.cancel_message())
    } else {
        Ok(())
    }
}

/// The cancel message when the operation was cancelled (a read or write stopped by
/// it), else `e`.
fn or_cancelled(pg: &ProgressCtx, e: String) -> String {
    if pg.is_cancelled() {
        pg.cancel_message()
    } else {
        e
    }
}

/// Bytes a streamed PC to PC copy moves at a time.
const PC_COPY_BUF: usize = 1 << 20;

/// Copies PC file `src` as the new file `dest`, streamed with progress in 1 MiB pieces,
/// keeping its permissions (read-only, the Unix modes) and, where the system allows,
/// its time. Any failure of the data (a cancel too) removes the partial `dest`.
fn copy_pc_file(src: &Path, dest: &Path, pg: &ProgressCtx) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let mut from = fs::File::open(src)?;
    let meta = from.metadata()?;
    let mut to = fs::OpenOptions::new().write(true).create_new(true).open(dest)?;
    let mut buf = vec![0u8; PC_COPY_BUF];
    let mut r = Ok(());
    let mut src = pg.reader(&mut from);
    loop {
        match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = to.write_all(&buf[..n]) {
                    r = Err(e);
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                r = Err(e);
                break;
            }
        }
    }
    if r.is_ok() {
        // A file system that keeps no times still gets the copy.
        if let Ok(t) = meta.modified() {
            let _ = to.set_modified(t);
        }
    }
    drop(to);
    if let Err(e) = r {
        let _ = fs::remove_file(dest);
        return Err(e);
    }
    let _ = fs::set_permissions(dest, meta.permissions());
    Ok(())
}

/// Largest SD file read for `target`: the rules for PC files, never more than a
/// Spectrum image may hold.
fn sd_import_limit(img: &Path, path: &str, target: &Image, block: u8) -> Result<u64, String> {
    let limit = match target {
        Image::Dsk(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Qdos(_) => MAX_IMAGE_BYTES,
        Image::Tzx(_) if sd::read_head(img, path, 8).map_err(ce)?.0.starts_with(TZX_SIG) => MAX_IMAGE_BYTES,
        Image::Pzx(_) if sd::read_head(img, path, 4).map_err(ce)?.0.starts_with(PZX_SIG) => MAX_IMAGE_BYTES,
        _ if block > 0 => 999 * u64::from(block) * 256,
        _ => u64::MAX,
    };
    Ok(limit.min(MAX_IMAGE_BYTES))
}

// ---------------------------------------------------------------- copy into an SD image

/// A copy into an SD image, worked out before anything is written: folders to make,
/// files to write, what was left out. Questions about existing files are answered on
/// it ([`Op::SdOverwrite`]); only then is the image opened for writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdPlan {
    pub img: PathBuf,
    /// The image as the panel listed it: written only if it is still so.
    pub stamp: SdStamp,
    /// Folders to make (full SD paths, parents first).
    pub dirs: Vec<String>,
    pub files: Vec<SdWrite>,
    /// Left out while planning, as `name (why)`.
    pub skipped: Vec<String>,
    /// Source folders whose folder at the target is made or there (done once the
    /// folders are made).
    pub from_dirs: Vec<Origin>,
    /// A move (F6): the source, which then loses what was copied whole.
    pub mv: Option<CopySource>,
    /// A drag: the source keeps its marks.
    pub keep: bool,
    /// The rows the plan was made from (they lose their marks once copied).
    pub source: Option<CopySource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdWrite {
    /// Full SD path (`"a/b/name"`).
    pub path: String,
    pub data: SdData,
    /// `None`: the time of writing.
    pub modified: Option<SystemTime>,
    pub action: SdAction,
    /// The source item the file is.
    pub origin: Origin,
    /// Its size as planned (for the progress).
    pub size: u64,
}

/// Where a file's bytes come from (read when it is written).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdData {
    Bytes(Vec<u8>),
    Pc(PathBuf),
    /// File `path` of SD image `img` (the target itself when `img` is `SdPlan::img`).
    Sd { img: PathBuf, path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdAction {
    /// Not there: written new (`write_new` checks again).
    New,
    /// A file of that name is there: the user is asked.
    Ask,
    Overwrite,
    Skip,
}

const SD_BUTTONS: [&str; 4] = ["Overwrite", "All", "Skip", "Cancel"];

/// Largest file a FAT volume holds.
const MAX_FAT_FILE: u64 = u32::MAX as u64;

/// True if `a` and `b` are one file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Builds an [`SdPlan`] against an open writer (only `exists` is used on it).
struct Planner<'w> {
    w: &'w SdWriter,
    plan: SdPlan,
}

impl Planner<'_> {
    fn skip(&mut self, name: &str, why: &str) {
        self.plan.skipped.push(format!("{name} ({why})"));
    }

    /// File `name` into SD folder `at` (`""` or `"a/b/"`); it is source item `origin`.
    fn file(&mut self, at: &str, name: &str, data: SdData, modified: Option<SystemTime>, origin: Origin, size: u64) {
        let path = format!("{at}{}", sd::fat_name(name));
        if matches!(&data, SdData::Sd { img, path: p } if *img == self.plan.img && p.eq_ignore_ascii_case(&path)) {
            return self.skip(&path, "same file");
        }
        // `None` is no proof the name is free: `write_new` checks again.
        let action = match self.w.exists(&path) {
            Some(true) => return self.skip(&path, "exists"),
            Some(false) => SdAction::Ask,
            None => SdAction::New,
        };
        self.plan.files.push(SdWrite { path, data, modified, action, origin, size });
    }

    /// Folder `name` in SD folder `at`: its path with `/`, or `None` when a file has the name.
    /// A folder already there is merged into. It is source folder `origin`.
    fn dir(&mut self, at: &str, name: &str, depth: usize, origin: Origin) -> Result<Option<String>, String> {
        if depth >= MAX_SD_DEPTH {
            return Err("Folders nested too deep".into());
        }
        let path = format!("{at}{}", sd::fat_name(name));
        match self.w.exists(&path) {
            Some(false) => {
                self.skip(&path, "exists");
                return Ok(None);
            }
            Some(true) => {}
            None => self.plan.dirs.push(path.clone()),
        }
        self.plan.from_dirs.push(origin);
        Ok(Some(format!("{path}/")))
    }

    /// PC file or folder `path` (all it holds) into SD folder `at`.
    fn pc(&mut self, at: &str, path: &Path, depth: usize) -> AppResult {
        let name = file_name(path);
        let meta = fs::metadata(path).map_err(io)?;
        if meta.is_dir() {
            let Some(sub) = self.dir(at, &name, depth, Origin::Pc(path.to_path_buf()))? else { return Ok(()) };
            let kids = fs::read_dir(path).map_err(io)?.map(|e| e.map(|e| e.path()));
            let mut kids: Vec<PathBuf> = kids.collect::<Result<_, _>>().map_err(io)?;
            kids.sort();
            return kids.iter().try_for_each(|k| self.pc(&sub, k, depth + 1));
        }
        // The SD image itself, shown in the PC folder: never read into itself.
        if same_file(path, &self.plan.img) {
            let at_path = format!("{at}{}", sd::fat_name(&name));
            self.skip(&at_path, "same file");
            return Ok(());
        }
        if meta.len() > MAX_FAT_FILE {
            self.skip(&name, TOO_LARGE);
            return Ok(());
        }
        self.file(at, &name, SdData::Pc(path.to_path_buf()), meta.modified().ok(), Origin::Pc(path.to_path_buf()), meta.len());
        Ok(())
    }

    /// Folder `sub` of BS-DOS image `img`, named `name`, with all it holds into SD
    /// folder `at` (files as F5 exports them); `img` is left in its folder.
    #[allow(clippy::too_many_arguments)]
    fn img_dir(&mut self, img: &mut Image, sub: BsLoc, at: &str, name: &str, depth: usize, raw: bool, cfg: &CopyCfg) -> AppResult {
        let Some(dir) = self.dir(at, &pc_folder_name(name), depth, Origin::None)? else { return Ok(()) };
        let back = img.folder();
        img.set_folder(Some(sub)).map_err(ce)?;
        let r = (|| {
            for (i, e) in img.entries().iter().enumerate() {
                if let Some(why) = img.copy_skip(i) {
                    self.skip(&e.name, why);
                    continue;
                }
                if let Some(s) = img.sub_folder(i) {
                    self.img_dir(img, s, &dir, &e.name, depth + 1, raw, cfg)?;
                    continue;
                }
                if e.deleted {
                    continue;
                }
                let t = img.load_transfer(i, cfg).map_err(ce)?;
                match copy::export_bytes(&t, raw, cfg) {
                    Ok(Some((n, data))) => {
                        let len = data.len() as u64;
                        self.file(&dir, &n, SdData::Bytes(data), None, Origin::None, len)
                    }
                    Ok(None) => self.skip(&t.display_name(), NOT_HERE),
                    Err(Error::TooLarge) => self.skip(&t.display_name(), TOO_LARGE),
                    Err(e) => return Err(ce(e)),
                }
            }
            Ok(())
        })();
        let b = img.set_folder(back).map_err(ce);
        r.and(b)
    }

    /// SD folder `path` (`"a/b/"`) of `img`, named `name`, with all it holds into SD folder `at`.
    fn sd_dir(&mut self, img: &Path, path: &str, at: &str, name: &str, depth: usize) -> AppResult {
        let origin = Origin::Sd(path.trim_end_matches('/').to_string());
        let Some(sub) = self.dir(at, name, depth, origin)? else { return Ok(()) };
        for e in sd::list(img, path).map_err(ce)? {
            if e.is_dir {
                self.sd_dir(img, &format!("{path}{}/", e.name), &sub, &e.name, depth + 1)?;
            } else {
                let file = format!("{path}{}", e.name);
                let data = SdData::Sd { img: img.to_path_buf(), path: file.clone() };
                self.file(&sub, &e.name, data, e.modified, Origin::Sd(file), e.size);
            }
        }
        Ok(())
    }
}

/// Works out the copy of `src` (`source`) into folder `dir` of SD image `img`, listed
/// at `stamp`. Nothing is written: the image is opened for writing only to look up
/// names (so one in use or changed is refused here) and closed untouched.
fn sd_plan(
    app: &App,
    src: &Src,
    source: &CopySource,
    raw: bool,
    img: &Path,
    dir: &str,
    stamp: &SdStamp,
) -> Result<SdPlan, String> {
    let w = SdWriter::open(img, Some(stamp)).map_err(ce)?;
    let plan = SdPlan {
        img: img.to_path_buf(),
        stamp: stamp.clone(),
        dirs: vec![],
        files: vec![],
        skipped: vec![],
        from_dirs: vec![],
        mv: None,
        keep: false,
        source: None,
    };
    let mut p = Planner { w: &w, plan };
    let r = sd_gather(app, &mut p, src, source, raw, dir);
    let plan = p.plan;
    // Nothing was written: closing changes nothing (the stamp still holds).
    let c = w.close().map_err(ce);
    r.and(c)?;
    Ok(plan)
}

fn sd_gather(app: &App, p: &mut Planner, src: &Src, source: &CopySource, raw: bool, at: &str) -> AppResult {
    let cfg = app.cfg.copy;
    match src {
        Src::Pc(_) => {
            // Folders go too, unlike into a Spectrum image.
            let paths: Vec<PathBuf> = match source {
                CopySource::PcFiles(paths) => paths.clone(),
                CopySource::Panel { side, items } => {
                    let PanelSource::Pc { dir } = &app.panel(*side).source else { return Ok(()) };
                    items
                        .iter()
                        .filter_map(|i| match i {
                            PanelPick::PcFile(n) | PanelPick::Other(n) => Some(dir.join(n)),
                            _ => None,
                        })
                        .collect()
                }
            };
            for path in paths.iter().filter(|f| f.exists()) {
                p.pc(at, path, 0)?;
            }
        }
        Src::Image { loc, dir, items } => {
            let mut img = open_image_in(loc, *dir)?;
            ensure_fresh(&img, zx_rows(items))?;
            for (name, why) in copy_skips(&img, items) {
                p.skip(&name, why);
            }
            for idx in load_items(&img, items) {
                let t = img.load_transfer(idx, &cfg).map_err(ce)?;
                match copy::export_bytes(&t, raw, &cfg) {
                    Ok(Some((name, data))) => {
                        let n = data.len() as u64;
                        p.file(at, &name, SdData::Bytes(data), None, Origin::Zx(idx), n)
                    },
                    Ok(None) => p.skip(&t.display_name(), NOT_HERE),
                    Err(Error::TooLarge) => p.skip(&t.display_name(), TOO_LARGE),
                    Err(e) => return Err(ce(e)),
                }
            }
            // BS-DOS folders with all they hold (a move leaves them: they are not
            // known to have gone whole).
            for (_, name, d) in zx_dirs(&img, items) {
                p.img_dir(&mut img, d, at, &name, 0, raw, &cfg)?;
            }
        }
        Src::Zip { zip, dir, items } => {
            let (z, files) = zip_files(zip, dir, items)?;
            let mut skipped = Skipped::default();
            for (idx, name) in files {
                if let Some(data) = read_zip(&z, idx, &name, &mut skipped)? {
                    let n = data.len() as u64;
                    p.file(at, &name, SdData::Bytes(data), None, Origin::Zip(idx), n);
                }
            }
            p.plan.skipped.extend(skipped.0);
        }
        Src::Sd { img, dir, items, .. } => {
            // The target image itself is read through the writer when it is written.
            let img = if same_file(img, &p.plan.img) { p.plan.img.clone() } else { img.clone() };
            let listed = sd::list(&img, dir).map_err(ce)?;
            for it in items.iter() {
                match it {
                    PanelPick::SdFile { name, size } => {
                        let modified = listed.iter().find(|e| e.name == *name).and_then(|e| e.modified);
                        let path = format!("{dir}{name}");
                        let data = SdData::Sd { img: img.clone(), path: path.clone() };
                        p.file(at, name, data, modified, Origin::Sd(path), *size);
                    }
                    PanelPick::SdDir(name) => p.sd_dir(&img, &format!("{dir}{name}/"), at, name, 0)?,
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// Asks about the first file from `from` on that is there already, or writes the plan.
fn sd_next(app: &mut App, plan: SdPlan, from: usize) -> AppResult {
    match plan.files.iter().skip(from).position(|f| f.action == SdAction::Ask) {
        Some(i) => {
            let at = from + i;
            let lines = [format!("File exists: {}", plan.files[at].path)];
            open_dialog(app, dialog::choice(lines, &SD_BUTTONS, Op::SdOverwrite { plan, at }))
        }
        None => sd_run(app, plan),
    }
}

/// The answer about `plan.files[at]`: Overwrite, All (every file still asked about),
/// Skip; Cancel (or anything else) drops the whole copy, nothing written.
fn sd_answer(app: &mut App, mut plan: SdPlan, at: usize, values: &[String]) -> AppResult {
    let answer = values.first().and_then(|v| v.parse::<usize>().ok());
    let set = |f: &mut SdWrite, a: SdAction| f.action = a;
    match (answer, plan.files.get_mut(at)) {
        (Some(0), Some(f)) => set(f, SdAction::Overwrite),
        (Some(1), Some(_)) => {
            plan.files[at..].iter_mut().filter(|f| f.action == SdAction::Ask).for_each(|f| set(f, SdAction::Overwrite))
        }
        (Some(2), Some(f)) => set(f, SdAction::Skip),
        _ => return Ok(()),
    }
    sd_next(app, plan, at + 1)
}

/// Writes `plan`; for a move the source then loses what was copied whole. Re-reads both
/// panels.
fn sd_run(app: &mut App, plan: SdPlan) -> AppResult {
    let mut done = Done::new();
    let pg = app.progress.clone();
    let writes = plan.files.iter().filter(|f| matches!(f.action, SdAction::New | SdAction::Overwrite));
    let (files, bytes) = (writes.clone().count(), writes.map(|f| f.size).sum());
    let from = match plan.files.first().map(|f| &f.data) {
        Some(SdData::Pc(p)) => p.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        Some(SdData::Sd { img, path }) => {
            format!("{}/{}", file_name(img), path.rsplit_once('/').map_or("", |(d, _)| d))
        }
        _ => match &plan.mv {
            Some(CopySource::Panel { side, .. }) => crate::layout::title(&app.panel(*side).source),
            _ => String::new(),
        },
    };
    let title = if plan.mv.is_some() { "Move" } else { "Copy" };
    app.progress_start(title, &from, &file_name(&plan.img), files, bytes);
    let r = sd_write_plan(&plan, &mut done, &pg);
    let left = plan.source.as_ref().map(|s| marks_left(app, s, plan.keep, &done));
    let m = match &plan.mv {
        Some(source) => remove_moved(app, source, &done),
        None => Ok(()),
    };
    let rf = refresh(app);
    if let (Some(CopySource::Panel { side, .. }), Some(left)) = (&plan.source, left) {
        remark(app.panel_mut(*side), left);
    }
    both(r, m).and(rf)
}

/// Opens the image for writing (refused if it is in use or no longer as planned), makes
/// the folders, writes the files: a file that does not fit is left out (an overwritten
/// one kept as it was) and the rest go on.
///
/// Any other error (a source that cannot be read, a corrupt volume, an I/O error) stops
/// the copy there: the writer is still closed, and the status says how many files
/// landed before it (`Copied N, then: ...`).
///
/// `done` gets the source items written whole, and the source folders once the folders
/// are made; nothing when the image could not be closed (synced) after writing.
///
/// Cancelled (`pg`): between files, or inside one (the partial file is removed, an
/// overwritten one kept as it was); the writer is closed as after an error, what was
/// written whole stays, and the status says `Cancelled: copied N of M`.
fn sd_write_plan(plan: &SdPlan, done: &mut Done, pg: &ProgressCtx) -> AppResult {
    let mut w = SdWriter::open(&plan.img, Some(&plan.stamp)).map_err(ce)?;
    let mut skipped = Skipped(plan.skipped.clone());
    let mut copied = 0;
    let mut got = Done::new();
    let r = sd_write_files(&mut w, plan, &mut skipped, &mut copied, &mut got, pg);
    let c = w.close().map_err(ce);
    if c.is_ok() {
        done.extend(got.items);
        done.wrote_sd(&plan.img, &plan.stamp);
    }
    match r.and(c) {
        Ok(()) => skipped.report(copied),
        Err(e) if e == pg.cancel_message() && pg.is_cancelled() => Err(e),
        Err(e) if copied > 0 => Err(format!("Copied {copied}, then: {e}")),
        Err(e) => Err(e),
    }
}

/// Why a file is left out while the rest go on: only a name taken in the meantime, no
/// room, too large. `None`: the copy must stop.
fn sd_skip_reason(e: &Error) -> Option<&'static str> {
    match e {
        Error::Exists => Some("exists"),
        Error::DiskFull => Some("disk full"),
        Error::TooLarge => Some(TOO_LARGE),
        _ => None,
    }
}

fn sd_write_files(
    w: &mut SdWriter,
    plan: &SdPlan,
    skipped: &mut Skipped,
    copied: &mut usize,
    done: &mut Done,
    pg: &ProgressCtx,
) -> AppResult {
    for d in &plan.dirs {
        w.mkdir_all(d).map_err(ce)?;
    }
    done.extend(plan.from_dirs.iter().cloned());
    // Target paths written, by whom: one written twice keeps only the last source.
    let mut written: HashMap<String, &Origin> = HashMap::new();
    for f in &plan.files {
        // An unanswered question writes nothing.
        let replace = match f.action {
            SdAction::New => false,
            SdAction::Overwrite => true,
            SdAction::Ask | SdAction::Skip => continue,
        };
        check(pg)?;
        pg.file(f.path.rsplit('/').next().unwrap_or(&f.path), f.size);
        let modified = f.modified.unwrap_or_else(SystemTime::now);
        // The source is read through the progress: a cancel fails the read, and the
        // writer removes the partial file (or keeps the old one).
        let put = |w: &mut SdWriter, src: &mut dyn std::io::Read, len: u64| {
            let src = &mut pg.reader(src);
            if replace {
                w.replace_from(&f.path, src, len, modified)
            } else {
                w.write_new_from(&f.path, src, len, modified)
            }
        };
        // PC and other SD files are streamed; the target's own files go through memory
        // (never more than it can have), as one image cannot be read and written at once.
        let r = match &f.data {
            SdData::Bytes(b) => put(w, &mut b.as_slice(), b.len() as u64),
            SdData::Pc(p) => fs::File::open(p)
                .and_then(|file| file.metadata().map(|m| (file, m.len())))
                .map_err(Error::from)
                .and_then(|(mut file, len)| put(w, &mut file, len)),
            SdData::Sd { img, path } if *img == plan.img => {
                w.read(path, MAX_FAT_FILE).and_then(|b| put(w, &mut b.as_slice(), b.len() as u64))
            }
            SdData::Sd { img, path } => sd::read_with(img, path, |src, len| put(w, src, len)),
        };
        match r {
            Ok(()) => {
                *copied += 1;
                pg.completed();
                if let Some(prev) = written.insert(f.path.to_uppercase(), &f.origin) {
                    done.remove(prev);
                }
                done.insert(f.origin.clone());
            }
            Err(_) if pg.is_cancelled() => return Err(pg.cancel_message()),
            Err(e) => match sd_skip_reason(&e) {
                Some(why) => skipped.add(&f.path, why),
                None => return Err(format!("{}: {}", f.path, ce(e))),
            },
        }
    }
    Ok(())
}

/// Whether entry `idx` of tape image `img` is a header followed by its data block.
fn tape_header_of_next(img: &Image, entries: &[Entry], idx: usize) -> bool {
    matches!(img, Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_))
        && entries.get(idx).is_some_and(|e| !e.ext.trim().is_empty())
        && entries.get(idx + 1).is_some_and(|n| n.ext.trim().is_empty())
}

/// The entries to load for the picked rows: on a tape a header row stands for its
/// file, which is the data block after it (it takes the header's name and type), so a
/// header and its data block picked together load once. Order is kept. Rows a copy
/// leaves out ([`Image::copy_skip`], see [`copy_skips`]) are not among them.
fn load_items(img: &Image, items: &[PanelPick]) -> Vec<usize> {
    let entries = img.entries();
    let mut out: Vec<usize> = Vec::new();
    for idx in zx_items(items) {
        let load = if tape_header_of_next(img, &entries, idx) { idx + 1 } else { idx };
        if !out.contains(&load) && img.copy_skip(load).is_none() {
            out.push(load);
        }
    }
    out
}

/// The picked rows a copy leaves out while the rest go on (QL folders and damaged
/// entries), as `(name, why)` for the status line.
fn copy_skips(img: &Image, items: &[PanelPick]) -> Vec<(String, &'static str)> {
    items
        .iter()
        .filter_map(|i| match i {
            PanelPick::Zx { idx, entry } if !entry.deleted => img.copy_skip(*idx).map(|why| (entry.name.clone(), why)),
            _ => None,
        })
        .collect()
}

/// Catalog index of the live image entries among `items` (files: folders go their own way).
fn zx_items(items: &[PanelPick]) -> impl Iterator<Item = usize> + '_ {
    items.iter().filter_map(|i| match i {
        PanelPick::Zx { idx, entry } if !entry.deleted && !entry.is_dir => Some(*idx),
        _ => None,
    })
}

/// Refuses to act on catalog rows the image on disk no longer has: the panel may
/// show an older copy (the file changed behind it), and `idx` would hit another entry.
fn ensure_fresh<'a>(img: &Image, rows: impl IntoIterator<Item = (usize, &'a Entry)>) -> Result<(), String> {
    let now = img.entries();
    for (idx, e) in rows {
        let same = now.get(idx).is_some_and(|n| {
            (&n.name, &n.ext, n.start, n.length, n.sectors) == (&e.name, &e.ext, e.start, e.length, e.sectors)
        });
        if !same {
            return Err(ce(Error::Changed));
        }
    }
    Ok(())
}

/// Rows of `items` that are image entries (deleted ones too).
fn zx_rows(items: &[PanelPick]) -> impl Iterator<Item = (usize, &Entry)> {
    items.iter().filter_map(|i| match i {
        PanelPick::Zx { idx, entry } => Some((*idx, entry)),
        _ => None,
    })
}

/// Saves `ts` (already in `img`'s form) into the in-memory `img` and commits
/// it once. Space and catalog are checked before anything is written; a
/// failed save leaves the file on disk as it was.
fn save_all(img: &mut Image, loc: &ImageLoc, ts: &[Transfer]) -> AppResult {
    if ts.is_empty() {
        return Ok(());
    }
    img.check_room(ts).map_err(ce)?;
    for t in ts {
        img.save_transfer(t).map_err(ce)?;
    }
    img.commit_loc(loc).map_err(ce)
}

// ---------------------------------------------------------------- delete (F8)

pub fn delete(app: &mut App) -> AppResult {
    let items = selection(app.active());
    let Some(first) = items.first() else { return Ok(()) };
    refuse_never_written(&app.active().source)?;
    let lines = match (&app.active().source, items.len()) {
        (PanelSource::Found { .. }, _) => return Err("Not available in find results".into()),
        (PanelSource::Zip { .. }, _) => return Err(READ_ONLY.into()),
        (PanelSource::Image { img: Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_), .. }, n) if n > 1 => {
            vec!["Do you wish to delete".to_string(), "this items ?".to_string()]
        }
        (_, n) if n > 1 => vec!["Do you wish to delete".to_string(), "this files ?".to_string()],
        (PanelSource::Image { img: Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_), .. }, _) => {
            vec!["Do you wish to delete".to_string(), format!("item \"{}\" ?", first.name.trim_end())]
        }
        (PanelSource::Image { .. }, _) => {
            let what = if first.is_dir() { "folder" } else { "file" };
            let mut l = vec!["Do you wish to delete".to_string(), format!("{what} \"{}\" ?", first.name.trim_end())];
            // A QL hard disk folder goes with everything in it.
            if first.is_dir() && ql_hard_disk(&app.active().source) {
                l[1] = format!("folder \"{}\" with all it holds ?", first.name.trim_end());
            }
            l
        }
        _ => {
            let what = if matches!(first.kind, ItemKind::Dir { .. } | ItemKind::SdDir { .. }) { "directory" } else { "file" };
            vec!["Do you wish to delete".to_string(), format!("{what} {} ?", first.name)]
        }
    };
    open_dialog(app, dialog::confirm(lines, Op::Delete))
}

/// Deletes the selection. PC files and folders and SD rows go one by one, with progress
/// and a cancel between them (a folder goes whole); an image is changed in one commit.
fn run_delete(app: &mut App) -> AppResult {
    let items = selection(app.active());
    let pg = app.progress.clone();
    let r = match loc(app.active())? {
        Loc::Zip { .. } => Err(READ_ONLY.into()),
        Loc::Sd { .. } => {
            let from = crate::layout::title(&app.active().source);
            app.progress_start("Delete", &from, "", items.len(), 0);
            run_delete_sd(app, &items, &pg, &from)
        }
        Loc::Pc(dir) => {
            let from = dir.display().to_string();
            app.progress_start("Delete", &from, "", items.len(), 0);
            // Every file and folder inside counts, so a big folder moves the bar.
            let total: usize = items.iter().map(|it| pc_count(&dir.join(&it.name))).sum();
            pg.start("Delete", &from, "", total, 0);
            pg.set_unit("Entries");
            items.iter().try_for_each(|it| pc_remove(&dir.join(&it.name), &pg, 0))
        }
        Loc::Image(loc, dir) => {
            let idxs: Vec<usize> = items
                .iter()
                .filter_map(|i| match i.kind {
                    ItemKind::Zx { idx, .. } => Some(idx),
                    _ => None,
                })
                .collect();
            open_image_in(&loc, dir).and_then(|mut img| {
                ensure_fresh(&img, zx_rows(&picks(app.active())))?;
                img.delete(&idxs, &app.cfg.copy).map_err(ce)?;
                img.commit_loc(&loc).map_err(ce)
            })
        }
    };
    let rf = refresh(app);
    r.and(rf)
}

// ---------------------------------------------------------------- move (F6)

/// Why F6 does nothing when both panels show one place (`what`: "folder",
/// "image"), with the key that renames instead (F9 by default).
fn same_place(app: &App, what: &str) -> String {
    match crate::menu::key_of(&app.cfg, crate::menu::Cmd::Run(crate::app::Action::RenameOnly)) {
        Some(k) => format!("Both panels show the same {what}; {k} renames"),
        None => format!("Both panels show the same {what}"),
    }
}

/// F6: moves the selected rows into the other panel's place, keeping their names
/// (renaming is F9). PC to PC and within one SD image the field holds the target
/// folder and may be edited to another folder; any other pair asks `Move N file(s)
/// to ...?` and copies, then removes the source. Both panels on one folder or
/// image: refused, pointing to the rename key.
pub fn move_files(app: &mut App) -> AppResult {
    let items = selection(app.active());
    if items.is_empty() {
        return Ok(());
    }
    let find = || Err("Not available in find results".to_string());
    match (&app.active().source, &other(app).source) {
        (PanelSource::Zip { .. }, _) | (_, PanelSource::Zip { .. }) => Err(READ_ONLY.into()),
        (PanelSource::ZxArt { .. }, _) | (_, PanelSource::ZxArt { .. }) => {
            let zx = if matches!(app.active().source, PanelSource::ZxArt { .. }) { app.active() } else { other(app) };
            Err(crate::zxart::read_only(&zx.source).into())
        }
        _ if crate::zxart::cache_copy(app.active()) || crate::zxart::cache_copy(other(app)) => Err(crate::zxart::CACHE_COPY.into()),
        (PanelSource::Found { .. }, _) | (_, PanelSource::Found { .. }) => find(),
        (PanelSource::Sd { img, dir: here, .. }, PanelSource::Sd { img: o, dir, .. }) if o == img || same_file(o, img) => {
            if here.eq_ignore_ascii_case(dir) {
                return Err(same_place(app, "folder"));
            }
            let f = Field::new("Move to", &format!("/{dir}"), 255);
            open_dialog(app, dialog::input("Move", vec![f], Op::MoveSd))
        }
        (PanelSource::Image { loc, .. }, PanelSource::Image { loc: o, .. }) if same_image(o, loc) => {
            Err(same_place(app, "image"))
        }
        (PanelSource::Pc { dir: here }, PanelSource::Pc { dir }) => {
            if same_file(here, dir) {
                return Err(same_place(app, "folder"));
            }
            let f = Field::new("Move to", &dir.display().to_string(), 255);
            open_dialog(app, dialog::input("Move", vec![f], Op::MovePc))
        }
        _ => {
            if holds_target(app, &items) {
                return Err("Cannot move into itself".into());
            }
            // Checked before copying: nothing could be removed afterwards.
            let read_only = match &app.active().source {
                PanelSource::Image { img: Image::Dsk(d), .. } => d.read_only,
                PanelSource::Image { img: Image::Qdos(q), .. } => q.read_only() || never_written(&app.active().source),
                PanelSource::Image { .. } if never_written(&app.active().source) => true,
                PanelSource::Image { img: Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_), .. } => true,
                _ => false,
            };
            if read_only {
                return Err(ce(Error::ReadOnly));
            }
            let (from, to) = match app.focus {
                Side::Left => (Side::Left, Side::Right),
                Side::Right => (Side::Right, Side::Left),
            };
            let lines = [format!("Move {} file(s) to {}?", items.len(), crate::layout::title(&other(app).source))];
            let source = CopySource::Panel { side: from, items: items.iter().map(PanelPick::of).collect() };
            open_dialog(app, dialog::confirm(lines, Op::Move { source, to }))
        }
    }
}

/// True if `a` and `b` are one image, also when reached by different paths.
fn same_image(a: &ImageLoc, b: &ImageLoc) -> bool {
    match (a, b) {
        _ if a == b => true,
        (ImageLoc::File(a), ImageLoc::File(b)) => same_file(a, b),
        (ImageLoc::Zip { zip: a, raw_name: x, .. }, ImageLoc::Zip { zip: b, raw_name: y, .. }) => x == y && same_file(a, b),
        (ImageLoc::Sd { img: a, path: x, .. }, ImageLoc::Sd { img: b, path: y, .. }) => {
            x.eq_ignore_ascii_case(y) && same_file(a, b)
        }
        _ => false,
    }
}

/// True if one of `items` (rows of the active panel) is, or holds, the file the other
/// panel shows the inside of: moving it there would remove the target itself.
fn holds_target(app: &App, items: &[Item]) -> bool {
    let (outer, inner) = match &other(app).source {
        PanelSource::Image { loc: ImageLoc::File(p), .. } => (p, None),
        PanelSource::Image { loc: ImageLoc::Zip { zip, .. }, .. } => (zip, None),
        PanelSource::Image { loc: ImageLoc::Sd { img, path, .. }, .. } => (img, Some((img, path.as_str()))),
        PanelSource::Sd { img, dir, .. } => (img, Some((img, dir.as_str()))),
        _ => return false,
    };
    match &app.active().source {
        PanelSource::Pc { dir } => {
            let outer = fs::canonicalize(outer).unwrap_or_else(|_| outer.clone());
            items.iter().any(|it| {
                let p = dir.join(&it.name);
                same_file(&p, &outer) || fs::canonicalize(&p).is_ok_and(|p| outer.starts_with(p))
            })
        }
        PanelSource::Sd { img, dir, .. } => inner.is_some_and(|(o, path)| {
            let path = path.trim_end_matches('/').to_uppercase();
            (o == img || same_file(o, img))
                && items.iter().any(|it| {
                    let p = format!("{dir}{}", it.name).to_uppercase();
                    path == p || path.starts_with(&format!("{p}/"))
                })
        }),
        _ => false,
    }
}

/// The F6 window for image entry `idx` shown as `entry`. Tapes: a 10-character name;
/// DSK: `NAME.EXT` in one field; MDOS: a 10-character name and type; BS-DOS: a
/// 10-character name (a folder 26; the type is F4's); QL: 36 characters (the
/// type is F4's); TR-DOS: name and type.
fn rename_image_dialog(img: &Image, idx: usize, entry: &Entry, cfg: &CopyCfg) -> Result<Dialog, String> {
    if matches!(img, Image::Qdos(q) if q.is_win() && q.read_only()) || matches!(img, Image::Tzx(t) if t.read_only()) {
        return Err(ce(Error::ReadOnly));
    }
    if matches!(img, Image::Bsdos(_)) && img.folder().is_none() {
        return Err(crate::keymap::key_text("Not available for a whole disk (Alt+L names it)"));
    }
    let (max, typed) = match img {
        Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) => (10, false),
        Image::Dsk(_) => (12, false),
        Image::Mdos(_) => (10, true),
        Image::Bsdos(_) if entry.is_dir => (BSDOS_DIR_NAME_LEN, false),
        Image::Bsdos(_) => (10, false),
        Image::Mdr(_) => (10, false),
        Image::Mgt(_) => (10, false),
        Image::Opus(_) => (10, false),
        Image::Kdi(_) => (10, false),
        Image::Qdos(_) => (qdos::NAME_LEN, false),
        _ => (8, true),
    };
    let mut fields = vec![Field::new("Name", entry.name.trim_end(), max)];
    if typed {
        fields.push(Field::new("Type", &entry.ext, 1));
    }
    let (name, typ) = entry_bytes(img, idx, cfg)?;
    let op = Op::RenameImage {
        idx,
        name,
        typ,
        shown_name: entry.name.trim_end().to_string(),
        shown_ext: entry.ext.clone(),
    };
    Ok(dialog::input("Rename", fields, op))
}

/// The entry's own name bytes and type (CP866 text does not round-trip every byte).
/// A DSK file is renamed by its `NAME.EXT` text and has no type byte.
fn entry_bytes(img: &Image, idx: usize, cfg: &CopyCfg) -> Result<(Vec<u8>, u8), String> {
    if let Image::Dsk(fs) = img {
        let e = fs.files.get(idx).ok_or("No such file")?;
        return Ok((name83(&e.name, &e.ext).into_bytes(), b' '));
    }
    if let Image::Mdos(m) = img {
        let e = m.entries().get(idx).cloned().ok_or("No such file")?;
        if e.deleted || e.odd {
            return Err("Damaged or deleted file".into());
        }
        let end = e.name.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), e.typ));
    }
    if let Image::Mdr(m) = img {
        let e = m.entries().get(idx).cloned().ok_or("No such file")?;
        if e.damage.is_some() {
            return Err("Damaged file".into());
        }
        let end = e.name.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), b' '));
    }
    if let Image::Opus(o) = img {
        let e = o.entries().get(idx).ok_or("No such file")?;
        let end = e.name.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), b' '));
    }
    if let Image::Kdi(k) = img {
        let e = k.entries().get(idx).ok_or("No such file")?;
        let end = e.name.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), b' '));
    }
    if let Image::Mgt(m) = img {
        let e = m.entries().get(idx).cloned().ok_or("No such file")?;
        if e.odd {
            return Err("Damaged file".into());
        }
        let end = e.name.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), e.raw_type));
    }
    if let Image::Qdos(q) = img {
        let e = q.entries().get(idx).cloned().ok_or("No such file")?;
        if e.odd {
            return Err("Damaged file".into());
        }
        return Ok((e.name, e.typ));
    }
    if let Image::Bsdos(v) = img {
        let e = v.rows().map_err(ce)?.get(idx).cloned().ok_or("No such file")?;
        if !e.is_dir && (e.deleted || e.odd || !e.has_header) {
            return Err("Damaged, deleted or headerless file".into());
        }
        let end = e.name.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
        return Ok((e.name[..end].to_vec(), e.typ));
    }
    match dos_entry(img, idx) {
        Some(e) => Ok((e.name.to_vec(), e.typ)),
        None => img.load(idx, cfg).map(|f| (f.name, f.typ)).map_err(ce),
    }
}

fn run_rename_image(app: &mut App, op: Op, values: &[String]) -> AppResult {
    let Op::RenameImage { idx, name: orig_name, shown_name, shown_ext, .. } = op else { return Ok(()) };
    let (loc, dir) = image_loc(app)?;
    let name = values[0].trim_end();
    if name.trim().is_empty() {
        return Err("Empty name".into());
    }
    let ql = matches!(app.active().source, PanelSource::Image { img: Image::Qdos(_), .. });
    let new_name = match name != shown_name {
        true if ql => Some(ql_bytes(name)),
        true => Some(zx_bytes(name)?),
        false => None,
    };
    let new_type = match values.get(1).filter(|t| t.as_str() != shown_ext).and_then(|t| t.chars().next()) {
        Some(c) => Some(zx_bytes(&c.to_string())?[0]),
        None => None,
    };
    if new_name.is_none() && new_type.is_none() {
        return Ok(());
    }
    let mut img = open_image_in(&loc, dir)?;
    // The marked rows and the renamed one (F9 renames the cursor row, marked or not).
    let mut rows = picks(app.active());
    rows.extend(
        app.active().items.iter().filter(|i| matches!(i.kind, ItemKind::Zx { idx: n, .. } if n == idx)).map(PanelPick::of),
    );
    if let Err(e) = ensure_fresh(&img, zx_rows(&rows)) {
        let _ = refresh(app);
        return Err(e);
    }
    img.rename(idx, &new_name.unwrap_or(orig_name), new_type).map_err(ce)?;
    // A QL hard disk moves entries by their names (SMSQ/E): say so.
    let moved = img_win(&img).map_or(0, QlWin::last_moved);
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)?;
    if moved > 0 {
        return Err(format!("Renamed; moved {moved} entries by their names"));
    }
    Ok(())
}

fn run_move_pc(app: &mut App, values: &[String]) -> AppResult {
    let dir = pc_dir(app)?;
    let items = selection(app.active());
    let text = values[0].trim();
    if text.is_empty() {
        return Err("Empty name".into());
    }
    let wanted = Path::new(text);
    let full = if wanted.is_absolute() { wanted.to_path_buf() } else { dir.join(wanted) };
    // Only into a folder: the names stay (F9 renames).
    if !full.is_dir() {
        return Err(format!("No such folder: {text}"));
    }
    if same_file(&full, &dir) {
        return Err(same_place(app, "folder"));
    }
    let target = fs::canonicalize(&full).unwrap_or_else(|_| full.clone());
    let mut result = Ok(());
    for it in &items {
        let src = dir.join(&it.name);
        if fs::canonicalize(&src).is_ok_and(|s| target.starts_with(s)) {
            result = Err("Cannot move into itself".to_string());
            break;
        }
        let dest = full.join(&it.name);
        if fs::symlink_metadata(&dest).is_ok() {
            result = Err(format!("{} already exists", dest.display()));
            break;
        }
        if let Err(e) = fs::rename(&src, &dest) {
            result = Err(io(e));
            break;
        }
    }
    let rf = refresh(app);
    result.and(rf)
}

// ---------------------------------------------------------------- rename (F9)

/// Renames the row under the cursor in its own folder: marks are ignored, `..` does
/// nothing, a name with a path is refused (no moving). In an image: its rename window.
pub fn rename_only(app: &mut App) -> AppResult {
    let Some(cur) = app.active().current().filter(|i| !i.is_parent()).cloned() else { return Ok(()) };
    match &app.active().source {
        PanelSource::Zip { .. } => Err(READ_ONLY.into()),
        PanelSource::ZxArt { .. } => Err(crate::zxart::read_only(&app.active().source).into()),
        PanelSource::Found { .. } => Err("Not available in find results".into()),
        PanelSource::Image { img, .. } => {
            refuse_never_written(&app.active().source)?;
            let ItemKind::Zx { idx, entry, .. } = &cur.kind else { return Ok(()) };
            let d = rename_image_dialog(img, *idx, entry, &app.cfg.copy)?;
            open_dialog(app, d)
        }
        PanelSource::Sd { .. } => {
            let f = Field::new("Rename to", &cur.name, 255);
            open_dialog(app, dialog::input("Rename", vec![f], Op::RenameOnlySd { name: cur.name }))
        }
        PanelSource::Pc { .. } => {
            let f = Field::new("Rename to", &cur.name, 255);
            open_dialog(app, dialog::input("Rename", vec![f], Op::RenameOnlyPc { name: cur.name }))
        }
    }
}

fn run_rename_only_pc(app: &mut App, name: &str, values: &[String]) -> AppResult {
    let dir = pc_dir(app)?;
    let new = values[0].trim();
    if new == name {
        return Ok(());
    }
    valid_name(new)?;
    let (src, dest) = (dir.join(name), dir.join(new));
    // A case-only rename names the same file; a link to it under another name does not.
    let same = new.to_lowercase() == name.to_lowercase()
        && matches!((fs::canonicalize(&src), fs::canonicalize(&dest)), (Ok(a), Ok(b)) if a == b);
    if !same && fs::symlink_metadata(&dest).is_ok() {
        return Err(format!("{new} already exists"));
    }
    fs::rename(&src, &dest).map_err(io)?;
    refresh(app)?;
    app.active_mut().select(new);
    Ok(())
}

fn run_rename_only_sd(app: &mut App, name: &str, values: &[String]) -> AppResult {
    let typed = values[0].trim();
    if typed.is_empty() || typed == "." || typed == ".." || typed.contains(['/', '\\']) {
        return Err("Invalid file name".into());
    }
    let new = sd::fat_name(typed);
    if new == name {
        return Ok(());
    }
    sd_edit(app, |w, dir| {
        w.rename(&sd_path(dir, name), &sd_path(dir, &new)).map_err(|e| match e {
            Error::Exists => format!("{new} already exists"),
            e => ce(e),
        })
    })?;
    app.active_mut().select(&new);
    Ok(())
}

// ---------------------------------------------------------------- F6, F7, F8 in an SD image

/// The panel's folder (`""` or `"a/b/"`) and stamp when it shows an SD image.
fn sd_where(app: &App) -> Result<(PathBuf, String, SdStamp), String> {
    match loc(app.active())? {
        Loc::Sd { img, dir, stamp } => Ok((img, dir, stamp)),
        _ => Err("Not available on a PC panel".into()),
    }
}

/// `text` as a path inside the image: relative to `dir`, or from the root when it starts
/// with a slash; `.` and `..` are followed (not past the root), names made FAT names.
/// The root is `""`.
fn sd_target(dir: &str, text: &str) -> Result<String, String> {
    let rooted = text.starts_with(['/', '\\']);
    let mut parts: Vec<String> = if rooted {
        Vec::new()
    } else {
        dir.split('/').filter(|p| !p.is_empty()).map(str::to_string).collect()
    };
    for seg in text.split(['/', '\\']).filter(|s| !s.is_empty() && *s != ".") {
        if seg == ".." {
            parts.pop().ok_or("Outside the image")?;
        } else {
            parts.push(sd::fat_name(seg));
        }
    }
    Ok(parts.join("/"))
}

fn sd_path(dir: &str, name: &str) -> String {
    format!("{}{name}", dir.trim_start_matches('/'))
}

/// Runs `f` on the image opened for writing at the panel's stamp (`Busy`, `Changed`
/// refuse), always closes it, and re-reads both panels (also after a failure).
fn sd_edit(app: &mut App, f: impl FnOnce(&mut SdWriter, &str) -> AppResult) -> AppResult {
    let (img, dir, stamp) = sd_where(app)?;
    let r = SdWriter::open(&img, Some(&stamp)).map_err(ce).and_then(|mut w| {
        let r = f(&mut w, &dir);
        let c = w.close().map_err(ce);
        r.and(c)
    });
    let rf = refresh(app);
    r.and(rf)
}

/// Deepest folder level `pc_count`/`pc_remove` go into (a loop guard; symlinks are
/// never followed anyway).
const PC_MAX_DEPTH: usize = 256;

/// Files and folders at `p`, itself included; a symlink counts as one entry.
fn pc_count(p: &Path) -> usize {
    fn walk(p: &Path, depth: usize) -> usize {
        let is_dir = fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
        if !is_dir || depth >= PC_MAX_DEPTH {
            return 1;
        }
        1 + fs::read_dir(p).map_or(0, |rd| rd.flatten().map(|e| walk(&e.path(), depth + 1)).sum())
    }
    walk(p, 0)
}

/// Removes file or folder `p` entry by entry (a symlink itself, never what it
/// points to), each one counted in the window; a cancel stops between entries.
fn pc_remove(p: &Path, pg: &ProgressCtx, depth: usize) -> AppResult {
    let meta = fs::symlink_metadata(p).map_err(io)?;
    let deep = meta.is_dir() && depth < PC_MAX_DEPTH;
    if deep {
        for e in fs::read_dir(p).map_err(io)?.flatten() {
            pc_remove(&e.path(), pg, depth + 1)?;
        }
    }
    pg.file(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), 0);
    check(pg)?;
    if deep {
        fs::remove_dir(p)
    } else if meta.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
    .map_err(io)?;
    pg.completed();
    Ok(())
}

/// SD rows go entry by entry: the window counts every file and folder inside the
/// selected folders (counted first), names the one being removed, and a cancel
/// stops before the next entry.
fn run_delete_sd(app: &mut App, items: &[Item], pg: &ProgressCtx, from: &str) -> AppResult {
    sd_edit(app, |w, dir| {
        let mut total = 0;
        for it in items {
            check(pg)?;
            total += w.count_all(&sd_path(dir, &it.name)).map_err(ce)?;
        }
        pg.start("Delete", from, "", total, 0);
        pg.set_unit("Entries");
        items.iter().try_for_each(|it| {
            check(pg)?;
            let mut each = |p: &str, done: bool| {
                if done {
                    pg.completed();
                    return true;
                }
                pg.file(p.rsplit('/').next().unwrap_or(p), 0);
                !pg.cancelled()
            };
            match w.remove_all_with(&sd_path(dir, &it.name), &mut each) {
                Err(Error::Cancelled) => Err(pg.cancel_message()),
                r => r.map_err(ce),
            }
        })
    })
}

fn run_move_sd(app: &mut App, values: &[String]) -> AppResult {
    let items = selection(app.active());
    let (_, dir, _) = sd_where(app)?;
    let text = values[0].trim();
    if text.is_empty() {
        return Err("Empty name".into());
    }
    // The target folder (`""`: the root); the names stay (F9 renames).
    let full = sd_target(&dir, text)?;
    if full.eq_ignore_ascii_case(dir.trim_end_matches('/')) {
        return Err(same_place(app, "folder"));
    }
    let folder = format!("{full}/").to_lowercase();
    sd_edit(app, |w, dir| {
        if !full.is_empty() && w.exists(&full) != Some(true) {
            return Err(format!("No such folder: {text}"));
        }
        for it in &items {
            let src = sd_path(dir, &it.name);
            if folder.starts_with(&format!("{}/", src.to_lowercase())) {
                return Err("Cannot move into itself".into());
            }
            let dest = if full.is_empty() { it.name.clone() } else { format!("{full}/{}", it.name) };
            w.rename(&src, &dest).map_err(|e| match e {
                Error::Exists => format!("{} already exists", it.name),
                e => ce(e),
            })?;
        }
        Ok(())
    })
}

fn run_mkdir_sd(app: &mut App, values: &[String]) -> AppResult {
    let typed = values[0].trim();
    if typed.is_empty() || typed == "." || typed == ".." || typed.contains(['/', '\\']) {
        return Err("Invalid file name".into());
    }
    let name = sd::fat_name(typed);
    let r = sd_edit(app, |w, dir| {
        let path = sd_path(dir, &name);
        if w.exists(&path).is_some() {
            return Err(format!("{name} already exists"));
        }
        w.mkdir_all(&path).map_err(ce)
    });
    app.active_mut().select(&name);
    r
}
// ---------------------------------------------------------------- F7, Alt+L, F4

pub fn compact(app: &mut App) -> AppResult {
    if let PanelSource::Image { img, .. } = &app.active().source {
        match (img, img.info()) {
            (Image::Opus(o), _) => {
                if !o.fragmented() {
                    return Ok(());
                }
            }
            (Image::Kdi(k), _) => {
                if !k.fragmented() {
                    return Ok(());
                }
            }
            (_, None) => return Err("Not supported for this image".into()),
            // Nothing to move.
            (_, Some(i)) if i.deleted == 0 && !img.entries().iter().any(|e| e.deleted) => return Ok(()),
            _ => {}
        }
    }
    if app.cfg.copy.auto_move {
        // No dialog: refresh on failure here, as `run` does for the confirmed one.
        return run(app, Op::Compact, Vec::new());
    }
    open_dialog(app, dialog::confirm(["Do you wish to move this disk ?"], Op::Compact))
}

fn run_compact(app: &mut App) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let mut img = open_image_in(&loc, dir)?;
    img.compact().map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// Characters of an MDOS label (and file name).
const MDOS_NAME_LEN: usize = 10;

/// `text` as QL name bytes: ASCII as it is, anything else `_` (QL names are ASCII).
fn ql_bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' }).collect()
}

pub fn label(app: &mut App) -> AppResult {
    refuse_never_written(&app.active().source)?;
    let PanelSource::Image { img, .. } = &app.active().source else { return Err("Not available on a PC panel".into()) };
    if let Image::Mdos(m) = img {
        let shown: Vec<u8> = m.label().iter().map(|&c| if c == 0 { b' ' } else { c }).collect();
        let f = Field::new("Label", zxsn_core::zx_name_display(&shown).trim_end(), MDOS_NAME_LEN);
        return open_dialog(app, dialog::input("Disk label", vec![f], Op::Label));
    }
    if let Image::Opus(o) = img {
        let f = Field::new("Label", &o.label(), 10);
        return open_dialog(app, dialog::input("Disk label", vec![f], Op::Label));
    }
    if let Image::Kdi(k) = img {
        let f = Field::new("Label", &k.label(), 10);
        return open_dialog(app, dialog::input("Disk label", vec![f], Op::Label));
    }
    if let Image::Mdr(m) = img {
        let f = Field::new("Label", zxsn_core::zx_name_display(&m.label()).trim_end(), zxsn_core::mdr::NAME_LEN);
        return open_dialog(app, dialog::input("Cartridge name", vec![f], Op::Label));
    }
    if let Image::Qdos(q) = img {
        // A hard disk's volume name has 20 characters.
        let len = if q.is_win() { qdos::win::VOLUME_NAME_LEN } else { qdos::LABEL_LEN };
        let f = Field::new("Label", qdos::name_text(&q.label()).trim_end(), len);
        return open_dialog(app, dialog::input("Disk label", vec![f], Op::Label));
    }
    if let Image::Bsdos(v) = img {
        if v.folder().is_none() {
            return Err("Open a disk first".into());
        }
        let f = Field::new("Label", &zxsn_core::bsdos::view::shown(&v.label()), BSDOS_DIR_NAME_LEN);
        return open_dialog(app, dialog::input("Disk label", vec![f], Op::Label));
    }
    let Some(info) = img.info() else { return Err("Not supported for this image".into()) };
    let f = Field::new("Label", &info.label_text(), LABEL_LEN);
    open_dialog(app, dialog::input("Disk label", vec![f], Op::Label))
}

fn run_label(app: &mut App, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let mut img = open_image_in(&loc, dir)?;
    if matches!(img, Image::Bsdos(_)) {
        img.set_bsdos_label(&zx_bytes(values[0].trim_end())?).map_err(ce)?;
    } else if matches!(img, Image::Mdr(_)) {
        img.set_mdr_label(&zx_bytes(values[0].trim_end())?).map_err(ce)?;
    } else if matches!(img, Image::Opus(_) | Image::Kdi(_)) {
        img.set_opus_label(&zx_bytes(values[0].trim_end())?).map_err(ce)?;
    } else if matches!(img, Image::Mdos(_)) {
        img.set_mdos_label(&zx_bytes(values[0].trim_end())?).map_err(ce)?;
    } else if matches!(img, Image::Qdos(_)) {
        img.set_qdos_label(&ql_bytes(values[0].trim_end())).map_err(ce)?;
    } else {
        img.set_label(zx_name(&values[0])?).map_err(ce)?;
    }
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// F4 on an MDOS file: type and the two parameters (a program: autostart line and
/// length without variables; others: start and the second parameter).
fn edit_mdos(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Mdos(m), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = m.entries().get(idx).cloned().ok_or("No such file")?;
    if e.deleted || e.odd {
        return Err("Damaged or deleted file".into());
    }
    let (l1, l2) = if e.typ == b'P' { ("Line", "Prog length") } else { ("Start", "Param 2") };
    let fields = vec![
        Field::new("Type", &zxsn_core::cp866_to_char(e.typ).to_string(), 1),
        Field::new(l1, &e.param1.to_string(), 5),
        Field::new(l2, &e.param2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditMdos { idx }))
}

fn run_edit_mdos(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    let Image::Mdos(m) = &img else { return Err("Not supported for this image".into()) };
    let old = m.entries().get(idx).map(|e| e.typ).ok_or("No such file")?;
    // The type is rewritten only when edited (CP866 does not round-trip every byte).
    let typ = match values[0].chars().next() {
        Some(c) if values[0] != entry.ext => zx_bytes(&c.to_string())?[0],
        Some(_) => old,
        None => return Err("Empty type".into()),
    };
    img.set_mdos_params(idx, typ, num(&values[1])?, num(&values[2])?).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// F4 on an Opus Discovery file with a header: tape type and the two
/// parameters (a program: autostart line and length without variables).
fn edit_opus(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Opus(o), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = o.entries().get(idx).ok_or("No such file")?;
    if !e.known() {
        return Err("Damaged or headerless file".into());
    }
    let (l1, l2) = if e.kind == 0 { ("Line", "Prog length") } else { ("Start", "Param 2") };
    let fields = vec![
        Field::new("Type", &e.letter().to_string(), 1),
        Field::new(l1, &e.param1.to_string(), 5),
        Field::new(l2, &e.param2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditOpus { idx }))
}

/// F4 on a KDI file: tape type and the two parameters (a program: autostart
/// line and length without variables).
fn edit_kdi(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Kdi(k), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = k.entries().get(idx).ok_or("No such file")?;
    if !e.ok {
        return Err("Damaged file".into());
    }
    let (l1, l2) = if e.kind == 0 { ("Line", "Prog length") } else { ("Start", "Param 2") };
    let fields = vec![
        Field::new("Type", &e.letter().to_string(), 1),
        Field::new(l1, &e.param1.to_string(), 5),
        Field::new(l2, &e.param2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditOpus { idx }))
}

fn run_edit_opus(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let c = values[0].trim().chars().next().map(|c| c.to_ascii_uppercase());
    let typ = c.and_then(|c| BSDOS_TYPES.iter().position(|&t| t == c)).ok_or("Type must be P, N, C or B")? as u8;
    let (p1, p2) = (num(&values[1])?, num(&values[2])?);
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    img.set_opus_params(idx, typ, p1, p2).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// Characters of a BS-DOS folder or disk name.
const BSDOS_DIR_NAME_LEN: usize = 26;

/// BS-DOS tape type letters, by type 0-3 (as in the panel's `T` column).
const BSDOS_TYPES: [char; 4] = ['P', 'N', 'C', 'B'];

/// F4 on a BS-DOS file: tape type and the two parameters (a program: autostart line
/// and length without variables; others: start and the second parameter). A folder
/// has none (F6 renames it).
fn edit_bsdos(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Bsdos(v), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    if entry.is_dir {
        return Ok(());
    }
    let e = v.rows().map_err(ce)?.get(idx).cloned().ok_or("No such file")?;
    if e.deleted || e.odd || !e.has_header {
        return Err("Damaged, deleted or headerless file".into());
    }
    let typ = BSDOS_TYPES.get(e.typ as usize).copied().unwrap_or('B');
    let (l1, l2) = if e.typ == 0 { ("Line", "Prog length") } else { ("Start", "Param 2") };
    let fields = vec![
        Field::new("Type", &typ.to_string(), 1),
        Field::new(l1, &e.param1.to_string(), 5),
        Field::new(l2, &e.param2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditBsdos { idx }))
}

fn run_edit_bsdos(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let c = values[0].trim().chars().next().map(|c| c.to_ascii_uppercase());
    let typ = c.and_then(|c| BSDOS_TYPES.iter().position(|&t| t == c)).ok_or("Type must be P, N, C or B")? as u8;
    let (p1, p2) = (num(&values[1])?, num(&values[2])?);
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    img.set_bsdos_params(idx, typ, p1, p2).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// F4 on a Microdrive file: tape type and the two parameters (a program:
/// autostart line and length without variables; others: start). A PRINT
/// file has none.
fn edit_mdr(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Mdr(m), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = m.entries().get(idx).cloned().ok_or("No such file")?;
    if e.damage.is_some() {
        return Err("Damaged file".into());
    }
    let Some(h) = e.header else { return Err("A PRINT file has no parameters".into()) };
    let typ = BSDOS_TYPES.get(h.typ as usize).copied().unwrap_or('B');
    let (l1, v1, l2, v2) = match h.typ {
        0 => ("Line", h.line, "Prog length", h.prog),
        _ => ("Start", h.start, "Param 2", h.prog),
    };
    let fields = vec![
        Field::new("Type", &typ.to_string(), 1),
        Field::new(l1, &v1.to_string(), 5),
        Field::new(l2, &v2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditMdr { idx }))
}

fn run_edit_mdr(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let c = values[0].trim().chars().next().map(|c| c.to_ascii_uppercase());
    let typ = c.and_then(|c| BSDOS_TYPES.iter().position(|&t| t == c)).ok_or("Type must be P, N, C or B")? as u8;
    let (p1, p2) = (num(&values[1])?, num(&values[2])?);
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    img.set_mdr_params(idx, typ, p1, p2).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// MGT type letters of the panel's `T` column with their directory types:
/// program, number / character array, code, SCREEN$.
const MGT_TYPES: [(char, u8); 5] = [('P', 1), ('N', 2), ('C', 3), ('B', 4), ('S', 7)];

/// F4 on an MGT file: type and the two parameters (a program: autostart line and
/// length without variables; others: start, or the array name, and the second
/// parameter). Snapshots and the other types have none.
fn edit_mgt(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Mgt(m), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = m.entries().get(idx).cloned().ok_or("No such file")?;
    if e.odd {
        return Err("Damaged file".into());
    }
    let Some(&(typ, _)) = MGT_TYPES.iter().find(|t| t.1 == e.typ) else {
        return Err(format!("{}: no parameters for this file type", zxsn_core::mgt::type_name(e.raw_type)));
    };
    let (l1, l2) = if typ == 'P' { ("Line", "Prog length") } else { ("Start", "Param 2") };
    let fields = vec![
        Field::new("Type", &typ.to_string(), 1),
        Field::new(l1, &e.param1.to_string(), 5),
        Field::new(l2, &e.param2.to_string(), 5),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditMgt { idx }))
}

fn run_edit_mgt(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let c = values[0].trim().chars().next().map(|c| c.to_ascii_uppercase());
    let typ = c.and_then(|c| MGT_TYPES.iter().find(|t| t.0 == c)).ok_or("Type must be P, N, C, B or S")?.1;
    let (p1, p2) = (num(&values[1])?, num(&values[2])?);
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    img.set_mgt_params(idx, typ, p1, p2).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// QL file types with parameters, by type number (as in the panel's `Typ` column).
const QL_TYPES: [&str; 3] = ["DAT", "EXE", "REL"];

/// F4 on a QL file: type (`DAT`, `EXE`, `REL`, or 0-2) and data space (kept
/// only for an executable). A directory and other types have none.
fn edit_qdos(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Qdos(q), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let e = q.entries().get(idx).cloned().ok_or("No such file")?;
    if e.odd {
        return Err("Damaged file".into());
    }
    let Some(typ) = QL_TYPES.get(e.typ as usize) else {
        return Err(format!("{}: no parameters for this file type", qdos::type_name(e.typ)));
    };
    let fields = vec![Field::new("Type", typ, 3), Field::new("Data space", &e.data_space.to_string(), 10)];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditQdos { idx }))
}

fn run_edit_qdos(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let t = values[0].trim();
    let typ = QL_TYPES
        .iter()
        .position(|n| n.eq_ignore_ascii_case(t))
        .or_else(|| t.parse::<usize>().ok().filter(|&n| n < QL_TYPES.len()))
        .ok_or("Type must be DAT, EXE or REL (0, 1, 2)")? as u8;
    let space = values[1].trim();
    let space = space.parse::<u32>().map_err(|_| format!("Invalid number: {space}"))?;
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    img.set_qdos_params(idx, typ, space).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

/// +3DOS header type letters, by header type 0-3 (as in the panel's `T` column).
const PLUS3_TYPES: [char; 4] = ['P', 'N', 'S', 'C'];

/// F4 on a DSK file: type, start (for a program its length without the
/// variables, header param 2), length and autostart line of its `PLUS3DOS` header.
fn edit_plus3(app: &mut App) -> AppResult {
    let PanelSource::Image { img: Image::Dsk(fs3), .. } = &app.active().source else { return Ok(()) };
    let Some(Item { kind: ItemKind::Zx { idx, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let h = fs3.files.get(idx).ok_or("No such file")?.header.ok_or("No +3DOS header")?;
    let program = h.typ == 0;
    let typ = PLUS3_TYPES.get(h.typ as usize).copied().unwrap_or('C');
    let start = if program { h.param2 } else { h.param1 };
    let line = if program && h.param1 <= 9999 { h.param1.to_string() } else { String::new() };
    let fields = vec![
        Field::new("Type", &typ.to_string(), 1),
        Field::new(if program { "Prog length" } else { "Start" }, &start.to_string(), 5),
        Field::new("Length", &h.length.to_string(), 5),
        Field::new("Line", &line, 4),
    ];
    open_dialog(app, dialog::input("File parameters", fields, Op::EditPlus3 { idx }))
}

fn run_edit_plus3(app: &mut App, idx: usize, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    let Image::Dsk(fs3) = &img else { return Err("Not supported for this image".into()) };
    let old = fs3.files.get(idx).and_then(|e| e.header).ok_or("No +3DOS header")?;
    let c = values[0].trim().chars().next().map(|c| c.to_ascii_uppercase());
    let typ = c.and_then(|c| PLUS3_TYPES.iter().position(|&t| t == c)).ok_or("Type must be P, N, S or C")? as u8;
    let (start, length) = (num(&values[1])?, num(&values[2])?);
    let h = if typ == 0 {
        // Program: param1 is the autostart line (32768 and up: none), param2 the
        // program length (where the variables start).
        let line = match values[3].trim() {
            "" => 0x8000,
            _ => match num(&values[3])? {
                n @ 0..=9999 => n,
                _ => return Err("Line must be 0-9999".into()),
            },
        };
        Plus3Header { typ, length, param1: line, param2: start }
    } else {
        let param2 = if old.typ == 0 { 32768 } else { old.param2 };
        Plus3Header { typ, length, param1: start, param2 }
    };
    img.set_plus3_header(idx, h).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

pub fn edit_params(app: &mut App) -> AppResult {
    refuse_never_written(&app.active().source)?;
    let PanelSource::Image { img, .. } = &app.active().source else { return Err("Not available on a PC panel".into()) };
    if matches!(img, Image::Dsk(_)) {
        return edit_plus3(app);
    }
    if matches!(img, Image::Bsdos(_)) {
        return edit_bsdos(app);
    }
    if matches!(img, Image::Mdos(_)) {
        return edit_mdos(app);
    }
    if matches!(img, Image::Opus(_)) {
        return edit_opus(app);
    }
    if matches!(img, Image::Kdi(_)) {
        return edit_kdi(app);
    }
    if matches!(img, Image::Mdr(_)) {
        return edit_mdr(app);
    }
    if matches!(img, Image::Mgt(_)) {
        return edit_mgt(app);
    }
    if matches!(img, Image::Qdos(_)) {
        return edit_qdos(app);
    }
    if img.info().is_none() {
        return Err("Not supported for this image".into());
    }
    let Some(Item { kind: ItemKind::Zx { idx, entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let mut fields = vec![
        Field::new("Name", entry.name.trim_end(), 8),
        Field::new("Type", &entry.ext, 1),
        Field::new("Start", &entry.start.unwrap_or(0).to_string(), 5),
        Field::new("Length", &entry.catalog_length().to_string(), 5),
        Field::new("Sectors", &entry.sectors.unwrap_or(0).to_string(), 3),
    ];
    let mut line = String::new();
    if entry.ext == "B" {
        let f = img.load(idx, &app.cfg.copy).map_err(ce)?;
        line = basic_line(&f).map(|l| l.to_string()).unwrap_or_default();
        fields.push(Field::new("Line", &line, 4));
    }
    open_dialog(app, dialog::input("File parameters", fields, Op::EditParams { idx, line }))
}

fn run_edit_params(app: &mut App, idx: usize, shown_line: &str, values: &[String]) -> AppResult {
    let (loc, dir) = image_loc(app)?;
    let Some(Item { kind: ItemKind::Zx { entry, .. }, .. }) = app.active().current().cloned() else {
        return Ok(());
    };
    let num = |s: &String| s.trim().parse::<u16>().map_err(|_| format!("Invalid number: {}", s.trim()));
    let mut img = open_image_in(&loc, dir)?;
    if let Err(e) = ensure_fresh(&img, [(idx, &entry)]) {
        let _ = refresh(app);
        return Err(e);
    }
    let old = dos_entry(&img, idx).ok_or("Not supported for this image")?;
    // Name and type are rewritten only when edited (CP866 does not round-trip every byte).
    if values[0].trim().is_empty() {
        return Err("Empty name".into());
    }
    let name = if values[0].trim_end() == entry.name.trim_end() { old.name } else { zx_name(&values[0])? };
    let typ = match values[1].chars().next() {
        Some(c) if values[1] != entry.ext => zx_bytes(&c.to_string())?[0],
        _ => old.typ,
    };
    let sectors = values[4].trim().parse::<u8>().map_err(|_| format!("Invalid number: {}", values[4].trim()))?;
    let new = DirEntry { name, typ, start: num(&values[2])?, length: num(&values[3])?, sectors, ..old };
    // The line is written only when the user changed it.
    let line = match values.get(5) {
        Some(l) if l != shown_line && !l.trim().is_empty() => {
            let n = num(l)?;
            if n > 9999 {
                return Err("Line must be 0-9999".into());
            }
            Some(n)
        }
        _ => None,
    };
    img.edit_params(idx, new, line).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)
}

// ---------------------------------------------------------------- F2 on PC, F7 on PC

/// What F2 (SN: F9) creates, chosen by its first window (the format).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewKind {
    Trd { tracks: u8, label: String },
    /// A blank standard +3 disk (40 tracks, 1 side, 9x512, 173K free).
    Dsk,
    /// An empty TZX 1.20 tape.
    Tzx,
    /// An empty PZX 1.0 tape.
    Pzx,
    /// An empty TAP tape (no bytes).
    Tap,
    /// An SCL archive without files.
    Scl,
    /// A blank MDOS disk of 40 (D40) or 80 (D80) tracks, double-sided.
    Mdos { tracks: u8, label: String },
    /// A blank Kempston Disk Interface disk (KDOS).
    Kdi { label: String },
    /// A blank Opus Discovery disk.
    Opus { tracks: usize, sides: usize, label: String },
    /// A blank MGT (+D/DISCiPLE) disk: 819200 zero bytes.
    Mgt,
    /// A blank 720K Sinclair QL disk, labelled.
    Qdos { label: String },
    /// A blank ZX Microdrive cartridge (Interface 1), named.
    Mdr { label: String },
    /// A blank Sinclair QL Microdrive cartridge, labelled.
    Mdv { label: String },
    /// A blank Sinclair QL hard disk (QXL.WIN) of `size_mb` MB, with a volume name.
    Win { label: String, size_mb: u32 },
    /// A blank SAM Coupé disk in a SAD file.
    Sad,
    /// A blank BS-DOS floppy (82 tracks, 2 sides, 11 sectors of 1K), labelled.
    Mbd { label: String },
    /// A blank MB-02 hard disk of `disks` BS-DOS disks (2M slots), each labelled `label`
    Mbh { label: String, disks: usize },
    /// An SD card image of `size_mb` MB (PC folders only).
    Img { size_mb: u32 },
    /// An HDF (RS-IDE) hard disk image of `size_mb` MB with a FAT volume (PC folders only).
    Hdf { size_mb: u32 },
}

/// Characters of a TRD label: the 8 TR-DOS shows and the 3 unused bytes after them.
const LABEL_LEN: usize = 11;

/// The sizes the new SD image window offers, with their MB; the cursor starts on 2G.
const IMG_SIZES: [(&str, u32); 7] =
    [("512M", 512), ("1G", 1024), ("2G", 2048), ("4G", 4096), ("8G", 8192), ("16G", 16384), ("32G", 32768)];
const IMG_SIZE_DEFAULT: usize = 2;
/// The sizes the new HDF window offers; the cursor starts on 64M.
const HDF_SIZES: [(&str, u32); 7] = [("32M", 32), ("64M", 64), ("128M", 128), ("256M", 256), ("512M", 512), ("1G", 1024), ("2G", 2048)];
const HDF_SIZE_DEFAULT: usize = 1;

/// The image formats of the F2 window, in the order of its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Trd,
    Scl,
    Tap,
    Tzx,
    /// A PZX (Perfect ZX Tape) tape.
    Pzx,
    /// A ZX Microdrive cartridge (Interface 1).
    Mdr,
    Dsk,
    D80,
    D40,
    Mbd,
    /// An MB-02 hard disk (`.mbh`).
    Mbh,
    Mgt,
    /// A SAM Coupé disk in a SAD file.
    Sad,
    /// A SAM Coupé disk as a plain 819200-byte `.dsk` (the MGT layout).
    SamDsk,
    /// A Sinclair QL disk (`.img` too).
    Ql,
    /// An Opus Discovery disk (`.opd`).
    Opd,
    /// A Kempston Disk Interface disk (`.kdi`).
    Kdi,
    /// A Sinclair QL Microdrive cartridge.
    Mdv,
    /// A Sinclair QL hard disk (QLWA, `QXL.WIN`).
    Win,
    Img,
    /// An IDE hard disk image (`.hdf`) with a FAT volume, for esxDOS / DivIDE / DivMMC.
    Hdf,
}

impl ImageFormat {
    /// The rows of the F2 window: group headers, each with its formats.
    const GROUPS: [(&'static str, &'static [ImageFormat]); 6] = [
        ("TR-DOS", &[ImageFormat::Trd, ImageFormat::Scl]),
        ("Tape", &[ImageFormat::Tap, ImageFormat::Tzx, ImageFormat::Pzx, ImageFormat::Mdr]),
        (
            "Spectrum disks",
            &[ImageFormat::Dsk, ImageFormat::D80, ImageFormat::D40, ImageFormat::Mbd, ImageFormat::Mbh, ImageFormat::Mgt, ImageFormat::Opd, ImageFormat::Kdi],
        ),
        ("SAM Coupe", &[ImageFormat::Sad, ImageFormat::SamDsk]),
        ("Sinclair QL", &[ImageFormat::Ql, ImageFormat::Mdv, ImageFormat::Win]),
        ("SD card, IDE disk", &[ImageFormat::Img, ImageFormat::Hdf]),
    ];

    fn button(self) -> &'static str {
        match self {
            ImageFormat::Trd => "TRD",
            ImageFormat::Scl => "SCL",
            ImageFormat::Tap => "TAP",
            ImageFormat::Tzx => "TZX",
            ImageFormat::Pzx => "PZX",
            ImageFormat::Mdr => "MDR",
            ImageFormat::Dsk | ImageFormat::SamDsk => "DSK",
            ImageFormat::D80 => "D80",
            ImageFormat::D40 => "D40",
            ImageFormat::Mbd => "MBD",
            ImageFormat::Mbh => "MBH",
            ImageFormat::Mgt => "MGT",
            ImageFormat::Sad => "SAD",
            ImageFormat::Mdv => "MDV",
            ImageFormat::Opd => "OPD",
            ImageFormat::Kdi => "KDI",
            ImageFormat::Win => "WIN",
            ImageFormat::Ql | ImageFormat::Img => "IMG",
            ImageFormat::Hdf => "HDF",
        }
    }

    fn describe(self) -> &'static str {
        match self {
            ImageFormat::Trd => "Standard TR-DOS disk image",
            ImageFormat::Scl => "Hobeta98 (AMD Copier)",
            ImageFormat::Tap => "Tape image",
            ImageFormat::Tzx => "Tape image (TZX 1.20)",
            ImageFormat::Pzx => "Tape image (PZX 1.0)",
            ImageFormat::Mdr => "ZX Microdrive cartridge",
            ImageFormat::Dsk => "+3DOS disk (Spectrum +3)",
            ImageFormat::D80 => "MDOS disk (Didaktik 80)",
            ImageFormat::D40 => "MDOS disk (Didaktik 40)",
            ImageFormat::Mbd => "BS-DOS disk (MB-02)",
            ImageFormat::Mbh => "BS-DOS hard disk (MB-02)",
            ImageFormat::Mgt => "+D/DISCiPLE disk",
            ImageFormat::Sad => "SAM Coupé disk (SimCoupé SAD)",
            ImageFormat::SamDsk => "SAM Coupé disk (800K DSK)",
            ImageFormat::Ql => "Sinclair QL disk (QDOS)",
            ImageFormat::Mdv => "Sinclair QL Microdrive cartridge",
            ImageFormat::Opd => "Opus Discovery disk",
            ImageFormat::Kdi => "Kempston Disk Interface disk",
            ImageFormat::Win => "Sinclair QL hard disk (QXL.WIN)",
            ImageFormat::Img => "SD card image (FAT32)",
            ImageFormat::Hdf => "IDE hard disk image (HDF, FAT)",
        }
    }

    fn ext(self) -> &'static str {
        match self {
            ImageFormat::Trd => ".trd",
            ImageFormat::Scl => ".scl",
            ImageFormat::Tap => ".tap",
            ImageFormat::Tzx => ".tzx",
            ImageFormat::Pzx => ".pzx",
            ImageFormat::Mdr => ".mdr",
            ImageFormat::Dsk | ImageFormat::SamDsk => ".dsk",
            ImageFormat::D80 => ".d80",
            ImageFormat::D40 => ".d40",
            ImageFormat::Mbd => ".mbd",
            ImageFormat::Mbh => ".mbh",
            ImageFormat::Mgt => ".mgt",
            ImageFormat::Sad => ".sad",
            ImageFormat::Mdv => ".mdv",
            ImageFormat::Opd => ".opd",
            ImageFormat::Kdi => ".kdi",
            ImageFormat::Win => ".win",
            ImageFormat::Ql | ImageFormat::Img => ".img",
            ImageFormat::Hdf => ".hdf",
        }
    }
}

/// F2: the first window asks the format (no `IMG` inside an SD image).
pub fn new_trd(app: &mut App) -> AppResult {
    let in_sd = matches!(app.active().source, PanelSource::Sd { .. });
    if !in_sd {
        pc_dir(app)?;
    }
    // The formats in the order of their groups, without the group names.
    let formats: Vec<Option<ImageFormat>> = ImageFormat::GROUPS
        .iter()
        .flat_map(|g| g.1.iter().copied())
        .filter(|f| !(in_sd && matches!(*f, ImageFormat::Img | ImageFormat::Hdf)))
        .map(Some)
        .collect();
    let rows = formats.iter().flatten().map(|f| (f.button().to_string(), f.describe().to_string())).collect();
    // The cursor always starts on TRD, the first row.
    open_dialog(app, dialog::list_at("New image", rows, 0, Op::NewImageFormat { formats }))
}

/// `name` without the extension `ext` (any case), if it ends in it with something before it.
fn strip_ext<'a>(name: &'a str, ext: &str) -> Option<&'a str> {
    let i = name.len().checked_sub(ext.len()).filter(|&i| i > 0 && name.is_char_boundary(i))?;
    name[i..].eq_ignore_ascii_case(ext).then_some(&name[..i])
}

/// The format window's answer (a row index into the formats it listed): asks the file name.
fn run_new_format(app: &mut App, formats: &[Option<ImageFormat>], values: &[String]) -> AppResult {
    let Some(&Some(format)) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| formats.get(i)) else {
        return Ok(());
    };
    open_dialog(app, dialog::input("New image", vec![Field::new("Name", "", 64)], Op::NewImageName { format }))
}

/// The name window's answer. The extension of the format is added unless the name has it
/// (any case). SCL, TAP, TZX, DSK, D80, D40, MBD, MGT are made at once (MDOS, MBD labelled by the name); IMG asks the size, a TRD the label and
/// tracks in a second window, a QL disk the label.
fn run_new_image(app: &mut App, format: ImageFormat, values: &[String]) -> AppResult {
    let in_sd = matches!(app.active().source, PanelSource::Sd { .. });
    if !in_sd {
        pc_dir(app)?;
    }
    let name = values[0].trim();
    if in_sd {
        if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
            return Err("Invalid file name".into());
        }
    } else {
        valid_name(name)?;
    }
    let stem = strip_ext(name, format.ext()).unwrap_or(name);
    let file = format!("{stem}{}", name.get(stem.len()..).filter(|e| e.eq_ignore_ascii_case(format.ext())).unwrap_or(format.ext()));
    let kind = match format {
        ImageFormat::Img => {
            if in_sd {
                return Err(SD_NOT_AVAILABLE.into());
            }
            let sizes: Vec<&str> = IMG_SIZES.iter().map(|s| s.0).collect();
            let op = Op::NewImageImg { name: file };
            return open_dialog(app, dialog::choice_titled("New image", ["Image size"], &sizes, IMG_SIZE_DEFAULT, op));
        }
        ImageFormat::Hdf => {
            if in_sd {
                return Err(SD_NOT_AVAILABLE.into());
            }
            let sizes: Vec<&str> = HDF_SIZES.iter().map(|s| s.0).collect();
            let op = Op::NewImageHdf { name: file };
            return open_dialog(app, dialog::choice_titled("New image", ["Image size"], &sizes, HDF_SIZE_DEFAULT, op));
        }
        ImageFormat::Dsk => NewKind::Dsk,
        ImageFormat::Tzx => NewKind::Tzx,
        ImageFormat::Pzx => NewKind::Pzx,
        ImageFormat::Tap => NewKind::Tap,
        ImageFormat::Scl => NewKind::Scl,
        // The cartridge name is the file name (Alt+L changes it).
        ImageFormat::Mdr => NewKind::Mdr { label: stem.chars().take(zxsn_core::mdr::NAME_LEN).collect() },
        // The label is the name (Alt+L changes it).
        ImageFormat::D80 | ImageFormat::D40 => {
            let tracks = if format == ImageFormat::D40 { 40 } else { 80 };
            NewKind::Mdos { tracks, label: stem.chars().take(MDOS_NAME_LEN).collect() }
        }
        // The label is the name (Alt+L changes it).
        ImageFormat::Mbd => NewKind::Mbd { label: stem.chars().take(BSDOS_DIR_NAME_LEN).collect() },
        ImageFormat::Mbh => {
            let op = Op::NewImageMbh { name: file };
            let counts: Vec<String> = MBH_DISKS.iter().map(usize::to_string).collect();
            let buttons: Vec<&str> = counts.iter().map(String::as_str).collect();
            return open_dialog(app, dialog::choice_titled("New MB-02 hard disk", ["Disks (2M each)"], &buttons, MBH_DISKS_DEFAULT, op));
        }
        ImageFormat::Mgt => NewKind::Mgt,
        ImageFormat::Sad => NewKind::Sad,
        // The same 819200 zero bytes as MGT, named .dsk.
        ImageFormat::SamDsk => NewKind::Mgt,
        ImageFormat::Ql | ImageFormat::Mdv => {
            let label: String = stem.chars().take(qdos::LABEL_LEN).collect();
            let fields = vec![Field::new("Label", &label, qdos::LABEL_LEN)];
            let (title, op) = if format == ImageFormat::Mdv {
                ("New QL cartridge", Op::NewImageMdv { name: file })
            } else {
                ("New QL disk", Op::NewImageQl { name: file })
            };
            return open_dialog(app, dialog::input(title, fields, op));
        }
        // The label is the name (Alt+L changes it).
        ImageFormat::Kdi => NewKind::Kdi { label: stem.chars().take(10).collect() },
        ImageFormat::Opd => {
            let op = Op::NewImageOpus { name: file };
            let sizes = OPD_SIZES.map(|s| s.0);
            return open_dialog(app, dialog::choice_titled("New image", ["Disk size"], &sizes, 0, op));
        }
        ImageFormat::Win => {
            let label: String = stem.chars().take(qdos::win::VOLUME_NAME_LEN).collect();
            let fields = vec![Field::new("Label", &label, qdos::win::VOLUME_NAME_LEN)];
            return open_dialog(app, dialog::input("New QL hard disk", fields, Op::NewImageWin { name: file }));
        }
        ImageFormat::Trd => {
            let label: String = stem.chars().take(LABEL_LEN).collect();
            let fields = vec![Field::new("Label", &label, LABEL_LEN), Field::new("Tracks", "80", 2)];
            return open_dialog(app, dialog::input("New TRD", fields, Op::NewImageTrd { name: file }));
        }
    };
    make_new_image(app, &file, kind)
}

/// The sizes a new Opus Discovery disk offers: button, tracks a side, sides.
const OPD_SIZES: [(&str, usize, usize); 3] = [("40x1", 40, 1), ("80x1", 80, 1), ("80x2", 80, 2)];

/// The size window of an Opus Discovery disk: the button's index; the label is the file name.
fn run_new_opus(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let Some(&(_, tracks, sides)) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| OPD_SIZES.get(i)) else {
        return Ok(());
    };
    let stem = strip_ext(file, ".opd").unwrap_or(file);
    make_new_image(app, file, NewKind::Opus { tracks, sides, label: stem.chars().take(10).collect() })
}

/// The disk counts a new MB-02 hard disk offers; 10 first (20M, as Unreal
/// Speccy's formatted_hdd.mbh).
const MBH_DISKS: [usize; 6] = [1, 2, 4, 8, 10, 16];
const MBH_DISKS_DEFAULT: usize = 4;

/// The disk count window of an MB-02 hard disk: the button's index; the
/// disks are labelled with the file name and their number.
fn run_new_mbh(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let Some(&disks) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| MBH_DISKS.get(i)) else {
        return Ok(());
    };
    let stem = strip_ext(file, ".mbh").unwrap_or(file);
    make_new_image(app, file, NewKind::Mbh { label: stem.chars().take(BSDOS_DIR_NAME_LEN).collect(), disks })
}

/// The second window of a TRD: label (up to 11 ZX characters) and tracks (40 or 80).
fn run_new_trd(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let label = values[0].trim_end();
    zx_name::<LABEL_LEN>(label)?;
    let tracks = match values[1].trim().parse::<u8>() {
        Ok(t @ (40 | 80)) => t,
        _ => return Err("Tracks must be 40 or 80".into()),
    };
    make_new_image(app, file, NewKind::Trd { tracks, label: label.to_string() })
}

/// The label window of a QL disk: up to 10 characters (non-ASCII as `_`).
fn run_new_ql(app: &mut App, file: &str, values: &[String]) -> AppResult {
    make_new_image(app, file, NewKind::Qdos { label: values[0].trim_end().to_string() })
}

/// The label window of a QL Microdrive cartridge: up to 10 characters (non-ASCII as `_`).
fn run_new_mdv(app: &mut App, file: &str, values: &[String]) -> AppResult {
    make_new_image(app, file, NewKind::Mdv { label: values[0].trim_end().to_string() })
}

/// The sizes a new QL hard disk may have: in an SD image only those it can open
/// (the image limit, 32M).
fn win_sizes(in_sd: bool) -> Vec<u32> {
    qdos::win::BLANK_SIZES_MB.iter().copied().filter(|&mb| !in_sd || u64::from(mb) << 20 <= MAX_IMAGE_BYTES).collect()
}

/// The volume name window of a QL hard disk (up to 20 characters, non-ASCII as
/// `_`): then its size, 16M first.
fn run_new_win(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let in_sd = matches!(app.active().source, PanelSource::Sd { .. });
    let sizes: Vec<String> = win_sizes(in_sd).iter().map(|mb| format!("{mb}M")).collect();
    let buttons: Vec<&str> = sizes.iter().map(String::as_str).collect();
    let op = Op::NewImageWinSize { name: file.to_string(), label: values[0].trim_end().to_string() };
    open_dialog(app, dialog::choice_titled("New QL hard disk", ["Disk size"], &buttons, qdos::win::BLANK_SIZE_DEFAULT, op))
}

/// The size window of a QL hard disk: the button's index.
fn run_new_win_size(app: &mut App, file: &str, label: &str, values: &[String]) -> AppResult {
    let in_sd = matches!(app.active().source, PanelSource::Sd { .. });
    let Some(size_mb) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| win_sizes(in_sd).get(i).copied()) else {
        return Ok(());
    };
    make_new_image(app, file, NewKind::Win { label: label.to_string(), size_mb })
}

/// The size window of an SD image: the button's index.
fn run_new_img(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let Some(&(_, size_mb)) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| IMG_SIZES.get(i))
    else {
        return Ok(());
    };
    make_new_image(app, file, NewKind::Img { size_mb })
}

/// The size window of an HDF: the button's index.
fn run_new_hdf(app: &mut App, file: &str, values: &[String]) -> AppResult {
    let Some(&(_, size_mb)) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| HDF_SIZES.get(i)) else {
        return Ok(());
    };
    make_new_image(app, file, NewKind::Hdf { size_mb })
}

/// Image `file` in the panel's folder (PC or SD); one there already is asked about first.
fn make_new_image(app: &mut App, file: &str, kind: NewKind) -> AppResult {
    if matches!(app.active().source, PanelSource::Sd { .. }) {
        return new_image_sd(app, file, kind);
    }
    let path = pc_dir(app)?.join(file);
    if fs::symlink_metadata(&path).is_ok() {
        let lines = vec![format!("File {file} already exists."), " Overwrite?".to_string()];
        return open_dialog(app, dialog::confirm(lines, Op::NewImageOverwrite { path, kind }));
    }
    write_new_image(app, &path, &kind)
}

/// The new image `kind` (not an SD image).
fn new_image(kind: &NewKind) -> Result<Image, String> {
    Ok(match kind {
        NewKind::Trd { tracks, label } => {
            let disk = make_trd(*tracks, &zx_bytes(label)?).map_err(ce)?;
            Image::from_bytes(disk.to_bytes(), "trd").map_err(ce)?
        }
        NewKind::Dsk => Image::from_bytes(DskImage::blank_plus3().to_bytes(), "dsk").map_err(ce)?,
        NewKind::Tzx => Image::Tzx(Tzx::new()),
        NewKind::Pzx => Image::Pzx(Pzx::new()),
        NewKind::Tap => Image::Tap(Tap::new()),
        NewKind::Scl => Image::Scl(Scl::new()),
        NewKind::Mdos { tracks, label } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Mdos(Mdos::blank(*tracks, &label).map_err(ce)?)
        }
        NewKind::Mbd { label } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Bsdos(BsdosView::new(Bsdos::blank(&label).map_err(ce)?))
        }
        NewKind::Mbh { label, disks } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Bsdos(BsdosView::new(Bsdos::blank_hdd(&label, *disks).map_err(ce)?))
        }
        NewKind::Mgt => Image::Mgt(Mgt::blank()),
        NewKind::Kdi { label } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Kdi(Kdi::blank(&label).map_err(ce)?)
        }
        NewKind::Opus { tracks, sides, label } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Opus(Opus::blank(*tracks, *sides, &label).map_err(ce)?)
        }
        NewKind::Qdos { label } => Image::Qdos(Qdos::blank(&ql_bytes(label)).into()),
        NewKind::Mdr { label } => {
            let label = zx_bytes(label).unwrap_or_else(|_| label.bytes().filter(u8::is_ascii).collect());
            Image::Mdr(Mdr::blank(&label))
        }
        NewKind::Mdv { label } => Image::Qdos(Mdv::blank(&ql_bytes(label)).into()),
        NewKind::Win { label, size_mb } => Image::Qdos(QlWin::blank(&ql_bytes(label), *size_mb).map_err(ce)?.into()),
        NewKind::Sad => Image::Mgt(Mgt::blank_sad()),
        NewKind::Img { .. } | NewKind::Hdf { .. } => return Err(SD_NOT_AVAILABLE.into()),
    })
}

fn write_new_image(app: &mut App, path: &Path, kind: &NewKind) -> AppResult {
    match kind {
        // A large SD image takes a while: progress, and a cancel leaves no file.
        NewKind::Img { size_mb } | NewKind::Hdf { size_mb } => {
            let hdf = matches!(kind, NewKind::Hdf { .. });
            let pg = app.progress.clone();
            let dir = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
            app.progress_start("New image", "", &dir, 1, 0);
            let name = file_name(path);
            let (mut told, mut first) = (0, true);
            let mut tick = |done: u64, total: u64| {
                // The first call gives the total (bytes formatting writes, about).
                if std::mem::take(&mut first) {
                    pg.start("New image", "", &dir, 1, total);
                    pg.file(&name, total);
                }
                pg.advance(done.saturating_sub(told));
                told = told.max(done);
                !pg.cancelled()
            };
            let made = if hdf { sd::create_hdf_with(path, *size_mb, &mut tick) } else { sd::create_image_with(path, *size_mb, &mut tick) };
            made.map_err(|e| match e {
                Error::Cancelled => pg.cancel_message(),
                e => ce(e),
            })?;
            pg.completed();
        }
        _ => new_image(kind)?.commit(path).map_err(ce)?,
    }
    refresh(app)?;
    if let Some(n) = path.file_name() {
        app.active_mut().select(&n.to_string_lossy());
    }
    Ok(())
}

/// A new image `file` in the SD panel's folder; one there already is asked about first.
fn new_image_sd(app: &mut App, file: &str, kind: NewKind) -> AppResult {
    let data = new_image(&kind)?.to_bytes();
    let name = sd::fat_name(file);
    let mut path = String::new();
    let mut exists = false;
    sd_edit(app, |w, dir| {
        path = sd_path(dir, &name);
        match w.exists(&path) {
            // A folder is not offered to be overwritten.
            Some(true) => return Err(format!("{name} already exists")),
            Some(false) => {
                exists = true;
                return Ok(());
            }
            None => {}
        }
        w.write_new(&path, &data, SystemTime::now()).map_err(ce)
    })?;
    if exists {
        let lines = vec![format!("File {name} already exists."), " Overwrite?".to_string()];
        return open_dialog(app, dialog::confirm(lines, Op::NewImageOverwriteSd { path, kind }));
    }
    app.active_mut().select(&name);
    Ok(())
}

fn replace_new_image_sd(app: &mut App, path: &str, kind: &NewKind) -> AppResult {
    let data = new_image(kind)?.to_bytes();
    sd_edit(app, |w, _| {
        w.replace(path, &data, SystemTime::now()).map_err(|e| match e {
            // A folder of that name made since the question.
            Error::Exists => format!("{} already exists", path.rsplit('/').next().unwrap_or(path)),
            e => ce(e),
        })
    })?;
    if let Some(n) = path.rsplit('/').next() {
        app.active_mut().select(n);
    }
    Ok(())
}

pub fn mkdir(app: &mut App) -> AppResult {
    refuse_never_written(&app.active().source)?;
    let in_bsdos = matches!(app.active().source, PanelSource::Image { img: Image::Bsdos(_), .. });
    if in_bsdos {
        let f = Field::new("Name", "", BSDOS_DIR_NAME_LEN);
        return open_dialog(app, dialog::input("Make directory", vec![f], Op::MkDir));
    }
    // A QL hard disk: a level-2 directory, its name 36 characters with the path.
    if ql_hard_disk(&app.active().source) {
        let f = Field::new("Name", "", qdos::NAME_LEN);
        return open_dialog(app, dialog::input("Make directory", vec![f], Op::MkDir));
    }
    if !matches!(app.active().source, PanelSource::Sd { .. }) {
        pc_dir(app)?;
    }
    open_dialog(app, dialog::input("Make directory", vec![Field::new("Name", "", 64)], Op::MkDir))
}

fn run_mkdir(app: &mut App, values: &[String]) -> AppResult {
    if matches!(app.active().source, PanelSource::Image { img: Image::Bsdos(_), .. }) {
        return run_mkdir_bsdos(app, values);
    }
    if ql_hard_disk(&app.active().source) {
        return run_mkdir_ql(app, values);
    }
    if matches!(app.active().source, PanelSource::Sd { .. }) {
        return run_mkdir_sd(app, values);
    }
    let dir = pc_dir(app)?;
    let name = values[0].trim();
    valid_name(name)?;
    fs::create_dir(dir.join(name)).map_err(io)?;
    refresh(app)?;
    app.active_mut().select(name);
    Ok(())
}

/// F7 in a BS-DOS folder: a new folder there (26 characters), cursor on it.
fn run_mkdir_bsdos(app: &mut App, values: &[String]) -> AppResult {
    let name = values[0].trim();
    if name.is_empty() {
        return Err("Empty name".into());
    }
    let (loc, dir) = image_loc(app)?;
    let mut img = open_image_in(&loc, dir)?;
    img.mkdir(&zx_bytes(name)?).map_err(ce)?;
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)?;
    let shown = zxsn_core::bsdos::view::shown(&zxsn_core::bsdos::sanitize_dir_name(&zx_bytes(name)?));
    app.active_mut().select(&shown);
    Ok(())
}

/// F7 in a QL hard disk folder: a level-2 directory there (SMSQ/E's `MAKE_DIR`:
/// entries starting with its name and `_` go into it), cursor on it.
fn run_mkdir_ql(app: &mut App, values: &[String]) -> AppResult {
    let name = values[0].trim();
    if name.is_empty() {
        return Err("Empty name".into());
    }
    let (loc, dir) = image_loc(app)?;
    let mut img = open_image_in(&loc, dir)?;
    let made = img.mkdir(&ql_bytes(name)).map_err(ce)?;
    let shown = (0..img.entries().len()).find(|&i| img.sub_folder(i) == Some(made)).map(|i| img.entries()[i].name.clone());
    img.commit_loc(&loc).map_err(ce)?;
    refresh(app)?;
    if let Some(n) = shown {
        app.active_mut().select(&n);
    }
    Ok(())
}

// ---------------------------------------------------------------- Alt+C, Alt+P, Alt+R

/// The TRD image Alt+C / Alt+P act on: the open one, or the file under the cursor.
fn trd_target(app: &App) -> Result<ImageLoc, String> {
    let not_trd = || "Not a TRD image".to_string();
    let p = app.active();
    match &p.source {
        PanelSource::Image { loc, img: Image::Trd(_) } => Ok(loc.clone()),
        PanelSource::Pc { dir } => match p.current() {
            Some(Item { name, kind: ItemKind::File { .. }, .. }) => {
                let path = dir.join(name);
                match Image::open(&path) {
                    Ok(Image::Trd(_)) => Ok(ImageLoc::File(path)),
                    _ => Err(not_trd()),
                }
            }
            _ => Err(not_trd()),
        },
        _ => Err(not_trd()),
    }
}

pub fn trd_clean(app: &mut App) -> AppResult {
    let loc = trd_target(app)?;
    let lines = ["Function: TRD clean", "Do you wish zero not used sectors?"];
    open_dialog(app, dialog::confirm(lines, Op::TrdClean { loc }))
}

pub fn trd_pack(app: &mut App) -> AppResult {
    let loc = trd_target(app)?;
    let lines = ["Function: TRD pack", "Do you wish remove not used sectors?"];
    open_dialog(app, dialog::confirm(lines, Op::TrdPack { loc }))
}

fn run_trd(app: &mut App, loc: &ImageLoc, pack: bool) -> AppResult {
    let mut img = open_image(loc)?;
    if pack {
        img.pack().map_err(ce)?;
    } else {
        img.clean().map_err(ce)?;
    }
    img.commit_loc(loc).map_err(ce)?;
    refresh(app)
}

pub fn toggle_hobeta(app: &mut App) -> AppResult {
    let dir = pc_dir(app)?;
    let Some(Item { name, kind: ItemKind::File { size, .. }, .. }) = app.active().current().cloned() else {
        return Err("Not a file".into());
    };
    let path = dir.join(name);
    let is_hobeta = size <= MAX_HOBETA + 17 && hobeta::parse(&fs::read(&path).map_err(io)?).is_some();
    let head = if is_hobeta {
        "Function: Remove HOBETA Header"
    } else if size <= MAX_HOBETA {
        "Function: Add HOBETA Header"
    } else {
        return Err(ce(Error::TooLarge));
    };
    open_dialog(app, dialog::confirm([head, "Continue?"], Op::ToggleHobeta { path }))
}

// ---------------------------------------------------------------- dialog answers

/// Carries out the confirmed or filled-in dialog `op`.
/// A failed operation re-reads both panels too, so that a refused save of a
/// stale image (or zip entry) leaves the panels showing what is on disk.
pub fn run(app: &mut App, op: Op, values: Vec<String>) -> AppResult {
    // A copy that failed keeps the marks of what it did not copy.
    let copying = matches!(op, Op::Move { .. } | Op::CopyBlock { .. } | Op::SdOverwrite { .. });
    let go = |app: &mut App, op, values| {
        run_op(app, op, values).inspect_err(|_| {
            let _ = if copying { refresh_marked(app) } else { refresh(app) };
        })
    };
    match &op {
        Op::CopyBlock { source, keep, .. } => {
            let (source, keep) = (source.clone(), *keep);
            keeping_marks(app, &source, keep, |app| go(app, op, values))
        }
        // Only a setting changes: a bad number leaves the panels (and marks) as they are.
        Op::CopySettings | Op::About => run_op(app, op, values),
        _ => go(app, op, values),
    }
}

fn run_op(app: &mut App, op: Op, values: Vec<String>) -> AppResult {
    match op {
        Op::CopyBlock { raw, source, to, mv, keep } => {
            let block = match values[0].trim().parse::<u8>() {
                Ok(b) if b > 0 => b,
                _ => return Err("Block size must be 1-255 sectors".into()),
            };
            run_copy(app, &source, to, raw, block, mv, keep)
        }
        Op::Move { source, to } => copy_or_move(app, source, to, false, false, true),
        Op::ZxArtCopy { from, picks, to, keep } => crate::zxart::copy_all(app, from, &picks, to, keep),
        Op::ZxdbDatabase { side } => crate::zxart::zxdb::update(app, side),
        Op::Delete => run_delete(app),
        op @ Op::RenameImage { .. } => run_rename_image(app, op, &values),
        Op::MovePc => run_move_pc(app, &values),
        Op::MoveSd => run_move_sd(app, &values),
        Op::RenameOnlyPc { name } => run_rename_only_pc(app, &name, &values),
        Op::RenameOnlySd { name } => run_rename_only_sd(app, &name, &values),
        Op::Compact => run_compact(app),
        Op::Label => run_label(app, &values),
        Op::EditParams { idx, line } => run_edit_params(app, idx, &line, &values),
        Op::EditPlus3 { idx } => run_edit_plus3(app, idx, &values),
        Op::EditMdos { idx } => run_edit_mdos(app, idx, &values),
        Op::EditOpus { idx } => run_edit_opus(app, idx, &values),
        Op::EditBsdos { idx } => run_edit_bsdos(app, idx, &values),
        Op::EditMdr { idx } => run_edit_mdr(app, idx, &values),
        Op::EditMgt { idx } => run_edit_mgt(app, idx, &values),
        Op::EditQdos { idx } => run_edit_qdos(app, idx, &values),
        Op::NewImageFormat { formats } => run_new_format(app, &formats, &values),
        Op::NewImageName { format } => run_new_image(app, format, &values),
        Op::NewImageTrd { name } => run_new_trd(app, &name, &values),
        Op::NewImageImg { name } => run_new_img(app, &name, &values),
        Op::NewImageHdf { name } => run_new_hdf(app, &name, &values),
        Op::NewImageQl { name } => run_new_ql(app, &name, &values),
        Op::NewImageMdv { name } => run_new_mdv(app, &name, &values),
        Op::NewImageOpus { name } => run_new_opus(app, &name, &values),
        Op::NewImageMbh { name } => run_new_mbh(app, &name, &values),
        Op::NewImageWin { name } => run_new_win(app, &name, &values),
        Op::NewImageWinSize { name, label } => run_new_win_size(app, &name, &label, &values),
        Op::NewImageOverwrite { path, kind } => write_new_image(app, &path, &kind),
        Op::NewImageOverwriteSd { path, kind } => replace_new_image_sd(app, &path, &kind),
        Op::TrdClean { loc } => run_trd(app, &loc, false),
        Op::TrdPack { loc } => run_trd(app, &loc, true),
        Op::ToggleHobeta { path } => {
            let new = copy::toggle_hobeta(&path, &app.cfg.copy).map_err(ce)?;
            refresh(app)?;
            if let Some(n) = new.file_name() {
                app.active_mut().select(&n.to_string_lossy());
            }
            Ok(())
        }
        Op::MkDir => run_mkdir(app, &values),
        Op::About => Ok(()),
        Op::History { places } => run_history(app, &places, &values),
        Op::SdOverwrite { plan, at } => sd_answer(app, plan, at, &values),
        Op::CopySettings => {
            let addr = values[2].trim().parse::<u16>().map_err(|_| "Start address must be 0-65535".to_string())?;
            app.cfg.copy.auto_move = values[0] == "1";
            app.cfg.copy.no_hob_naming = u8::from(values[1] == "1");
            app.cfg.copy.hobeta_start_addr = addr;
            Ok(())
        }
    }
}

/// Alt+F12: the places the panels were in, the latest first; the row after
/// the current place has the cursor.
pub fn history(app: &mut App) -> AppResult {
    let places = app.history.clone();
    if places.is_empty() {
        return Err("No history yet".into());
    }
    let items = places.iter().map(|p| p.row()).collect();
    let at = usize::from(places.len() > 1);
    open_dialog(app, dialog::list_at("Folders history", items, at, Op::History { places }))
}

/// Goes to the place the history window picked (in the active panel).
fn run_history(app: &mut App, places: &[crate::app::HistEntry], values: &[String]) -> AppResult {
    use crate::app::HistEntry;
    let Some(place) = values.first().and_then(|v| v.parse::<usize>().ok()).and_then(|i| places.get(i)) else {
        return Ok(());
    };
    let name_of = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let folder_of = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
    let p = app.active_mut();
    match place {
        HistEntry::Folder(d) => {
            if !d.is_dir() {
                return Err(format!("{}: not found", d.display()));
            }
            p.open_dir(d.clone(), None)
        }
        HistEntry::Zip(z, d) => p.open_zip_or_leave(z.clone(), d.clone(), None),
        HistEntry::Sd(i, d) => p.open_sd_or_leave(i.clone(), d.clone(), None),
        HistEntry::Image(f) => {
            if !f.is_file() {
                return Err(format!("{}: not found", f.display()));
            }
            // The folder with the cursor on the image, then Enter on it.
            p.open_dir(folder_of(f), name_of(f).as_deref())?;
            app.handle(crate::app::Action::Enter)
        }
    }
}

