//! Tar archives (POSIX ustar, GNU, PAX and the old V7 layout) read as a
//! [`ZipArchive`]: every regular file is a stored entry whose `local_offset` is
//! the file position of its data. Read only; links and devices are left out.

use std::fs::File;
use std::path::Path;

use super::read::{read_at, ZipArchive, ZipEntry, FLAG_UTF8};
use super::write::dos_datetime;
use crate::{cp866_to_char, Error, Result};

/// The size of a header and of the data's unit.
pub const BLOCK: usize = 512;
/// Longest GNU long name or PAX header read (longer ones are not names).
const MAX_META: u64 = 64 * 1024;

fn bad(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

/// A numeric field: octal digits padded with spaces or NULs, or GNU's base-256
/// (high bit of the first byte set). `None` when it holds anything else.
fn number(field: &[u8]) -> Option<u64> {
    if let Some((&first, rest)) = field.split_first() {
        if first & 0x80 != 0 {
            let mut v = u64::from(first & 0x7F);
            for &b in rest {
                v = v.checked_mul(256)?.checked_add(u64::from(b))?;
            }
            return Some(v);
        }
    }
    let digits = field.iter().copied().skip_while(|&b| b == b' ').take_while(|&b| b != 0 && b != b' ');
    let mut v = 0u64;
    let mut any = false;
    for b in digits {
        if !(b'0'..=b'7').contains(&b) {
            return None;
        }
        v = v.checked_mul(8)?.checked_add(u64::from(b - b'0'))?;
        any = true;
    }
    // Only padding after the digits.
    let tail_ok = field.iter().skip_while(|&&b| b == b' ').skip_while(|&&b| b.is_ascii_digit()).all(|&b| b == 0 || b == b' ');
    (tail_ok && (any || field.iter().all(|&b| b == 0 || b == b' '))).then_some(v)
}

/// Whether `h` starts with a tar header block: a name, a size and a checksum that
/// matches the block (the unsigned sum, or the signed one old tars wrote).
pub fn is_tar_head(h: &[u8]) -> bool {
    let Some(h) = h.get(..BLOCK) else { return false };
    if h[0] == 0 || number(&h[124..136]).is_none() {
        return false;
    }
    let Some(sum) = number(&h[148..156]).filter(|_| h[148..156].iter().any(u8::is_ascii_digit)) else {
        return false;
    };
    let field = 148..156;
    let unsigned: u64 = h.iter().enumerate().map(|(i, &b)| if field.contains(&i) { 32 } else { u64::from(b) }).sum();
    let signed: i64 = h.iter().enumerate().map(|(i, &b)| if field.contains(&i) { 32 } else { i64::from(b as i8) }).sum();
    sum == unsigned || i64::try_from(sum).is_ok_and(|s| s == signed)
}

/// `field` up to its first NUL.
fn cstr(field: &[u8]) -> &[u8] {
    field.iter().position(|&b| b == 0).map_or(field, |n| &field[..n])
}

/// The `path` record of a PAX extended header (`"len key=value\n"` records).
fn pax_path(data: &[u8]) -> Option<Vec<u8>> {
    let mut rest = data;
    while !rest.is_empty() {
        let sp = rest.iter().position(|&b| b == b' ')?;
        let len: usize = std::str::from_utf8(&rest[..sp]).ok()?.parse().ok()?;
        let rec = rest.get(sp + 1..len)?;
        let rec = rec.strip_suffix(b"\n").unwrap_or(rec);
        if let Some(v) = rec.strip_prefix(b"path=") {
            return Some(v.to_vec());
        }
        rest = &rest[len..];
    }
    None
}

/// The name as sn shows it (UTF-8, else CP866; `\` as `/`, no leading `./` or `/`)
/// and whether it was UTF-8.
fn decode(raw: &[u8]) -> (String, bool) {
    let (s, utf8) = match std::str::from_utf8(raw) {
        Ok(s) => (s.to_string(), true),
        Err(_) => (raw.iter().map(|&b| cp866_to_char(b)).collect(), false),
    };
    let mut s = s.replace('\\', "/");
    loop {
        if let Some(r) = s.strip_prefix("./") {
            s = r.to_string();
        } else if let Some(r) = s.strip_prefix('/') {
            s = r.to_string();
        } else {
            break;
        }
    }
    (s, utf8)
}

/// Reads the headers of the tar archive `path` (open as `f`); the data is not read.
pub(super) fn read_tar(path: &Path, f: &mut File) -> Result<ZipArchive> {
    let len = f.metadata()?.len();
    let mut entries: Vec<ZipEntry> = Vec::new();
    let mut pos = 0u64;
    // A GNU long name (`L`) or a PAX path (`x`) for the next header.
    let mut next_name: Option<Vec<u8>> = None;
    while pos + BLOCK as u64 <= len {
        let h = read_at(f, pos, BLOCK)?;
        if h.iter().all(|&b| b == 0) {
            break;
        }
        if !is_tar_head(&h) {
            return Err(bad(if pos == 0 { "not a tar archive" } else { "bad tar header" }));
        }
        let size = number(&h[124..136]).ok_or_else(|| bad("bad tar header"))?;
        let data = pos + BLOCK as u64;
        let end = data.checked_add(size).filter(|&e| e <= len).ok_or_else(|| bad("truncated tar archive"))?;
        let kind = h[156];
        match kind {
            b'L' | b'x' => {
                let meta = read_at(f, data, size.min(MAX_META) as usize)?;
                next_name = if kind == b'L' { Some(cstr(&meta).to_vec()) } else { pax_path(&meta).or(next_name) };
            }
            b'K' | b'g' => {}
            _ => {
                let raw = next_name.take().unwrap_or_else(|| {
                    let name = cstr(&h[0..100]);
                    let prefix = cstr(&h[345..500]);
                    if &h[257..262] == b"ustar" && !prefix.is_empty() {
                        [prefix, b"/", name].concat()
                    } else {
                        name.to_vec()
                    }
                });
                let (mut name, utf8) = decode(&raw);
                let file = matches!(kind, 0 | b'0' | b'7') && !name.ends_with('/');
                let is_dir = kind == b'5' || (matches!(kind, 0 | b'0') && name.ends_with('/'));
                if is_dir && !name.ends_with('/') {
                    name.push('/');
                }
                if (file || is_dir) && name != "/" && !name.is_empty() {
                    let (dos_time, dos_date) = dos_datetime(number(&h[136..148]).unwrap_or(0));
                    let size = if file { size } else { 0 };
                    entries.push(ZipEntry {
                        index: entries.len(),
                        raw_name: raw,
                        name,
                        is_dir,
                        method: 0,
                        flags: if utf8 { FLAG_UTF8 } else { 0 },
                        crc: 0,
                        comp_size: size,
                        size,
                        dos_time,
                        dos_date,
                        local_offset: data,
                    });
                }
            }
        }
        pos = end.div_ceil(BLOCK as u64) * BLOCK as u64;
    }
    if pos == 0 && len > 0 {
        return Err(bad("not a tar archive"));
    }
    Ok(ZipArchive::tar(path, entries, len))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A ustar header for `name` of `size` bytes of `kind`, checksum filled in.
    pub(crate) fn header(name: &str, size: usize, kind: u8) -> Vec<u8> {
        let mut h = vec![0u8; BLOCK];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000644");
        h[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
        h[136..147].copy_from_slice(b"14000000000");
        h[156] = kind;
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        h
    }

    /// A tar of `(name, data, kind)` entries, ended by two zero blocks.
    pub(crate) fn tar(items: &[(&str, &[u8], u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data, kind) in items {
            out.extend(header(name, data.len(), *kind));
            out.extend(*data);
            out.resize(out.len().div_ceil(BLOCK) * BLOCK, 0);
        }
        out.extend([0u8; 2 * BLOCK]);
        out
    }

    #[test]
    fn numbers_octal_and_base256() {
        assert_eq!(number(b"00000001750\0"), Some(1000));
        assert_eq!(number(b"   1750 \0\0\0\0"), Some(1000));
        assert_eq!(number(b"\0\0\0\0"), Some(0));
        assert_eq!(number(&[0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x00]), Some(256));
        assert_eq!(number(b"12x4"), None);
        assert_eq!(number(b"0009"), None);
    }

    #[test]
    fn a_header_is_known_by_its_checksum() {
        let h = header("a.trd", 10, b'0');
        assert!(is_tar_head(&h));
        let mut broken = h.clone();
        broken[0] = b'b';
        assert!(!is_tar_head(&broken));
        assert!(!is_tar_head(&[0u8; BLOCK]));
        assert!(!is_tar_head(&h[..100]));
    }

    #[test]
    fn pax_records() {
        let rec = b"30 mtime=1432668921.098285006\n22 path=dir/long name\n";
        assert_eq!(pax_path(rec), Some(b"dir/long name".to_vec()));
        assert_eq!(pax_path(b"20 mtime=1432668921\n"), None);
    }

    #[test]
    fn names_are_decoded_and_cleaned() {
        assert_eq!(decode(b"./GAMES/a.trd"), ("GAMES/a.trd".to_string(), true));
        assert_eq!(decode(b"/x\\y.tap"), ("x/y.tap".to_string(), true));
        assert_eq!(decode(&[0x8F, 0xE0, b'.', b't', b'r', b'd']), ("Пр.trd".to_string(), false));
    }
}

#[cfg(test)]
mod archive_tests {
    use super::tests::{header, tar};
    use super::*;
    use crate::zip::{is_zip_file, replace_entry};

    fn temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sn-tar-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn a_tar_opens_as_an_archive() {
        let big = vec![7u8; 1000];
        let bytes = tar(&[("WOLF/", b"", b'5'), ("WOLF/WOLF.BAS", b"10 RUN", b'0'), ("WOLF/LEVEL06/MAP.DAT", &big, b'0'), ("WOLF/link", b"", b'2')]);
        let p = temp("WOLF2026.TAR", &bytes);
        assert!(is_zip_file(&p));
        let z = ZipArchive::open(&p).unwrap();
        let names: Vec<&str> = z.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["WOLF/", "WOLF/WOLF.BAS", "WOLF/LEVEL06/MAP.DAT"]);
        let top = z.list("");
        assert_eq!((top.len(), top[0].name.as_str(), top[0].is_dir), (1, "WOLF", true));
        let inner: Vec<(String, bool)> = z.list("WOLF/").into_iter().map(|i| (i.name, i.is_dir)).collect();
        assert_eq!(inner, [("WOLF.BAS".to_string(), false), ("LEVEL06".to_string(), true)]);
        assert_eq!(z.read_entry(1).unwrap(), b"10 RUN");
        assert_eq!(z.read_entry(2).unwrap(), big);
        let mut s = Vec::new();
        z.entry_reader(2).unwrap().read_to_end(&mut s).unwrap();
        assert_eq!(s, big);
        let e = &z.entries[1];
        assert!(replace_entry(&p, &e.raw_name, e.crc, e.size, b"x").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), bytes);
    }

    #[test]
    fn long_names_and_prefixes() {
        let long = format!("{}/game.tap", "d".repeat(120));
        let mut bytes = header("././@LongLink", long.len() + 1, b'L');
        bytes.extend(long.as_bytes());
        bytes.push(0);
        bytes.resize(bytes.len().div_ceil(BLOCK) * BLOCK, 0);
        let mut h = header("game.tap", 3, b'0');
        h[345..348].copy_from_slice(b"pre");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        bytes.extend(header("x.tap", 0, b'0'));
        bytes.extend(h);
        bytes.extend(b"abc");
        bytes.resize(bytes.len().div_ceil(BLOCK) * BLOCK + 2 * BLOCK, 0);
        let p = temp("long.tar", &bytes);
        let z = ZipArchive::open(&p).unwrap();
        let names: Vec<&str> = z.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, [long.as_str(), "pre/game.tap"]);
        assert_eq!(z.read_entry(1).unwrap(), b"abc");
    }

    #[test]
    fn broken_tars_are_refused() {
        let mut bytes = tar(&[("a.trd", &[1u8; 600], b'0')]);
        bytes.truncate(BLOCK + 100);
        assert!(ZipArchive::open(&temp("cut.tar", &bytes)).is_err());
        assert!(ZipArchive::open(&temp("junk.tar", &[b'x'; 1024])).is_err());
        assert!(!is_zip_file(&temp("junk.bin", &[b'x'; 1024])));
    }

    use std::io::Read;
}
