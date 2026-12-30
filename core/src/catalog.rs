//! A text catalog of an image file (F3 on an image): format summary, the
//! track layout of a DSK and the file list as the panel shows it.

use crate::disk::{DskImage, SectorDisk};
use crate::image::{Entry, Image};
use crate::mgt::sam::Form;
use crate::plus3::Plus3Fs;
use crate::qdos::QlMedium;
use crate::tap::num;
use crate::trdos::is_trdos;
use crate::tzx::Tzx;
use crate::Error;

/// The catalog of `bytes`, or `None` when they are neither an image
/// [`Image::from_bytes`] accepts nor a DSK container. A DSK whose filesystem
/// cannot be read still gets its layout and a `Directory: <error>` line.
pub fn catalog(bytes: &[u8], ext_hint: &str) -> Option<Vec<String>> {
    build(bytes, ext_hint, true).map(|c| c.0)
}

/// [`catalog`] and how many leading lines form its header (the summary and
/// the column titles; the file rows follow). 0 when there is no file list
/// (a DSK whose filesystem cannot be read).
pub fn catalog_parts(bytes: &[u8], ext_hint: &str) -> Option<(Vec<String>, usize)> {
    build(bytes, ext_hint, true)
}

/// [`catalog`] without the file list: the format line and, for a DSK, its
/// track layout (the info panel).
pub fn summary(bytes: &[u8], ext_hint: &str) -> Option<Vec<String>> {
    build(bytes, ext_hint, false).map(|c| c.0)
}

fn build(bytes: &[u8], ext_hint: &str, files: bool) -> Option<(Vec<String>, usize)> {
    if !may_be_image(bytes, ext_hint) {
        return None;
    }
    match Image::from_bytes(bytes.to_vec(), ext_hint) {
        Ok(img) if files => Some(image_catalog(&img)),
        Ok(img) => Some((image_summary(&img), 0)),
        Err(e) if DskImage::has_signature(bytes) => Some((broken_dsk(bytes, &e), 0)),
        Err(_) => None,
    }
}
/// it has them) may be an image [`Image::from_bytes`] accepts: a signature
/// (SCL, FDI (TR-DOS, IS-DOS), FDD, DSK, TZX, QL `QL5A`/`QL5B`/`QLWA`, SAD, gzip, NEX `Next` (see [`crate::nex::is_nex`]), SPG `SpectrumProg` at 0x20,
/// MDOS `SDOS` at 204, BS-DOS `80 02` at 2), a QL Microdrive sector (preambles), a ZX Microdrive sector (checksums), extension `tap`,
/// `d80`, `d40`, `mbd`, `mbh`, `mgt`, `mdv`, `mdr`, `dsk`, `sad`, `opd` or `opu`, a cartridge (`rom` of the whole
/// 16384 bytes, `dck` whose bytes are whole blocks), or a TR-DOS sector 9.
pub fn may_be_image(head: &[u8], ext_hint: &str) -> bool {
    const SIGS: [&[u8]; 10] = [
        crate::hdf::SIGNATURE,
        b"SINCLAIR",
        b"FDI",
        b"SPM DISK",
        b"ZXTape!\x1A",
        b"QL5A",
        b"QL5B",
        crate::qdos::win::SIGNATURE,
        crate::mgt::sam::SAD_SIGNATURE,
        b"\x1F\x8B\x08",
    ];
    SIGS.iter().any(|s| head.starts_with(s))
        || DskImage::has_signature(head)
        || crate::nex::is_nex(head, ext_hint)
        || crate::spg::is_spg(head)
        || crate::snap::is_snap(head, ext_hint)
        || crate::zxprog::is_prog(head, ext_hint)
        || head.starts_with(crate::pzx::SIGNATURE)
        || crate::csw::is_csw(head)
        || head.starts_with(b"UDI!")
        || crate::disk::td0::is_td0(head, ext_hint)
        || crate::cart::is_if2(head.len(), ext_hint)
        || crate::cart::is_dck(head, ext_hint)
        || head.get(204..208) == Some(b"SDOS")
        || head.get(2..4) == Some(&crate::bsdos::boot::SIGNATURE[..])
        || crate::qdos::mdv::is_mdv_head(head)
        || crate::mdr::is_mdr_head(head)
        || ["tap", "d80", "d40", "mbd", "mbh", "mgt", "mdv", "mdr", "dsk", "sad", "opd", "opu", "udi", "pzx"]
            .iter()
            .any(|e| ext_hint.eq_ignore_ascii_case(e))
        || head.get(0x800..0x900).and_then(|s| <&[u8; 256]>::try_from(s).ok()).is_some_and(is_trdos)
}

fn err_text(e: &Error) -> String {
    match e {
        Error::Format(s) => s.clone(),
        e => e.to_string(),
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{} {one}{}", num(n as u32), if n == 1 { "" } else { "s" })
}

fn container(disk: &DskImage) -> &'static str {
    if disk.is_extended() {
        "Extended DSK"
    } else {
        "DSK"
    }
}

fn image_catalog(img: &Image) -> (Vec<String>, usize) {
    let mut out = image_summary(img);
    out.push(String::new());
    // The column titles are the first line of the file list.
    let header = out.len() + 1;
    out.extend(file_list(img, &img.entries()));
    (out, header)
}

/// The catalog of an open image without its file list (see [`summary`]).
pub fn image_summary(img: &Image) -> Vec<String> {
    let entries = img.entries();
    let mut out = Vec::new();
    match img {
        Image::Trd(_) | Image::Fdi(_) | Image::Fdd(_) | Image::Sec(_) => {
            let kind = match img {
                Image::Trd(_) => "TRD",
                Image::Fdi(_) => "FDI",
                Image::Sec(t) => t.disk.kind(),
                _ => "FDD",
            };
            let mut s = format!("TR-DOS disk ({kind})");
            if let Some(i) = img.info() {
                let label = i.label_text().trim().to_string();
                if !label.is_empty() {
                    s += &format!(", label {label}");
                }
                s += &format!(", {}", plural(i.files.into(), "file"));
                if i.deleted > 0 {
                    s += &format!(", {} deleted", i.deleted);
                }
                s += &format!(", {} sectors free", num(i.free.into()));
                if matches!(img, Image::Fdi(t) if t.disk.read_only()) || matches!(img, Image::Trd(t) if t.disk.read_only) || matches!(img, Image::Sec(_)) {
                    s += ", read-only";
                }
                if matches!(img, Image::Sec(t) if !t.disk.crc_ok()) {
                    s += ", CRC error";
                }
            }
            out.push(s);
        }
        Image::Scl(s) => out.push(match s.flaw {
            Some(why) => format!("SCL image, {}, read-only ({why})", plural(entries.len(), "file")),
            None => format!("SCL image, {}", plural(entries.len(), "file")),
        }),
        Image::Tap(t) => out.push(match t.flaw {
            Some(why) => format!("TAP tape, {}, read-only ({why})", plural(entries.len(), "block")),
            None => format!("TAP tape, {}", plural(entries.len(), "block")),
        }),
        Image::Tzx(Tzx { csw: Some(c), .. }) => {
            let cut = if c.cut { ", cut short" } else { "" };
            out.push(format!("CSW {}.{:02} tape, {}, read-only{cut}", c.major, c.minor, plural(entries.len(), "block")));
        }
        Image::Tzx(t) => out.push(format!("TZX {}.{:02} tape, {}", t.major, t.minor, plural(entries.len(), "block"))),
        Image::Pzx(t) => {
            let (major, minor) = t.version();
            let title = t.title();
            let title = if title.is_empty() { String::new() } else { format!(", \"{title}\"") };
            out.push(format!("PZX {major}.{minor} tape{title}, {}", plural(entries.len(), "block")));
        }
        Image::Dsk(fs) => {
            let ro = if fs.read_only { ", read-only" } else { "" };
            out.push(format!(
                "+3DOS disk ({}, {} format), {}x{} tracks, {}, {}K free{ro}",
                container(&fs.disk),
                fs.format().label(),
                fs.disk.cylinders(),
                fs.disk.heads(),
                plural(entries.len(), "file"),
                fs.free_kb()
            ));
            out.push(String::new());
            out.extend(layout(&fs.disk, Some(fs)));
        }
        Image::Mdos(m) => {
            let g = m.geometry();
            let kind = if g.tracks == 40 { "D40" } else { "D80" };
            let mut s = format!("MDOS disk ({kind})");
            let label: Vec<u8> = m.label().iter().map(|&c| if c == 0 { b' ' } else { c }).collect();
            let label = crate::zx_name_display(&label).trim().to_string();
            if !label.is_empty() {
                s += &format!(", label {label}");
            }
            let deleted = entries.iter().filter(|e| e.deleted).count();
            s += &format!(", {}", plural(entries.len() - deleted, "file"));
            if deleted > 0 {
                s += &format!(", {deleted} deleted");
            }
            let free = num((m.free_bytes() / 1024) as u32);
            s += &format!(", {}x{} tracks, {free}K free", g.tracks, g.sides);
            if m.read_only() {
                s += ", read-only";
            }
            out.push(s);
        }
        Image::Mdr(m) => {
            let mut s = "ZX Microdrive cartridge".to_string();
            let label = crate::zx_name_display(&m.label()).trim().to_string();
            if !label.is_empty() {
                s += &format!(", label {label}");
            }
            s += &format!(", {}, {} sectors, {}K free", plural(entries.len(), "file"), m.sectors(), m.free_bytes() / 1024);
            if m.bad_sectors() > 0 {
                s += &format!(", {} bad", m.bad_sectors());
            }
            if m.damaged_sectors() > 0 {
                s += &format!(", {} damaged", m.damaged_sectors());
            }
            if !m.formatted() {
                s += ", not formatted";
            }
            if m.write_protected() {
                s += ", write-protected";
            } else if m.damaged() || !m.formatted() {
                s += ", read-only";
            }
            out.push(s);
        }
        Image::Bsdos(v) => {
            let kind = if v.is_hdd() { "hard disk" } else { "floppy" };
            let mut s = format!("BS-DOS {kind} (MB-02)");
            let label = crate::bsdos::view::shown(&v.label());
            if !label.trim().is_empty() {
                s += &format!(", label {}", label.trim());
            }
            let path = v.path_text();
            if !path.is_empty() {
                s += &format!(", folder /{path}");
            }
            let dirs = entries.iter().filter(|e| e.is_dir).count();
            let deleted = entries.iter().filter(|e| e.deleted).count();
            if v.folder().is_none() && v.is_hdd() {
                s += &format!(", {}", plural(dirs, "disk"));
            } else {
                s += &format!(", {}", plural(entries.len() - deleted - dirs, "file"));
                if dirs > 0 {
                    s += &format!(", {}", plural(dirs, "folder"));
                }
                if deleted > 0 {
                    s += &format!(", {deleted} deleted");
                }
            }
            if let Some(g) = v.geometry() {
                s += &format!(", {}x{}x{} sectors", g.tracks, g.sides, g.sectors);
            }
            if let Some(free) = v.free_bytes() {
                s += &format!(", {}K free", num((free / 1024) as u32));
            }
            out.push(s);
        }
        Image::Mgt(m) => {
            let ro = if m.read_only() { ", read-only" } else { "" };
            let sam = m.entries().iter().any(|e| e.typ >= 16);
            let kind = match (m.form(), sam) {
                (Form::Sad, _) => "SAD disk (SAM Coupe)",
                (Form::Edsk, _) => "Extended DSK, MGT layout (SAM Coupe)",
                (Form::Mgt, true) => "MGT disk (SAM Coupe)",
                (Form::Mgt, false) => "MGT disk (+D/DISCiPLE)",
            };
            out.push(format!(
                "{kind}, {}, 80x2 tracks, {}K free{ro}",
                plural(entries.len(), "file"),
                num((m.free_bytes() / 1024) as u32)
            ));
        }
        Image::Qdos(QlMedium::Win(w)) => {
            let mut s = "QL hard disk (QXL.WIN, QLWA)".to_string();
            let label = crate::qdos::name_text(&w.label());
            if !label.trim().is_empty() {
                s += &format!(", volume {}", label.trim());
            }
            let path = w.path_text();
            if !path.is_empty() {
                s += &format!(", folder /{path}");
            }
            let dirs = entries.iter().filter(|e| e.is_dir).count();
            s += &format!(", {}", plural(entries.len() - dirs, "file"));
            if dirs > 0 {
                s += &format!(", {}", plural(dirs, "folder"));
            }
            s += &format!(
                ", {} groups of {}K, {}K free{}",
                num(w.groups() as u32),
                w.group_bytes() / 1024,
                num((w.free_bytes() / 1024).min(u32::MAX as u64) as u32),
                if w.read_only() { ", read-only" } else { "" }
            );
            out.push(s);
        }
        Image::Qdos(q) => {
            let mut s = match q.is_mdv() {
                true => "QL Microdrive cartridge".to_string(),
                false => format!("QL disk (QDOS{})", if q.is_hd() { ", HD" } else { "" }),
            };
            let label = crate::qdos::name_text(&q.label());
            if !label.trim().is_empty() {
                s += &format!(", label {}", label.trim());
            }
            let geometry = match q.mdv() {
                Some(m) => format!("{} sectors", m.sectors()),
                None => "80x2 tracks".to_string(),
            };
            s += &format!(", {}, {geometry}, {}K free", plural(entries.len(), "file"), num((q.free_bytes() / 1024) as u32));
            if q.read_only() {
                s += ", read-only";
            }
            out.push(s);
        }
        Image::Nex(n) => out.extend(n.header_lines()),
        Image::Cart(c) => out.extend(c.info_lines()),
        Image::Spg(s) => out.extend(s.header_lines()),
        Image::Snap(s) => out.extend(s.header_lines()),
        Image::Prog(p) => out.extend(p.header_lines()),
        Image::Opus(o) => {
            let mut s = format!("Opus Discovery disk, {}x{} tracks", o.tracks(), o.sides());
            let label = o.label();
            if !label.is_empty() {
                s += &format!(", label {label}");
            }
            s += &format!(", {}, {}K free, read-only", plural(entries.len(), "file"), num((o.free_bytes() / 1024) as u32));
            if o.lost_first() {
                s += ", first directory sector lost";
            }
            out.push(s);
        }
        Image::Kdi(k) => {
            let mut s = format!("KDI disk (Kempston, KDOS), {} tracks", k.tracks());
            let label = k.label();
            if !label.is_empty() {
                s += &format!(", label {label}");
            }
            s += &format!(", {}, {}K free, read-only", plural(entries.len(), "file"), num((k.free_bytes() / 1024) as u32));
            out.push(s);
        }
        Image::Hdf(h) => {
            let hd = h.header();
            let mut s = format!("HDF hard disk, +3e IDEDOS, {} cylinders x {} heads x {} sectors", h.geometry.cylinders, h.geometry.heads, h.geometry.sectors);
            if !hd.model.is_empty() {
                s += &format!(", {}", hd.model);
            }
            if h.eight_bit() {
                s += ", 8-bit";
            }
            let path = h.path_text();
            if !path.is_empty() {
                s += &format!(", partition {}", path.trim_end_matches('/'));
            } else {
                s += &format!(", {}", plural(h.top_rows().len(), "partition"));
            }
            if let Some(free) = h.free_kb() {
                s += &format!(", {}K free", num(free));
            }
            if h.skipped() > 0 {
                s += &format!(", {} left out (damaged)", plural(h.skipped(), "file"));
            }
            s += ", read-only";
            out.push(s);
        }
        Image::Isdos(d) => {
            let mut s = format!("IS-DOS disk ({})", d.container());
            let label = crate::zx_name_display(&d.label());
            if !label.trim().is_empty() {
                s += &format!(", label {}", label.trim());
            }
            let path = d.path_text();
            if !path.is_empty() {
                s += &format!(", folder /{path}");
            }
            s += &format!(", {}", plural(d.total_files(), "file"));
            if d.total_folders() > 0 {
                s += &format!(", {}", plural(d.total_folders(), "folder"));
            }
            if d.broken_folders() > 0 {
                s += &format!(", {} unreadable", plural(d.broken_folders(), "folder"));
            }
            if let Some(free) = d.free_blocks() {
                s += &format!(", {}K free", num(free / 4));
            }
            s += ", read-only";
            if d.crc_error() {
                s += ", CRC error";
            }
            out.push(s);
            // An image cut short (an FDI of 79 cylinders of a disk of 80).
            if d.volume() > d.blocks() {
                out.push(format!(
                    "The image holds {} of the disk's {} blocks: files past them do not read",
                    num(d.blocks()),
                    num(d.volume())
                ));
            }
        }
    }
    out
}

fn broken_dsk(bytes: &[u8], e: &Error) -> Vec<String> {
    match DskImage::from_bytes(bytes) {
        Ok(disk) => {
            let mut out =
                vec![format!("{} image, {}x{} tracks", container(&disk), disk.cylinders(), disk.heads()), String::new()];
            out.extend(layout(&disk, None));
            out.push(String::new());
            out.push(format!("Directory: {}", err_text(e)));
            out
        }
        Err(ce) => {
            let kind = if bytes.starts_with(b"EXTENDED") { "Extended DSK" } else { "DSK" };
            vec![format!("{kind} image"), String::new(), format!("Container: {}", err_text(&ce))]
        }
    }
}

/// Column rows as the panel draws them, without cutting names.
fn file_list(img: &Image, entries: &[Entry]) -> Vec<String> {
    let mut out = vec![match img {
        Image::Tap(_) | Image::Tzx(_) | Image::Pzx(_) | Image::Mdos(_) | Image::Bsdos(_) | Image::Mgt(_) | Image::Mdr(_) | Image::Opus(_) | Image::Kdi(_) => {
            format!("{:<10} {}{:>8}{:>8}{:>7}", "Name", "T", "Start", "Length", "Line")
        }
        Image::Dsk(_) => format!("{:<12} {}{:>7}{:>9}{:>5}", "Name.Ext", "T", "Start", "Length", "User"),
        Image::Hdf(h) if h.in_partition() => format!("{:<12} {}{:>7}{:>9}{:>5}", "Name.Ext", "T", "Start", "Length", "User"),
        Image::Hdf(_) => format!("{:<16} {:<8}{:>9}", "Partition", "Type", "KB"),
        Image::Isdos(_) => format!("{:<12} {}{:>6}{:>8} {:^8}", "Name.Ext", "T", "Start", "Length", "Date"),
        Image::Qdos(_) => format!("{:<36} {:<3}{:>9}{:>8}", "Name", "Typ", "Length", "Data"),
        Image::Nex(_) => format!("{:<14}{:>10}{:>8}", "Name", "Offset", "Length"),
        Image::Cart(_) => format!("{:<8}{:>9}{:>8} {}", "Name", "Offset", "Length", "Addr"),
        Image::Spg(_) => format!("{:<9}{:>3} {:>5}{:>10} {}", "Name", "Pg", "Addr", "Length", "Pack"),
        Image::Snap(_) | Image::Prog(_) => format!("{:<15}{:>7}{:>8}", "Name", "Address", "Length"),
        _ => format!("{:<8} {}{:>9}{:>9}{:>9}", "Name", "T", "Start", "Length", "Sectors"),
    }];
    for e in entries {
        if let Image::Hdf(h) = img {
            if !h.in_partition() {
                out.push(format!("{:<16} {:<8}{:>9}{}", e.name, e.cols[0], e.cols[1], if e.is_dir { "  <DIR>" } else { "" }));
                continue;
            }
        }
        if e.is_dir {
            out.push(format!("{:<26} {}", e.name, "<DIR>"));
            continue;
        }
        out.push(match (img, e.start, e.sectors) {
            (Image::Dsk(_) | Image::Hdf(_), _, _) => format!("{:<12} {}{:>7}{:>9}{:>5}", e.name, e.ext, e.cols[0], e.cols[1], e.cols[2]),
            (Image::Isdos(_), _, _) => format!("{:<12} {}{:>6}{:>8} {:>8}", e.name, e.ext, e.cols[0], e.cols[1], e.cols[2]),
            (Image::Qdos(_), _, _) => format!("{:<36} {:<3}{:>9}{:>8}", e.name, e.ext, e.cols[1], e.cols[0]),
            (Image::Nex(_), _, _) => {
                format!("{:<14}{:>10}{:>8} {}", e.name, e.cols[0], e.cols[1], e.cols[2]).trim_end().to_string()
            }
            (Image::Cart(_), _, _) => {
                format!("{:<8}{:>9}{:>8} {}", e.name, e.cols[0], e.cols[1], e.cols[2]).trim_end().to_string()
            }
            (Image::Snap(_) | Image::Prog(_), _, _) => format!("{:<15}{:>7}{:>8}", e.name, e.cols[0], num(e.length)),
            (Image::Spg(_), _, _) => {
                format!("{:<9}{:>3} {:>5}{:>10} {}", e.name, e.cols[0], e.cols[1], num(e.length), e.cols[2]).trim_end().to_string()
            }
            (_, Some(start), Some(sec)) => format!(
                "{:<8} {}{:>9}{:>9}{:>9}",
                e.name,
                e.ext,
                num(start.into()),
                num(e.length),
                format!("({sec:>4})")
            ),
            _ => format!("{:<10} {}{:>8}{:>8}{:>7}", e.name, e.ext, e.cols[0], e.cols[1], e.cols[2]),
        });
    }
    if entries.is_empty() {
        out.push("No files".to_string());
    }
    out
}

/// What one track holds, for grouping runs of identical tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TrackKind {
    Unformatted,
    /// `count` sectors of `size` bytes with consecutive IDs `lo..=hi`.
    Uniform { count: usize, size: usize, lo: u8, hi: u8 },
    /// Anything else: the real sector list (R, data length, N).
    Irregular(Vec<(u8, usize, u8)>),
}

fn track_kind(ids: Option<Vec<(u8, usize, u8)>>, fs: Option<(&Plus3Fs, bool)>) -> TrackKind {
    let ids = match ids {
        Some(ids) if !ids.is_empty() => ids,
        _ => return TrackKind::Unformatted,
    };
    let n = ids[0].2;
    let size = if n <= 8 { 128usize << n } else { 0 };
    let mut rs: Vec<u8> = ids.iter().map(|x| x.0).collect();
    rs.sort_unstable();
    let uniform = size != 0
        && ids.iter().all(|&(_, len, sn)| sn == n && len == size)
        && rs.windows(2).all(|w| w[0].checked_add(1) == Some(w[1]));
    // A track the filesystem uses must also match its geometry.
    let fits = match fs {
        Some((fs, true)) => {
            ids.len() == fs.geom.sectors as usize
                && n == fs.geom.n
                && fs.geom.base_r().is_none_or(|b| rs[0] == b)
        }
        _ => true,
    };
    if uniform && fits {
        TrackKind::Uniform { count: ids.len(), size, lo: rs[0], hi: rs[rs.len() - 1] }
    } else {
        TrackKind::Irregular(ids)
    }
}

fn track_range(a: u8, b: u8) -> String {
    if a == b {
        format!("Track  {a:>2}   ")
    } else {
        format!("Tracks {a:>2}-{b:<2}")
    }
}

/// One line per run of identical tracks; irregular tracks one by one, marked `*`.
fn layout(disk: &DskImage, fs: Option<&Plus3Fs>) -> Vec<String> {
    let mut out = vec!["Layout:".to_string()];
    for head in 0..disk.heads() {
        let mut run: Option<(u8, u8, TrackKind)> = None;
        let flush = |run: &mut Option<(u8, u8, TrackKind)>, out: &mut Vec<String>| {
            if let Some((a, b, k)) = run.take() {
                out.push(match k {
                    TrackKind::Unformatted => format!("  {} side {head}: unformatted", track_range(a, b)),
                    TrackKind::Uniform { count, size, lo, hi } => {
                        let ids = if lo == hi { format!("{lo:02X}") } else { format!("{lo:02X}-{hi:02X}") };
                        format!("  {} side {head}: {count} x {size}, IDs {ids}", track_range(a, b))
                    }
                    TrackKind::Irregular(_) => String::new(),
                });
            }
        };
        for cyl in 0..disk.cylinders() {
            let used = fs.map(|fs| (fs, fs.geom.logical_of(cyl, head).is_some()));
            let kind = track_kind(disk.track_ids(cyl, head), used);
            if let TrackKind::Irregular(ids) = &kind {
                flush(&mut run, &mut out);
                let list: Vec<String> = ids
                    .iter()
                    .map(|&(r, len, n)| {
                        let full = (n <= 8).then(|| 128usize << n);
                        if full == Some(len) {
                            format!("{r:02X}/{len}")
                        } else {
                            format!("{r:02X}/{len}/N{n}")
                        }
                    })
                    .collect();
                out.push(format!(
                    "* {} side {head}: {}: {}",
                    track_range(cyl, cyl),
                    plural(ids.len(), "sector"),
                    list.join(" ")
                ));
                continue;
            }
            match &mut run {
                Some((_, b, k)) if *k == kind => *b = cyl,
                _ => {
                    flush(&mut run, &mut out);
                    run = Some((cyl, cyl, kind));
                }
            }
        }
        flush(&mut run, &mut out);
    }
    if disk.heads() == 0 || disk.cylinders() == 0 {
        out.push("  no tracks".to_string());
    }
    out
}

/// One framed group of the info panel (`Files`, `Sectors`...): label and value rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoGroup {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// What the info panel (Ctrl+L) shows of an open image besides its name and size.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageInfo {
    /// Kind and geometry: `TRD, 80x2`.
    pub format: String,
    /// Title of the section about the file system: `ZX Spectrum Disk Info`.
    pub title: String,
    /// Rows right under the title (the label of the disk).
    pub head: Vec<(String, String)>,
    pub groups: Vec<InfoGroup>,
    /// Whole lines after the head: `Read-only (why)`, header lines of a NEX.
    pub notes: Vec<String>,
}

fn row(label: &str, value: impl ToString) -> (String, String) {
    (label.to_string(), value.to_string())
}

fn group(title: &str, rows: Vec<(String, String)>) -> InfoGroup {
    InfoGroup { title: title.to_string(), rows }
}

/// Shown for a UDI or TD0 whose checksums do not match (the image opens anyway).
const CRC_NOTE: &str = "CRC error: a checksum of the container does not match, the disk may be damaged";

fn read_only_note(why: Option<&str>) -> String {
    match why {
        Some(w) => format!("Read-only ({w})"),
        None => "Read-only".to_string(),
    }
}

/// `n` with thousands separated as the catalog does.
fn kb(n: u64) -> String {
    num(n.min(u64::from(u32::MAX)) as u32)
}

/// The info of an open image as data (the text is drawn by the UI).
pub fn image_info(img: &Image) -> ImageInfo {
    let entries = img.entries();
    let files = entries.iter().filter(|e| !e.is_dir && !e.deleted).count();
    let dirs = entries.iter().filter(|e| e.is_dir).count();
    let deleted = entries.iter().filter(|e| e.deleted).count();
    let bytes: u64 = entries.iter().filter(|e| !e.is_dir && !e.deleted).map(|e| u64::from(e.length)).sum();
    let mut out = ImageInfo::default();
    let mut ro: Option<Option<&str>> = None;
    let files_group = || {
        let mut rows = vec![row("Total", files)];
        if dirs > 0 {
            rows.push(row("Folders", dirs));
        }
        rows.push(row("Deleted", deleted));
        group("Files", rows)
    };
    let rows_group = || group("Rows", vec![row("Total", entries.len()), row("Bytes", kb(bytes))]);
    match img {
        Image::Trd(_) | Image::Fdi(_) | Image::Fdd(_) | Image::Sec(_) => {
            let (kind, tracks, read_only) = match img {
                Image::Trd(t) => ("TRD", t.disk.tracks(), t.disk.read_only),
                Image::Fdi(t) => ("FDI", t.disk.tracks(), t.disk.read_only()),
                Image::Fdd(t) => ("FDD", t.disk.tracks(), false),
                Image::Sec(t) => (t.disk.kind(), t.disk.tracks(), true),
                _ => unreachable!(),
            };
            out.title = "ZX Spectrum Disk Info".into();
            out.format = kind.to_string();
            if let Some(i) = img.info() {
                let sides: u16 = if matches!(i.disk_type, 0x18 | 0x19) { 1 } else { 2 };
                if tracks > 0 {
                    out.format = format!("{kind}, {}x{sides}", tracks / sides);
                }
                out.head.push(row("Name:", i.label_text().trim()));
                let total = (u32::from(tracks) * 16).saturating_sub(16);
                let used = total.saturating_sub(u32::from(i.free));
                out.groups.push(group("Files", vec![row("Total", i.files), row("Deleted", i.deleted)]));
                out.groups.push(group("Sectors", vec![row("Used", used), row("Free", i.free)]));
                out.groups.push(group(
                    "Other",
                    vec![
                        row("Sect. on disk", total),
                        row("1st Free Sector", i.first_free_sector),
                        row("1st Free Track", i.first_free_track),
                        row("Free KBytes", format!("{:.2}", f64::from(i.free) / 4.0)),
                    ],
                ));
            }
            if read_only {
                ro = Some(None);
            }
            if let Image::Sec(t) = img {
                if !t.disk.crc_ok() {
                    out.notes.push(CRC_NOTE.into());
                }
            }
        }
        Image::Scl(s) => {
            out.title = "ZX Spectrum Disk Info".into();
            out.format = "SCL".into();
            let sectors: u32 = s.entries.iter().map(|e| u32::from(e.sectors)).sum();
            out.groups.push(group("Files", vec![row("Total", s.entries.len())]));
            out.groups.push(group("Sectors", vec![row("Used", sectors)]));
            if s.read_only() {
                ro = Some(s.flaw);
            }
        }
        Image::Tap(t) => {
            out.title = "Tape Info".into();
            out.format = "TAP".into();
            out.groups.push(group("Blocks", vec![row("Total", entries.len()), row("Bytes", kb(bytes))]));
            if t.read_only() {
                ro = Some(t.flaw);
            }
        }
        Image::Tzx(Tzx { csw: Some(c), blocks, .. }) => {
            out.title = "Tape Info".into();
            out.format = format!("CSW {}.{:02}", c.major, c.minor);
            let raw = blocks.iter().filter(|b| b.id != 0x10).count();
            out.groups.push(group("Blocks", vec![row("Total", entries.len()), row("Not recognized", raw), row("Bytes", kb(bytes))]));
            let length = format!("{}:{:02}", c.seconds / 60, c.seconds % 60);
            out.groups.push(group("Signal", vec![row("Length", length), row("Sample rate", c.rate), row("Pulses", num(c.pulses as u32))]));
            ro = Some(c.cut.then_some("the file is cut short"));
        }
        Image::Tzx(t) => {
            out.title = "Tape Info".into();
            out.format = format!("TZX {}.{:02}", t.major, t.minor);
            out.groups.push(group("Blocks", vec![row("Total", entries.len()), row("Bytes", kb(bytes))]));
        }
        Image::Pzx(t) => {
            let (major, minor) = t.version();
            out.title = "Tape Info".into();
            out.format = format!("PZX {major}.{minor}");
            for l in t.info() {
                if let Some((k, v)) = l.split_once(": ") {
                    out.head.push(row(&format!("{k}:"), v));
                }
            }
            out.groups.push(group("Blocks", vec![row("Total", entries.len()), row("Bytes", kb(bytes))]));
        }
        Image::Dsk(fs) => {
            out.title = "+3DOS Disk Info".into();
            out.format = format!("{}, {}x{}", container(&fs.disk), fs.disk.cylinders(), fs.disk.heads());
            out.groups.push(files_group());
            out.groups.push(group("Space", vec![row("Free K", fs.free_kb())]));
            out.groups.push(group(
                "Other",
                vec![
                    row("Tracks", format!("{}x{}", fs.disk.cylinders(), fs.disk.heads())),
                    row("Format", fs.format().label()),
                ],
            ));
            if fs.read_only {
                ro = Some(None);
            }
        }
        Image::Mdos(m) => {
            let g = m.geometry();
            out.title = "MDOS Disk Info".into();
            out.format = format!("{}, {}x{}", if g.tracks == 40 { "D40" } else { "D80" }, g.tracks, g.sides);
            let label: Vec<u8> = m.label().iter().map(|&c| if c == 0 { b' ' } else { c }).collect();
            out.head.push(row("Name:", crate::zx_name_display(&label).trim()));
            out.groups.push(files_group());
            out.groups.push(group("Space", vec![row("Free K", kb(m.free_bytes() / 1024))]));
            out.groups.push(group("Other", vec![row("Tracks", format!("{}x{}", g.tracks, g.sides))]));
            if m.read_only() {
                ro = Some(None);
            }
        }
        Image::Mdr(m) => {
            out.title = "Microdrive Info".into();
            out.format = "MDR".into();
            out.head.push(row("Name:", crate::zx_name_display(&m.label()).trim()));
            out.groups.push(group("Files", vec![row("Total", entries.len())]));
            out.groups.push(group("Space", vec![row("Free K", kb(m.free_bytes() / 1024))]));
            let mut other = vec![row("Sectors", m.sectors())];
            if m.bad_sectors() > 0 {
                other.push(row("Bad", m.bad_sectors()));
            }
            if m.damaged_sectors() > 0 {
                other.push(row("Damaged", m.damaged_sectors()));
            }
            if !m.formatted() {
                other.push(row("Formatted", "no"));
            }
            out.groups.push(group("Other", other));
            if m.write_protected() {
                out.notes.push("Write-protected".into());
            } else if m.damaged() || !m.formatted() {
                ro = Some(None);
            }
        }
        Image::Bsdos(v) => {
            out.title = "BS-DOS Disk Info".into();
            out.format = if v.is_hdd() { "BS-DOS hard disk".into() } else { "BS-DOS floppy".into() };
            let label = crate::bsdos::view::shown(&v.label());
            out.head.push(row("Name:", label.trim()));
            let path = v.path_text();
            if !path.is_empty() {
                out.head.push(row("Folder:", format!("/{path}")));
            }
            out.groups.push(files_group());
            if let Some(f) = img.free_kb() {
                out.groups.push(group("Space", vec![row("Free K", num(f))]));
            }
            if let Some(g) = v.geometry() {
                out.groups.push(group(
                    "Other",
                    vec![row("Tracks", g.tracks), row("Sides", g.sides), row("Sectors", g.sectors)],
                ));
            }
        }
        Image::Mgt(m) => {
            let sam = m.entries().iter().any(|e| e.typ >= 16);
            out.title = "MGT Disk Info".into();
            out.format = match (m.form(), sam) {
                (Form::Sad, _) => "SAD, 80x2",
                (Form::Edsk, _) => "Extended DSK, 80x2",
                (Form::Mgt, true) => "MGT (SAM Coupe), 80x2",
                (Form::Mgt, false) => "MGT (+D/DISCiPLE), 80x2",
            }
            .into();
            out.groups.push(group("Files", vec![row("Total", entries.len())]));
            out.groups.push(group("Space", vec![row("Free K", kb(m.free_bytes() / 1024))]));
            out.groups.push(group("Other", vec![row("Tracks", "80x2")]));
            if m.read_only() {
                ro = Some(None);
            }
        }
        Image::Qdos(QlMedium::Win(w)) => {
            out.title = "QL Hard Disk Info".into();
            out.format = "QLWA".into();
            out.head.push(row("Name:", crate::qdos::name_text(&w.label()).trim()));
            let path = w.path_text();
            if !path.is_empty() {
                out.head.push(row("Folder:", format!("/{path}")));
            }
            out.groups.push(files_group());
            out.groups.push(group("Space", vec![row("Free K", kb(w.free_bytes() / 1024))]));
            out.groups.push(group(
                "Other",
                vec![row("Groups", num(w.groups() as u32)), row("Group size K", w.group_bytes() / 1024)],
            ));
            if w.read_only() {
                ro = Some(w.read_only_why());
            }
        }
        Image::Qdos(q) => {
            out.title = if q.is_mdv() { "QL Microdrive Info" } else { "QL Disk Info" }.into();
            out.format = match (q.is_mdv(), q.is_hd()) {
                (true, _) => "MDV".to_string(),
                (false, true) => "QDOS, HD".to_string(),
                (false, false) => "QDOS, 80x2".to_string(),
            };
            out.head.push(row("Name:", crate::qdos::name_text(&q.label()).trim()));
            out.groups.push(group("Files", vec![row("Total", entries.len())]));
            out.groups.push(group("Space", vec![row("Free K", kb(q.free_bytes() / 1024))]));
            out.groups.push(group(
                "Other",
                vec![match q.mdv() {
                    Some(m) => row("Sectors", m.sectors()),
                    None => row("Tracks", "80x2"),
                }],
            ));
            if q.read_only() {
                ro = Some(None);
            }
        }
        Image::Nex(n) => {
            out.title = "NEX Info".into();
            out.format = "NEX".into();
            out.groups.push(rows_group());
            out.notes.extend(n.header_lines());
            ro = Some(None);
        }
        Image::Cart(c) => {
            out.title = "Cartridge Info".into();
            out.format = "Cartridge".into();
            out.groups.push(rows_group());
            out.notes.extend(c.info_lines());
            ro = Some(None);
        }
        Image::Spg(s) => {
            out.title = "SPG Info".into();
            out.format = "SPG".into();
            out.groups.push(rows_group());
            out.notes.extend(s.header_lines());
            ro = Some(None);
        }
        Image::Snap(s) => {
            out.title = "Snapshot Info".into();
            out.format = s.format.name().into();
            out.groups.push(rows_group());
            out.notes.extend(s.header_lines());
            ro = Some(None);
        }
        Image::Prog(p) => {
            out.title = "Program Info".into();
            out.format = format!("{} program", p.machine.name());
            out.groups.push(rows_group());
            out.notes.extend(p.header_lines());
            ro = Some(None);
        }
        Image::Opus(o) => {
            out.title = "Opus Discovery Disk Info".into();
            out.format = format!("OPD, {}x{} tracks", o.tracks(), o.sides());
            out.head.push(row("Name:", o.label()));
            out.groups.push(group("Files", vec![row("Total", entries.len())]));
            let free = (o.free_bytes() / 1024) as u32;
            let used = (o.total_sectors() as u32 / 4).saturating_sub(free);
            out.groups.push(group("Space", vec![row("Used K", num(used)), row("Free K", num(free))]));
            out.groups.push(group("Other", vec![row("Directory sectors", o.dir_sectors()), row("Sectors", o.total_sectors())]));
            if o.lost_first() {
                out.notes.push("The first directory sector holds a copy of the boot sector: the disk record and up to 15 files are lost, the disk is read-only".into());
            }
            ro = Some(None);
        }
        Image::Kdi(k) => {
            out.title = "KDI Disk Info".into();
            out.format = format!("KDI, {} tracks", k.tracks());
            out.head.push(row("Name:", k.label()));
            out.groups.push(group("Files", vec![row("Total", entries.len())]));
            let free = (k.free_bytes() / 1024) as u32;
            let used = (k.total_blocks() as u32).saturating_sub(free);
            out.groups.push(group("Space", vec![row("Used K", num(used)), row("Free K", num(free))]));
            out.groups.push(group("Other", vec![row("Blocks", k.total_blocks())]));
            ro = Some(Some("the KDOS write rules are not known"));
        }
        Image::Hdf(h) => {
            out.title = "HDF Disk Info".into();
            out.format = format!("HDF {}.{} (+3e IDEDOS)", h.header().revision >> 4, h.header().revision & 15);
            if !h.header().model.is_empty() {
                out.head.push(row("Model:", h.header().model.clone()));
            }
            let path = h.path_text();
            if !path.is_empty() {
                out.head.push(row("Partition:", path.trim_end_matches('/')));
            }
            out.groups.push(group("Files", vec![row("Rows", h.row_count()), row("Partitions", h.top_rows().len())]));
            if let Some(free) = h.free_kb() {
                out.groups.push(group("Space", vec![row("Free K", num(free))]));
            }
            out.groups.push(group(
                "Other",
                vec![
                    row("Cylinders", h.geometry.cylinders),
                    row("Heads", h.geometry.heads),
                    row("Sectors/track", h.geometry.sectors),
                    row("Disk K", num((h.disk_bytes() / 1024).min(u64::from(u32::MAX)) as u32)),
                ],
            ));
            if h.eight_bit() {
                out.notes.push("8-bit image: sectors of 256 bytes".into());
            }
            ro = Some(Some("the +3DOS partitions are read only here"));
        }
        Image::Isdos(d) => {
            out.title = "IS-DOS Disk Info".into();
            out.format = format!("IS-DOS ({})", d.container());
            out.head.push(row("Name:", crate::zx_name_display(&d.label()).trim()));
            let path = d.path_text();
            if !path.is_empty() {
                out.head.push(row("Folder:", format!("/{path}")));
            }
            let mut f = vec![row("Total", d.total_files())];
            if d.total_folders() > 0 {
                f.push(row("Folders", d.total_folders()));
            }
            if d.broken_folders() > 0 {
                f.push(row("Unreadable", d.broken_folders()));
            }
            out.groups.push(group("Files", f));
            if let Some(free) = d.free_blocks() {
                let used = d.volume().saturating_sub(free);
                out.groups.push(group("Space", vec![row("Used K", num(used / 4)), row("Free K", num(free / 4))]));
            }
            out.groups.push(group("Other", vec![row("Blocks", num(d.volume())), row("In image", num(d.blocks()))]));
            if d.volume() > d.blocks() {
                out.notes.push("Image is shorter than the disk: files past it do not read".into());
            }
            if d.crc_error() {
                out.notes.push(CRC_NOTE.into());
            }
            ro = Some(None);
        }
    }
    if let Some(why) = ro {
        out.notes.insert(0, read_only_note(why));
    }
    out
}

/// The `File` group of the info panel for file `idx` of `img`; `name` as the
/// panel shows it. A folder gives a `Folder` group.
pub fn file_info(img: &Image, idx: usize, name: &str) -> Option<InfoGroup> {
    let e = img.entries().into_iter().nth(idx)?;
    let mut rows = vec![row("Name", name.trim_end())];
    if e.is_dir {
        return Some(group("Folder", rows));
    }
    if let Image::Isdos(d) = img {
        if let Some(r) = d.rows().get(idx) {
            if !r.date_text().is_empty() {
                rows.push(row("Date", r.date_text()));
            }
            rows.push(row("Attr", format!("{:02X}", r.attr)));
        }
        let sum = match d.sum_ok(idx) {
            Ok(Some(true)) => "ok".to_string(),
            Ok(Some(false)) => "wrong".to_string(),
            Ok(None) => "none".to_string(),
            Err(e) => e.to_string(),
        };
        rows.push(row("Checksum", sum));
    }
    if let Image::Kdi(k) = img {
        if let Some(r) = k.entries().get(idx) {
            rows.push(row("Blocks", format!("{} from {}", r.blocks, r.first)));
        }
    }
    if let Image::Opus(o) = img {
        if let Some(r) = o.entries().get(idx) {
            rows.push(row("Sectors", format!("{}-{}", r.first, r.last)));
        }
    }
    if !e.ext.trim().is_empty() {
        let trdos = matches!(img, Image::Trd(_) | Image::Fdi(_) | Image::Fdd(_) | Image::Sec(_) | Image::Scl(_));
        let kind = match (trdos, e.ext.as_str()) {
            (true, "B") => " BASIC",
            (true, "C") => " Code",
            (true, "D") => " Data",
            (true, "#") => " Print",
            _ => "",
        };
        rows.push(row("Type", format!("{}{kind}", e.ext.trim())));
    }
    match e.start {
        Some(start) => rows.push(row("Start", start)),
        None if !e.cols[0].trim().is_empty() => rows.push(row("Start", e.cols[0].trim())),
        None => {}
    }
    rows.push(row("Length", num(e.catalog_length())));
    if let Some(line) = img.basic_line(idx) {
        rows.push(row("Line", line));
    } else if e.start.is_none() && e.ext == "P" && !e.cols[2].trim().is_empty() {
        // Tape-like rows: the third column is the autostart line.
        rows.push(row("Line", e.cols[2].trim()));
    }
    if let Some(sec) = e.sectors {
        rows.push(row("Sectors", sec));
    }
    if let Some((t, s)) = img.first_pos(idx) {
        rows.push(row("First track", t));
        rows.push(row("First sector", s));
    }
    if e.deleted {
        rows.push(row("Deleted", "yes"));
    }
    Some(group("File", rows))
}
