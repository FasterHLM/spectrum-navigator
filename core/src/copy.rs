//! Moving files between the PC file system and images: Hobeta export/import
//! (`hobSave`, `noHobCopy`), +3DOS and TZX block files, and the Alt+R Hobeta
//! header toggle.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::hobeta;
use crate::image::{atomic_write, write_temp, Image, MAX_IMAGE_BYTES};
use crate::bsdos::BsdosFile;
use crate::mdos::MdosFile;
use crate::mgt::MgtFile;
use crate::pcname;
use crate::plus3::header::{self as p3header, HEADER_LEN};
use crate::plus3::{Plus3File, Plus3Header};
use crate::qdos::{self, QdosFile};
use crate::transfer::Transfer;
use crate::{csw, wav};
use crate::pzx::{Pzx, SIGNATURE as PZX_SIGNATURE};
use crate::tzx::{block_label, is_flow_control, Tzx, SIGNATURE as TZX_SIGNATURE};
use crate::zx81;
use crate::{Error, Result, ZxFile};

/// TZX "glue" block: a marker between concatenated tapes, dropped on import.
const TZX_GLUE: u8 = 0x5A;

/// Settings that affect copying (SN: `HobetaStartAddr`, `noHobNaming`, `auto_move`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyCfg {
    pub hobeta_start_addr: u16,
    /// 1: pieces after the first get type `'0'`, `'1'`, ...; 0: the piece number
    /// is written into the name (`LZZ`).
    pub no_hob_naming: u8,
    pub auto_move: bool,
}

impl Default for CopyCfg {
    fn default() -> Self {
        CopyCfg { hobeta_start_addr: 32768, no_hob_naming: 1, auto_move: false }
    }
}

/// Largest file that fits a Hobeta container (255 sectors).
const MAX_HOBETA: usize = 65280;

fn fmt_err(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

/// Writes `f` into `dir` as a Hobeta file (17-byte header + `sectors * 256`
/// bytes) or, with `raw`, as a plain dump of `data_len` bytes (+4 for BASIC:
/// program, variables and the autostart tail).
/// An existing file is never overwritten: the name gets a counter instead.
pub fn export(f: &ZxFile, dir: &Path, raw: bool) -> Result<PathBuf> {
    let (name, data) = export_data(f, raw);
    write_new(dir, &name, &data)
}

/// PC name and content [`export`] writes for `f`.
fn export_data(f: &ZxFile, raw: bool) -> (String, Vec<u8>) {
    // Body size as `hobSave` picks it: whole sectors, except raw dumps and
    // sector-less files use `data_len` (+4 for BASIC); a zero length means
    // whole sectors again. A raw dump has no more than the body (a bogus
    // length past the sectors gives no zeros).
    let by_length = f.data_len() + if f.typ == b'B' { 4 } else { 0 };
    let mut n = f.sectors as usize * 256;
    if raw || f.sectors == 0 {
        n = by_length;
    }
    if raw {
        n = n.min(f.body.len());
    }
    if f.data_len() == 0 {
        n = f.sectors as usize * 256;
    }
    let mut body = f.body.clone();
    body.resize(n, 0);
    let data = if raw {
        body
    } else {
        let mut d = hobeta::header(f).to_vec();
        d.extend_from_slice(&body);
        d
    };
    (hobeta::pc_file_name(f, raw), data)
}

/// Writes `data` as a new file `dir/name` (made unique by `pcname::unique`,
/// never overwriting); a partly written file is removed on error.
fn write_new(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf> {
    let path = pcname::unique(dir, name);
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    if let Err(e) = out.write_all(data).and_then(|_| out.sync_all()) {
        drop(out);
        let _ = fs::remove_file(&path);
        return Err(e.into());
    }
    Ok(path)
}

/// PC name `NAME.EXT` of a +3 file (no dot without an extension).
fn plus3_pc_name(p: &Plus3File) -> String {
    let mut name = hobeta::hob2pc(&p.name);
    if name.is_empty() {
        name = "________".to_string();
    }
    let ext = hobeta::hob2pc(&p.ext);
    if ext.is_empty() {
        name
    } else {
        format!("{name}.{ext}")
    }
}

/// Writes a transfer into `dir`. `Zx` goes through [`export`]. A +3 file is
/// written as it is on disk (`NAME.EXT`, with its `PLUS3DOS` header) with
/// `raw`, otherwise as Hobeta via [`Plus3File::to_zx`]. A non-standard TZX
/// block becomes a one-block `<label>.tzx`; a flow-control block is skipped
/// (`Ok(None)`). A headerless +3 file exported as Hobeta starts at
/// `cfg.hobeta_start_addr`.
pub fn export_transfer(t: &Transfer, dir: &Path, raw: bool, cfg: &CopyCfg) -> Result<Option<PathBuf>> {
    match export_bytes(t, raw, cfg)? {
        Some((name, data)) => write_new(dir, &name, &data).map(Some),
        None => Ok(None),
    }
}

/// Name and content [`export_transfer`] writes for `t` (before the name is made
/// unique in the target folder); `None` for a flow-control TZX block.
pub fn export_bytes(t: &Transfer, raw: bool, cfg: &CopyCfg) -> Result<Option<(String, Vec<u8>)>> {
    Ok(Some(match t {
        Transfer::Zx(f) => export_data(f, raw),
        Transfer::Plus3(p) if raw => (plus3_pc_name(p), p.to_bytes()),
        Transfer::Plus3(p) => export_data(&p.to_zx(cfg.hobeta_start_addr)?, false),
        // MDOS: content through the TR-DOS form (as TR-DOS files are written); a
        // file too long for it is dumped whole with `raw`. The PC name keeps all
        // 10 characters of the MDOS name (a Hobeta header holds 8).
        Transfer::Mdos(m) => {
            let (data, typ) = match m.to_zx() {
                Ok(z) => (export_data(&z, raw).1, z.typ),
                Err(Error::TooLarge) if raw => (m.data.clone(), b'C'),
                Err(e) => return Err(e),
            };
            (pc_name10(&m.name, typ, raw), data)
        }
        // BS-DOS: the same way as MDOS; a headerless block is `noname`.
        Transfer::Bsdos(b) => {
            let (data, typ, name) = match b.to_zx(cfg.hobeta_start_addr) {
                Ok(z) => (export_data(&z, raw).1, z.typ, z.name),
                Err(Error::TooLarge) if raw => (b.data.clone(), b'C', b.name.clone()),
                Err(e) => return Err(e),
            };
            (pc_name10(&name, typ, raw), data)
        }
        // MGT: the same way as MDOS; a snapshot or another type without a tape
        // form goes as it is (`raw` or not; a SAM file without its 9-byte header),
        // named `name.<type>` (`game.snp48k`, `game.samcode`).
        Transfer::Mgt(m) => match m.to_zx() {
            Ok(z) => (pc_name10(&m.name, z.typ, raw), export_data(&z, raw).1),
            Err(Error::TooLarge) if raw => (pc_name10(&m.name, b'C', true), m.data.clone()),
            Err(_) if m.tape_type().is_none() => (mgt_pc_name(m), m.body().to_vec()),
            Err(e) => return Err(e),
        },
        // QL: the same bytes for F5 and Alt+F5 (Hobeta means nothing to a QL):
        // data as it is, other types after a Q-emuLator header.
        Transfer::Qdos(q) => (ql_pc_name(&q.name), q.to_pc()),
        // IS-DOS: the bytes as they are on the disk, F5 and Alt+F5 alike.
        Transfer::Isdos(f) => (f.pc_name(), f.data.clone()),
        // Opus Discovery: through the tape form (`.$b` as TR-DOS files), `raw` dumps the data.
        Transfer::Opus(o) => {
            // A data file has no header: its bytes as they are.
            if o.kind > 3 {
                return Ok(Some((pc_name10(&o.name, b'D', true), o.data.clone())));
            }
            match o.to_zx() {
                Ok(z) => (pc_name10(&o.name, z.typ, raw), export_data(&z, raw).1),
                Err(Error::TooLarge) if raw => (pc_name10(&o.name, b'C', true), o.data.clone()),
                Err(e) => return Err(e),
            }
        }
        // A NEX row: its bytes as they are in the file, F5 and Alt+F5 alike.
        Transfer::Nex(p) => (p.kind.file_name(), p.data.clone()),
        // A cartridge row: its bytes as they are, F5 and Alt+F5 alike.
        Transfer::Cart(p) => (p.file_name(), p.data.clone()),
        // An SPG row: its data (a packed block unpacked when it can be), F5 and Alt+F5 alike.
        Transfer::Spg(p) => (p.file_name.clone(), p.data.clone()),
        // A snapshot row: its bytes (registers.txt, screen.scr, page5_4000.bin), F5 and Alt+F5 alike.
        Transfer::Snap(p) => (p.file_name.clone(), p.data.clone()),
        // A ZX81 or ZX80 program row: its bytes (sysvars.bin, program.bin, display.bin, variables.bin).
        Transfer::Prog(p) => (p.file_name.clone(), p.data.clone()),
        Transfer::PzxRaw(g) => (format!("{}.pzx", g.label()), g.to_file_bytes()),
        Transfer::Raw(b) if is_flow_control(b.id) => return Ok(None),
        Transfer::Raw(b) => {
            let tape = Tzx { blocks: vec![b.clone()], ..Tzx::new() };
            (format!("{}.tzx", block_label(b.id)), tape.to_bytes())
        }
    }))
}

/// The first `N` characters of `s` as name bytes (non-ASCII and control → `_`),
/// padded with spaces.
fn ascii_name<const N: usize>(s: &str) -> [u8; N] {
    let mut out = [b' '; N];
    let chars = s.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' });
    for (d, c) in out.iter_mut().zip(chars) {
        *d = c;
    }
    out
}

/// A PC file as one +3 file: a valid `PLUS3DOS` file keeps its header and
/// data; a Hobeta file goes through [`Plus3File::from_zx`]; anything else is
/// Code at `hobeta_start_addr` (headerless past 65535 bytes). The name is the
/// PC name's stem (8) and the first 3 characters of its extension.
fn import_plus3(name: &Path, data: &[u8], cfg: &CopyCfg) -> Result<Plus3File> {
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return Err(Error::TooLarge);
    }
    let p3 = p3header::parse(data).filter(|&(_, total)| total as usize >= HEADER_LEN);
    if p3.is_none() {
        if let Some(f) = hobeta::parse(data) {
            return Ok(Plus3File::from_zx(&f));
        }
    }
    let file_name = ascii_name::<8>(&stem(name));
    let ext = ascii_name::<3>(&name.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default());
    let (header, body) = match p3 {
        // The header's file size wins over trailing padding; a short file keeps what it has.
        Some((h, total)) => (Some(h), &data[HEADER_LEN..(total as usize).min(data.len())]),
        None => {
            let h = u16::try_from(data.len()).ok().map(|len| Plus3Header {
                typ: 3,
                length: len,
                param1: cfg.hobeta_start_addr,
                param2: 32768,
            });
            (h, data)
        }
    };
    Ok(Plus3File { name: file_name, ext, user: 0, header, data: body.to_vec() })
}

/// PC name of an MDOS or BS-DOS file: `name.$t` (`!` appended for raw) with the
/// whole 10-character name and the TR-DOS type letter `typ` it maps to.
fn pc_name10(name: &[u8], typ: u8, raw: bool) -> String {
    let name: Vec<u8> = name.iter().take(10).map(|&c| if c == 0 { b' ' } else { c }).collect();
    let mut name = hobeta::hob2pc(&name).to_lowercase();
    if name.is_empty() {
        name = "________".to_string();
    }
    let t = hobeta::pc_char(typ).to_lowercase().next().unwrap_or('_');
    format!("{name}.${t}{}", if raw { "!" } else { "" })
}

/// PC name of a QL file: its name as it is, with `_` for what a PC name cannot
/// hold (control and non-ASCII bytes, `\ / : * ? " < > |`, trailing dots and
/// spaces); `_` for an empty name, `_` after a Windows device name (`con_`,
/// `nul_.txt`).
fn ql_pc_name(name: &[u8]) -> String {
    let s: String = name
        .iter()
        .map(|&c| match c {
            b'\\' | b'/' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|' => '_',
            0x20..=0x7E => c as char,
            _ => '_',
        })
        .collect();
    let s = s.trim_end_matches(['.', ' ']);
    if s.is_empty() {
        "_".to_string()
    } else {
        pcname::not_device(s)
    }
}

/// A PC file as one QL file: the whole PC name (QL keeps 36 characters,
/// non-ASCII as `_`); a Q-emuLator header or an `XTcc` trailer gives the
/// type and data space, anything else is data (see [`QdosFile::from_pc`]).
fn import_qdos(name: &Path, data: &[u8]) -> Result<QdosFile> {
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return Err(Error::TooLarge);
    }
    let name: Vec<u8> = name
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .collect();
    Ok(QdosFile::from_pc(&name, data))
}

/// PC name of an MGT file without a tape form: the 10-character name and its
/// type name in lower case without spaces and dots (`snp48k`, `opentype`).
fn mgt_pc_name(m: &MgtFile) -> String {
    let mut name = hobeta::hob2pc(&m.name).to_lowercase();
    if name.is_empty() {
        name = "________".to_string();
    }
    let tag: String = crate::mgt::type_name(m.typ)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    format!("{name}.{}", if tag.is_empty() { "mgt" } else { &tag })
}

/// A PC file as one MGT file: a Hobeta file through [`MgtFile::from_zx`];
/// anything else whole as code at `hobeta_start_addr` (`TooLarge` past 65535
/// bytes), named after the PC name's stem (MGT keeps 10 characters).
fn import_mgt(name: &Path, data: &[u8], cfg: &CopyCfg) -> Result<MgtFile> {
    if let Some(f) = hobeta::parse(data) {
        return Ok(MgtFile::from_zx(&f));
    }
    if data.len() > u16::MAX as usize {
        return Err(Error::TooLarge);
    }
    let name: Vec<u8> = stem(name)
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .take(10)
        .collect();
    Ok(MgtFile::code(&name, cfg.hobeta_start_addr, data.to_vec()))
}

/// A PC file as one MDOS file: a Hobeta file through [`MdosFile::from_zx`];
/// anything else whole as bytes (`B`) at `hobeta_start_addr`, named after the
/// PC name's stem (MDOS keeps 10 characters).
fn import_mdos(name: &Path, data: &[u8], cfg: &CopyCfg) -> Result<MdosFile> {
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return Err(Error::TooLarge);
    }
    if let Some(f) = hobeta::parse(data) {
        return Ok(MdosFile::from_zx(&f));
    }
    let name = stem(name)
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .take(10)
        .collect();
    Ok(MdosFile { name, typ: b'B', param1: cfg.hobeta_start_addr, param2: 0x8000, attr: 0x0F, data: data.to_vec() })
}

/// A PC file as one BS-DOS file: a Hobeta file through [`BsdosFile::from_zx`];
/// anything else whole as code at `hobeta_start_addr`, named after the PC
/// name's stem (BS-DOS keeps 10 characters). Its header length is cut at 65535
/// (the body keeps all of it).
fn import_bsdos(name: &Path, data: &[u8], cfg: &CopyCfg) -> Result<BsdosFile> {
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return Err(Error::TooLarge);
    }
    if let Some(f) = hobeta::parse(data) {
        return Ok(BsdosFile::from_zx(&f));
    }
    let name = stem(name)
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .take(10)
        .collect();
    Ok(BsdosFile { typ: 3, name, param1: cfg.hobeta_start_addr, param2: 32768, has_header: true, data: data.to_vec() })
}

/// True if the file starts with the TZX signature.
fn is_tzx_file(path: &Path) -> Result<bool> {
    starts_with_file(path, TZX_SIGNATURE)
}

/// True if the file starts with `sig`.
fn starts_with_file(path: &Path, sig: &[u8]) -> Result<bool> {
    let mut buf = [0u8; 8];
    let sig_len = sig.len();
    let sig_buf = &mut buf[..sig_len];
    let mut f = fs::File::open(path)?;
    let mut got = 0;
    while got < sig_len {
        match f.read(&mut sig_buf[got..])? {
            0 => break,
            n => got += n,
        }
    }
    Ok(got == sig_len && sig_buf == sig)
}

/// A PC file as transfers for `target`: sizes no target could take are
/// refused before reading, then the contents go to [`import_bytes_transfer`].
pub fn import_pc_transfer(path: &Path, target: &Image, block_sectors: u8, cfg: &CopyCfg) -> Result<Vec<Transfer>> {
    let limit = match target {
        Image::Dsk(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Qdos(_) => MAX_IMAGE_BYTES,
        Image::Tzx(_) if is_tzx_file(path)? => MAX_IMAGE_BYTES,
        Image::Pzx(_) if starts_with_file(path, PZX_SIGNATURE)? => MAX_IMAGE_BYTES,
        _ if block_sectors > 0 => 999 * block_sectors as u64 * 256,
        _ => u64::MAX,
    };
    if fs::metadata(path)?.len() > limit {
        return Err(Error::TooLarge);
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    import_bytes_transfer(&name, &fs::read(path)?, target, block_sectors, cfg)
}

/// File `name` (no directory) holding `data` as transfers for `target`. MDOS:
/// one `Mdos` (see the private `import_mdos`). DSK:
/// one `Plus3` (see the private `import_plus3`). TZX: a TZX file gives all
/// its blocks except glue as `Raw`, a CSW or WAV recording the blocks found in it; anything else is cut as for TAP. Other
/// targets: pieces as [`import_pc`] makes them. A ZX81 `.p` (sane system
/// variables, see [`zx81::sysvars`]) goes as code at 16393, where it sat in
/// the ZX81's memory, instead of `hobeta_start_addr`.
pub fn import_bytes_transfer(
    name: &str,
    data: &[u8],
    target: &Image,
    block_sectors: u8,
    cfg: &CopyCfg,
) -> Result<Vec<Transfer>> {
    let zx81_cfg = CopyCfg { hobeta_start_addr: zx81::ORIGIN, ..*cfg };
    let cfg = match zx81::has_ext(name) && zx81::sysvars(data).is_some() {
        true => &zx81_cfg,
        false => cfg,
    };
    let name = Path::new(name);
    match target {
        Image::Dsk(_) => Ok(vec![Transfer::Plus3(import_plus3(name, data, cfg)?)]),
        Image::Mdos(_) => Ok(vec![Transfer::Mdos(import_mdos(name, data, cfg)?)]),
        Image::Bsdos(_) => Ok(vec![Transfer::Bsdos(import_bsdos(name, data, cfg)?)]),
        Image::Mgt(_) => Ok(vec![Transfer::Mgt(import_mgt(name, data, cfg)?)]),
        Image::Qdos(_) => Ok(vec![Transfer::Qdos(import_qdos(name, data)?)]),
        Image::Tzx(_) if data.starts_with(TZX_SIGNATURE) => {
            if data.len() as u64 > MAX_IMAGE_BYTES {
                return Err(Error::TooLarge);
            }
            let tape = Tzx::parse(data)?;
            Ok(tape.blocks.into_iter().filter(|b| b.id != TZX_GLUE).map(Transfer::Raw).collect())
        }
        // A recording: the blocks found in it and the rest of its signal, as they are.
        Image::Tzx(_) if recording(data).is_some() => {
            Ok(recording(data).into_iter().flat_map(|t| t.blocks).map(Transfer::Raw).collect())
        }
        Image::Pzx(_) if data.starts_with(PZX_SIGNATURE) => {
            if data.len() as u64 > MAX_IMAGE_BYTES {
                return Err(Error::TooLarge);
            }
            Ok(Pzx::parse(data)?.groups().into_iter().map(Transfer::PzxRaw).collect())
        }
        _ => {
            let tape = matches!(target, Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) | Image::Mdr(_));
            Ok(import_data(name, data, block_sectors, tape, cfg)?.into_iter().map(Transfer::Zx).collect())
        }
    }
}

/// The tape in a recording (CSW, or a WAV with tape blocks in it).
fn recording(data: &[u8]) -> Option<Tzx> {
    if data.len() as u64 > MAX_IMAGE_BYTES {
        return None;
    }
    match () {
        _ if csw::is_csw(data) => csw::parse(data).ok(),
        _ if wav::is_wav(data) => wav::parse(data).ok(),
        _ => None,
    }
}

/// Extensions of image files whose files F5 copies into another image one by one.
const UNPACK_EXTS: [&str; 19] = ["scl", "tap", "tzx", "pzx", "csw", "wav", "trd", "fdi", "fdd", "udi", "td0", "dsk", "d80", "d40", "mbd", "mgt", "sad", "mdr", "kdi"];

/// Whether `name` has the extension of an image kind F5 takes apart.
pub fn is_unpack_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| UNPACK_EXTS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// The image held in file `name` (`data`), when its extension is one of the
/// Spectrum image kinds and the bytes really are such an image.
pub fn image_in_file(name: &str, data: &[u8]) -> Option<Image> {
    if !is_unpack_name(name) || data.len() as u64 > MAX_IMAGE_BYTES {
        return None;
    }
    let ext = Path::new(name).extension()?.to_string_lossy().to_ascii_lowercase();
    Image::from_bytes(data.to_vec(), &ext).ok()
}

/// The image whose files F5 copies into `target` instead of the file
/// `name`/`data` itself: into a QL disk or cartridge only a QL disk or
/// Microdrive cartridge (by its content, any name; a Spectrum image goes in whole, as data); elsewhere [`image_in_file`]
/// (a TZX going into a TZX keeps its own block-by-block path, and a QL disk
/// named `.img` or a cartridge stays a file: its files could go nowhere but a
/// QL disk or cartridge).
fn unpack_image(name: &str, data: &[u8], target: &Image) -> Option<Image> {
    match target {
        Image::Qdos(_) if qdos::QlMedium::detect(data) => match Image::from_bytes(data.to_vec(), "img") {
            Ok(img @ Image::Qdos(_)) => Some(img),
            _ => None,
        },
        Image::Qdos(_) => None,
        Image::Tzx(_) if data.starts_with(TZX_SIGNATURE) || recording(data).is_some() => None,
        Image::Pzx(_) if data.starts_with(PZX_SIGNATURE) => None,
        _ => image_in_file(name, data),
    }
}

/// Whether F5 copies the files inside `name`/`data` rather than the file itself
/// (see the private `unpack_image`).
pub fn unpacks_into(name: &str, data: &[u8], target: &Image) -> bool {
    unpack_image(name, data, target).is_some()
}

/// [`import_bytes_transfer`], except that with `unpack` an image file (see
/// [`unpacks_into`]) gives the transfers of the files inside it (deleted entries
/// left out) instead of one file holding the whole image.
pub fn import_bytes_unpacking(
    name: &str,
    data: &[u8],
    target: &Image,
    block_sectors: u8,
    cfg: &CopyCfg,
    unpack: bool,
) -> Result<Vec<Transfer>> {
    if unpack {
        if let Some(img) = unpack_image(name, data, target) {
            let tape = matches!(img, Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_));
            let entries = img.entries();
            let mut out = Vec::new();
            for (idx, e) in entries.iter().enumerate() {
                // On a tape a file is the data block after its header (it takes the
                // header's name and type); the header block itself is left out.
                let is_header = !e.ext.trim().is_empty();
                let header_of_next = tape && is_header && entries.get(idx + 1).is_some_and(|n| n.ext.trim().is_empty());
                // Folders are left out: only the files at the top of the image go
                // (and of a QL disk not its damaged entries).
                if !e.deleted && !e.is_dir && !header_of_next && img.copy_skip(idx).is_none() {
                    out.push(img.load_transfer_to(idx, target, cfg)?);
                }
            }
            return Ok(out);
        }
    }
    import_bytes_transfer(name, data, target, block_sectors, cfg)
}

/// [`import_pc_transfer`] with [`import_bytes_unpacking`]'s `unpack`.
pub fn import_pc_unpacking(path: &Path, target: &Image, block_sectors: u8, cfg: &CopyCfg, unpack: bool) -> Result<Vec<Transfer>> {
    if unpack && fs::metadata(path)?.len() <= MAX_IMAGE_BYTES {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let data = fs::read(path)?;
        if unpacks_into(&name, &data, target) {
            return import_bytes_unpacking(&name, &data, target, block_sectors, cfg, true);
        }
    }
    import_pc_transfer(path, target, block_sectors, cfg)
}

/// File name without directory and without the last extension, as text.
fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Lowercased stem as TR-DOS name bytes, padded or cut to `len`; characters
/// outside ASCII become `_`.
fn zx_name(path: &Path, len: usize) -> Vec<u8> {
    let mut n: Vec<u8> = stem(path)
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .take(len)
        .collect();
    n.resize(len, b' ');
    n
}

/// A PC file as pieces for the target image. A Hobeta file is one piece with
/// its own name, type, start and length. Anything else is cut into pieces of
/// `block_sectors` sectors (the last piece holds the remainder), named after
/// the file (`noHobCopy`). Free-space and catalog checks are the caller's job.
pub fn import_pc(
    path: &Path,
    block_sectors: u8,
    target_is_tap: bool,
    cfg: &CopyCfg,
) -> Result<Vec<ZxFile>> {
    // Refuse before reading what could never be cut into 999 pieces.
    if block_sectors > 0 && fs::metadata(path)?.len() > 999 * block_sectors as u64 * 256 {
        return Err(Error::TooLarge);
    }
    import_data(path, &fs::read(path)?, block_sectors, target_is_tap, cfg)
}

/// [`import_pc`] on contents already read; `name` gives the piece names.
fn import_data(name: &Path, data: &[u8], block_sectors: u8, target_is_tap: bool, cfg: &CopyCfg) -> Result<Vec<ZxFile>> {
    if block_sectors > 0 && data.len() as u64 > 999 * block_sectors as u64 * 256 {
        return Err(Error::TooLarge);
    }
    if let Some(f) = hobeta::parse(data) {
        return Ok(vec![f]);
    }
    if block_sectors == 0 {
        return Err(fmt_err("block size must be at least 1 sector"));
    }
    let block = block_sectors as usize * 256;
    let count = data.len().div_ceil(block).max(1);
    if count > 999 {
        return Err(Error::TooLarge);
    }
    let name_len = if target_is_tap { 10 } else { 8 };
    let base = zx_name(name, name_len);
    let mut parts = Vec::with_capacity(count);
    for w in 0..count {
        let chunk = &data[(w * block).min(data.len())..((w + 1) * block).min(data.len())];
        let sectors = chunk.len().div_ceil(256);
        let mut body = chunk.to_vec();
        body.resize(sectors * 256, 0);
        let mut name = base.clone();
        let number = format!("{:03}", w % 1000);
        if count > 1 && (target_is_tap || cfg.no_hob_naming == 0) {
            let at = name_len - 3;
            name[at..].copy_from_slice(number.as_bytes());
        }
        let typ = if w > 0 && cfg.no_hob_naming == 1 { (w as u8).wrapping_add(47) } else { b'C' };
        parts.push(ZxFile {
            name,
            typ,
            start: cfg.hobeta_start_addr,
            length: chunk.len() as u16,
            sectors: sectors as u8,
            line: None,
            body,
        });
    }
    Ok(parts)
}

/// Writes `content` as `dir/name` through a temp file. A name already taken
/// by another file is made unique; replacing `src` itself is allowed. `src` is
/// removed afterwards unless it was replaced.
fn replace_file(src: &Path, name: &str, content: &[u8]) -> Result<PathBuf> {
    let dir = src.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let wanted = dir.join(name);
    let same = wanted.exists()
        && matches!((fs::canonicalize(&wanted), fs::canonicalize(src)), (Ok(a), Ok(b)) if a == b);
    if same {
        atomic_write(&wanted, content)?;
        return Ok(wanted);
    }
    let tmp = write_temp(&wanted, content)?;
    let mut target = if wanted.exists() { pcname::unique(dir, name) } else { wanted };
    // A hard link fails if the target appeared meanwhile, so nothing is
    // overwritten; where links are unavailable, fall back to a rename.
    loop {
        match fs::hard_link(&tmp, &target) {
            Ok(()) => {
                let _ = fs::remove_file(&tmp);
                break;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => target = pcname::unique(dir, name),
            Err(_) => {
                // No links here: rename, but never over a file that appeared meanwhile.
                if fs::symlink_metadata(&target).is_ok() {
                    target = pcname::unique(dir, name);
                    continue;
                }
                if let Err(e) = fs::rename(&tmp, &target) {
                    let _ = fs::remove_file(&tmp);
                    return Err(e.into());
                }
                break;
            }
        }
    }
    fs::remove_file(src)?;
    Ok(target)
}

/// Alt+R on a PC file (`AltRPressed`, `TRDOS3=false`). A Hobeta file loses its
/// header and is cut to its data length (+4 for BASIC), named `.scr` (6912), `.xpc`
/// (18432) or `<ext>!`; any other file up to 65280 bytes gets a header and the
/// name `<name>.$c` / `.$b`. The source goes only after the result is written.
pub fn toggle_hobeta(path: &Path, cfg: &CopyCfg) -> Result<PathBuf> {
    let data = fs::read(path)?;
    let st = stem(path);
    if let Some(h) = hobeta::parse(&data) {
        let keep = h.data_len() + if h.typ == b'B' { 4 } else { 0 };
        let mut body = data[17..].to_vec();
        body.truncate(keep);
        let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let new_name = match h.data_len() {
            6912 => format!("{st}.scr"),
            18432 => format!("{st}.xpc"),
            _ => format!("{st}{ext}!"),
        };
        return replace_file(path, &new_name, &body);
    }
    let len = data.len();
    if len > MAX_HOBETA {
        return Err(Error::TooLarge);
    }
    let sectors = len.div_ceil(256);
    let (typ, start, length) = if len >= 4 && data[len - 4] == 0x80 && data[len - 3] == 0xAA {
        (b'B', (len - 4) as u16, (len - 4) as u16)
    } else if len == 6912 {
        (b'C', 16384, len as u16)
    } else {
        (b'C', cfg.hobeta_start_addr, len as u16)
    };
    let mut body = data;
    body.resize(sectors * 256, 0);
    let f = ZxFile {
        name: zx_name(path, 8),
        typ,
        start,
        length,
        sectors: sectors as u8,
        line: None,
        body,
    };
    let mut out = hobeta::header(&f).to_vec();
    out.extend_from_slice(&f.body);
    let new_name = format!("{st}.${}", if typ == b'B' { 'b' } else { 'c' });
    replace_file(path, &new_name, &out)
}
