//! The pages of vtrd.in as data: game lists (`games.php?t=...`), the press
//! list (`press.php?l=...`) and a release
//! page (`release.php?r=...`). The site is plain HTML in UTF-8 (one page in
//! windows-1251); nothing here touches the network.

use zxsn_core::encoding::{self, Encoding};

use crate::zxart::api::clean_text;

/// A bytes-to-text step: UTF-8 when the bytes are valid UTF-8, else
/// windows-1251 (the site has pages in both).
pub fn decode_page(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding::decode(Encoding::Cp1251, bytes),
    }
}

/// A file of the site: a game, an update, an issue of a magazine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prog {
    pub title: String,
    /// Its address: a path on the site (`/gamez/a/A_TO_Z_1.zip`) or a whole `https://vtrd.in/...` URL.
    pub path: String,
    /// The first column: the firm and year as the site writes them (`IEC Software'85`).
    pub publisher: String,
    /// The second column: the version or whoever released it (`g0blinish'24`).
    pub version: String,
    /// The kind of an update (`Game // English`); empty elsewhere.
    pub kind: String,
    /// The size in sectors of 256 bytes (the games lists give that: the disk image).
    pub sectors: Option<u64>,
    /// The size of the file in bytes, when the page gives it (updates).
    pub bytes: Option<u64>,
    /// The id of its `release.php` page.
    pub release: Option<String>,
    /// What the site says about it (`electronic book`, `(win)`); empty when nothing.
    pub desc: String,
}

impl Prog {
    /// The size the panel shows: the file's, else the image's (sectors x 256).
    pub fn size(&self) -> Option<u64> {
        self.bytes.or(self.sectors.map(|s| s * 256))
    }

    /// The file name at the end of the path (as the site gives it).
    pub fn file_name(&self) -> String {
        let p = self.path.split(['?', '#']).next().unwrap_or("");
        p.rsplit('/').next().unwrap_or("").to_string()
    }
}

/// The case-insensitive position of `needle` (ASCII) in `s` from `from`.
pub(in crate::zxart) fn find_ci(s: &str, needle: &str, from: usize) -> Option<usize> {
    let (h, n) = (s.as_bytes(), needle.as_bytes());
    if n.is_empty() || h.len() < n.len() || from > h.len() - n.len() {
        return None;
    }
    (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// The value of attribute `name` of the tag text `tag` (`<a href="x">`).
pub(in crate::zxart) fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=");
    let mut from = 0;
    loop {
        let i = find_ci(tag, &key, from)?;
        let before_ok = i == 0 || !tag.as_bytes()[i - 1].is_ascii_alphanumeric();
        let rest = &tag[i + key.len()..];
        if before_ok {
            let q = rest.chars().next()?;
            if q == '"' || q == '\'' {
                let r = &rest[1..];
                return r.find(q).map(|e| &r[..e]);
            }
            let e = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
            return Some(&rest[..e]);
        }
        from = i + 1;
    }
}

/// The release id in `release.php?r=<md5>` found in `s`.
pub(super) fn release_id(s: &str) -> Option<String> {
    let i = s.find("release.php?r=")? + "release.php?r=".len();
    let id: String = s[i..].chars().take_while(char::is_ascii_alphanumeric).collect();
    (!id.is_empty()).then_some(id)
}

/// The rows of a table: from each `<tr` to the next one.
pub(in crate::zxart) fn rows(s: &str) -> Vec<&str> {
    let mut starts = Vec::new();
    let mut at = 0;
    while let Some(i) = find_ci(s, "<tr", at) {
        let next = s.as_bytes().get(i + 3).copied().unwrap_or(b'>');
        if next == b'>' || next.is_ascii_whitespace() {
            starts.push(i);
        }
        at = i + 3;
    }
    starts.iter().enumerate().map(|(k, &i)| &s[i..starts.get(k + 1).copied().unwrap_or(s.len())]).collect()
}

/// The cells (`<td ...>`..`</td>`) of a row: the text between.
pub(in crate::zxart) fn cells(row: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = find_ci(row, "<td", at) {
        let Some(gt) = row[i..].find('>') else { break };
        let start = i + gt + 1;
        let end = find_ci(row, "</td>", start).unwrap_or(row.len());
        out.push(&row[start..end]);
        at = end;
    }
    out
}

/// A column's text: tags and entities away, one line.
pub(super) fn text(s: &str) -> String {
    clean_text(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn number(s: &str) -> Option<u64> {
    let t = s.trim();
    (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse().ok()).flatten()
}

/// The programs of a games page: rows `<td><a href="/..zip">&nbsp;&nbsp;Title</a></td>
/// <td>Firm'YY</td><td>Version</td><td>Sectors</td>`. Rows of another form
/// (headers) are left out.
pub fn parse_games(html: &str) -> Vec<Prog> {
    let mut out = Vec::new();
    for row in rows(html) {
        let c = cells(row);
        if c.len() < 4 {
            continue;
        }
        let Some(a) = find_ci(c[0], "<a ", 0) else { continue };
        let Some(gt) = c[0][a..].find('>') else { continue };
        let tag = &c[0][a..a + gt];
        let Some(href) = attr(tag, "href") else { continue };
        if !href.to_ascii_lowercase().ends_with(".zip") {
            continue;
        }
        let end = find_ci(c[0], "</a>", a).unwrap_or(c[0].len());
        let title = text(&c[0][a + gt + 1..end]);
        if title.is_empty() {
            continue;
        }
        out.push(Prog {
            title,
            path: href.to_string(),
            publisher: text(c[1]),
            version: text(c[2]),
            kind: String::new(),
            sectors: number(&text(c[3])),
            bytes: None,
            release: release_id(row),
            ..Default::default()
        });
    }
    out
}

/// A magazine of the press list with its issues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mag {
    pub name: String,
    /// Issues in the site's order: `title` is the issue's label (`01`, `A`).
    pub issues: Vec<Prog>,
}

/// The magazines of a press page: a row holds the name in `<b>` and a
/// `<span>` with a link for each issue.
pub fn parse_press(html: &str) -> Vec<Mag> {
    let mut out = Vec::new();
    for row in rows(html) {
        let Some(b) = find_ci(row, "<b>", 0) else { continue };
        let Some(e) = find_ci(row, "</b>", b) else { continue };
        let name = text(&row[b + 3..e]);
        // The issue links, each with the text up to the next one (its details link).
        let mut links: Vec<(usize, &str)> = Vec::new();
        let mut at = e;
        while let Some(i) = find_ci(row, "<a ", at) {
            let Some(gt) = row[i..].find('>') else { break };
            at = i + gt + 1;
            let href = attr(&row[i..i + gt], "href").unwrap_or("");
            if href.starts_with("/press/") && href.to_ascii_lowercase().ends_with(".zip") {
                links.push((i, href));
            }
        }
        let mut issues = Vec::new();
        for (k, &(tag_at, href)) in links.iter().enumerate() {
            let start = row[tag_at..].find('>').map_or(row.len(), |g| tag_at + g + 1);
            let close = find_ci(row, "</a>", start).unwrap_or(row.len());
            let upto = links.get(k + 1).map_or(row.len(), |l| l.0);
            issues.push(Prog {
                title: text(&row[start..close]),
                path: href.to_string(),
                publisher: String::new(),
                version: String::new(),
                kind: String::new(),
                sectors: None,
                bytes: None,
                release: release_id(&row[close.min(upto)..upto]),
                ..Default::default()
            });
        }
        if !name.is_empty() && !issues.is_empty() {
            out.push(Mag { name, issues });
        }
    }
    out
}

/// What a release page says: its lines (`Made by IEC Software'85`, `Game
/// type: English`, `Size in sectors: 96`...), the part after the first rule.
pub fn parse_release(html: &str) -> Vec<String> {
    let Some(hr) = find_ci(html, "<hr", 0) else { return Vec::new() };
    let rest = &html[hr..];
    let end = find_ci(rest, "</font>", 0).unwrap_or(rest.len());
    let body = &rest[rest.find('>').map_or(0, |i| i + 1)..end];
    clean_text(body).lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_and_windows_1251_pages() {
        assert_eq!(decode_page("Тест".as_bytes()), "Тест");
        // "Тест" in windows-1251.
        assert_eq!(decode_page(&[0xD2, 0xE5, 0xF1, 0xF2]), "Тест");
    }

    #[test]
    fn a_game_row() {
        let html = r##"<table><tr bgcolor="#787878"><td nowrap><a href="/gamez/a/A_TO_Z_1.zip">&nbsp;&nbsp;A to Z &amp; 1</a></td><td>IEC Software'85</td><td>g0blinish'24</td><td>96</td><td><a target="_blank" href="/release.php?r=08a7d66a67a9c71a7713b8b9d394c5d5"><img src="x.gif"></a></td></tr>
<tr><td>junk</td></tr></table>"##;
        let v = parse_games(html);
        assert_eq!(v.len(), 1);
        let p = &v[0];
        assert_eq!(p.title, "A to Z & 1");
        assert_eq!(p.path, "/gamez/a/A_TO_Z_1.zip");
        assert_eq!((p.publisher.as_str(), p.version.as_str()), ("IEC Software'85", "g0blinish'24"));
        assert_eq!(p.size(), Some(96 * 256));
        assert_eq!(p.release.as_deref(), Some("08a7d66a67a9c71a7713b8b9d394c5d5"));
        assert_eq!(p.file_name(), "A_TO_Z_1.zip");
    }
}
