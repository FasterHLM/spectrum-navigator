//! The local index of ZXDB: the software of the dump with what the panel shows
//! (title, year, machine, genre, availability, publishers, authors, and the
//! files to download), kept in one small file. Built from the dump by
//! [`super::build`], read at start without the network.
//!
//! File format (all numbers are LEB128 varints, a string is its byte length
//! and its UTF-8): `ZXDBIDX`, the format byte, the dump's date (a string), then
//! the deflated body: the string table (shared texts: machines, genres, names,
//! kinds, release labels; string 0 is empty), the entries (sorted by id; each:
//! id as the step from the one before, title, year, machine, genre,
//! availability, publishers, authors, files), where a file is path, size,
//! kind, release label and machine.

use std::collections::HashMap;
use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

const MAGIC: &[u8] = b"ZXDBIDX";
/// Bumped when the layout changes: an older file is asked for again.
pub const FORMAT: u8 = 1;
/// Largest index taken (it is a few megabytes).
pub const MAX_INDEX: u64 = 64 << 20;

/// A program of the index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    pub title: String,
    /// The year of the first release (0: unknown).
    pub year: u16,
    /// Strings of the table (0: none): `ZX-Spectrum 48K`, `Arcade Game: Maze`, `Available`.
    pub machine: u32,
    pub genre: u32,
    pub avail: u32,
    /// Names, in the order ZXDB gives.
    pub publishers: Vec<u32>,
    pub authors: Vec<u32>,
    pub files: Vec<FileRec>,
}

/// A file to download of a release of a program.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileRec {
    /// `/pub/sinclair/games/h/HeadOverHeels.tzx.zip` or `/zxdb/sinclair/entries/0002259/x.zip`.
    pub path: String,
    /// Bytes (0: not given).
    pub size: u32,
    /// `Tape image`.
    pub kind: u32,
    /// `Ocean Software Ltd, 1987`.
    pub release: u32,
    /// The machine the file is for (`ZX-Spectrum 128K`), 0 when ZXDB gives none.
    pub machine: u32,
}

/// What a machine folder of the root holds: its name and the machine types
/// (as ZXDB names them) of its programs. A type may be in several folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub name: &'static str,
    pub types: &'static [&'static str],
}

/// The folders of the root, in order. `Other machines` also takes programs of
/// no or an unknown type.
pub const GROUPS: [Group; 7] = [
    Group { name: "ZX Spectrum 48K", types: &["ZX-Spectrum 16K", "ZX-Spectrum 16K/48K", "ZX-Spectrum 48K", "ZX-Spectrum 48K/128K"] },
    Group {
        name: "ZX Spectrum 128K",
        types: &[
            "ZX-Spectrum 48K/128K",
            "ZX-Spectrum 128K",
            "ZX-Spectrum 128K (load in USR0 mode)",
            "ZX-Spectrum 128 +2",
            "ZX-Spectrum 128 +2A/+3",
            "ZX-Spectrum 128 +2B",
            "ZX-Spectrum 128 +3",
        ],
    },
    Group { name: "Pentagon, Scorpion", types: &["Pentagon 128", "Scorpion", "ATM", "Baltic", "ZX-Evolution"] },
    Group { name: "ZX Spectrum Next, ZX-UNO", types: &["ZX-Spectrum Next", "ZX-UNO"] },
    Group { name: "Timex, TK90X", types: &["Timex TC2048", "Timex Tx2068", "Timex TC2048/Tx2068", "TK90X/TK95"] },
    Group { name: "ZX80, ZX81", types: &["ZX80", "ZX81 1K", "ZX81 2K", "ZX81 16K", "ZX81 16K/32K", "ZX81 32K", "ZX81 64K"] },
    Group { name: "Other machines", types: &[] },
];

/// The index of the group `Other machines`.
const OTHER: usize = GROUPS.len() - 1;

/// The software of ZXDB.
#[derive(Debug, Default)]
pub struct Index {
    /// The dump's date (`2026-11-26`).
    pub stamp: String,
    strs: Vec<String>,
    /// By id.
    pub entries: Vec<Entry>,
    /// Entries (positions in `entries`) of each group, by title.
    groups: Vec<Vec<u32>>,
    by_id: HashMap<u32, u32>,
}

/// Interns strings into a table (for the builder).
#[derive(Debug, Default)]
pub struct Strings {
    pub list: Vec<String>,
    map: HashMap<String, u32>,
}

impl Strings {
    pub fn new() -> Strings {
        Strings { list: vec![String::new()], map: HashMap::new() }
    }

    /// The number of `s` (0 for empty).
    pub fn id(&mut self, s: &str) -> u32 {
        if s.is_empty() {
            return 0;
        }
        if let Some(&i) = self.map.get(s) {
            return i;
        }
        let i = self.list.len() as u32;
        self.list.push(s.to_string());
        self.map.insert(s.to_string(), i);
        i
    }
}

/// The sort key of a title: lower case, no accents to speak of.
fn sort_key(title: &str) -> String {
    title.chars().flat_map(char::to_lowercase).collect()
}

/// The letter folder of a title: `#` for anything but a Latin letter or a
/// digit (the first character decides; accented Latin letters count as theirs),
/// `0-9` for a digit, else `A`..`Z`.
pub fn letter_of(title: &str) -> String {
    let c = title.trim_start().chars().next().unwrap_or(' ');
    if c.is_ascii_alphabetic() {
        return c.to_ascii_uppercase().to_string();
    }
    if c.is_ascii_digit() {
        return "0-9".into();
    }
    let base = match c {
        'À'..='Å' | 'à'..='å' => 'A',
        'Ç' | 'ç' => 'C',
        'È'..='Ë' | 'è'..='ë' => 'E',
        'Ì'..='Ï' | 'ì'..='ï' => 'I',
        'Ñ' | 'ñ' => 'N',
        'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' => 'O',
        'Ù'..='Ü' | 'ù'..='ü' => 'U',
        'Ý' | 'ý' | 'ÿ' => 'Y',
        'Š' | 'š' | 'Ś' | 'ś' => 'S',
        'Ž' | 'ž' | 'Ź' | 'ź' | 'Ż' | 'ż' => 'Z',
        'Č' | 'č' | 'Ć' | 'ć' => 'C',
        'Ł' | 'ł' => 'L',
        _ => return "#".into(),
    };
    base.to_string()
}

impl Index {
    /// An index of `entries` (any order) with the string table `strs`.
    pub fn new(stamp: String, strs: Vec<String>, mut entries: Vec<Entry>) -> Index {
        entries.sort_by_key(|e| e.id);
        entries.dedup_by_key(|e| e.id);
        let mut ix = Index { stamp, strs, entries, groups: Vec::new(), by_id: HashMap::new() };
        if ix.strs.is_empty() {
            ix.strs.push(String::new());
        }
        ix.finish();
        ix
    }

    /// The groups and the lookup by id.
    fn finish(&mut self) {
        self.by_id = self.entries.iter().enumerate().map(|(i, e)| (e.id, i as u32)).collect();
        let mut groups: Vec<Vec<u32>> = vec![Vec::new(); GROUPS.len()];
        for (i, e) in self.entries.iter().enumerate() {
            let m = self.str(e.machine);
            let mut any = false;
            for (g, grp) in GROUPS.iter().enumerate().take(OTHER) {
                if grp.types.contains(&m) {
                    groups[g].push(i as u32);
                    any = true;
                }
            }
            if !any {
                groups[OTHER].push(i as u32);
            }
        }
        for g in &mut groups {
            g.sort_by_cached_key(|&i| (sort_key(&self.entries[i as usize].title), self.entries[i as usize].id));
        }
        self.groups = groups;
    }

    pub fn str(&self, i: u32) -> &str {
        self.strs.get(i as usize).map_or("", String::as_str)
    }

    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.by_id.get(&id).and_then(|&i| self.entries.get(i as usize))
    }

    pub fn names(&self, ids: &[u32]) -> Vec<String> {
        ids.iter().map(|&i| self.str(i).to_string()).filter(|s| !s.is_empty()).collect()
    }

    /// How many files all programs have.
    pub fn file_count(&self) -> usize {
        self.entries.iter().map(|e| e.files.len()).sum()
    }

    /// The programs of group `g` (title order), all or those of `letter` (`#`, `0-9`, `A`..`Z`).
    pub fn programs(&self, g: usize, letter: Option<&str>) -> Vec<&Entry> {
        let Some(list) = self.groups.get(g) else { return Vec::new() };
        list.iter().map(|&i| &self.entries[i as usize]).filter(|e| letter.is_none_or(|l| letter_of(&e.title) == l)).collect()
    }

    /// How many programs group `g` has.
    pub fn group_len(&self, g: usize) -> usize {
        self.groups.get(g).map_or(0, Vec::len)
    }

    /// The letters group `g` has programs under, in order (`#`, `0-9`, `A`..`Z`) with their counts.
    pub fn letters(&self, g: usize) -> Vec<(String, usize)> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for e in self.programs(g, None) {
            *counts.entry(letter_of(&e.title)).or_default() += 1;
        }
        let mut order = vec!["#".to_string(), "0-9".to_string()];
        order.extend(('A'..='Z').map(|c| c.to_string()));
        order.into_iter().filter_map(|l| counts.get(&l).map(|&n| (l, n))).collect()
    }

    /// Programs whose title has `text` in it (any case), of group `g` or all
    /// (then each once, by title); at most `max`, and how many there are in all.
    pub fn search(&self, text: &str, g: Option<usize>, max: usize) -> (Vec<&Entry>, usize) {
        let needle = sort_key(text.trim());
        let hit = |e: &&Entry| sort_key(&e.title).contains(&needle);
        let mut found: Vec<&Entry> = match g {
            Some(g) => self.programs(g, None).into_iter().filter(hit).collect(),
            None => self.entries.iter().filter(hit).collect(),
        };
        if g.is_none() {
            found.sort_by_cached_key(|e| (sort_key(&e.title), e.id));
        }
        let total = found.len();
        found.truncate(max);
        (found, total)
    }

    // ------------------------------------------------------------ the file

    /// The index as a file's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        put(&mut body, self.strs.len() as u64);
        for s in &self.strs {
            put_str(&mut body, s);
        }
        put(&mut body, self.entries.len() as u64);
        let mut last = 0u32;
        for e in &self.entries {
            put(&mut body, u64::from(e.id - last));
            last = e.id;
            put_str(&mut body, &e.title);
            for n in [e.year as u64, e.machine as u64, e.genre as u64, e.avail as u64] {
                put(&mut body, n);
            }
            for list in [&e.publishers, &e.authors] {
                put(&mut body, list.len() as u64);
                for &n in list {
                    put(&mut body, n as u64);
                }
            }
            put(&mut body, e.files.len() as u64);
            for f in &e.files {
                put_str(&mut body, &f.path);
                for n in [f.size as u64, f.kind as u64, f.release as u64, f.machine as u64] {
                    put(&mut body, n);
                }
            }
        }
        let mut out = MAGIC.to_vec();
        out.push(FORMAT);
        put_str(&mut out, &self.stamp);
        let mut enc = DeflateEncoder::new(out, Compression::best());
        // Writing to memory does not fail.
        let _ = enc.write_all(&body);
        enc.finish().unwrap_or_default()
    }

    /// Reads a file made by [`Index::encode`].
    pub fn decode(bytes: &[u8]) -> Result<Index, String> {
        let bad = || "The ZXDB index is damaged: update the database".to_string();
        let head = bytes.get(..MAGIC.len() + 1).ok_or_else(bad)?;
        if &head[..MAGIC.len()] != MAGIC {
            return Err(bad());
        }
        if head[MAGIC.len()] != FORMAT {
            return Err("The ZXDB index is of another version: update the database".into());
        }
        let mut cur = Cur { b: &bytes[MAGIC.len() + 1..] };
        let stamp = cur.str().ok_or_else(bad)?;
        let mut body = Vec::new();
        DeflateDecoder::new(cur.b).take(MAX_INDEX).read_to_end(&mut body).map_err(|_| bad())?;
        let mut c = Cur { b: &body };
        let n = c.num().ok_or_else(bad)? as usize;
        // Each string takes a byte at least: a claim beyond the data is a lie.
        if n > body.len() {
            return Err(bad());
        }
        let mut strs = Vec::with_capacity(n);
        for _ in 0..n {
            strs.push(c.str().ok_or_else(bad)?);
        }
        let count = c.num().ok_or_else(bad)? as usize;
        if count > body.len() {
            return Err(bad());
        }
        let mut entries = Vec::with_capacity(count);
        let mut id = 0u32;
        let idx = |v: u64| -> Option<u32> { u32::try_from(v).ok().filter(|&i| (i as usize) < n) };
        for _ in 0..count {
            id = id.checked_add(u32::try_from(c.num().ok_or_else(bad)?).map_err(|_| bad())?).ok_or_else(bad)?;
            let title = c.str().ok_or_else(bad)?;
            let year = u16::try_from(c.num().ok_or_else(bad)?).map_err(|_| bad())?;
            let machine = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
            let genre = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
            let avail = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
            let mut lists: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
            for l in &mut lists {
                let k = c.num().ok_or_else(bad)? as usize;
                if k > body.len() {
                    return Err(bad());
                }
                for _ in 0..k {
                    l.push(idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?);
                }
            }
            let [publishers, authors] = lists;
            let k = c.num().ok_or_else(bad)? as usize;
            if k > body.len() {
                return Err(bad());
            }
            let mut files = Vec::with_capacity(k);
            for _ in 0..k {
                let path = c.str().ok_or_else(bad)?;
                let size = u32::try_from(c.num().ok_or_else(bad)?).map_err(|_| bad())?;
                let kind = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
                let release = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
                let machine = idx(c.num().ok_or_else(bad)?).ok_or_else(bad)?;
                files.push(FileRec { path, size, kind, release, machine });
            }
            entries.push(Entry { id, title, year, machine, genre, avail, publishers, authors, files });
        }
        if !c.b.is_empty() {
            return Err(bad());
        }
        Ok(Index::new(stamp, strs, entries))
    }
}

pub(in crate::zxart) fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push((n as u8 & 0x7f) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub(in crate::zxart) fn put_str(out: &mut Vec<u8>, s: &str) {
    put(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

pub(in crate::zxart) struct Cur<'a> {
    pub b: &'a [u8],
}

impl Cur<'_> {
    pub fn num(&mut self) -> Option<u64> {
        let mut n = 0u64;
        let mut shift = 0;
        loop {
            let (&b, rest) = self.b.split_first()?;
            self.b = rest;
            if shift > 63 {
                return None;
            }
            n |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Some(n);
            }
            shift += 7;
        }
    }

    pub fn str(&mut self) -> Option<String> {
        let n = usize::try_from(self.num()?).ok()?;
        if n > self.b.len() {
            return None;
        }
        let (s, rest) = self.b.split_at(n);
        self.b = rest;
        String::from_utf8(s.to_vec()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn sample() -> Index {
        let mut s = Strings::new();
        let (m48, m128, g, av) = (s.id("ZX-Spectrum 48K"), s.id("ZX-Spectrum 128K"), s.id("Arcade Game: Maze"), s.id("Available"));
        let (p, t) = (s.id("Ocean Software Ltd"), s.id("Tape image"));
        let rel = s.id("Ocean Software Ltd, 1987");
        let file = |path: &str| FileRec { path: path.into(), size: 1234, kind: t, release: rel, machine: m48 };
        let e = |id, title: &str, machine| Entry {
            id,
            title: title.into(),
            year: 1987,
            machine,
            genre: g,
            avail: av,
            publishers: vec![p],
            authors: vec![],
            files: vec![file(&format!("/pub/{id}.tzx.zip"))],
        };
        Index::new(
            "2026-11-26".into(),
            s.list,
            vec![e(30, "Head over Heels", m48), e(10, "3D Deathchase", m48), e(20, "Élite", m128), e(40, "'Allo 'Allo", 0), e(50, "Zub", m128)],
        )
    }

    #[test]
    fn varints_and_the_file_round_trip() {
        let ix = sample();
        let bytes = ix.encode();
        let back = Index::decode(&bytes).unwrap();
        assert_eq!(back.stamp, "2026-11-26");
        assert_eq!(back.entries, ix.entries);
        assert_eq!(back.str(back.entries[0].machine), "ZX-Spectrum 48K");
        assert!(bytes.len() < 400, "{}", bytes.len());
    }

    #[test]
    fn damaged_files_are_refused() {
        let bytes = sample().encode();
        assert!(Index::decode(b"").is_err());
        assert!(Index::decode(b"ZXDBIDX").is_err());
        assert!(Index::decode(&bytes[..bytes.len() / 2]).is_err());
        let mut v = bytes.clone();
        v[7] = 99;
        assert!(Index::decode(&v).unwrap_err().contains("version"));
        let mut v = bytes;
        let n = v.len();
        v[n - 3] ^= 0x55;
        // Flipped bits in the deflated body: an error or a different index, never a panic.
        let _ = Index::decode(&v);
        assert!(Index::decode(b"ZXDBIDX\x01\x00garbage").is_err());
    }

    #[test]
    fn groups_letters_and_search() {
        let ix = sample();
        assert_eq!(ix.group_len(0), 2);
        let t: Vec<&str> = ix.programs(0, None).iter().map(|e| e.title.as_str()).collect();
        assert_eq!(t, ["3D Deathchase", "Head over Heels"]);
        // 128K: Élite, Zub; no machine: Other.
        assert_eq!(ix.programs(1, None).len(), 2);
        assert_eq!(ix.programs(6, None)[0].title, "'Allo 'Allo");
        assert_eq!(ix.letters(1), [("E".to_string(), 1), ("Z".to_string(), 1)]);
        assert_eq!(ix.letters(0), [("0-9".to_string(), 1), ("H".to_string(), 1)]);
        assert_eq!(ix.letters(6), [("#".to_string(), 1)]);
        assert_eq!(ix.programs(0, Some("H")).len(), 1);
        let (f, total) = ix.search("HEAD", None, 10);
        assert_eq!((f.len(), total, f[0].id), (1, 1, 30));
        let (f, total) = ix.search("e", None, 1);
        assert_eq!((f.len(), total), (1, 3));
        assert_eq!(ix.entry(20).unwrap().title, "Élite");
        assert!(ix.entry(21).is_none());
    }

    #[test]
    fn letters_of_titles() {
        for (t, l) in [("Abu Simbel", "A"), ("  zub", "Z"), ("1942", "0-9"), ("Élite", "E"), ("'Allo", "#"), ("Ёж", "#"), ("", "#"), ("Łódź", "L")] {
            assert_eq!(letter_of(t), l, "{t}");
        }
    }
}
