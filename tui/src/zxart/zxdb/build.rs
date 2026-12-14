//! The index from the dump: the tables read ([`super::dump`]) and joined.
//!
//! Tables and columns used (names as the dump's `INSERT` lists them; a table or
//! column that is missing is an error naming it):
//! - `machinetypes`, `genretypes`, `availabletypes`, `filetypes`: `id`, `text`;
//! - `entries`: `id`, `title`, `machinetype_id`, `genretype_id`, `availabletype_id`;
//! - `releases`: `entry_id`, `release_seq`, `release_year`;
//! - `publishers`: `entry_id`, `release_seq`, `label_id`, `publisher_seq`;
//! - `authors`: `entry_id`, `label_id`, `author_seq`;
//! - `labels`: `id`, `name` (only the ones used);
//! - `downloads`: `entry_id`, `release_seq`, `file_link`, `file_size`,
//!   `filetype_id`, `machinetype_id` (only links in `/pub/` and `/zxdb/`).
//!
//! Programs are the entries that are not books, hardware, magazines or
//! advertising (by their genre); their files the tape and disk images,
//! snapshots, archives and the like ([`KINDS`]), not pictures, inlays or texts.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::dump::{self, Sink, Val};
use super::index::{Entry, FileRec, Index, Strings};

/// The kinds of file (`filetypes.text`) a program offers.
pub const KINDS: [&str; 11] = [
    "Tape image",
    "Disk image",
    "Snapshot image",
    "Archive file",
    "Covertape version",
    "BUGFIX tape image",
    "ZX81 archive file",
    "Computer/ZX Interface 2 cartridge ROM image dump",
    "DOCK cartridge ROM image dump",
    "RZX playback file",
    "POK pokes file",
];

/// Genres (by the start of their text) of entries that are no programs.
const NOT_SOFTWARE: [&str; 6] = ["Book", "Hardware", "E-Book", "Electronic Magazine", "Advertising", "Box Set"];

/// Rows read, by table.
#[derive(Default)]
struct Raw {
    machines: HashMap<i64, String>,
    genres: HashMap<i64, String>,
    avail: HashMap<String, String>,
    kinds: HashMap<i64, String>,
    labels: HashMap<u32, String>,
    entries: Vec<RawEntry>,
    /// (entry, release) -> year.
    years: HashMap<(u32, u16), u16>,
    /// (entry, release, label, publisher_seq)
    publishers: Vec<(u32, u16, u32, u16)>,
    /// (entry, label, author_seq)
    authors: Vec<(u32, u32, u16)>,
    files: Vec<RawFile>,
}

struct RawEntry {
    id: u32,
    title: String,
    machine: Option<i64>,
    genre: Option<i64>,
    avail: Option<String>,
}

struct RawFile {
    entry: u32,
    release: u16,
    path: String,
    size: u32,
    kind: i64,
    machine: Option<i64>,
}

/// Which table's rows come now, and where their columns are.
enum Cur {
    None,
    Lookup(&'static str, [usize; 2]),
    Entries([usize; 5]),
    Releases([usize; 3]),
    Publishers([usize; 4]),
    Authors([usize; 3]),
    Labels([usize; 2]),
    Downloads([usize; 6]),
}

struct Builder {
    raw: Raw,
    cur: Cur,
    /// Tables seen with rows, to name one that is missing.
    seen: HashSet<&'static str>,
}

const TABLES: [&str; 10] =
    ["machinetypes", "genretypes", "availabletypes", "filetypes", "entries", "releases", "publishers", "authors", "labels", "downloads"];

fn pick<const N: usize>(table: &str, cols: &[String], want: [&str; N]) -> Result<[usize; N], String> {
    let mut out = [0; N];
    for (i, w) in want.iter().enumerate() {
        out[i] = cols.iter().position(|c| c == w).ok_or_else(|| format!("The dump has no column {w} in table {table}"))?;
    }
    Ok(out)
}

fn u32_of(v: &Val) -> Option<u32> {
    v.int().and_then(|n| u32::try_from(n).ok())
}

fn u16_of(v: &Val) -> Option<u16> {
    v.int().and_then(|n| u16::try_from(n).ok())
}

impl Sink for Builder {
    fn want(&mut self, table: &str, cols: &[String]) -> Result<bool, String> {
        let Some(name) = TABLES.iter().copied().find(|t| *t == table) else { return Ok(false) };
        self.cur = match name {
            "machinetypes" => Cur::Lookup("machinetypes", pick(name, cols, ["id", "text"])?),
            "genretypes" => Cur::Lookup("genretypes", pick(name, cols, ["id", "text"])?),
            "availabletypes" => Cur::Lookup("availabletypes", pick(name, cols, ["id", "text"])?),
            "filetypes" => Cur::Lookup("filetypes", pick(name, cols, ["id", "text"])?),
            "entries" => Cur::Entries(pick(name, cols, ["id", "title", "machinetype_id", "genretype_id", "availabletype_id"])?),
            "releases" => Cur::Releases(pick(name, cols, ["entry_id", "release_seq", "release_year"])?),
            "publishers" => Cur::Publishers(pick(name, cols, ["entry_id", "release_seq", "label_id", "publisher_seq"])?),
            "authors" => Cur::Authors(pick(name, cols, ["entry_id", "label_id", "author_seq"])?),
            "labels" => Cur::Labels(pick(name, cols, ["id", "name"])?),
            "downloads" => Cur::Downloads(pick(name, cols, ["entry_id", "release_seq", "file_link", "file_size", "filetype_id", "machinetype_id"])?),
            _ => return Ok(false),
        };
        self.seen.insert(name);
        Ok(true)
    }

    fn row(&mut self, v: &[Val]) -> Result<(), String> {
        let raw = &mut self.raw;
        let get = |i: usize| v.get(i).unwrap_or(&Val::Null);
        match &self.cur {
            Cur::None => {}
            Cur::Lookup(table, [id, text]) => {
                let Some(t) = get(*text).text() else { return Ok(()) };
                match *table {
                    "availabletypes" => {
                        if let Some(k) = get(*id).show() {
                            raw.avail.insert(k, t.to_string());
                        }
                    }
                    t_name => {
                        let Some(k) = get(*id).int() else { return Ok(()) };
                        match t_name {
                            "machinetypes" => raw.machines.insert(k, t.to_string()),
                            "genretypes" => raw.genres.insert(k, t.to_string()),
                            _ => raw.kinds.insert(k, t.to_string()),
                        };
                    }
                }
            }
            Cur::Entries([id, title, machine, genre, avail]) => {
                let (Some(id), Some(title)) = (u32_of(get(*id)), get(*title).text()) else { return Ok(()) };
                raw.entries.push(RawEntry { id, title: title.trim().to_string(), machine: get(*machine).int(), genre: get(*genre).int(), avail: get(*avail).show() });
            }
            Cur::Releases([entry, seq, year]) => {
                if let (Some(e), Some(s), Some(y)) = (u32_of(get(*entry)), u16_of(get(*seq)), u16_of(get(*year))) {
                    if y > 0 {
                        raw.years.insert((e, s), y);
                    }
                }
            }
            Cur::Publishers([entry, seq, label, pseq]) => {
                if let (Some(e), Some(s), Some(l), Some(p)) = (u32_of(get(*entry)), u16_of(get(*seq)), u32_of(get(*label)), u16_of(get(*pseq))) {
                    raw.publishers.push((e, s, l, p));
                }
            }
            Cur::Authors([entry, label, seq]) => {
                if let (Some(e), Some(l)) = (u32_of(get(*entry)), u32_of(get(*label))) {
                    raw.authors.push((e, l, u16_of(get(*seq)).unwrap_or(0)));
                }
            }
            Cur::Labels([id, name]) => {
                if let (Some(i), Some(n)) = (u32_of(get(*id)), get(*name).text()) {
                    raw.labels.insert(i, n.trim().to_string());
                }
            }
            Cur::Downloads([entry, seq, link, size, kind, machine]) => {
                let Some(path) = get(*link).text().filter(|p| p.starts_with("/pub/") || p.starts_with("/zxdb/")) else { return Ok(()) };
                let (Some(e), Some(k)) = (u32_of(get(*entry)), get(*kind).int()) else { return Ok(()) };
                raw.files.push(RawFile {
                    entry: e,
                    release: u16_of(get(*seq)).unwrap_or(0),
                    path: path.to_string(),
                    size: u32_of(get(*size)).unwrap_or(0),
                    kind: k,
                    machine: get(*machine).int(),
                });
            }
        }
        Ok(())
    }
}

/// The text of a release: `Publisher, Publisher, 1987`.
fn release_label(names: &[String], year: Option<u16>) -> String {
    let mut s = names.join(", ");
    if let Some(y) = year {
        if s.is_empty() {
            s = y.to_string();
        } else {
            s = format!("{s}, {y}");
        }
    }
    s
}

/// The index of the dump read from `r`, dated `stamp`. `progress` hears the
/// bytes read and stops the build by returning false.
pub fn build<R: std::io::Read>(r: R, stamp: &str, progress: &mut dyn FnMut(u64) -> bool) -> Result<Index, String> {
    let mut b = Builder { raw: Raw::default(), cur: Cur::None, seen: HashSet::new() };
    dump::read(r, &mut b, progress)?;
    for t in ["entries", "downloads", "labels", "publishers", "machinetypes", "genretypes", "availabletypes", "filetypes"] {
        if !b.seen.contains(t) {
            return Err(format!("This is not the ZXDB dump: no rows of table {t}"));
        }
    }
    let raw = b.raw;
    let mut strs = Strings::new();

    // Publishers by (entry, release), in their order.
    let mut pubs: HashMap<(u32, u16), Vec<(u16, u32)>> = HashMap::new();
    for &(e, s, l, p) in &raw.publishers {
        pubs.entry((e, s)).or_default().push((p, l));
    }
    let names_of = |list: &[(u16, u32)]| -> Vec<String> {
        let mut sorted = list.to_vec();
        sorted.sort();
        let mut out: Vec<String> = Vec::new();
        for (_, l) in sorted {
            if let Some(n) = raw.labels.get(&l).filter(|n| !n.is_empty()) {
                if !out.contains(n) {
                    out.push(n.clone());
                }
            }
        }
        out
    };
    // The releases of each entry (for the first one with a publisher or year).
    let mut seqs: HashMap<u32, Vec<u16>> = HashMap::new();
    for (e, s) in pubs.keys().chain(raw.years.keys()) {
        seqs.entry(*e).or_default().push(*s);
    }
    for v in seqs.values_mut() {
        v.sort_unstable();
        v.dedup();
    }
    let mut authors: HashMap<u32, Vec<(u16, u32)>> = HashMap::new();
    for &(e, l, s) in &raw.authors {
        authors.entry(e).or_default().push((s, l));
    }
    let mut files: HashMap<u32, Vec<&RawFile>> = HashMap::new();
    for f in &raw.files {
        if raw.kinds.get(&f.kind).is_some_and(|k| KINDS.contains(&k.as_str())) {
            files.entry(f.entry).or_default().push(f);
        }
    }

    let mut entries = Vec::new();
    let mut ids = HashSet::new();
    for e in &raw.entries {
        let genre = e.genre.and_then(|g| raw.genres.get(&g)).map_or("", String::as_str);
        if NOT_SOFTWARE.iter().any(|p| genre.starts_with(p)) || e.title.is_empty() || !ids.insert(e.id) {
            continue;
        }
        let machine = e.machine.and_then(|m| raw.machines.get(&m)).map_or("", String::as_str);
        let avail = e.avail.as_ref().and_then(|a| raw.avail.get(a)).map_or("", String::as_str);
        let rel = seqs.get(&e.id).map_or(&[][..], Vec::as_slice);
        // The year of the original release, else the earliest known.
        let year = raw.years.get(&(e.id, 0)).copied().or_else(|| rel.iter().filter_map(|s| raw.years.get(&(e.id, *s))).min().copied());
        // The publishers of the original release, else of the first that has any.
        let first = pubs.get(&(e.id, 0)).map(|l| names_of(l)).filter(|n| !n.is_empty()).or_else(|| rel.iter().find_map(|s| pubs.get(&(e.id, *s)).map(|l| names_of(l)).filter(|n| !n.is_empty()))).unwrap_or_default();
        let who: Vec<u32> = first.iter().map(|n| strs.id(n)).collect();
        let mut by: Vec<(u16, u32)> = authors.get(&e.id).cloned().unwrap_or_default();
        by.sort();
        let mut wrote: Vec<u32> = Vec::new();
        for (_, l) in by {
            if let Some(n) = raw.labels.get(&l).filter(|n| !n.is_empty()) {
                let i = strs.id(n);
                if !wrote.contains(&i) {
                    wrote.push(i);
                }
            }
        }
        let mut list: Vec<&RawFile> = files.get(&e.id).cloned().unwrap_or_default();
        list.sort_by(|a, b| (a.release, &a.path).cmp(&(b.release, &b.path)));
        list.dedup_by(|a, b| a.path == b.path);
        let recs: Vec<FileRec> = list
            .iter()
            .map(|f| {
                let names = pubs.get(&(e.id, f.release)).map(|l| names_of(l)).unwrap_or_default();
                let label = release_label(&names, raw.years.get(&(e.id, f.release)).copied());
                FileRec {
                    path: f.path.clone(),
                    size: f.size,
                    kind: strs.id(raw.kinds.get(&f.kind).map_or("", String::as_str)),
                    release: strs.id(&label),
                    machine: strs.id(f.machine.and_then(|m| raw.machines.get(&m)).map_or("", String::as_str)),
                }
            })
            .collect();
        entries.push(Entry {
            id: e.id,
            title: e.title.clone(),
            year: year.unwrap_or(0),
            machine: strs.id(machine),
            genre: strs.id(genre),
            avail: strs.id(avail),
            publishers: who,
            authors: wrote,
            files: recs,
        });
    }
    if entries.is_empty() {
        return Err("The dump has no programs".into());
    }
    Ok(Index::new(stamp.to_string(), strs.list, entries))
}

/// Counts of the index: programs and files, and by machine group.
pub fn counts(ix: &Index) -> BTreeMap<&'static str, usize> {
    super::index::GROUPS.iter().enumerate().map(|(i, g)| (g.name, ix.group_len(i))).collect()
}
