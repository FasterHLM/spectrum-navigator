//! One interface over TRD, FDI, FDD, SCL, TAP, DSK (+3DOS), TZX and MDOS
//! (Didaktik D40/D80), BS-DOS (MB-02 `.mbd`, `.mbh`) and MGT (+D/DISCiPLE)
//! images (also SAM Coupé disks: `.dsk`, `.sad`, Extended DSK, gzip),
//! Sinclair QL (QDOS) disks and Microdrive cartridges, and ZX Spectrum Next
//! `.nex` files, TS-Config `.spg` programs, Interface 2 (`.rom`) and Timex
//! (`.dck`) cartridges, read only. IS-DOS disks (Iskra Soft, FDI) are read only too.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::bsdos::{self, Bsdos, BsdosEntry, BsdosFile, BsdosView, Folder};
use crate::cart::{self, Cart};
use crate::copy::CopyCfg;
use crate::disk::sec::{isdos_raw, Sec};
use crate::disk::{DskImage, FddDisk, FdiDisk, SecDisk, SectorDisk, TrdDisk};
use crate::hdf::HdfHeader;
use crate::idedos::{Idedos, Partition};
use crate::isdos::{Isdos, IsdosEntry};
use crate::kdi::{Kdi, KdiEntry};
use crate::loc::{changed_on_disk, ImageLoc};
use crate::mdos::{self, Mdos, MdosEntry, MdosFile};
use crate::mdr::{self, Mdr, MdrEntry, MdrFile};
use crate::mgt::{self, Mgt, MgtEntry, MgtFile};
use crate::nex::{self, Nex};
use crate::opus::{Opus, OpusEntry, OpusFile};
use crate::{csw, wav};
use crate::pzx::{Pzx, SIGNATURE as PZX_SIGNATURE};
use crate::plus3::{name83, Plus3Entry, Plus3File, Plus3Fs, Plus3Header};
use crate::qdos::{self, QdosEntry, QdosFile, QlMedium, QlWin};
use crate::scl::Scl;
use crate::sd::{self, SdWriter};
use crate::snap::{self, Snap};
use crate::zxprog::{self, Prog};
use crate::spg::{self, Spg};
use crate::tap::{num, Tap, TapEntry};
use crate::transfer::Transfer;
use crate::trdos::{DirEntry, DiskInfo, TrDos};
use crate::tzx::{is_flow_control, Tzx, SIGNATURE as TZX_SIGNATURE};
use crate::zip::{replace_entry, ZipArchive};
use crate::{cp866_to_char, zx_name_display, Error, Result, ZxFile};

/// Largest file `Image::open` reads (no supported image comes close).
pub const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
/// TR-DOS catalog capacity.
pub const TRD_FILES: usize = 128;
/// SCL file limit.
pub const SCL_FILES: usize = 255;

pub enum Image {
    Trd(TrDos<TrdDisk>),
    Fdi(TrDos<FdiDisk>),
    Fdd(TrDos<FddDisk>),
    /// A TR-DOS disk in a UDI or TD0 container, read only (see [`SecDisk`]).
    Sec(TrDos<SecDisk>),
    Scl(Scl),
    Tap(Tap),
    Dsk(Plus3Fs),
    /// A TZX tape, or a CSW or WAV recording of one (read only, see [`crate::pulses`]).
    Tzx(Tzx),
    /// A PZX tape (Perfect ZX Tape): rows as in TAP and TZX.
    Pzx(Pzx),
    Mdos(Mdos),
    /// A BS-DOS floppy or hard disk, with the folder the panel is in.
    Bsdos(BsdosView),
    /// A +D/DISCiPLE (G+DOS) disk, also SAM Coupé.
    Mgt(Mgt),
    /// A ZX Microdrive cartridge (Interface 1, `.mdr`).
    Mdr(Mdr),
    /// A Sinclair QL disk (QDOS `QL5A`, HD `QL5B`), Microdrive cartridge (`.mdv`) or
    /// QLWA hard disk (`QXL.WIN`, with directories as folders).
    Qdos(QlMedium),
    /// A ZX Spectrum Next program (`.nex`), read only: its header, screens, banks.
    Nex(Nex),
    /// A ROM cartridge (Interface 2 `.rom`, Timex `.dck`), read only: its rows.
    Cart(Cart),
    /// A TS-Config program (`.spg`), read only: its header and blocks (unpacked).
    Spg(Spg),
    /// A memory snapshot (`.z80`, `.sna`, `.szx`), read only: registers, screen, RAM pages.
    Snap(Snap),
    /// A ZX81 `.p` or ZX80 `.o` program, read only: system variables, BASIC, display, variables.
    Prog(Prog),
    /// An IS-DOS disk (Iskra Soft DOS, FDI), read only: its folders and files.
    Isdos(Isdos),
    /// A +3e IDEDOS hard disk in an HDF (`.hdf`), read only: partitions as folders, +3DOS files.
    Hdf(Idedos),
    /// An Opus Discovery disk (`.opd`): its files.
    Opus(Opus),
    /// A Kempston Disk Interface disk (`.kdi`, KDOS / SP-DOS), read only: its files.
    Kdi(Kdi),
}

/// A panel row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// DSK: `NAME.EXT`.
    pub name: String,
    /// File type: the type character (TAP/TZX: `P`, `N`, `C`, `B` or a space;
    /// DSK: `P`, `N`, `S`, `C` by +3DOS header, `-` without one; MDOS: its
    /// letter, `-` deleted, `?` a damaged slot).
    pub ext: String,
    /// `None` for TAP, TZX, DSK and MDOS rows (the start lives in `cols`).
    pub start: Option<u16>,
    /// Bytes of the file (sums, progress, sorting). A TR-DOS/SCL BASIC row:
    /// its whole length (program and variables) — the larger of the catalog
    /// fields (a file written by zxsn 2.0 and older has them swapped), at
    /// most its sectors; the catalog's own length field is
    /// [`Entry::catalog_length`].
    pub length: u32,
    /// `None` for TAP/TZX blocks, DSK and MDOS files.
    pub sectors: Option<u8>,
    pub deleted: bool,
    /// Ready-made columns: TR-DOS and SCL `[start, length, sectors]`, TAP/TZX
    /// as in `TapEntry::cols`, DSK `[start or "", length, user]`, MDOS like a
    /// tape `[start or "", length, autostart line or ""]`.
    pub cols: [String; 3],
    /// A folder inside the image (BS-DOS; on a hard disk also a disk).
    pub is_dir: bool,
}

impl Entry {
    /// The length field as the catalog holds it: for a TR-DOS/SCL row (start
    /// and sectors known) the `length` column, which differs from
    /// [`Entry::length`] for BASIC; for other rows `length`.
    pub fn catalog_length(&self) -> u32 {
        match (self.start, self.sectors) {
            (Some(_), Some(_)) => self.cols[1].parse().unwrap_or(self.length),
            _ => self.length,
        }
    }
}

fn unsupported() -> Error {
    Error::Format("not supported for this image".into())
}

fn not_native() -> Error {
    Error::Format("file is not in this image's form".into())
}

fn pad<const N: usize>(name: &[u8]) -> [u8; N] {
    let mut n = [b' '; N];
    let k = name.len().min(N);
    n[..k].copy_from_slice(&name[..k]);
    n
}

fn name8(name: &[u8]) -> [u8; 8] {
    pad(name)
}

fn entry(name: &[u8], typ: u8, start: u16, length: u16, sectors: u8, deleted: bool) -> Entry {
    Entry {
        name: zx_name_display(name),
        ext: cp866_to_char(typ).to_string(),
        start: Some(start),
        length: match typ {
            b'B' => u32::from(start.max(length)).min(u32::from(sectors) * 256),
            _ => length.into(),
        },
        sectors: Some(sectors),
        deleted,
        cols: [start.to_string(), length.to_string(), sectors.to_string()],
        is_dir: false,
    }
}

fn dos_entries<D: SectorDisk>(t: &TrDos<D>) -> Vec<Entry> {
    t.dir.iter().map(|e| entry(&e.name, e.typ, e.start, e.length, e.sectors, e.is_deleted())).collect()
}

fn tape_entry(e: TapEntry) -> Entry {
    Entry {
        name: e.name,
        ext: e.kind.to_string(),
        start: None,
        length: e.length.into(),
        sectors: None,
        deleted: false,
        cols: e.cols,
        is_dir: false,
    }
}

fn plus3_entry(e: &Plus3Entry) -> Entry {
    let (ext, start) = match e.header {
        Some(h) => match h.typ {
            0 => ("P", h.param2.to_string()),
            1 => ("N", String::new()),
            2 => ("S", String::new()),
            _ => ("C", h.param1.to_string()),
        },
        None => match e.amsdos {
            Some(a) => ("A", a.load.to_string()),
            None => ("-", String::new()),
        },
    };
    Entry {
        name: name83(&e.name, &e.ext),
        ext: ext.to_string(),
        start: None,
        length: e.size,
        sectors: None,
        deleted: false,
        cols: [start, num(e.size), e.user.to_string()],
        is_dir: false,
    }
}

fn mdos_entry(e: &MdosEntry) -> Entry {
    let shown: Vec<u8> = e.name.iter().map(|&c| if c == 0 { b' ' } else { c }).collect();
    let ext = if e.deleted {
        "-".to_string()
    } else if e.odd {
        "?".to_string()
    } else {
        cp866_to_char(e.typ).to_string()
    };
    let program = e.typ == b'P' && !e.deleted && !e.odd;
    let (start, line) = if program {
        (String::new(), if e.param1 <= 9999 { e.param1.to_string() } else { String::new() })
    } else {
        (num(e.param1.into()), String::new())
    };
    Entry {
        name: zx_name_display(&shown).trim_end().to_string(),
        ext,
        start: None,
        length: e.length,
        sectors: None,
        deleted: e.deleted,
        cols: [start, num(e.length), line],
        is_dir: false,
    }
}

/// A Microdrive row: the type letter (see [`MdrEntry::letter`]), columns
/// like MDOS `[start or "", length, autostart line or ""]`.
fn mdr_entry(e: &MdrEntry) -> Entry {
    let (start, line) = match (e.letter(), e.header) {
        ('P', Some(h)) => (String::new(), if h.line <= 9999 { h.line.to_string() } else { String::new() }),
        ('?' | '#', _) | (_, None) => (String::new(), String::new()),
        (_, Some(h)) => (num(h.start.into()), String::new()),
    };
    Entry {
        name: zx_name_display(&e.name).trim_end().to_string(),
        ext: e.letter().to_string(),
        start: None,
        length: e.length,
        sectors: None,
        deleted: false,
        cols: [start, num(e.length), line],
        is_dir: false,
    }
}

/// Tape type letters of BS-DOS files, by type 0–3 (as a TAP shows them).
const BSDOS_TYPES: [char; 4] = ['P', 'N', 'C', 'B'];

/// A BS-DOS row. A folder: its 26-character name; a disk of a hard disk
/// (`top`): `disk N` and its name. A file: the type letter (`-` deleted,
/// `?` damaged, a space for a headerless block), columns like MDOS.
fn bsdos_entry(e: &BsdosEntry, top: bool) -> Entry {
    if e.is_dir {
        let label = bsdos::view::shown(&e.name);
        let name = match (top, label.trim().is_empty()) {
            (true, true) => format!("disk {}", e.dir),
            (true, false) => format!("disk {}: {}", e.dir, label.trim()),
            (false, _) => label,
        };
        return Entry {
            name,
            ext: String::new(),
            start: None,
            length: 0,
            sectors: None,
            deleted: false,
            cols: Default::default(),
            is_dir: true,
        };
    }
    let ext = if e.deleted {
        "-".to_string()
    } else if e.odd {
        "?".to_string()
    } else if !e.has_header {
        " ".to_string()
    } else {
        BSDOS_TYPES.get(e.typ as usize).copied().unwrap_or('?').to_string()
    };
    let live = !e.deleted && !e.odd && e.has_header;
    let (start, line) = match (live, e.typ) {
        (true, 0) => (String::new(), if e.param1 <= 9999 { e.param1.to_string() } else { String::new() }),
        (true, _) => (num(e.param1.into()), String::new()),
        (false, _) => (String::new(), String::new()),
    };
    let name = if e.has_header || e.deleted { bsdos::view::shown(&e.name) } else { "noname".to_string() };
    Entry {
        name,
        ext,
        start: None,
        length: e.length,
        sectors: None,
        deleted: e.deleted,
        cols: [start, num(e.length), line],
        is_dir: false,
    }
}

/// Autostart line of a SAM BASIC program (bytes 243–244, unless 242 is 0xFF).
fn sam_line(e: &MgtEntry) -> String {
    let t = |at: usize| e.tail[at - mgt::dir::TAIL_AT];
    if e.typ != mgt::dir::SAM_BASIC || e.odd || t(242) == 0xFF {
        return String::new();
    }
    u16::from_le_bytes([t(243), t(244)]).to_string()
}

/// An MGT row: `P` program, `N` / `C` number / character array, `B` code,
/// `S` SCREEN$ (columns as MDOS), `Z` a snapshot and `*` any other type
/// (its type name where the start would be: `SNP 48k`, `SAM CODE`; a SAM
/// BASIC program its autostart line), `?` a damaged entry.
fn mgt_entry(e: &MgtEntry) -> Entry {
    let ext = match (e.odd, e.typ) {
        (true, _) => '?',
        (_, mgt::dir::BASIC) => 'P',
        (_, mgt::dir::NUM_ARRAY) => 'N',
        (_, mgt::dir::CHR_ARRAY) => 'C',
        (_, mgt::dir::CODE) => 'B',
        (_, mgt::dir::SCREEN) => 'S',
        (_, mgt::dir::SNAP48 | mgt::dir::SNAP128) => 'Z',
        _ => '*',
    };
    let (start, line) = match ext {
        '?' => (String::new(), String::new()),
        'P' => (String::new(), if e.param1 <= 9999 { e.param1.to_string() } else { String::new() }),
        'N' | 'C' | 'B' | 'S' => (num(e.param1.into()), String::new()),
        _ => (mgt::dir::short_type_name(e.raw_type).to_string(), sam_line(e)),
    };
    Entry {
        name: zx_name_display(&e.name).trim_end().to_string(),
        ext: ext.to_string(),
        start: None,
        length: e.length,
        sectors: None,
        deleted: false,
        cols: [start, num(e.length), line],
        is_dir: false,
    }
}

/// `m`, unless it is a read-only disk (MasterDOS's longer directory).
fn mgt_rw(m: &mut Mgt) -> Result<&mut Mgt> {
    if m.read_only() {
        return Err(Error::ReadOnly);
    }
    Ok(m)
}

/// A QL row: the whole name (36), the type (`DAT`, `EXE`, `REL`, `DIR`, the
/// number of any other, `?` a damaged entry), columns `[data space of an
/// executable, length, ""]`.
fn qdos_entry(e: &QdosEntry) -> Entry {
    let ext = match (e.odd, e.typ) {
        (true, _) => "?".to_string(),
        (_, 0) => "DAT".to_string(),
        (_, 1) => "EXE".to_string(),
        (_, 2) => "REL".to_string(),
        (_, qdos::TYPE_DIR) => "DIR".to_string(),
        (_, t) => t.to_string(),
    };
    let space = if e.typ == 1 && !e.odd { num(e.data_space) } else { String::new() };
    Entry {
        name: qdos::name_text(&e.name),
        ext,
        start: None,
        length: e.length,
        sectors: None,
        deleted: false,
        cols: [space, num(e.length), String::new()],
        // A level-2 directory: on a floppy or cartridge listed with the files, never
        // opened or copied; on a QLWA hard disk a folder.
        is_dir: e.typ == qdos::TYPE_DIR && !e.odd,
    }
}

/// `q`, unless it is a read-only disk (a level-2 directory on it).
fn qdos_rw(q: &mut QlMedium) -> Result<&mut QlMedium> {
    if q.read_only() {
        return Err(Error::ReadOnly);
    }
    Ok(q)
}

/// A NEX row: its name (`bank 5`), no type, columns `[offset, length,
/// "short" when the file ends inside it]`.
fn nex_entry(p: &nex::Part) -> Entry {
    Entry {
        name: p.kind.name(),
        ext: String::new(),
        start: None,
        length: p.len as u32,
        sectors: None,
        deleted: false,
        cols: [num(p.offset as u32), num(p.len as u32), if p.is_short() { "short".into() } else { String::new() }],
        is_dir: false,
    }
}

/// A cartridge row: name, offset in the file, length, address and ROM/RAM.
fn cart_entry(r: &cart::Row) -> Entry {
    let kind = if r.kind.is_rom() { "ROM" } else { "RAM" };
    Entry {
        name: r.kind.name(),
        ext: String::new(),
        start: None,
        length: r.len as u32,
        sectors: None,
        deleted: false,
        cols: [num(r.offset as u32), num(r.len as u32), format!("#{:04X} {kind}", r.kind.addr())],
        is_dir: false,
    }
}

/// An SPG row: its name (`block 3`), no type, columns `[page, address,
/// packing]` (`MLZ!` when it does not unpack); the length is of its data.
fn spg_entry(r: &spg::Row) -> Entry {
    Entry {
        name: r.kind.name(),
        ext: String::new(),
        start: None,
        length: r.len_of_data() as u32,
        sectors: None,
        deleted: false,
        cols: [
            r.page.map(|p| format!("{p:02X}")).unwrap_or_default(),
            r.addr.map(|a| format!("#{a:04X}")).unwrap_or_default(),
            r.pack_label(),
        ],
        is_dir: false,
    }
}

/// A snapshot row: its name (`page 5 (#4000)`), no type, columns `[address, length]`.
fn snap_entry(r: &snap::Row) -> Entry {
    Entry {
        name: r.name.clone(),
        ext: String::new(),
        start: None,
        length: r.len as u32,
        sectors: None,
        deleted: false,
        cols: [r.addr.map(|a| format!("#{a:04X}")).unwrap_or_default(), num(r.len as u32), String::new()],
        is_dir: false,
    }
}

/// A ZX80/ZX81 program row: its name (`program`), columns `[address, length]`.
fn prog_entry(r: &zxprog::Row) -> Entry {
    Entry {
        name: r.name.clone(),
        ext: String::new(),
        start: None,
        length: r.len as u32,
        sectors: None,
        deleted: false,
        cols: [format!("#{:04X}", r.addr), num(r.len as u32), String::new()],
        is_dir: false,
    }
}

/// An Opus Discovery row: the tape type letter (`P`, `N`, `C`, `B`, `?` when the
/// header is damaged), columns like a tape `[start or "", length, autostart line or ""]`.
fn opus_entry(e: &OpusEntry) -> Entry {
    let (start, line) = match (e.letter(), e.param1) {
        ('P', l) => (String::new(), if l <= 9999 { l.to_string() } else { String::new() }),
        ('B', a) => (num(a.into()), String::new()),
        _ => (String::new(), String::new()),
    };
    Entry {
        name: e.display_name(),
        ext: e.letter().to_string(),
        start: None,
        length: e.size(),
        sectors: None,
        deleted: false,
        cols: [start, num(e.size()), line],
        is_dir: false,
    }
}

/// A KDI row: like an Opus Discovery one (type letter, columns `[start or "", length,
/// autostart line or ""]`).
fn kdi_entry(e: &KdiEntry) -> Entry {
    let (start, line) = match (e.letter(), e.param1) {
        ('P', l) => (String::new(), if l <= 9999 { l.to_string() } else { String::new() }),
        ('B', a) => (num(a.into()), String::new()),
        _ => (String::new(), String::new()),
    };
    Entry {
        name: e.display_name(),
        ext: if e.ok { e.letter() } else { '?' }.to_string(),
        start: None,
        length: e.length.into(),
        sectors: None,
        deleted: false,
        cols: [start, num(e.length.into()), line],
        is_dir: false,
    }
}

/// An IS-DOS row: `NAME.EXT` (a folder: its name), `C` for a code file with a
/// load address, columns `[load address or "", length, attributes in hex]`.
fn isdos_entry(e: &IsdosEntry) -> Entry {
    if e.is_dir {
        return Entry {
            name: e.display_name(),
            ext: String::new(),
            start: None,
            length: 0,
            sectors: None,
            deleted: e.deleted,
            cols: [String::new(), String::new(), e.date_text()],
            is_dir: true,
        };
    }
    Entry {
        name: e.display_name(),
        ext: if e.load != 0 { "C" } else { " " }.to_string(),
        start: None,
        length: e.size,
        sectors: None,
        deleted: e.deleted,
        // Start, length, date (the attributes are not all known: not shown).
        cols: [if e.load != 0 { e.load.to_string() } else { String::new() }, num(e.size), e.date_text()],
        is_dir: false,
    }
}

/// An IDEDOS partition row: a +3DOS partition is a folder, any other a plain row with its type.
fn partition_entry(p: &Partition) -> Entry {
    Entry {
        name: p.name.clone(),
        ext: if p.is_folder() { String::new() } else { "-".to_string() },
        start: None,
        length: p.len.min(u64::from(u32::MAX)) as u32,
        sectors: None,
        deleted: false,
        cols: [p.type_name().to_string(), num((p.len / 1024).min(u64::from(u32::MAX)) as u32), String::new()],
        is_dir: p.is_folder(),
    }
}

/// A file that starts with the HDF signature.
fn is_hdf_file(path: &Path) -> bool {
    let mut sig = [0u8; 7];
    File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut sig)).is_ok() && HdfHeader::is_hdf(&sig)
}

/// An HDF with a +3e IDEDOS table; anything else in it is refused with what the header says.
fn open_hdf_bytes(bytes: Vec<u8>) -> Result<Image> {
    let len = bytes.len() as u64;
    let head = HdfHeader::parse(&bytes, len)?;
    Idedos::from_bytes(bytes).map(Image::Hdf).map_err(|e| hdf_refusal(&head, len, e))
}

fn open_hdf_file(path: &Path) -> Result<Image> {
    let len = std::fs::metadata(path)?.len();
    let mut head = [0u8; crate::hdf::HEADER_LEN];
    File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))?;
    let head = HdfHeader::parse(&head, len)?;
    Idedos::open_file(path).map(Image::Hdf).map_err(|e| hdf_refusal(&head, len, e))
}

fn hdf_refusal(head: &HdfHeader, len: u64, e: Error) -> Error {
    match e {
        Error::Format(m) if m.contains("no PLUSIDEDOS") => Error::Format(format!(
            "{}: no +3e IDEDOS partition table, and no FAT volume zxsn can open (an HDF with a FAT volume is opened as a disk)",
            head.summary(len)
        )),
        e => e,
    }
}

fn no_row() -> Error {
    Error::Format("no such row".into())
}

fn ql_only() -> Error {
    Error::Format("QL file: not for this image".into())
}

/// The QL name of a Spectrum file whose PC name is `pc`: `!` dropped, `.$`
/// and other dots as `_` (QL's extension separator): `game.$c!` → `game_c`.
fn ql_name_of(pc: &str) -> Vec<u8> {
    pc.trim_end_matches('!')
        .replace(".$", "_")
        .replace('.', "_")
        .chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() { c as u8 } else { b'_' })
        .collect()
}

/// True if `bytes` hold a TR-DOS system sector at 0x800 (sector 9 of track 0).
fn has_trdos_sector9(bytes: &[u8]) -> bool {
    bytes.get(0x800..0x900).and_then(|s| <&[u8; 256]>::try_from(s).ok()).is_some_and(crate::trdos::is_trdos)
}

/// gzip's magic and deflate method (`1f 8b 08`).
fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1F, 0x8B, 0x08])
}

/// The data of a gzip file (all members), at most [`MAX_IMAGE_BYTES`].
fn gunzip(bytes: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::MultiGzDecoder::new(bytes)
        .take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::Format(format!("gzip: {e}")))?;
    if out.len() as u64 > MAX_IMAGE_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(out)
}

/// The unpacked data of `bytes` when [`Image::from_bytes`] opens them unpacked:
/// `None` when they are not gzip, only look like it (a broken stream) or hold
/// gzip again; more than [`MAX_IMAGE_BYTES`] unpacked is `TooLarge`.
fn unpack_gzip(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    if !is_gzip(bytes) {
        return Ok(None);
    }
    match gunzip(bytes) {
        Err(Error::TooLarge) => Err(Error::TooLarge),
        Ok(inner) if !is_gzip(&inner) => Ok(Some(inner)),
        _ => Ok(None),
    }
}

/// `data` as one gzip member (default level), as SimCoupé reads it.
fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data)?;
    Ok(e.finish()?)
}

/// Whether `source` (an image's bytes as stored) is a gzip [`Image::from_bytes`]
/// unpacks; a source that cannot be read is not (writing it reports the error).
fn was_gzip(source: Result<Vec<u8>>) -> bool {
    source.and_then(|b| unpack_gzip(&b)).is_ok_and(|inner| inner.is_some())
}

/// Whether the image file at `path` is a gzip [`Image::open`] unpacks (a missing
/// or unreadable file is not; writing it reports the error).
fn file_is_gzip(path: &Path) -> Result<bool> {
    use std::io::Read;
    let mut head = Vec::new();
    match File::open(path) {
        Ok(f) => f.take(3).read_to_end(&mut head)?,
        Err(_) => return Ok(false),
    };
    if !is_gzip(&head) {
        return Ok(false);
    }
    Ok(unpack_gzip(&std::fs::read(path)?)?.is_some())
}

/// A DSK container: a SAM-layout disk (10 × 512 sectors, two sides) as MGT
/// when its directory reads cleanly or +3DOS cannot read it, else +3DOS.
fn dsk_image(d: DskImage) -> Result<Image> {
    if Kdi::is_kdi(&d) {
        return Kdi::from_dsk(d).map(Image::Kdi);
    }
    if mgt::sam::is_sam_dsk(&d) {
        let m = Mgt::from_dsk(&d)?;
        if m.entries().iter().all(|e| !e.odd) {
            return Ok(Image::Mgt(m));
        }
        // +3DOS only as it reads strictly (no relaxed rule).
        return Ok(Plus3Fs::open(d).ok().filter(|fs| !fs.relaxed).map_or(Image::Mgt(m), Image::Dsk));
    }
    Plus3Fs::open(d).map(Image::Dsk)
}

/// An FDI: a TR-DOS disk, else an IS-DOS one (five sectors of 1024 bytes, boot
/// sector `18 5E`), read only. An IS-DOS disk that does not read says so.
fn open_fdi(bytes: &[u8]) -> Result<Image> {
    let err = match FdiDisk::from_bytes(bytes.to_vec()).and_then(TrDos::open_relaxed) {
        Ok(t) => return Ok(Image::Fdi(t)),
        Err(e) => e,
    };
    let Ok(raw) = FdiDisk::from_bytes_raw(bytes.to_vec()) else { return Err(err) };
    if raw.read_1k(0, 0).map_or(true, |b| b[..2] != [0x18, 0x5E]) {
        return Err(err);
    }
    Isdos::open(raw).map(Image::Isdos)
}

/// A UDI or TD0 disk from its tracks: TR-DOS, read only, else IS-DOS (its blocks
/// in order, see [`crate::disk::sec::isdos_raw`]).
fn open_sec(kind: &'static str, tracks: Result<(Vec<Vec<Sec>>, bool)>) -> Result<Image> {
    let (tracks, crc_ok) = tracks?;
    if let Some(raw) = isdos_raw(&tracks) {
        return Isdos::open_raw(raw).map(|mut d| {
            d.set_container(kind, crc_ok);
            Image::Isdos(d)
        });
    }
    SecDisk::new(kind, tracks)
        .map(|mut d| {
            d.set_crc_ok(crc_ok);
            d
        })
        .and_then(TrDos::open_relaxed)
        .map(Image::Sec)
}

/// Runs `$body` on the TR-DOS layer of TRD/FDI/FDD images, `$other` otherwise.
macro_rules! dos {
    ($self:expr, $t:ident => $body:expr, $other:expr) => {
        match $self {
            Image::Trd($t) => $body,
            Image::Fdi($t) => $body,
            Image::Fdd($t) => $body,
            Image::Sec($t) => $body,
            _ => $other,
        }
    };
}

impl Image {
    /// Files larger than [`MAX_IMAGE_BYTES`] are refused with `TooLarge` without being
    /// read, except a BS-DOS hard disk (extension `mbh`, or whole 2 MiB slots with a
    /// disk in the first), which is opened slot by slot ([`BsdosView::open_file`]),
    /// a QLWA hard disk (`QLWA` first), read where it lies ([`QlWin::open_file`]), and a
    /// WAV recording up to [`wav::MAX_WAV`].
    pub fn open(path: &Path) -> Result<Image> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if std::fs::metadata(path)?.len() > MAX_IMAGE_BYTES {
            if ext.eq_ignore_ascii_case("mbh") || BsdosView::probe_file(path) {
                return BsdosView::open_file(path).map(Image::Bsdos);
            }
            if qdos::win::probe_file(path) {
                return QlWin::open_file(path).map(|w| Image::Qdos(QlMedium::Win(w)));
            }
            if is_hdf_file(path) {
                return open_hdf_file(path);
            }
            // Sound is large: a tape in it is not.
            if std::fs::metadata(path)?.len() <= wav::MAX_WAV && ext.eq_ignore_ascii_case("wav") {
                return wav::parse(&std::fs::read(path)?).map(Image::Tzx);
            }
            return Err(Error::TooLarge);
        }
        let bytes = std::fs::read(path)?;
        Image::from_bytes(bytes, ext)
    }

    /// A gzip file is unpacked first (more than `MAX_IMAGE_BYTES`: `TooLarge`) and
    /// its bytes detected ([`to_bytes`](Self::to_bytes) gives them unpacked, a commit
    /// over a gzip packs them again). Detection order: a QLWA hard disk (`QLWA`,
    /// any name and size; its bytes are kept, not copied), NEX (`Next`
    /// and a version or extension `nex`, see [`nex::is_nex`]), SPG (`SpectrumProg`
    /// at 0x20, see [`spg::is_spg`]), a cartridge (see
    /// [`cart::is_cart`]: `.rom` of 16384 bytes, `.dck` of whole blocks), a QL disk
    /// (`QL5A`/`QL5B` and its size, any name) or Microdrive cartridge (174930
    /// bytes with a sector preamble, or extension `mdv`), SCL, FDI, FDD, SAD (SAM),
    /// DSK/EDSK (SAM layout as MGT, see `mgt::sam::is_sam_dsk`, else +3DOS), MDOS (`SDOS` in the
    /// boot sector with a matching size, or extension `d80`/`d40`), BS-DOS (a
    /// sane boot sector with a matching size or whole 2 MiB slots, or extension
    /// `mbd`/`mbh`), MGT by extension `mgt` (also `dsk`/`sad` of 819200 bytes
    /// without a TR-DOS sector 9), TZX, CSW, WAV with tape blocks in it, TAP (only for extension `tap`), a ZX Microdrive
    /// cartridge (see [`mdr::is_mdr`], or extension `mdr`),
    /// MGT by content (819200 bytes, a sane directory, no TR-DOS sector 9), TRD.
    /// A signature that fails to parse falls
    /// through to the TRD check (a TRD may start with a file named `FDI...`);
    /// the signature error is returned only if TRD fails too.
    pub fn from_bytes(bytes: Vec<u8>, ext_hint: &str) -> Result<Image> {
        // gzip (SAM disks on zxart, SimCoupé): the unpacked bytes (commits pack them
        // again); a file that only looks like gzip (or holds gzip again) goes on as it is.
        if let Some(inner) = unpack_gzip(&bytes)? {
            return Image::from_bytes(inner, ext_hint);
        }
        // A QLWA hard disk keeps the bytes it was read from (a large image is not copied).
        let win_err = match qdos::win::is_win(&bytes).then(|| QlWin::layout(&bytes)) {
            Some(Ok(l)) => return Ok(Image::Qdos(QlMedium::Win(QlWin::with_bytes(l, bytes)))),
            Some(Err(e)) => Some(e),
            None => None,
        };
        let sam_ext = ["dsk", "sad"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e));
        let first: Option<Result<Image>> = if let Some(e) = win_err {
            Some(Err(e))
        } else if HdfHeader::is_hdf(&bytes) {
            Some(open_hdf_bytes(bytes.clone()))
        } else if nex::is_nex(&bytes, ext_hint) {
            Some(Nex::parse(bytes.clone()).map(Image::Nex))
        } else if spg::is_spg(&bytes) {
            Some(Spg::parse(bytes.clone()).map(Image::Spg))
        } else if zxprog::is_prog(&bytes, ext_hint) {
            Some(Prog::parse(bytes.clone(), ext_hint).map(Image::Prog))
        } else if snap::is_snap(&bytes, ext_hint) {
            Some(Snap::parse(bytes.clone(), ext_hint).map(Image::Snap))
        } else if cart::is_cart(&bytes, ext_hint) {
            Some(Cart::parse(bytes.clone(), ext_hint).map(Image::Cart))
        } else if ["opd", "opu"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) {
            Some(Opus::parse(bytes.clone()).map(Image::Opus))
        } else if Isdos::is_raw(&bytes) {
            // An IS-DOS disk or partition saved block after block (`sv_image.com`).
            Some(Isdos::open_raw(bytes.clone()).map(Image::Isdos))
        } else if QlMedium::detect(&bytes) || ext_hint.eq_ignore_ascii_case("mdv") {
            Some(QlMedium::parse(&bytes).map(Image::Qdos))
        } else if bytes.starts_with(b"SINCLAIR") {
            // A flawed SCL over a TR-DOS disk (its first file named SINCLAIR) is that disk.
            let scl = Scl::parse(&bytes).and_then(|s| match s.flaw {
                Some(why) if has_trdos_sector9(&bytes) => Err(Error::Format(format!("SCL {why}"))),
                _ => Ok(s),
            });
            Some(scl.map(Image::Scl))
        } else if bytes.starts_with(b"FDI") {
            Some(open_fdi(&bytes))
        } else if crate::disk::udi::is_udi(&bytes) {
            Some(open_sec("UDI", crate::disk::udi::tracks(&bytes).map(|t| (t, crate::disk::udi::crc_ok(&bytes)))))
        } else if crate::disk::td0::is_td0(&bytes, ext_hint) {
            Some(open_sec("TD0", crate::disk::td0::tracks_checked(&bytes)))
        } else if bytes.starts_with(b"SPM DISK") {
            Some(FddDisk::from_bytes(bytes.clone()).and_then(TrDos::open).map(Image::Fdd))
        } else if mgt::sam::is_sad(&bytes) {
            Some(Mgt::from_sad(&bytes).map(Image::Mgt))
        } else if DskImage::has_signature(&bytes) {
            Some(DskImage::from_bytes(&bytes).and_then(dsk_image))
        } else if mdos::is_mdos(&bytes) || ["d80", "d40"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) {
            Some(Mdos::parse(&bytes).map(Image::Mdos))
        } else if bsdos::is_bsdos(&bytes) || ["mbd", "mbh"].iter().any(|e| ext_hint.eq_ignore_ascii_case(e)) {
            Some(Bsdos::parse(&bytes).map(|fs| Image::Bsdos(BsdosView::new(fs))))
        } else if ext_hint.eq_ignore_ascii_case("mgt") || (sam_ext && bytes.len() == mgt::IMAGE_LEN && !has_trdos_sector9(&bytes)) {
            Some(Mgt::parse(&bytes).map(Image::Mgt))
        } else if bytes.starts_with(TZX_SIGNATURE) {
            Some(Tzx::parse(&bytes).map(Image::Tzx))
        } else if csw::is_csw(&bytes) {
            Some(csw::parse(&bytes).map(Image::Tzx))
        } else if wav::is_wav(&bytes) {
            Some(wav::parse(&bytes).map(Image::Tzx))
        } else if bytes.starts_with(PZX_SIGNATURE) {
            Some(Pzx::parse(&bytes).map(Image::Pzx))
        } else if ext_hint.eq_ignore_ascii_case("tap") {
            Some(Tap::parse(&bytes).map(Image::Tap))
        } else if mdr::is_mdr(&bytes) || ext_hint.eq_ignore_ascii_case("mdr") {
            Some(Mdr::parse(&bytes).map(Image::Mdr))
        } else if mgt::is_mgt(&bytes) && !has_trdos_sector9(&bytes) {
            Some(Mgt::parse(&bytes).map(Image::Mgt))
        } else {
            None
        };
        if let Some(Ok(img)) = first {
            return Ok(img);
        }
        let zip = bytes.starts_with(b"PK\x03\x04");
        // A boot catalogue with the TR-DOS mark but invalid disk information
        // (a loader's own format behind it) opens read-only, as FDI does.
        let trd = TrdDisk::from_bytes(bytes)
            .and_then(|d| {
                TrDos::open(d.clone()).or_else(|e| {
                    let mut d = d;
                    d.read_only = true;
                    TrDos::open_relaxed(d).map_err(|_| e)
                })
            })
            .map(Image::Trd);
        match (trd, first) {
            (Ok(img), _) => Ok(img),
            (Err(_), Some(Err(e))) => Err(e),
            (Err(_), None) if zip => Err(Error::Format("a ZIP archive, not a disk image".into())),
            (Err(e), _) => Err(e),
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        match self {
            Image::Trd(t) => dos_entries(t),
            Image::Fdi(t) => dos_entries(t),
            Image::Fdd(t) => dos_entries(t),
            Image::Sec(t) => dos_entries(t),
            Image::Scl(s) => {
                s.entries.iter().map(|e| entry(&e.name, e.typ, e.start, e.length, e.sectors, false)).collect()
            }
            Image::Tap(t) => t.entries().into_iter().map(tape_entry).collect(),
            Image::Tzx(t) => t.entries().into_iter().map(tape_entry).collect(),
            Image::Pzx(t) => t.entries().into_iter().map(tape_entry).collect(),
            Image::Dsk(fs) => fs.files.iter().map(plus3_entry).collect(),
            Image::Mdos(m) => m.entries().iter().map(mdos_entry).collect(),
            Image::Mdr(m) => m.entries().iter().map(mdr_entry).collect(),
            // A folder that cannot be listed is refused when it is entered.
            Image::Bsdos(v) => {
                let top = v.folder().is_none();
                v.rows().unwrap_or_default().iter().map(|e| bsdos_entry(e, top)).collect()
            }
            Image::Mgt(m) => m.entries().iter().map(mgt_entry).collect(),
            Image::Qdos(q) => q.entries().iter().map(qdos_entry).collect(),
            Image::Nex(n) => n.parts.iter().map(nex_entry).collect(),
            Image::Cart(c) => c.rows.iter().map(cart_entry).collect(),
            Image::Spg(s) => s.rows.iter().map(spg_entry).collect(),
            Image::Snap(s) => s.rows.iter().map(snap_entry).collect(),
            Image::Prog(p) => p.rows.iter().map(prog_entry).collect(),
            Image::Isdos(d) => d.rows().iter().map(isdos_entry).collect(),
            Image::Hdf(h) if h.in_partition() => h.files().into_iter().map(plus3_entry).collect(),
            Image::Hdf(h) => h.top_rows().into_iter().map(partition_entry).collect(),
            Image::Opus(o) => o.entries().iter().map(opus_entry).collect(),
            Image::Kdi(k) => k.entries().iter().map(kdi_entry).collect(),
        }
    }

    /// The folder a BS-DOS or QLWA panel is in (`None` elsewhere, at the top of a
    /// BS-DOS hard disk and in the root of a QLWA disk; a QLWA folder is its first
    /// group as `dir`, `disk` 0).
    pub fn folder(&self) -> Folder {
        match self {
            Image::Bsdos(v) => v.folder(),
            Image::Isdos(d) => d.folder(),
            Image::Hdf(h) => h.folder(),
            Image::Qdos(QlMedium::Win(w)) => w.folder(),
            _ => None,
        }
    }

    /// Goes to folder `f` of a BS-DOS or QLWA image (an error leaves it where it
    /// was); other images have only `None`.
    pub fn set_folder(&mut self, f: Folder) -> Result<()> {
        match (self, f) {
            (Image::Bsdos(v), f) => v.set_folder(f),
            (Image::Isdos(d), f) => d.set_folder(f),
            (Image::Hdf(h), f) => h.set_folder(f),
            (Image::Qdos(QlMedium::Win(w)), f) => w.set_folder(f),
            (_, None) => Ok(()),
            _ => Err(unsupported()),
        }
    }

    /// The folder row `idx` opens (BS-DOS, QLWA), `None` for a file.
    pub fn sub_folder(&self, idx: usize) -> Option<bsdos::Loc> {
        match self {
            Image::Bsdos(v) => v.sub_folder(idx),
            Image::Isdos(d) => d.sub_folder(idx),
            Image::Hdf(h) => h.sub_folder(idx),
            Image::Qdos(QlMedium::Win(w)) => w.sub_folder(idx),
            _ => None,
        }
    }

    /// Enter on row `idx`: true when it was a folder, now shown.
    pub fn enter_dir(&mut self, idx: usize) -> Result<bool> {
        match self {
            Image::Bsdos(v) => v.enter(idx),
            Image::Isdos(d) => d.enter(idx),
            Image::Hdf(h) => h.enter(idx),
            Image::Qdos(QlMedium::Win(w)) => w.enter(idx),
            _ => Ok(false),
        }
    }

    /// One folder up inside the image: `Ok(None)` when there is none (the
    /// panel leaves the image), else the name of the row of the folder it came
    /// from (empty if it is not listed).
    pub fn dir_up(&mut self) -> Result<Option<String>> {
        let up = match self {
            Image::Bsdos(v) => v.up_folder(),
            Image::Isdos(d) => d.up_folder(),
            Image::Hdf(h) => h.up_folder(),
            Image::Qdos(QlMedium::Win(w)) => w.up_folder(),
            _ => None,
        };
        let Some(up) = up else { return Ok(None) };
        let came = self.folder();
        self.set_folder(up)?;
        let rows = self.entries();
        let row = (0..rows.len()).find(|&i| self.sub_folder(i) == came);
        Ok(Some(row.and_then(|i| rows.get(i).map(|e| e.name.clone())).unwrap_or_default()))
    }

    /// The folder path inside the image for the panel title (`"disk 2/GAMES/"`),
    /// `""` at the top and for images without folders.
    pub fn dir_path(&self) -> String {
        match self {
            Image::Bsdos(v) => v.path_text(),
            Image::Isdos(d) => d.path_text(),
            Image::Hdf(h) => h.path_text(),
            Image::Qdos(QlMedium::Win(w)) => w.path_text(),
            _ => String::new(),
        }
    }

    /// F7 in a BS-DOS folder: a new folder `name` (26 characters) there; in a
    /// QLWA directory a level-2 directory (36 characters with the path).
    pub fn mkdir(&mut self, name: &[u8]) -> Result<bsdos::Loc> {
        match self {
            Image::Bsdos(v) => v.mkdir(name),
            Image::Qdos(q @ QlMedium::Win(_)) => q.mkdir(name),
            _ => Err(unsupported()),
        }
    }

    /// How a folder named `name` (as typed) is listed here: BS-DOS cuts and
    /// pads it to 26 characters, a QLWA disk keeps a QL name (36 bytes at
    /// most, non-ASCII as `_`). For finding a folder a copy made or merges into.
    pub fn folder_name_shown(&self, name: &str) -> String {
        match self {
            Image::Qdos(QlMedium::Win(_)) => {
                let b: Vec<u8> = name.chars().map(|c| if c.is_ascii() { c as u8 } else { b'_' }).collect();
                qdos::name_text(&qdos::sanitize_name(&b))
            }
            _ => bsdos::view::shown(&bsdos::sanitize_dir_name(name.as_bytes())),
        }
    }

    /// Entry `idx` as a TR-DOS file; a +3 file goes through
    /// [`Plus3File::to_zx`], a TZX block must be a standard one.
    pub fn load(&self, idx: usize, cfg: &CopyCfg) -> Result<ZxFile> {
        match self {
            Image::Trd(t) => t.load(idx),
            Image::Fdi(t) => t.load(idx),
            Image::Fdd(t) => t.load(idx),
            Image::Sec(t) => t.load(idx),
            Image::Scl(s) => s.load(idx),
            Image::Tap(t) => t.load(idx, cfg.hobeta_start_addr),
            Image::Tzx(t) => t.load(idx, cfg.hobeta_start_addr),
            Image::Pzx(t) => t.load(idx, cfg.hobeta_start_addr),
            Image::Dsk(fs) => fs.load(idx)?.to_zx(cfg.hobeta_start_addr),
            Image::Mdos(m) => m.load(idx)?.to_zx(),
            Image::Mdr(m) => m.load_zx(idx),
            Image::Bsdos(v) => v.load(idx)?.to_zx(cfg.hobeta_start_addr),
            Image::Mgt(m) => m.load(idx)?.to_zx(),
            Image::Qdos(_) => Err(ql_only()),
            Image::Nex(n) => n.part(idx).ok_or_else(no_row)?.to_zx(cfg.hobeta_start_addr),
            Image::Cart(c) => c.part(idx).ok_or_else(no_row)?.to_zx(),
            Image::Spg(s) => s.part(idx).ok_or_else(no_row)?.to_zx(cfg.hobeta_start_addr),
            Image::Snap(s) => s.part(idx).ok_or_else(no_row)?.to_zx(cfg.hobeta_start_addr),
            Image::Prog(p) => p.part(idx).ok_or_else(no_row)?.to_zx(),
            Image::Isdos(d) => d.load(idx)?.to_zx(),
            Image::Hdf(h) => h.load(idx)?.to_zx(cfg.hobeta_start_addr),
            Image::Opus(o) => o.load(idx)?.to_zx(),
            Image::Kdi(k) => k.load(idx)?.to_zx(),
        }
    }

    /// Saves a TR-DOS file; DSK takes it through [`Plus3File::from_zx`],
    /// MDOS through [`MdosFile::from_zx`].
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        match self {
            Image::Trd(t) => t.save(f),
            Image::Fdi(t) => t.save(f),
            Image::Fdd(t) => t.save(f),
            Image::Scl(s) => s.save(f),
            Image::Tap(t) => t.save(f),
            Image::Tzx(t) => t.save(f),
            Image::Pzx(t) => t.save(f),
            Image::Dsk(fs) => fs.save(&Plus3File::from_zx(f)),
            Image::Mdos(m) => m.save(&MdosFile::from_zx(f)),
            Image::Mdr(m) => m.save(&MdrFile::from_zx(f)),
            Image::Bsdos(v) => v.save(&BsdosFile::from_zx(f)),
            Image::Mgt(m) => mgt_rw(m)?.save(&MgtFile::from_zx(f)),
            Image::Opus(o) => o.save(&OpusFile::from_zx(f)),
            Image::Kdi(k) => k.save(&OpusFile::from_zx(f)),
            Image::Qdos(_) => Err(not_native()),
            Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_) => Err(Error::ReadOnly),
        }
    }

    /// Why a copy leaves row `idx` out and goes on with the rest, `None` if it
    /// loads: a QL level-2 directory of a floppy or cartridge (`"folder"`; a QLWA
    /// directory is a folder and goes its own way, unless the tree stopped short of it:
    /// `"not indexed"`) or damaged entry (`"damaged"`).
    pub fn copy_skip(&self, idx: usize) -> Option<&'static str> {
        if let Image::Mdr(m) = self {
            return m.entries().get(idx).and_then(|e| e.damage.as_ref()).map(|_| "damaged");
        }
        let Image::Qdos(q) = self else { return None };
        if let Some(w) = q.win() {
            return w.copy_skip(idx);
        }
        let e = q.entries().into_iter().nth(idx)?;
        if e.odd {
            Some("damaged")
        } else if e.typ == qdos::TYPE_DIR {
            Some("folder")
        } else {
            None
        }
    }

    /// Entry `idx` in the source's own form: DSK → `Plus3`, MDOS → `Mdos`, a TZX standard
    /// speed block → `Zx` (`Raw` when too large for a TR-DOS file, so it
    /// still copies TZX → TZX), any other TZX block → `Raw`, the rest → `Zx`.
    pub fn load_transfer(&self, idx: usize, cfg: &CopyCfg) -> Result<Transfer> {
        match self {
            Image::Dsk(fs) => Ok(Transfer::Plus3(fs.load(idx)?)),
            Image::Mdos(m) => Ok(Transfer::Mdos(m.load(idx)?)),
            Image::Bsdos(v) => Ok(Transfer::Bsdos(v.load(idx)?)),
            Image::Mgt(m) => Ok(Transfer::Mgt(m.load(idx)?)),
            Image::Qdos(q) => Ok(Transfer::Qdos(q.load(idx)?)),
            Image::Nex(n) => Ok(Transfer::Nex(n.part(idx).ok_or_else(no_row)?)),
            Image::Cart(c) => Ok(Transfer::Cart(c.part(idx).ok_or_else(no_row)?)),
            Image::Spg(s) => Ok(Transfer::Spg(s.part(idx).ok_or_else(no_row)?)),
            Image::Snap(s) => Ok(Transfer::Snap(s.part(idx).ok_or_else(no_row)?)),
            Image::Prog(p) => Ok(Transfer::Prog(p.part(idx).ok_or_else(no_row)?)),
            Image::Isdos(d) => Ok(Transfer::Isdos(d.load(idx)?)),
            Image::Hdf(h) => Ok(Transfer::Plus3(h.load(idx)?)),
            Image::Opus(o) => Ok(Transfer::Opus(o.load(idx)?)),
            Image::Kdi(k) => Ok(Transfer::Opus(k.load(idx)?)),
            Image::Tzx(t) => {
                let b = t.blocks.get(idx).ok_or_else(|| Error::Format("no such block".into()))?;
                if !t.is_file_block(idx) {
                    return Ok(Transfer::Raw(b.clone()));
                }
                match t.load(idx, cfg.hobeta_start_addr) {
                    Ok(f) => Ok(Transfer::Zx(f)),
                    Err(Error::TooLarge) => Ok(Transfer::Raw(b.clone())),
                    Err(e) => Err(e),
                }
            }
            Image::Pzx(t) => {
                if !t.is_standard(idx) {
                    return Ok(Transfer::PzxRaw(t.group(idx)?));
                }
                match t.load(idx, cfg.hobeta_start_addr) {
                    Ok(f) => Ok(Transfer::Zx(f)),
                    Err(Error::TooLarge) => Ok(Transfer::PzxRaw(t.group(idx)?)),
                    Err(e) => Err(e),
                }
            }
            _ => Ok(Transfer::Zx(self.load(idx, cfg)?)),
        }
    }

    /// Entry `idx` loaded for copying into `target`: TZX → TZX carries every
    /// block, standard ones too, as `Raw` byte for byte (flow-control blocks
    /// are still skipped by [`Image::accept`]); otherwise [`Image::load_transfer`].
    pub fn load_transfer_to(&self, idx: usize, target: &Image, cfg: &CopyCfg) -> Result<Transfer> {
        match (self, target) {
            (Image::Tzx(t), Image::Tzx(_)) => {
                let b = t.blocks.get(idx).ok_or_else(|| Error::Format("no such block".into()))?;
                Ok(Transfer::Raw(b.clone()))
            }
            (Image::Pzx(t), Image::Pzx(_)) => Ok(Transfer::PzxRaw(t.group(idx)?)),
            _ => self.load_transfer(idx, cfg),
        }
    }

    /// Converts `t` into this image's own form: DSK takes `Plus3` (`Zx` via
    /// [`Plus3File::from_zx`]); TR-DOS, SCL and TAP take `Zx` (`Plus3` via
    /// [`Plus3File::to_zx`], which may be `TooLarge`); TZX takes `Zx` and
    /// `Raw`; MDOS takes `Mdos` (`Zx` via [`MdosFile::from_zx`], `Plus3`
    /// through a ZX file); an `Mdos` file goes elsewhere via
    /// [`MdosFile::to_zx`] (`TooLarge` past 65280 bytes). `Ok(None)` means
    /// "skip": a `Raw` block outside TZX, or any flow-control block (its
    /// offsets would not survive the move). BS-DOS takes `Bsdos` (`Zx`,
    /// `Mdos`, `Plus3` straight through [`BsdosFile`]'s conversions, which keep
    /// files of any length); a `Bsdos` file goes to MDOS and DSK whole, elsewhere
    /// via [`BsdosFile::to_zx`] (`TooLarge` past 65280 bytes). MGT takes `Mgt`
    /// as it is and the others through [`MgtFile`]'s conversions; an `Mgt` file
    /// goes elsewhere through them too, except snapshots and the other types
    /// without a tape form, which are skipped (`Ok(None)`). A QL disk takes
    /// `Qdos` as it is and any other file as data (type 0): the bytes `Alt+F5`
    /// writes to the PC, named as there with `.` → `_` (`game.$c!` → `game_c`);
    /// a `Qdos` file goes into no other image (`Ok(None)`).
    /// A NEX file takes nothing (`ReadOnly`); a NEX row goes elsewhere as a
    /// CODE file ([`crate::nex::NexPart::to_zx`]: bank 5 at 16384, bank 2 at
    /// 32768, other banks at 49152, the ULA screen at 16384, the rest at
    /// `hobeta_start_addr`; `TooLarge` past 65280 bytes), into a QL disk as data.
    /// A cartridge takes nothing either; its rows go elsewhere as CODE files
    /// at their address ([`crate::cart::CartPart::to_zx`]), into a QL disk as data.
    /// A TS-Config `.spg` takes nothing either; its rows go elsewhere as CODE
    /// files at their address ([`crate::spg::SpgPart::to_zx`], unpacked), into a QL disk as data.
    pub fn accept(&self, t: Transfer, cfg: &CopyCfg) -> Result<Option<Transfer>> {
        let h = cfg.hobeta_start_addr;
        Ok(Some(match (self, t) {
            (Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_), _) => return Err(Error::ReadOnly),
            (Image::Qdos(_), q @ Transfer::Qdos(_)) => q,
            (_, Transfer::Qdos(_)) => return Ok(None),
            (Image::Qdos(_), t) => match crate::copy::export_bytes(&t, true, cfg)? {
                Some((name, data)) => Transfer::Qdos(QdosFile::data(&ql_name_of(&name), data)),
                None => return Ok(None),
            },
            // A NEX row: a CODE file (see `NexPart::to_zx`), then as any.
            (_, Transfer::Nex(p)) => return self.accept(Transfer::Zx(p.to_zx(h)?), cfg),
            // A cartridge row: a CODE file at its address, then as any.
            (_, Transfer::Cart(p)) => return self.accept(Transfer::Zx(p.to_zx()?), cfg),
            // An SPG row: a CODE file at its address (see `SpgPart::to_zx`), then as any.
            (_, Transfer::Spg(p)) => return self.accept(Transfer::Zx(p.to_zx(h)?), cfg),
            // A snapshot row: a CODE file at its address (see `SnapPart::to_zx`), then as any.
            (_, Transfer::Snap(p)) => return self.accept(Transfer::Zx(p.to_zx(h)?), cfg),
            (_, Transfer::Prog(p)) => return self.accept(Transfer::Zx(p.to_zx()?), cfg),
            // An IS-DOS file: a CODE file at its load address when it has one (and fits), then
            // as any; any other has no form on a Spectrum disk and is skipped.
            (_, Transfer::Isdos(f)) if f.is_code() => return self.accept(Transfer::Zx(f.to_zx()?), cfg),
            (_, Transfer::Isdos(_)) => return Ok(None),
            (Image::Opus(_), o @ Transfer::Opus(_)) => o,
            (Image::Kdi(_), o @ Transfer::Opus(_)) => o,
            (Image::Kdi(_), Transfer::Zx(f)) => Transfer::Opus(OpusFile::from_zx(&f)),
            (Image::Opus(_), Transfer::Zx(f)) => Transfer::Opus(OpusFile::from_zx(&f)),
            (_, Transfer::Opus(f)) => return self.accept(Transfer::Zx(f.to_zx()?), cfg),
            (Image::Pzx(_), g @ Transfer::PzxRaw(_)) => g,
            (_, Transfer::PzxRaw(_)) => return Ok(None),
            (Image::Tzx(_), Transfer::Raw(b)) if !is_flow_control(b.id) => Transfer::Raw(b),
            (_, Transfer::Raw(_)) => return Ok(None),
            (Image::Mgt(_), m @ Transfer::Mgt(_)) => m,
            (Image::Mgt(_), Transfer::Zx(f)) => Transfer::Mgt(MgtFile::from_zx(&f)),
            (Image::Mgt(_), Transfer::Mdos(m)) => Transfer::Mgt(MgtFile::from_mdos(&m)),
            (Image::Mgt(_), Transfer::Plus3(p)) => Transfer::Mgt(MgtFile::from_plus3(&p, h)),
            (Image::Mgt(_), Transfer::Bsdos(b)) => Transfer::Mgt(MgtFile::from_bsdos(&b, h)),
            (_, Transfer::Mgt(m)) if m.tape_type().is_none() => return Ok(None),
            (Image::Bsdos(_), Transfer::Mgt(m)) => Transfer::Bsdos(m.to_bsdos()?),
            (Image::Mdos(_), Transfer::Mgt(m)) => Transfer::Mdos(m.to_mdos()?),
            (Image::Dsk(_), Transfer::Mgt(m)) => Transfer::Plus3(m.to_plus3()?),
            (_, Transfer::Mgt(m)) => Transfer::Zx(m.to_zx()?),
            (Image::Bsdos(_), b @ Transfer::Bsdos(_)) => b,
            (Image::Bsdos(_), Transfer::Zx(f)) => Transfer::Bsdos(BsdosFile::from_zx(&f)),
            (Image::Bsdos(_), Transfer::Mdos(m)) => Transfer::Bsdos(BsdosFile::from_mdos(&m)),
            (Image::Bsdos(_), Transfer::Plus3(p)) => Transfer::Bsdos(BsdosFile::from_plus3(&p, h)),
            (Image::Mdos(_), Transfer::Bsdos(b)) => Transfer::Mdos(b.to_mdos(h)),
            (Image::Dsk(_), Transfer::Bsdos(b)) => Transfer::Plus3(b.to_plus3()),
            (_, Transfer::Bsdos(b)) => Transfer::Zx(b.to_zx(h)?),
            (Image::Mdos(_), m @ Transfer::Mdos(_)) => m,
            (Image::Mdos(_), Transfer::Zx(f)) => Transfer::Mdos(MdosFile::from_zx(&f)),
            (Image::Mdos(_), Transfer::Plus3(p)) => {
                Transfer::Mdos(MdosFile::from_zx(&p.to_zx(cfg.hobeta_start_addr)?))
            }
            (Image::Dsk(_), Transfer::Mdos(m)) => Transfer::Plus3(Plus3File::from_zx(&m.to_zx()?)),
            (_, Transfer::Mdos(m)) => Transfer::Zx(m.to_zx()?),
            (Image::Dsk(_), Transfer::Zx(f)) => Transfer::Plus3(Plus3File::from_zx(&f)),
            (Image::Dsk(_), p @ Transfer::Plus3(_)) => p,
            (_, Transfer::Plus3(p)) => Transfer::Zx(p.to_zx(cfg.hobeta_start_addr)?),
            (_, z @ Transfer::Zx(_)) => z,
        }))
    }

    /// Refuses with `DiskFull` / `DirFull` (`ReadOnly` for an irregular DSK)
    /// if `ts`, already in this image's form, would not all fit.
    pub fn check_room(&self, ts: &[Transfer]) -> Result<()> {
        let flawed = matches!(self, Image::Fdi(t) if t.disk.read_only())
            || matches!(self, Image::Trd(t) if t.disk.read_only)
            || matches!(self, Image::Scl(s) if s.read_only())
            || matches!(self, Image::Tap(t) if t.read_only())
            || matches!(self, Image::Tzx(t) if t.read_only());
        if flawed {
            return Err(Error::ReadOnly);
        }
        if let Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_) = self {
            return Err(Error::ReadOnly);
        }
        if let Image::Dsk(fs) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Plus3(p) => Ok(p),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return fs.check_room(&files);
        }
        if let Image::Mdr(m) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Zx(f) => Ok(MdrFile::from_zx(f)),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return m.check_room(&files.iter().collect::<Vec<_>>());
        }
        if let Image::Opus(o) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Opus(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return o.check_room(&files);
        }
        if let Image::Kdi(k) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Opus(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return k.check_room(&files);
        }
        if let Image::Mdos(m) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Mdos(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return m.check_room(&files);
        }
        if let Image::Bsdos(v) = self {
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Bsdos(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return v.check_room(&files);
        }
        if let Image::Mgt(m) = self {
            if m.read_only() {
                return Err(Error::ReadOnly);
            }
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Mgt(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return m.check_room(&files);
        }
        if let Image::Qdos(q) = self {
            if q.read_only() {
                return Err(Error::ReadOnly);
            }
            let files = ts
                .iter()
                .map(|t| match t {
                    Transfer::Qdos(f) => Ok(f),
                    _ => Err(not_native()),
                })
                .collect::<Result<Vec<_>>>()?;
            return q.check_room(&files);
        }
        let mut need = 0usize;
        for t in ts {
            match (self, t) {
                (_, Transfer::Zx(f)) => need += f.sectors as usize,
                (Image::Tzx(_), Transfer::Raw(_)) => {}
                (Image::Pzx(_), Transfer::PzxRaw(_)) => {}
                _ => return Err(not_native()),
            }
        }
        if self.free_sectors().is_some_and(|free| need > free as usize) {
            return Err(Error::DiskFull);
        }
        let limit = match self {
            Image::Scl(_) => SCL_FILES,
            Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) => usize::MAX,
            _ => TRD_FILES,
        };
        if self.file_count().saturating_add(ts.len()) > limit {
            return Err(Error::DirFull);
        }
        Ok(())
    }

    /// Saves `t`, which must already be in this image's form (see [`Image::accept`]).
    pub fn save_transfer(&mut self, t: &Transfer) -> Result<()> {
        match (self, t) {
            (Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_), _) => Err(Error::ReadOnly),
            (Image::Dsk(fs), Transfer::Plus3(p)) => fs.save(p),
            (Image::Mdos(m), Transfer::Mdos(f)) => m.save(f),
            (Image::Opus(o), Transfer::Opus(f)) => o.save(f),
            (Image::Kdi(k), Transfer::Opus(f)) => k.save(f),
            (Image::Bsdos(v), Transfer::Bsdos(f)) => v.save(f),
            (Image::Mgt(m), Transfer::Mgt(f)) => mgt_rw(m)?.save(f),
            (Image::Qdos(q), Transfer::Qdos(f)) => qdos_rw(q)?.save(f),
            (Image::Tzx(z), Transfer::Raw(_)) if z.read_only() => Err(Error::ReadOnly),
            (Image::Tzx(z), Transfer::Raw(b)) => {
                z.push_raw(b.clone());
                Ok(())
            }
            (Image::Pzx(z), Transfer::PzxRaw(g)) => {
                z.push_group(g);
                Ok(())
            }
            (Image::Dsk(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Qdos(_) | Image::Opus(_) | Image::Kdi(_), _)
            | (
                _,
                Transfer::Plus3(_)
                | Transfer::Mdos(_)
                | Transfer::Bsdos(_)
                | Transfer::Mgt(_)
                | Transfer::Qdos(_)
                | Transfer::Nex(_)
                | Transfer::Cart(_)
                | Transfer::Spg(_)
                | Transfer::Snap(_)
                | Transfer::Prog(_)
                | Transfer::Isdos(_)
                | Transfer::Opus(_)
                | Transfer::PzxRaw(_)
                | Transfer::Raw(_),
            ) => {
                Err(not_native())
            }
            (img, Transfer::Zx(f)) => img.save(f),
        }
    }

    /// Replaces the `PLUS3DOS` header fields of a DSK file.
    pub fn set_plus3_header(&mut self, idx: usize, h: Plus3Header) -> Result<()> {
        match self {
            Image::Dsk(fs) => fs.set_header(idx, h),
            _ => Err(unsupported()),
        }
    }

    pub fn delete(&mut self, idxs: &[usize], cfg: &CopyCfg) -> Result<()> {
        match self {
            Image::Trd(t) => t.delete(idxs, cfg.auto_move),
            Image::Fdi(t) => t.delete(idxs, cfg.auto_move),
            Image::Fdd(t) => t.delete(idxs, cfg.auto_move),
            Image::Scl(s) => s.delete(idxs),
            Image::Tap(t) => t.delete(idxs),
            Image::Tzx(t) => t.delete(idxs),
            Image::Pzx(t) => t.delete(idxs),
            Image::Dsk(fs) => fs.delete(idxs),
            Image::Mdos(m) => m.delete(idxs),
            Image::Opus(o) => o.delete(idxs),
            Image::Kdi(k) => k.delete(idxs),
            Image::Mdr(m) => m.delete(idxs),
            Image::Bsdos(v) => v.delete(idxs),
            Image::Mgt(m) => mgt_rw(m)?.delete(idxs),
            Image::Qdos(q) => qdos_rw(q)?.delete(idxs),
            Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_) => Err(Error::ReadOnly),
        }
    }

    /// QL: type (0 data, 1 executable, 2 relocatable) and data space of entry
    /// `idx` (see `Qdos::set_params`).
    pub fn set_qdos_params(&mut self, idx: usize, typ: u8, data_space: u32) -> Result<()> {
        match self {
            Image::Qdos(q) => qdos_rw(q)?.set_params(idx, typ, data_space),
            _ => Err(unsupported()),
        }
    }

    /// QL disk label (up to 10 bytes).
    pub fn set_qdos_label(&mut self, label: &[u8]) -> Result<()> {
        match self {
            Image::Qdos(q) => qdos_rw(q)?.set_label(label),
            _ => Err(unsupported()),
        }
    }

    /// MGT: type (1 BASIC, 2 / 3 number / character array, 4 code, 7
    /// SCREEN$) and the tape parameters (see `Mgt::set_params`) of entry `idx`.
    pub fn set_mgt_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        match self {
            Image::Mgt(m) => mgt_rw(m)?.set_params(idx, typ, param1, param2),
            _ => Err(unsupported()),
        }
    }

    /// MDOS: type letter and the two parameters (start / autostart line,
    /// program length without variables) of entry `idx`.
    pub fn set_mdos_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        match self {
            Image::Mdos(m) => m.set_params(idx, typ, param1, param2),
            _ => Err(unsupported()),
        }
    }

    /// Microdrive: type (0 program, 1 / 2 number / character array, 3 code)
    /// and the two parameters (start / autostart line, program length) of
    /// file `idx` (see `Mdr::set_params`).
    pub fn set_mdr_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        match self {
            Image::Mdr(m) => m.set_params(idx, typ, param1, param2),
            _ => Err(unsupported()),
        }
    }

    /// Microdrive cartridge name (up to 10 bytes).
    pub fn set_mdr_label(&mut self, label: &[u8]) -> Result<()> {
        match self {
            Image::Mdr(m) => m.set_label(label),
            _ => Err(unsupported()),
        }
    }

    /// Opus Discovery: type (0-3) and the two parameters of file `idx`.
    pub fn set_opus_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        match self {
            Image::Opus(o) => o.set_params(idx, typ, param1, param2),
            Image::Kdi(k) => k.set_params(idx, typ, param1, param2),
            _ => Err(unsupported()),
        }
    }

    /// Opus Discovery disk label (up to 10 bytes).
    pub fn set_opus_label(&mut self, label: &[u8]) -> Result<()> {
        match self {
            Image::Opus(o) => o.set_label(label),
            Image::Kdi(k) => k.set_label(label),
            _ => Err(unsupported()),
        }
    }

    /// MDOS disk label (up to 10 bytes).
    pub fn set_mdos_label(&mut self, label: &[u8]) -> Result<()> {
        match self {
            Image::Mdos(m) => m.set_label(label),
            _ => Err(unsupported()),
        }
    }

    /// BS-DOS: tape type (0–3) and the two parameters (start / autostart
    /// line, program length without variables) of row `idx` of the folder.
    pub fn set_bsdos_params(&mut self, idx: usize, typ: u8, param1: u16, param2: u16) -> Result<()> {
        match self {
            Image::Bsdos(v) => v.set_params(idx, typ, param1, param2),
            _ => Err(unsupported()),
        }
    }

    /// BS-DOS: name (up to 26 bytes) of the disk the panel is in.
    pub fn set_bsdos_label(&mut self, label: &[u8]) -> Result<()> {
        match self {
            Image::Bsdos(v) => v.set_label(label),
            _ => Err(unsupported()),
        }
    }

    /// `typ` of `None` keeps the current type; TAP and TZX ignore it. DSK
    /// splits `name` at its last `.` into an 8.3 name (`name must be 8.3` if a part is longer) and ignores `typ`.
    pub fn rename(&mut self, idx: usize, name: &[u8], typ: Option<u8>) -> Result<()> {
        let n = name8(name);
        match self {
            Image::Trd(t) => {
                let typ = typ.or_else(|| t.dir.get(idx).map(|e| e.typ)).unwrap_or(b'C');
                t.rename(idx, n, typ)
            }
            Image::Fdi(t) => {
                let typ = typ.or_else(|| t.dir.get(idx).map(|e| e.typ)).unwrap_or(b'C');
                t.rename(idx, n, typ)
            }
            Image::Fdd(t) => {
                let typ = typ.or_else(|| t.dir.get(idx).map(|e| e.typ)).unwrap_or(b'C');
                t.rename(idx, n, typ)
            }
            Image::Scl(s) => {
                let typ = typ.or_else(|| s.entries.get(idx).map(|e| e.typ)).unwrap_or(b'C');
                s.rename(idx, n, typ)
            }
            Image::Tap(t) => t.rename(idx, name),
            Image::Tzx(t) => t.rename(idx, name),
            Image::Pzx(t) => t.rename(idx, name),
            Image::Dsk(fs) => {
                let (base, ext) = match name.iter().rposition(|&c| c == b'.') {
                    Some(i) => (&name[..i], &name[i + 1..]),
                    None => (name, &[][..]),
                };
                if base.len() > 8 || ext.len() > 3 {
                    return Err(Error::Format("name must be 8.3".into()));
                }
                fs.rename(idx, pad(base), pad(ext))
            }
            // The name is rewritten only when it changed (its bytes as they are
            // on disk otherwise); type and name are checked together.
            Image::Mdos(m) => {
                let e = m.entries().get(idx).cloned().ok_or_else(|| Error::Format("no such file".into()))?;
                let trim = |s: &[u8]| s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
                let same = name[..trim(name)] == e.name[..trim(&e.name)];
                m.rename_typed(idx, (!same).then_some(name), typ)
            }
            // The name alone (the type is F4's); the same name writes nothing.
            Image::Mdr(m) => m.rename(idx, name),
            // A file (10 bytes) or a folder (26); the type is F4's. An unchanged
            // name is left as its bytes are.
            Image::Bsdos(v) => {
                let e = v.rows()?.get(idx).cloned().ok_or_else(|| Error::Format("no such file".into()))?;
                let trim = |s: &[u8]| s.iter().rposition(|&c| c != 0 && c != b' ').map_or(0, |p| p + 1);
                if name[..trim(name)] == e.name[..trim(&e.name)] {
                    return Ok(());
                }
                v.rename(idx, name)
            }
            // The name alone (the type is F4's); the same name writes nothing.
            Image::Mgt(m) => mgt_rw(m)?.rename(idx, name),
            Image::Opus(o) => o.rename(idx, name),
            Image::Kdi(k) => k.rename(idx, name),
            // Up to 36 bytes (the type is F4's); the same name writes nothing.
            Image::Qdos(q) => qdos_rw(q)?.rename(idx, name),
            Image::Nex(_) | Image::Cart(_) | Image::Spg(_) | Image::Snap(_) | Image::Prog(_) | Image::Isdos(_) | Image::Hdf(_) | Image::Sec(_) => Err(Error::ReadOnly),
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Image::Trd(t) => t.disk.to_bytes(),
            Image::Fdi(t) => t.disk.to_bytes(),
            Image::Fdd(t) => t.disk.to_bytes(),
            Image::Sec(t) => t.disk.to_bytes(),
            Image::Scl(s) => s.to_bytes(),
            Image::Tap(t) => t.to_bytes(),
            Image::Tzx(t) => t.to_bytes(),
            Image::Pzx(t) => t.to_bytes(),
            Image::Dsk(fs) => fs.to_bytes(),
            Image::Mdos(m) => m.to_bytes(),
            Image::Mdr(m) => m.to_bytes(),
            Image::Bsdos(v) => v.to_bytes(),
            Image::Mgt(m) => m.file_bytes(),
            // A QL hard disk whose file cannot be read now: empty. Writes go
            // through `try_to_bytes` (or in place), never these bytes.
            Image::Qdos(q) => q.to_bytes().unwrap_or_default(),
            Image::Nex(n) => n.bytes().to_vec(),
            Image::Cart(c) => c.bytes().to_vec(),
            Image::Spg(s) => s.bytes().to_vec(),
            Image::Snap(s) => s.bytes().to_vec(),
            Image::Prog(p) => p.bytes().to_vec(),
            Image::Isdos(d) => d.to_bytes(),
            Image::Hdf(h) => h.to_bytes(),
            Image::Kdi(k) => k.to_bytes(),
            Image::Opus(o) => o.to_bytes(),
        }
    }

    /// [`to_bytes`](Self::to_bytes), with the error of a QL hard disk that cannot be read.
    pub fn try_to_bytes(&self) -> Result<Vec<u8>> {
        match self {
            Image::Qdos(q) => q.to_bytes(),
            _ => Ok(self.to_bytes()),
        }
    }

    /// A QL hard disk (QXL.WIN) the opening check did not find whole is never written,
    /// nor a tape read from a recording (its bytes would become a TZX).
    fn writable(&self) -> Result<()> {
        if matches!(self, Image::Qdos(q) if q.is_win() && q.read_only()) || matches!(self, Image::Tzx(t) if t.read_only()) {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    /// Writes the image to `path` via a temp file in the same directory and
    /// a rename; on any error the original file is left untouched. A BS-DOS hard
    /// disk opened slot by slot writes its disk back in place instead
    /// ([`BsdosView::commit_file`]), and so does a QL hard disk read where it
    /// lies ([`QlWin::commit_file`]).
    pub fn commit(&self, path: &Path) -> Result<()> {
        self.writable()?;
        if let Image::Bsdos(v) = self {
            if v.commit_file(path)? {
                return Ok(());
            }
        }
        if let Image::Qdos(QlMedium::Win(w)) = self {
            if w.commit_file(path)? {
                return Ok(());
            }
        }
        let gz = file_is_gzip(path)?;
        atomic_write(path, &self.bytes_packed(gz)?)
    }

    /// [`to_bytes`](Self::to_bytes), gzip-packed when `gz` (the image was opened
    /// from a gzip, which stays one so SimCoupé and the like still read it).
    fn bytes_packed(&self, gz: bool) -> Result<Vec<u8>> {
        let raw = self.try_to_bytes()?;
        if gz {
            gzip(&raw)
        } else {
            Ok(raw)
        }
    }

    /// Opens an image file, a zip entry or a file inside an SD image; a zip entry no
    /// longer in the archive is `"Image changed on disk"`. An SD file is read without
    /// opening the SD image for writing, at most [`MAX_IMAGE_BYTES`] (more: `TooLarge`).
    pub fn open_loc(loc: &ImageLoc) -> Result<Image> {
        match loc {
            ImageLoc::File(path) => Image::open(path),
            ImageLoc::Zip { zip, raw_name, .. } => {
                let z = ZipArchive::open(zip)?;
                let e = z.find_entry(raw_name).ok_or_else(changed_on_disk)?;
                let bytes = z.read_entry(e.index)?;
                Image::from_bytes(bytes, &loc.ext_hint())
            }
            ImageLoc::Sd { img, path, .. } => Image::from_bytes(sd::read_file(img, path, MAX_IMAGE_BYTES)?, &loc.ext_hint()),
        }
    }

    /// [`commit`](Self::commit) for a file; for a zip entry, rebuilds the archive with
    /// the entry replaced, refusing if its CRC or size differ from `loc`'s; for an SD file,
    /// replaces it inside the SD image, refusing (`Changed`) if the image file's stamp
    /// differs from `loc`'s. After an SD commit `loc` is stale: take
    /// [`ImageLoc::refreshed`] before the next one. A QL hard disk inside a zip and
    /// any image inside a tar are read only (`ReadOnly`).
    pub fn commit_loc(&self, loc: &ImageLoc) -> Result<()> {
        self.writable()?;
        if loc.in_tar() {
            return Err(Error::ReadOnly);
        }
        let in_place = match self {
            Image::Bsdos(v) => !v.in_memory(),
            Image::Qdos(QlMedium::Win(w)) => {
                if matches!(loc, ImageLoc::Zip { .. }) {
                    return Err(Error::ReadOnly);
                }
                !w.in_memory()
            }
            _ => false,
        };
        if in_place && !matches!(loc, ImageLoc::File(_)) {
            return Err(unsupported());
        }
        match loc {
            ImageLoc::File(path) => self.commit(path),
            ImageLoc::Zip { zip, raw_name, crc, size, .. } => {
                let gz = was_gzip(ZipArchive::open(zip).and_then(|z| {
                    let e = z.find_entry(raw_name).ok_or_else(changed_on_disk)?;
                    z.read_entry(e.index)
                }));
                replace_entry(zip, raw_name, *crc, *size, &self.bytes_packed(gz)?)
            }
            ImageLoc::Sd { img, path, stamp } => {
                let gz = was_gzip(sd::read_file(img, path, MAX_IMAGE_BYTES));
                let bytes = self.bytes_packed(gz)?;
                let mut w = SdWriter::open(img, Some(stamp))?;
                let res = w.replace(path, &bytes, std::time::SystemTime::now());
                let closed = w.close();
                res.and(closed)
            }
        }
    }

    /// TR-DOS (TRD, FDI, FDD): track and sector of the first sector of file `idx`.
    pub fn first_pos(&self, idx: usize) -> Option<(u8, u8)> {
        dos!(self, t => t.dir.get(idx).map(|e| (e.first_track, e.first_sector)), None)
    }

    /// TR-DOS and SCL: the autostart line of BASIC file `idx` (the `0x80 0xAA line`
    /// tail after the program and its variables); `None` for other files and none set.
    pub fn basic_line(&self, idx: usize) -> Option<u16> {
        let f = match self {
            Image::Scl(s) => s.load(idx).ok()?,
            _ => dos!(self, t => t.load(idx).ok()?, return None),
        };
        if f.typ != b'B' {
            return None;
        }
        let at = f.data_len();
        let tail = f.body.get(at..at + 4)?;
        (tail[..2] == [0x80, 0xAA]).then(|| u16::from_le_bytes([tail[2], tail[3]])).filter(|&l| l <= 9999)
    }

    /// TR-DOS disk info; `None` for SCL, TAP, TZX and DSK.
    pub fn info(&self) -> Option<&DiskInfo> {
        dos!(self, t => Some(&t.info), None)
    }

    /// Free sectors of a TR-DOS disk image; `None` for SCL, TAP, TZX and DSK.
    pub fn free_sectors(&self) -> Option<u16> {
        self.info().map(|i| i.free)
    }

    /// Free space of a DSK, MDOS, BS-DOS, MGT or QL image in KB (BS-DOS: the disk
    /// the panel is in); `None` for the others.
    pub fn free_kb(&self) -> Option<u32> {
        match self {
            Image::Dsk(fs) => Some(fs.free_kb()),
            Image::Mdos(m) => Some((m.free_bytes() / 1024) as u32),
            Image::Mdr(m) => Some((m.free_bytes() / 1024) as u32),
            Image::Bsdos(v) => v.free_bytes().map(|b| (b / 1024) as u32),
            Image::Mgt(m) => Some((m.free_bytes() / 1024) as u32),
            Image::Hdf(h) => h.free_kb(),
            Image::Opus(o) => Some((o.free_bytes() / 1024) as u32),
            Image::Kdi(k) => Some((k.free_bytes() / 1024) as u32),
            Image::Qdos(q) => Some((q.free_bytes() / 1024) as u32),
            _ => None,
        }
    }

    /// Number of catalog entries (TAP, TZX: blocks).
    pub fn file_count(&self) -> usize {
        match self {
            Image::Trd(t) => t.dir.len(),
            Image::Fdi(t) => t.dir.len(),
            Image::Fdd(t) => t.dir.len(),
            Image::Sec(t) => t.dir.len(),
            Image::Scl(s) => s.entries.len(),
            Image::Tap(t) => t.blocks.len(),
            Image::Tzx(t) => t.blocks.len(),
            Image::Pzx(t) => t.row_count(),
            Image::Dsk(fs) => fs.files.len(),
            Image::Mdos(m) => m.entries().len(),
            Image::Mdr(m) => m.entries().len(),
            Image::Bsdos(v) => v.rows().map_or(0, |r| r.len()),
            Image::Mgt(m) => m.entries().len(),
            Image::Qdos(q) => q.entries().len(),
            Image::Nex(n) => n.parts.len(),
            Image::Cart(c) => c.rows.len(),
            Image::Spg(s) => s.rows.len(),
            Image::Snap(s) => s.rows.len(),
            Image::Prog(p) => p.rows.len(),
            Image::Isdos(d) => d.rows().len(),
            Image::Hdf(h) => h.row_count(),
            Image::Opus(o) => o.entries().len(),
            Image::Kdi(k) => k.entries().len(),
        }
    }

    pub fn compact(&mut self) -> Result<()> {
        if let Image::Opus(o) = self {
            return o.compact();
        }
        if let Image::Kdi(k) = self {
            return k.compact();
        }
        if let Image::Sec(_) = self {
            return Err(Error::ReadOnly);
        }
        dos!(self, t => t.compact(), Err(unsupported()))
    }

    pub fn clean(&mut self) -> Result<()> {
        if let Image::Sec(_) = self {
            return Err(Error::ReadOnly);
        }
        dos!(self, t => t.clean(), Err(unsupported()))
    }

    pub fn set_label(&mut self, label: [u8; 11]) -> Result<()> {
        if let Image::Sec(_) = self {
            return Err(Error::ReadOnly);
        }
        dos!(self, t => t.set_label(label), Err(unsupported()))
    }

    pub fn edit_params(&mut self, idx: usize, e: DirEntry, line: Option<u16>) -> Result<()> {
        if let Image::Sec(_) = self {
            return Err(Error::ReadOnly);
        }
        dos!(self, t => t.edit_params(idx, e, line), Err(unsupported()))
    }

    /// Alt+P: compact and cut the image; TRD only. Returns the new length.
    pub fn pack(&mut self) -> Result<usize> {
        match self {
            Image::Trd(t) => t.pack(),
            _ => Err(unsupported()),
        }
    }
}

/// Creates a fresh temp file next to `path` (`.<name>.<pid>-<n>.zxsn-tmp`,
/// `create_new`, so it never touches an existing file), lets `f` write it and
/// fsyncs. Only a file this call created is removed on failure.
fn write_temp_with(path: &Path, f: impl FnOnce(&mut File) -> Result<()>) -> Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .ok_or_else(|| Error::Format("path has no file name".into()))?
        .to_string_lossy()
        .into_owned();
    let (mut file, tmp) = loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(".{name}.{}-{n}.zxsn-tmp", std::process::id()));
        match OpenOptions::new().read(true).write(true).create_new(true).open(&tmp) {
            Ok(f) => break (f, tmp),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    if let Err(e) = f(&mut file).and_then(|_| Ok(file.sync_all()?)) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

/// [`write_temp_with`] writing `bytes`.
pub(crate) fn write_temp(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    write_temp_with(path, |f| Ok(f.write_all(bytes)?))
}

/// Writes `bytes` to a temp file next to `path`, fsyncs it and renames it over
/// `path`. The temp file is removed on failure.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_with(path, |f| Ok(f.write_all(bytes)?))
}

/// Like [`atomic_write`], but the temp file's content is written by `f`. An error
/// from `f` leaves `path` untouched and removes the temp file.
pub(crate) fn atomic_write_with(path: &Path, f: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let tmp = write_temp_with(path, f)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_leaves_zip() {
        let d = tempfile::tempdir().unwrap();
        let zip = d.path().join("games.zip");
        std::fs::write(&zip, b"original zip bytes").unwrap();
        let r = atomic_write_with(&zip, |w| {
            w.write_all(b"partial")?;
            Err(Error::Format("boom".into()))
        });
        assert!(matches!(r, Err(Error::Format(m)) if m == "boom"));
        assert_eq!(std::fs::read(&zip).unwrap(), b"original zip bytes");
        let names: Vec<_> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, [std::ffi::OsString::from("games.zip")]);
    }

    #[test]
    fn atomic_write_with_replaces() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.trd");
        std::fs::write(&p, b"old").unwrap();
        atomic_write_with(&p, |w| Ok(w.write_all(b"new")?)).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }
}
