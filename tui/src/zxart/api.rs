//! The zxart.ee API: the URLs the panel asks and their JSON answers. The
//! answers are read tolerantly: a missing or odd field gives an empty value,
//! never an error; only an answer that is not JSON, or says it failed, is one.

use serde_json::Value;

/// Where the API lives.
pub const BASE: &str = "https://zxart.ee/api";

/// A category of the catalogue (`zxProdCategory`): its sub-categories by id.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Category {
    pub id: u64,
    pub title: String,
    pub children: Vec<u64>,
}

/// A program (`zxProd`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prod {
    pub id: u64,
    pub title: String,
    pub year: Option<u32>,
    /// `unknown`, `insales` (sold, not offered here), `mia`, `donationware`...
    pub legal_status: String,
    pub release_ids: Vec<u64>,
    pub author_ids: Vec<u64>,
    /// Groups and publishers (ids of groups, group aliases or authors).
    pub group_ids: Vec<u64>,
    pub publisher_ids: Vec<u64>,
    /// Language codes (`en`, `ru`...).
    pub languages: Vec<String>,
    /// `Games/Action/Arcade`.
    pub categories: String,
    /// Plain text (tags and entities of the site's HTML undone).
    pub description: String,
}

impl Prod {
    /// Sold by its publisher: zxart.ee offers no file for it.
    pub fn paid(&self) -> bool {
        self.legal_status.eq_ignore_ascii_case("insales")
    }
}

/// A file of a release, or a folder (a zip, a folder in it) with what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileNode {
    pub name: String,
    pub size: u64,
    /// `zip`, `folder`, `file`, `tap`, `trd`... (the site's guess of the type).
    pub kind: String,
    pub children: Vec<FileNode>,
}

impl FileNode {
    /// Shown as a folder: an archive or a folder with something in it. An image
    /// (`tap`, `trd`...) is a file, whatever the site lists inside it.
    pub fn is_folder(&self) -> bool {
        let k = self.kind.to_ascii_lowercase();
        let zip = is_archive_kind(&k) || (k.is_empty() && zxsn_core::zip::is_zip_name(&self.name));
        (zip || k == "folder" || k == "dir" || k == "directory") && !self.children.is_empty()
    }

    /// A zip, tar, 7z or RAR archive (sn reads them all as a zip).
    pub fn is_zip(&self) -> bool {
        is_archive_kind(&self.kind.to_ascii_lowercase()) || zxsn_core::zip::is_zip_name(&self.name)
    }
}

/// The site's type of an archive sn opens as a folder.
fn is_archive_kind(k: &str) -> bool {
    matches!(k, "zip" | "tar" | "7z" | "rar")
}

/// A release of a program (`zxRelease`): one downloadable file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Release {
    pub id: u64,
    pub prod_id: u64,
    pub title: String,
    /// The download URL; `None` when the release has no file.
    pub file: Option<String>,
    pub file_name: String,
    pub year: Option<u32>,
    pub hardware: Vec<String>,
    pub formats: Vec<String>,
    /// `original`, `rerelease`, `compilation`...
    pub release_type: String,
    pub version: String,
    /// Publishers and authors of this release (ids, as for [`Prod`]).
    pub publisher_ids: Vec<u64>,
    pub author_ids: Vec<u64>,
    /// Language codes of this release (empty: the program's).
    pub languages: Vec<String>,
    /// What the file holds, as the site lists it: usually one zip at the top.
    pub structure: Vec<FileNode>,
}

/// One page of a list and how many there are in all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page<T> {
    pub total: u64,
    pub items: Vec<T>,
}

// ------------------------------------------------------------------- URLs

/// Every category (288 of them now: one page).
pub fn categories_url() -> String {
    format!("{BASE}/types:zxProdCategory/export:zxProdCategory/language:eng/start:0/limit:1000")
}

/// Programs matching `filter` (`zxProdCategory=92177`, `...;zxProdFirstLetter=a`,
/// `zxProdSearch=elite`) by title, `limit` from `start`; `desc` reverses the order.
pub fn prods_url(filter: &str, start: u64, limit: u64, desc: bool) -> String {
    let order = if desc { "desc" } else { "asc" };
    format!("{BASE}/types:zxProd/export:zxProd/language:eng/start:{start}/limit:{limit}/order:title,{order}/filter:{filter}")
}

/// The releases of program `prod`.
pub fn releases_url(prod: u64, start: u64, limit: u64) -> String {
    format!("{BASE}/types:zxRelease/export:zxRelease/language:eng/start:{start}/limit:{limit}/filter:zxProdId={prod}")
}

/// The authors `ids` (their names).
pub fn authors_url(ids: &[u64]) -> String {
    names_url("author", ids)
}

/// The kinds of element a name may belong to: credits name groups, group
/// aliases, authors or author aliases by their ids (one id space).
pub const NAME_KINDS: [&str; 4] = ["group", "groupAlias", "author", "authorAlias"];

/// The elements `ids` of `kind` (one of [`NAME_KINDS`]): their names.
pub fn names_url(kind: &str, ids: &[u64]) -> String {
    let list: Vec<String> = ids.iter().map(u64::to_string).collect();
    format!("{BASE}/types:{kind}/export:{kind}/language:eng/start:0/limit:{}/filter:{kind}Id={}", ids.len(), list.join(","))
}

/// The filter of programs that run on any of `codes` (`zxProdHardware=atm,atm2`;
/// a code's `+` sent as `%2B`, as the site wants it).
pub fn hardware_filter(codes: &[&str]) -> String {
    let list: Vec<String> = codes.iter().map(|c| encode(c)).collect();
    format!("zxProdHardware={}", list.join(","))
}

/// True if `url` may be asked: `https://` on zxart.ee or one of its sub-domains
/// (no other host, no plain HTTP, no user or port tricks).
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.contains('@') || host.contains(':') || host.contains('\\') {
        return false;
    }
    let host = host.to_ascii_lowercase();
    host == "zxart.ee" || host.ends_with(".zxart.ee")
}

/// `text` for a URL path: everything but letters, digits and `-_.~` as `%XX`
/// (the API's own separators `/ : ; ,` included).
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `%XX` sequences of `s` decoded (as UTF-8, else `s` as it is).
pub fn decode(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

// ------------------------------------------------------------------- JSON

/// The answer as JSON; an answer that says it failed is an error.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| "zxart.ee sent an answer that is not JSON".to_string())?;
    match v.get("responseStatus").and_then(Value::as_str) {
        Some(s) if !s.eq_ignore_ascii_case("success") => Err(format!("zxart.ee answered: {}", clean_text(s))),
        _ => Ok(v),
    }
}

/// A number, also one sent as a string.
fn num(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64().or_else(|| n.as_f64().filter(|f| *f >= 0.0 && f.is_finite()).map(|f| f as u64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A string, also a number as text; control characters dropped.
fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => clean_line(s),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// The strings (and numbers) of an array.
fn texts(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|x| text(Some(x))).filter(|s| !s.is_empty()).collect(),
        Some(Value::String(s)) if !s.is_empty() => vec![clean_line(s)],
        _ => Vec::new(),
    }
}

fn ids(v: Option<&Value>) -> Vec<u64> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| num(Some(x))).collect(),
        _ => Vec::new(),
    }
}

/// A year that makes sense (0 and the like are no year).
fn year(v: Option<&Value>) -> Option<u32> {
    num(v).and_then(|y| u32::try_from(y).ok()).filter(|y| (1970..=2200).contains(y))
}

/// The objects of `responseData.<key>`.
fn records<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get("responseData").and_then(|d| d.get(key)).and_then(Value::as_array).into_iter().flatten().filter(|x| x.is_object())
}

fn total(v: &Value, items: usize) -> u64 {
    num(v.get("totalAmount")).unwrap_or(items as u64).max(items as u64)
}

pub fn categories(v: &Value) -> Vec<Category> {
    records(v, "zxProdCategory")
        .filter_map(|c| {
            let id = num(c.get("id"))?;
            Some(Category { id, title: text(c.get("title")), children: ids(c.get("categories")) })
        })
        .collect()
}

pub fn prods(v: &Value) -> Page<Prod> {
    let items: Vec<Prod> = records(v, "zxProd")
        .filter_map(|p| {
            let id = num(p.get("id"))?;
            Some(Prod {
                id,
                title: text(p.get("title")),
                year: year(p.get("year")),
                legal_status: text(p.get("legalStatus")),
                release_ids: ids(p.get("releasesIds")),
                author_ids: author_ids(p),
                group_ids: unique_ids(p.get("groupsIds")),
                publisher_ids: unique_ids(p.get("publishersIds")),
                languages: texts(p.get("language")),
                categories: text(p.get("categoriesString")),
                description: p.get("description").and_then(Value::as_str).map(clean_text).unwrap_or_default(),
            })
        })
        .collect();
    Page { total: total(v, items.len()), items }
}

pub fn releases(v: &Value) -> Page<Release> {
    let items: Vec<Release> = records(v, "zxRelease")
        .filter_map(|r| {
            let id = num(r.get("id"))?;
            let file_name = text(r.get("fileName"));
            let file = r.get("file").and_then(Value::as_str).map(str::trim).filter(|f| allowed_url(f));
            // A URL that ends at the folder (`.../id:332899/`) names no file.
            let file = file.filter(|f| !f.ends_with('/') && !file_name.is_empty()).map(str::to_string);
            let structure = match r.get("releaseStructure") {
                Some(Value::Array(a)) => tree(a),
                _ => Vec::new(),
            };
            Some(Release {
                id,
                prod_id: num(r.get("prodId")).unwrap_or(0),
                title: text(r.get("title")),
                file,
                file_name,
                year: year(r.get("year")),
                hardware: texts(r.get("hardwareRequired")),
                formats: texts(r.get("releaseFormat")),
                release_type: text(r.get("releaseType")),
                version: text(r.get("version")),
                publisher_ids: unique_ids(r.get("publishersIds")),
                author_ids: author_ids(r),
                languages: texts(r.get("language")),
                structure,
            })
        })
        .collect();
    Page { total: total(v, items.len()), items }
}

/// (id, name) of the authors.
pub fn authors(v: &Value) -> Vec<(u64, String)> {
    names(v, "author")
}

/// (id, name) of the elements of `kind` in an answer of [`names_url`].
pub fn names(v: &Value, kind: &str) -> Vec<(u64, String)> {
    records(v, kind).filter_map(|a| Some((num(a.get("id"))?, text(a.get("title"))))).filter(|(_, n)| !n.is_empty()).collect()
}

/// The ids of `authorsInfo`, each once.
fn author_ids(v: &Value) -> Vec<u64> {
    let mut out: Vec<u64> = match v.get("authorsInfo") {
        Some(Value::Array(a)) => a.iter().filter_map(|x| num(x.get("authorId"))).collect(),
        _ => Vec::new(),
    };
    dedup(&mut out);
    out
}

fn unique_ids(v: Option<&Value>) -> Vec<u64> {
    let mut out = ids(v);
    dedup(&mut out);
    out
}

fn dedup(v: &mut Vec<u64>) {
    let mut seen = std::collections::BTreeSet::new();
    v.retain(|x| seen.insert(*x));
}

/// Deepest nesting of a release structure kept.
const MAX_DEPTH: usize = 32;
/// Most entries of a release structure read (the rest are left out).
pub const MAX_ENTRIES: usize = 20_000;

/// One entry of `releaseStructure`, flattened.
struct Flat {
    id: Option<u64>,
    parent_id: u64,
    /// The entry it was nested in (`items`), if any.
    nested_in: Option<usize>,
    node: FileNode,
}

/// The files of `releaseStructure`: nested by `items`, or flat with
/// `parentId` naming the folder (both forms are read; 0 is the top). At most
/// [`MAX_ENTRIES`] entries and [`MAX_DEPTH`] levels; no recursion on the
/// answer's own depth; a loop of parents is broken.
pub fn tree(list: &[Value]) -> Vec<FileNode> {
    // Every entry, nested ones too, in order (an explicit stack, not recursion).
    let mut flat: Vec<Flat> = Vec::new();
    let mut todo: Vec<(&Value, Option<usize>, usize)> = list.iter().rev().filter(|x| x.is_object()).map(|x| (x, None, 0)).collect();
    while let Some((v, nested_in, depth)) = todo.pop() {
        if flat.len() >= MAX_ENTRIES {
            break;
        }
        let i = flat.len();
        flat.push(Flat {
            id: num(v.get("id")),
            parent_id: num(v.get("parentId")).unwrap_or(0),
            nested_in,
            node: FileNode { name: text(v.get("fileName")), size: num(v.get("size")).unwrap_or(0), kind: text(v.get("type")), children: Vec::new() },
        });
        if depth + 1 < MAX_DEPTH {
            if let Some(Value::Array(a)) = v.get("items") {
                todo.extend(a.iter().rev().filter(|x| x.is_object()).map(|x| (x, Some(i), depth + 1)));
            }
        }
    }
    // Each entry's parent: where it was nested, else the entry its `parentId` names.
    let mut by_id: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for (i, f) in flat.iter().enumerate() {
        if let Some(id) = f.id {
            by_id.entry(id).or_insert(i);
        }
    }
    let parent: Vec<Option<usize>> = flat
        .iter()
        .enumerate()
        .map(|(i, f)| f.nested_in.or_else(|| (f.parent_id != 0).then(|| by_id.get(&f.parent_id).copied()).flatten().filter(|&p| p != i)))
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); flat.len()];
    for (i, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            children[*p].push(i);
        }
    }
    // Walked from the tops; entries in a loop of parents (no top) start one each.
    let mut visited = vec![false; flat.len()];
    let tops: Vec<usize> = (0..flat.len()).filter(|&i| parent[i].is_none()).chain(0..flat.len()).collect();
    let mut out = Vec::new();
    for t in tops {
        if visited[t] {
            continue;
        }
        // (entry, depth below this top) in visiting order, then built bottom-up.
        let mut order = Vec::new();
        let mut stack = vec![(t, 0usize)];
        while let Some((i, d)) = stack.pop() {
            if visited[i] {
                continue;
            }
            visited[i] = true;
            // Too deep: left out (its own entries too), not made a top.
            if d < MAX_DEPTH {
                order.push(i);
            }
            stack.extend(children[i].iter().rev().filter(|&&c| !visited[c]).map(|&c| (c, d + 1)));
        }
        let mut built: std::collections::HashMap<usize, FileNode> = std::collections::HashMap::new();
        let inside: std::collections::HashSet<usize> = order.iter().copied().collect();
        for &i in order.iter().rev() {
            let mut n = std::mem::take(&mut flat[i].node);
            n.children = children[i].iter().filter(|c| inside.contains(c)).filter_map(|c| built.remove(c)).collect();
            built.insert(i, n);
        }
        if let Some(mut n) = built.remove(&t) {
            // The top is the downloaded file: its name comes URL-encoded.
            n.name = clean_line(&decode(&n.name));
            out.push(n);
        }
    }
    out
}

// ------------------------------------------------------------------- text

/// One line of text: control characters dropped, entities decoded, spaces trimmed.
pub fn clean_line(s: &str) -> String {
    let s = entities(s);
    s.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// The site's HTML as plain text: `<br>` and `</p>` end lines, other tags go,
/// entities are decoded, runs of blank lines become one.
pub fn clean_text(s: &str) -> String {
    let mut plain = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        plain.push_str(&rest[..i]);
        match rest[i..].find('>') {
            Some(j) => {
                let tag = rest[i + 1..i + j].trim().to_ascii_lowercase();
                if tag.starts_with("br") || tag == "/p" || tag == "p" || tag.starts_with("p ") || tag == "/li" || tag == "/div" {
                    plain.push('\n');
                }
                rest = &rest[i + j + 1..];
            }
            None => {
                plain.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    plain.push_str(rest);
    let decoded = entities(&plain.replace("\r\n", "\n"));
    let mut out = String::new();
    let mut blank = false;
    for l in decoded.lines() {
        let l: String = l.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect();
        let l = l.trim();
        if l.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if blank {
            out.push('\n');
            blank = false;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(l);
    }
    out
}

/// `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;`, `&#39;`, `&#x27;` decoded.
fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let name = &tail[1..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => {
                    let n = name.strip_prefix('#')?;
                    let v = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(v)
                }
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &tail[e + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_coding() {
        assert_eq!(encode("Elite II/a;b"), "Elite%20II%2Fa%3Bb");
        assert_eq!(decode("%28TheLast%29Arkanoid.tap.zip"), "(TheLast)Arkanoid.tap.zip");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%zz%4"), "%zz%4");
        assert_eq!(decode("%FF"), "%FF");
    }

    #[test]
    fn html_to_text() {
        assert_eq!(clean_text("A &#039;game&#039;<br/>Line &amp; <b>two</b>"), "A 'game'\nLine & two");
        assert_eq!(clean_text("<p>One</p><p></p><p>Two</p>"), "One\n\nTwo");
        assert_eq!(clean_text("x < y"), "x < y");
        assert_eq!(clean_line("  a\u{0}b &bogus; &#x41; "), "ab &bogus; A");
    }

    #[test]
    fn odd_answers() {
        assert!(parse(b"<html>").is_err());
        assert!(parse(br#"{"responseStatus":"fail"}"#).is_err());
        let v = parse(br#"{"responseData":{"zxProd":[{"id":"7","title":5,"year":"0"},{"title":"no id"},3]}}"#).unwrap();
        let p = prods(&v);
        assert_eq!(p.total, 1);
        assert_eq!((p.items[0].id, p.items[0].title.as_str(), p.items[0].year), (7, "5", None));
        assert!(categories(&v).is_empty());
        assert!(releases(&Value::Null).items.is_empty());
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn only_https_on_zxart() {
        assert!(allowed_url("https://zxart.ee/releasefile/id:1/a.zip"));
        assert!(allowed_url("https://files.ZXART.ee/x"));
        assert!(allowed_url("https://zxart.ee"));
        for bad in [
            "http://zxart.ee/a",
            "https://zxart.ee.evil.com/a",
            "https://evilzxart.ee/a",
            "https://zxart.ee:8080/a",
            "https://user@zxart.ee/a",
            "https://evil.com/zxart.ee",
            "ftp://zxart.ee/a",
            "",
        ] {
            assert!(!allowed_url(bad), "{bad}");
        }
        // A release whose file is elsewhere has none.
        let v: Value = serde_json::from_str(r#"{"responseData":{"zxRelease":[{"id":1,"file":"http://zxart.ee/r/a.zip","fileName":"a.zip"},{"id":2,"file":"https://other.org/a.zip","fileName":"a.zip"}]}}"#).unwrap();
        assert!(releases(&v).items.iter().all(|r| r.file.is_none()));
    }

    #[test]
    fn deep_and_huge_flat_structures_are_bounded() {
        // A chain of 5000 entries, each the parent of the next: no deep recursion,
        // at most MAX_DEPTH levels kept.
        let chain: Vec<Value> = (1..=5000u64).map(|i| serde_json::json!({"id": i, "parentId": i - 1, "fileName": "d", "type": "folder"})).collect();
        let t = tree(&chain);
        assert_eq!(t.len(), 1);
        let mut depth = 0;
        let mut n = &t[0];
        while let Some(c) = n.children.first() {
            n = c;
            depth += 1;
        }
        assert!(depth < MAX_DEPTH, "{depth}");
        // More entries than MAX_ENTRIES: the rest is left out.
        let many: Vec<Value> = (1..=(MAX_ENTRIES as u64 + 500)).map(|i| serde_json::json!({"id": i, "parentId": 1, "fileName": "f"})).collect();
        let t = tree(&many);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].children.len(), MAX_ENTRIES - 1);
    }
}
