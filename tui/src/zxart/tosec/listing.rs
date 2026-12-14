//! The list of one TOSEC category: the titles (a folder each) and the files in
//! them, read from the HTML listing of the category's zip on archive.org, and
//! kept in one small file ([`Listing::encode`]).
//!
//! The listing's rows are `<tr><td><a href="...">Games/Title/file.tap</a><td><td>date<td id="size">1234</tr>`
//! for a file and `<tr><td>Games/Title/<td><td>date<td id="size"></tr>` for a
//! folder; the text is HTML-escaped.

use std::collections::HashMap;
use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::zxart::zxdb::index::{letter_of, put, put_str, Cur};

const MAGIC: &[u8] = b"TOSECLST";
/// Bumped when the layout changes: an older file is asked for again.
pub const FORMAT: u8 = 2;
/// Largest listing file taken.
pub const MAX_LISTING: u64 = 128 << 20;

/// A file of a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TFile {
    /// The path below the title's folder (`a.tap`; with a `/` if the zip has folders in it).
    pub rel: String,
    /// Bytes (0: not given).
    pub size: u64,
    /// Its whole path in the zip when it is not `root/title/rel` (a machine's
    /// zip of several categories); empty otherwise.
    pub src: String,
}

/// A title: a folder of the category with the files of the title's releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub name: String,
    /// A file that lies in the category's folder itself, with no folder of its
    /// own: the title is named after it.
    pub loose: bool,
    pub files: Vec<TFile>,
}

impl Title {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// What the zip of a category holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Listing {
    /// The day the listing was read (`2026-12-10`).
    pub stamp: String,
    /// The zip's top folder (`Games`).
    pub root: String,
    /// By name, as the panel lists them.
    pub titles: Vec<Title>,
    by_name: HashMap<String, usize>,
}

/// The sort key of a title: lower case.
fn sort_key(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).collect()
}

impl Listing {
    pub fn new(stamp: String, root: String, mut titles: Vec<Title>) -> Listing {
        titles.sort_by(|a, b| sort_key(&a.name).cmp(&sort_key(&b.name)).then_with(|| a.name.cmp(&b.name)));
        let by_name = titles.iter().enumerate().map(|(i, t)| (t.name.clone(), i)).collect();
        Listing { stamp, root, titles, by_name }
    }

    pub fn title(&self, name: &str) -> Option<&Title> {
        self.by_name.get(name).map(|&i| &self.titles[i])
    }

    pub fn file_count(&self) -> usize {
        self.titles.iter().map(|t| t.files.len()).sum()
    }

    /// The path of `f` of `t` in the zip.
    pub fn inner(&self, t: &Title, f: &TFile) -> String {
        if !f.src.is_empty() {
            f.src.clone()
        } else if t.loose {
            format!("{}/{}", self.root, f.rel)
        } else {
            format!("{}/{}/{}", self.root, t.name, f.rel)
        }
    }

    /// The letters the titles are under, in order (`#`, `0-9`, `A`..`Z`), with their counts.
    pub fn letters(&self) -> Vec<(String, usize)> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for t in &self.titles {
            *counts.entry(letter_of(&t.name)).or_default() += 1;
        }
        let mut order = vec!["#".to_string(), "0-9".to_string()];
        order.extend(('A'..='Z').map(|c| c.to_string()));
        order.into_iter().filter_map(|l| counts.get(&l).map(|&n| (l, n))).collect()
    }

    /// The titles under `letter`.
    pub fn in_letter(&self, letter: &str) -> Vec<&Title> {
        self.titles.iter().filter(|t| letter_of(&t.name) == letter).collect()
    }

    /// The titles with `text` in the name (any case); at most `max`, and how many there are in all.
    pub fn search(&self, text: &str, max: usize) -> (Vec<&Title>, usize) {
        let needle = sort_key(text.trim());
        let all: Vec<&Title> = self.titles.iter().filter(|t| sort_key(&t.name).contains(&needle)).collect();
        let total = all.len();
        (all.into_iter().take(max).collect(), total)
    }

    // ------------------------------------------------------------ the HTML

    /// The listing in `html` (a zip's contents page of archive.org) read on `stamp`.
    pub fn parse(html: &str, stamp: &str) -> Result<Listing, String> {
        let mut root = String::new();
        let mut titles: Vec<Title> = Vec::new();
        let mut index: HashMap<(String, bool), usize> = HashMap::new();
        for chunk in html.split("<tr>").skip(1) {
            let Some(row) = Row::of(chunk) else { continue };
            let parts: Vec<&str> = row.path.trim_end_matches('/').split('/').filter(|s| !s.is_empty()).collect();
            let Some((top, rest)) = parts.split_first() else { continue };
            if root.is_empty() {
                root = (*top).to_string();
            }
            let (name, loose, rel) = match (row.dir, rest) {
                (_, []) => continue,
                // A folder of the category: a title (a folder inside a title is not listed on its own).
                (true, [title, ..]) => ((*title).to_string(), false, None),
                (false, [file]) => (stem(file).to_string(), true, Some((*file).to_string())),
                (false, [title, inner @ ..]) => ((*title).to_string(), false, Some(inner.join("/"))),
            };
            let at = *index.entry((name.clone(), loose)).or_insert_with(|| {
                titles.push(Title { name, loose, files: Vec::new() });
                titles.len() - 1
            });
            if let Some(rel) = rel {
                titles[at].files.push(TFile { rel, size: row.size, src: String::new() });
            }
        }
        if titles.is_empty() {
            return Err("The listing has no titles (archive.org answered something else)".into());
        }
        // A file lying in the category's folder whose name is also a title's: told apart.
        let taken: std::collections::HashSet<String> = titles.iter().filter(|t| !t.loose).map(|t| t.name.clone()).collect();
        for t in titles.iter_mut().filter(|t| t.loose && taken.contains(&t.name)) {
            t.name = format!("{} [file]", t.name);
        }
        Ok(Listing::new(stamp.to_string(), root, titles))
    }

    /// The categories in `html`, the contents page of the one zip of a machine
    /// of the 2012 sets: `Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [P] (TOSEC-v...)/Name (1982)(Firm).zip`.
    /// The category is the folder's name after the machine's, to its format
    /// or version (`Games`; the formats of a category go together); a title
    /// gathers the files of one name (before the first ` (`), in name order.
    pub fn parse_machine(html: &str, stamp: &str) -> Result<Vec<(String, Listing)>, String> {
        let mut cats: Vec<(String, Vec<Title>)> = Vec::new();
        for chunk in html.split("<tr>").skip(1) {
            let Some(row) = Row::of(chunk) else { continue };
            if row.dir {
                continue;
            }
            let parts: Vec<&str> = row.path.split('/').filter(|s| !s.is_empty()).collect();
            let [_, folder, rest @ ..] = parts.as_slice() else { continue };
            if rest.is_empty() {
                continue;
            }
            let cat = machine_category(folder);
            let file = rest.join("/");
            let leaf = rest[rest.len() - 1];
            let name = match leaf.find(" (") {
                Some(i) if !leaf[..i].trim().is_empty() => leaf[..i].trim(),
                _ => stem(leaf),
            }
            .to_string();
            let at = match cats.iter().position(|(c, _)| *c == cat) {
                Some(i) => i,
                None => {
                    cats.push((cat, Vec::new()));
                    cats.len() - 1
                }
            };
            let titles = &mut cats[at].1;
            let t = match titles.iter().position(|t| t.name == name) {
                Some(i) => i,
                None => {
                    titles.push(Title { name, loose: false, files: Vec::new() });
                    titles.len() - 1
                }
            };
            titles[t].files.push(TFile { rel: file, size: row.size, src: row.path.clone() });
        }
        if cats.is_empty() {
            return Err("The listing has no titles (archive.org answered something else)".into());
        }
        cats.sort_by_key(|(c, _)| c.to_lowercase());
        Ok(cats.into_iter().map(|(c, titles)| (c, Listing::new(stamp.to_string(), String::new(), titles))).collect())
    }

    // ------------------------------------------------------------ the file

    /// The listing as a file's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        put_str(&mut body, &self.root);
        put(&mut body, self.titles.len() as u64);
        for t in &self.titles {
            put_str(&mut body, &t.name);
            put(&mut body, u64::from(t.loose));
            put(&mut body, t.files.len() as u64);
            for f in &t.files {
                put_str(&mut body, &f.rel);
                put(&mut body, f.size);
                put_str(&mut body, &f.src);
            }
        }
        let mut out = MAGIC.to_vec();
        out.push(FORMAT);
        put_str(&mut out, &self.stamp);
        let mut enc = DeflateEncoder::new(out, Compression::default());
        // Writing to memory does not fail.
        let _ = enc.write_all(&body);
        enc.finish().unwrap_or_default()
    }

    /// Reads a file made by [`Listing::encode`].
    pub fn decode(bytes: &[u8]) -> Result<Listing, String> {
        let bad = || "The TOSEC listing is damaged: Ctrl+R reads it again".to_string();
        let head = bytes.get(..MAGIC.len() + 1).ok_or_else(bad)?;
        if &head[..MAGIC.len()] != MAGIC {
            return Err(bad());
        }
        if head[MAGIC.len()] != FORMAT {
            return Err("The TOSEC listing is of another version: Ctrl+R reads it again".into());
        }
        let mut cur = Cur { b: &bytes[MAGIC.len() + 1..] };
        let stamp = cur.str().ok_or_else(bad)?;
        let mut body = Vec::new();
        DeflateDecoder::new(cur.b).take(MAX_LISTING).read_to_end(&mut body).map_err(|_| bad())?;
        let mut c = Cur { b: &body };
        let root = c.str().ok_or_else(bad)?;
        let count = c.num().ok_or_else(bad)? as usize;
        // Each title takes a byte at least: a claim beyond the data is a lie.
        if count > body.len() {
            return Err(bad());
        }
        let mut titles = Vec::with_capacity(count);
        for _ in 0..count {
            let name = c.str().ok_or_else(bad)?;
            let loose = c.num().ok_or_else(bad)? != 0;
            let k = c.num().ok_or_else(bad)? as usize;
            if k > body.len() {
                return Err(bad());
            }
            let mut files = Vec::with_capacity(k);
            for _ in 0..k {
                let rel = c.str().ok_or_else(bad)?;
                let size = c.num().ok_or_else(bad)?;
                let src = c.str().ok_or_else(bad)?;
                files.push(TFile { rel, size, src });
            }
            titles.push(Title { name, loose, files });
        }
        if !c.b.is_empty() {
            return Err(bad());
        }
        Ok(Listing::new(stamp, root, titles))
    }
}

/// The category of a folder of a machine's zip: `Sinclair ZX81 - Games - [P] (TOSEC-v...)` is `Games`.
fn machine_category(folder: &str) -> String {
    let after = folder.split_once(" - ").map_or(folder, |(_, r)| r);
    let cut = [" - [", " ("].iter().filter_map(|m| after.find(m)).min().unwrap_or(after.len());
    let cat = after[..cut].trim();
    if cat.is_empty() { folder.to_string() } else { cat.to_string() }
}

/// A file's name without its extension.
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// A row of the listing: a path, whether it is a folder, the size.
struct Row {
    path: String,
    dir: bool,
    size: u64,
}

impl Row {
    /// The row after its `<tr>`; `None` for the header and anything else.
    fn of(chunk: &str) -> Option<Row> {
        let row = chunk.split("</tr>").next().unwrap_or(chunk);
        let rest = row.strip_prefix("<td>")?;
        let (text, dir) = match rest.strip_prefix("<a ") {
            Some(link) => {
                let from = link.find('>')? + 1;
                let text = &link[from..];
                (&text[..text.find("</a>")?], false)
            }
            None => (&rest[..rest.find("<td>").unwrap_or(rest.len())], true),
        };
        let path = unescape(text);
        if path.is_empty() || (dir && !path.ends_with('/')) {
            return None;
        }
        let size = row.rfind("id=\"size\">").and_then(|i| row[i + 10..].trim().parse().ok()).unwrap_or(0);
        Some(Row { path, dir, size })
    }
}

/// `s` with HTML entities (`&amp;`, `&#39;`, `&#x27;`...) replaced by their characters.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let ch = end.and_then(|e| {
            let name = &rest[1..e];
            match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => {
                    let num = name.strip_prefix('#')?;
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => num.parse().ok()?,
                    };
                    char::from_u32(code)
                }
            }
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `s` as one piece of a URL path: everything but letters, digits and `-._~`
/// percent-encoded (UTF-8 bytes), a `/` too: the way archive.org names a file
/// inside a zip.
pub fn encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = concat!(
        "<html><table class=\"archext\">\n",
        "<tr><th>file<th>as jpg<th>timestamp<th>size</tr>\n",
        "<tr><td>Games/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n",
        "<tr><td>Games/3D-Roost/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n",
        "<tr><td><a href=\"//archive.org/download/x/Games.zip/Games%2F3D-Roost%2F3D-Roost%20%281998%29.trd\">Games/3D-Roost/3D-Roost (1998)(Fenomen)(128K)(BY)(en).trd</a><td><td>2023-09-29 16:49<td id=\"size\">98560</tr>\n",
        "<tr><td>Games/3D-Tanx/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n",
        "<tr><td>Games/Ant &amp; Bee/<td><td>2023-09-29 16:49<td id=\"size\"></tr>\n",
        "<tr><td><a href=\"//x\">Games/Ant &amp; Bee/Ant &amp; Bee (1983)(Sinclair)[a].tap</a><td><td>d<td id=\"size\">1234</tr>\n",
        "<tr><td><a href=\"//x\">Games/Ant &amp; Bee/Ant &amp; Bee (1983)(Sinclair)[a].tzx</a><td><td>d<td id=\"size\">1300</tr>\n",
        "<tr><td><a href=\"//x\">Games/It&#39;s here/It&#39;s here.z80</a><td><td>d<td id=\"size\">49152</tr>\n",
        "<tr><td><a href=\"//x\">Games/Loose.tap</a><td><td>d<td id=\"size\">10</tr>\n",
        "<tr><td><a href=\"//x\">Games/Deep/sub/a.tap</a><td><td>d<td id=\"size\">7</tr>\n",
        "<tr><td>Games/Deep/sub/<td><td>d<td id=\"size\"></tr>\n",
        "</table></html>\n"
    );

    #[test]
    fn rows_become_titles_and_files() {
        let l = Listing::parse(HTML, "2026-12-10").unwrap();
        assert_eq!(l.root, "Games");
        assert_eq!(l.stamp, "2026-12-10");
        let names: Vec<&str> = l.titles.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["3D-Roost", "3D-Tanx", "Ant & Bee", "Deep", "It's here", "Loose"]);
        let roost = l.title("3D-Roost").unwrap();
        assert_eq!(roost.files, [TFile { rel: "3D-Roost (1998)(Fenomen)(128K)(BY)(en).trd".into(), size: 98560, src: String::new() }]);
        // A folder with nothing in it is a title with no files.
        assert!(l.title("3D-Tanx").unwrap().files.is_empty());
        let ant = l.title("Ant & Bee").unwrap();
        assert_eq!(ant.files.iter().map(|f| f.size).collect::<Vec<_>>(), [1234, 1300]);
        assert_eq!(ant.bytes(), 2534);
        assert_eq!(l.title("It's here").unwrap().files[0].rel, "It's here.z80");
        // Folders in a title keep their path; a file of the category itself is a title.
        assert_eq!(l.title("Deep").unwrap().files[0].rel, "sub/a.tap");
        let loose = l.title("Loose").unwrap();
        assert!(loose.loose);
        assert_eq!(l.inner(loose, &loose.files[0]), "Games/Loose.tap");
        assert_eq!(l.inner(ant, &ant.files[1]), "Games/Ant & Bee/Ant & Bee (1983)(Sinclair)[a].tzx");
        assert_eq!(l.file_count(), 6);
    }

    const MACHINE: &str = concat!(
        "<tr><th>file<th>as jpg<th>timestamp<th>size</tr>\n",
        "<tr><td>Sinclair ZX81 [TOSEC]/<td><td>d<td id=\"size\"></tr>\n",
        "<tr><td>Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [P] (TOSEC-v2011-09-24_CM)/<td><td>d<td id=\"size\"></tr>\n",
        "<tr><td><a href=\"//x\">Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [P] (TOSEC-v2011-09-24_CM)/Mazogs (1981)(Bug-Byte).zip</a><td><td>d<td id=\"size\">5000</tr>\n",
        "<tr><td><a href=\"//x\">Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [P] (TOSEC-v2011-09-24_CM)/Mazogs (1981)(Bug-Byte)[a].zip</a><td><td>d<td id=\"size\">5001</tr>\n",
        "<tr><td><a href=\"//x\">Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [Multipart] (TOSEC-v2011-09-24_CM)/Big One (1983)(X &amp; Y).zip</a><td><td>d<td id=\"size\">900</tr>\n",
        "<tr><td><a href=\"//x\">Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Demos (TOSEC-v2011-09-24_CM)/Wave.zip</a><td><td>d<td id=\"size\">12</tr>\n",
        "<tr><td><a href=\"//x\">Sinclair ZX81 [TOSEC]/loose.txt</a><td><td>d<td id=\"size\">1</tr>\n",
    );

    #[test]
    fn a_machine_zip_is_split_into_categories_and_titles() {
        let cats = Listing::parse_machine(MACHINE, "2026-12-11").unwrap();
        let names: Vec<&str> = cats.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(names, ["Demos", "Games"]);
        let games = &cats[1].1;
        let titles: Vec<&str> = games.titles.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(titles, ["Big One", "Mazogs"]);
        let mazogs = games.title("Mazogs").unwrap();
        assert_eq!(mazogs.files.len(), 2);
        assert_eq!(games.inner(mazogs, &mazogs.files[1]), "Sinclair ZX81 [TOSEC]/Sinclair ZX81 - Games - [P] (TOSEC-v2011-09-24_CM)/Mazogs (1981)(Bug-Byte)[a].zip");
        assert_eq!(mazogs.files[1].rel, "Mazogs (1981)(Bug-Byte)[a].zip");
        assert_eq!(games.title("Big One").unwrap().files[0].rel, "Big One (1983)(X & Y).zip");
        // A name with no ` (`: its stem is the title.
        assert_eq!(cats[0].1.titles[0].name, "Wave");
        assert_eq!(machine_category("Sinclair QL - Applications (TOSEC-v2011-09-24_CM)"), "Applications");
        // Round trip keeps the paths.
        assert_eq!(Listing::decode(&games.encode()).unwrap(), *games);
        assert!(Listing::parse_machine("<html></html>", "d").is_err());
    }

    #[test]
    fn a_page_without_rows_is_refused() {
        assert!(Listing::parse("<html>Not found</html>", "d").is_err());
        assert!(Listing::parse("<tr><th>file<th>size</tr>", "d").is_err());
    }

    #[test]
    fn html_entities() {
        assert_eq!(unescape("A &amp; B"), "A & B");
        assert_eq!(unescape("It&#39;s &quot;x&quot; &lt;y&gt; &#x41;&#66;"), "It's \"x\" <y> AB");
        assert_eq!(unescape("a &b; c & d &#xZZ; &"), "a &b; c & d &#xZZ; &");
        assert_eq!(unescape("&#1089;&#1080;"), "си");
        assert_eq!(unescape("plain"), "plain");
    }

    #[test]
    fn file_names_inside_the_zip_are_encoded_as_archive_org_does() {
        assert_eq!(
            encode_component("Games/3D-Roost/3D-Roost (1998)(Fenomen)(128K)(BY)(en).trd"),
            "Games%2F3D-Roost%2F3D-Roost%20%281998%29%28Fenomen%29%28128K%29%28BY%29%28en%29.trd"
        );
        assert_eq!(encode_component("Ironman & Bugsy, [a]"), "Ironman%20%26%20Bugsy%2C%20%5Ba%5D");
        assert_eq!(encode_component("\u{44f}.tap"), "%D1%8F.tap");
    }

    #[test]
    fn letters_group_as_zxdb_does() {
        let t = |n: &str| Title { name: n.into(), loose: false, files: Vec::new() };
        let l = Listing::new("d".into(), "G".into(), vec![t("zebra"), t("3D-Roost"), t("[BASIC] x"), t("Ant"), t("apple"), t("Élan")]);
        // An accented letter counts as its Latin one.
        assert_eq!(l.letters(), [("#".to_string(), 1), ("0-9".into(), 1), ("A".into(), 2), ("E".into(), 1), ("Z".into(), 1)]);
        let a: Vec<&str> = l.in_letter("A").iter().map(|t| t.name.as_str()).collect();
        assert_eq!(a, ["Ant", "apple"]);
        let (found, total) = l.search("AN", 1);
        assert_eq!((found.len(), total), (1, 2));
    }

    #[test]
    fn the_file_round_trips_and_damage_is_refused() {
        let l = Listing::parse(HTML, "2026-12-10").unwrap();
        let bytes = l.encode();
        assert_eq!(Listing::decode(&bytes).unwrap(), l);
        assert!(Listing::decode(&bytes[..bytes.len() - 3]).is_err());
        assert!(Listing::decode(b"nope").is_err());
        let mut other = bytes.clone();
        other[MAGIC.len()] = 99;
        assert!(Listing::decode(&other).unwrap_err().contains("another version"));
        let mut flipped = bytes;
        let n = flipped.len();
        flipped[n / 2 + 1] ^= 0xFF;
        assert!(Listing::decode(&flipped).is_err() || Listing::decode(&flipped).unwrap() != l);
    }
}
