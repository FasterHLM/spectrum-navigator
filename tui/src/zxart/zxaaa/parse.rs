//! The pages of zxaaa.net as data: the three index pages (groups of demos,
//! groups of intros, collections of disks) and a group's page (the files it
//! offers). The site is hand-made HTML in UTF-8, with a tag now and then left
//! open (`alt="Title"</a>`), so the readers look for `<a ` and the attributes
//! after it rather than for well-formed tags. Nothing here touches the network.

use crate::zxart::api::{clean_text, decode};
use crate::zxart::pc_safe;
use crate::zxart::vtrd::parse::{attr, cells, find_ci, rows};

/// The site's address (the only host the panel asks).
pub const BASE: &str = "https://zxaaa.net";

/// The extensions of the files a page offers.
pub const EXTS: [&str; 7] = ["zip", "rar", "7z", "trd", "scl", "tap", "tzx"];

/// Pages of the site's own navigation: not groups.
const NAV: [&str; 5] = ["dema.html", "intra.html", "diski.html", "galer.html", "index.html"];

/// A group (or a collection of disks) of an index page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The folder's name: the picture's `alt` (for disks its `title`).
    pub name: String,
    /// The page's file name (`AAA.html`).
    pub page: String,
}

/// A file a group's page offers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct File {
    /// The text of the picture (`alt`), empty when the page gives none.
    pub title: String,
    /// The whole address (`https://zxaaa.net/DEMO/newmus1.zip`), as the page writes the path;
    /// of a gallery row its `get.php` link (it expires).
    pub url: String,
    /// A gallery row: the file's path on the site (the link's `f`), else empty.
    pub path: String,
    /// A gallery row: the id of its `view_demo.php` page.
    pub id: u32,
    pub year: String,
    pub author: String,
    pub city: String,
    pub party: String,
    /// A gallery row: the gallery (its `t`) and the list page it was read from (for a fresh link).
    pub src: Option<(u8, usize)>,
}

impl File {
    /// The size is not on the pages.
    pub fn size(&self) -> Option<u64> {
        None
    }

    /// The path of the address below the site (`DEMO/newmus1.zip`), without a query.
    pub fn path(&self) -> &str {
        if !self.path.is_empty() {
            return &self.path;
        }
        let p = self.url.strip_prefix(BASE).unwrap_or(&self.url).trim_start_matches('/');
        p.split(['?', '#']).next().unwrap_or("")
    }

    /// The file name the server has (`newmus1.zip`), its percent escapes decoded.
    pub fn server_name(&self) -> String {
        decode(self.path().rsplit('/').next().unwrap_or(""))
    }

    /// The row's name: the title and the file's own extension, safe for a PC
    /// (the server's name when the page gives no title).
    pub fn name(&self) -> String {
        let server = self.server_name();
        let title = self.title.trim();
        if title.is_empty() {
            return pc_safe(&server);
        }
        let ext = server.rfind('.').map(|i| &server[i..]).unwrap_or("");
        if ext.is_empty() || title.to_lowercase().ends_with(&ext.to_lowercase()) {
            return pc_safe(title);
        }
        pc_safe(&format!("{title}{ext}"))
    }
}

/// `html` in one line of plain text: tags and entities away, spaces joined.
fn text(s: &str) -> String {
    clean_text(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The address on the site that `href` names, or `None` for another host, a
/// page-internal or a script link, or one with a `..` step.
pub fn resolve(href: &str) -> Option<String> {
    let h = href.trim();
    let l = h.to_ascii_lowercase();
    if h.is_empty() || h.starts_with('#') || h.contains('\\') {
        return None;
    }
    let path = match ["https://", "http://", "//"].iter().find(|p| l.starts_with(**p)) {
        Some(p) => {
            let rest = &h[p.len()..];
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let host = rest[..end].to_ascii_lowercase();
            if host != "zxaaa.net" && host != "www.zxaaa.net" {
                return None;
            }
            rest[end..].to_string()
        }
        // `mailto:`, `javascript:`.
        None if l.split(['/', '?', '#']).next().is_some_and(|s| s.contains(':')) => return None,
        None if h.starts_with('/') => h.to_string(),
        None => {
            let mut s = h;
            while let Some(r) = s.strip_prefix("./") {
                s = r;
            }
            format!("/{s}")
        }
    };
    let step_up = path.split(['/', '?', '&', '=', '#']).any(|s| s == ".." || s.eq_ignore_ascii_case("%2e%2e"));
    (!step_up).then(|| format!("{BASE}{path}"))
}

/// The anchors of `html`: (the tag's text, what follows up to the next anchor).
fn anchors(html: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(a) = find_ci(html, "<a ", at) {
        let Some(gt) = html[a..].find('>') else { break };
        let body = a + gt + 1;
        let next = find_ci(html, "<a ", body).unwrap_or(html.len());
        out.push((&html[a..a + gt], &html[body..next]));
        at = body;
    }
    out
}

/// The pages a gallery list has, from its paginator (`new Paginator('paginator1', 25,500,...`).
pub fn parse_pages(html: &str) -> Option<usize> {
    let i = find_ci(html, "Paginator(", 0)? + "Paginator(".len();
    let rest = &html[i..];
    let rest = &rest[rest.find(',')? + 1..];
    let n: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok().filter(|n| *n > 0)
}

/// The value of query parameter `key` of `url`, percent escapes decoded.
fn query_param(url: &str, key: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|v| v.strip_prefix('=')).map(decode))
}

/// The rows of a gallery list page (`view_demos.php`): each with its `view_demo.php?id=`
/// link (the title), its `/get.php?` download link and the year, author, city and
/// party columns. `src` is the gallery and page number kept in each row. Rows
/// without a download are left out.
pub fn parse_gallery(html: &str, src: (u8, usize)) -> Vec<File> {
    let mut out: Vec<File> = Vec::new();
    for row in rows(html) {
        let c = cells(row);
        if c.len() < 8 {
            continue;
        }
        let (mut id, mut title, mut link) = (None, String::new(), None);
        for (tag, body) in anchors(c[0]) {
            let Some(href) = attr(tag, "href") else { continue };
            let href = href.replace("&amp;", "&");
            if let Some(n) = href.strip_prefix("view_demo.php?id=") {
                let n: String = n.chars().take_while(char::is_ascii_digit).collect();
                if id.is_none() {
                    id = n.parse::<u32>().ok();
                    title = text(body.split("</a>").next().unwrap_or(""));
                }
            } else if href.contains("get.php?") && link.is_none() {
                link = resolve(&href);
            }
        }
        let (Some(id), Some(url)) = (id, link) else { continue };
        let Some(path) = query_param(&url, "f").filter(|p| !p.is_empty() && !p.starts_with('/') && !p.split('/').any(|s| s == "..")) else { continue };
        if out.iter().any(|f| f.id == id) {
            continue;
        }
        out.push(File { title, url, path, id, year: text(c[3]), author: text(c[5]), city: text(c[6]), party: text(c[7]), src: Some(src) });
    }
    out
}

/// The groups of an index page: each link to a page of the site that holds a
/// picture with a name (`alt`, or `title` first when `title_first`). The site's
/// own navigation is left out; a page once.
pub fn parse_links(html: &str, title_first: bool) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    for (tag, body) in anchors(html) {
        let Some(url) = attr(tag, "href").and_then(resolve) else { continue };
        let path = url.strip_prefix(BASE).unwrap_or("").trim_start_matches('/');
        let page = path.split(['?', '#']).next().unwrap_or("");
        let lower = page.to_ascii_lowercase();
        if page.is_empty() || page.contains('/') || !(lower.ends_with(".html") || lower.ends_with(".htm")) || NAV.contains(&lower.as_str()) {
            continue;
        }
        let Some(i) = find_ci(body, "<img", 0) else { continue };
        let img = &body[i..body[i..].find('>').map_or(body.len(), |g| i + g)];
        let (first, second) = if title_first { ("title", "alt") } else { ("alt", "title") };
        let name = [first, second].iter().filter_map(|k| attr(img, k)).map(text).find(|n| !n.is_empty());
        let Some(name) = name else { continue };
        if !out.iter().any(|l| l.page.eq_ignore_ascii_case(page)) {
            out.push(Link { name, page: page.to_string() });
        }
    }
    out
}

/// True if `url`'s path ends in one of [`EXTS`].
fn is_file_url(url: &str) -> bool {
    let name = url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    name.rsplit_once('.').is_some_and(|(stem, e)| !stem.is_empty() && EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The files of a group's page: each link to a download, its title the first
/// `alt` after it (before the next link). One address once.
pub fn parse_files(html: &str) -> Vec<File> {
    let mut out: Vec<File> = Vec::new();
    for (tag, body) in anchors(html) {
        let Some(url) = attr(tag, "href").and_then(resolve) else { continue };
        if !is_file_url(&url) || out.iter().any(|f| f.url.eq_ignore_ascii_case(&url)) {
            continue;
        }
        // The alt of the picture; a stray one far below (a text block) is not looked for.
        let near = body.find("</a>").map_or(body, |e| &body[..e]);
        let title = attr(near, "alt").map(text).unwrap_or_default();
        out.push(File { title, url, ..Default::default() });
    }
    out
}

/// The pages a group's page splits into (`javascript:jumpto('intbis1998.html')` with
/// `[1998]` as its text): Bis From Rush's years, the big games collection's parts.
pub fn parse_subpages(html: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    for (tag, body) in anchors(html) {
        let Some(href) = attr(tag, "href") else { continue };
        let Some(page) = href.strip_prefix("javascript:jumpto('").and_then(|r| r.strip_suffix("')")) else { continue };
        // A page of the site's own folder only.
        let ok = page.len() > 5 && page.to_ascii_lowercase().ends_with(".html") && page.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c));
        if !ok || page.contains("..") || out.iter().any(|l| l.page == page) {
            continue;
        }
        let shown = text(body.find("</a>").map_or(body, |e| &body[..e]));
        let name = shown.trim_matches(|c: char| c == '[' || c == ']' || c.is_whitespace()).to_string();
        let name = if name.is_empty() { page.trim_end_matches(".html").to_string() } else { name };
        out.push(Link { name, page: page.to_string() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_year_pages_names_them() {
        let html = r#"<a href="javascript:gotoshow()">Show</a> <a href="sgteam.html"><img alt="SG"></a>
            <a href="javascript:jumpto('intbis1998.html')"><b>[1998]</b></a>
            <a href="javascript:jumpto('game000_047.html')"><b>[000-047]</b></a>
            <a href="javascript:jumpto('intbis1998.html')"><b>[1998]</b></a>
            <a href="javascript:jumpto('../x.html')">[x]</a> <a href="javascript:jumpto('a/b.html')">[y]</a>"#;
        let l = parse_subpages(html);
        assert_eq!(l, [Link { name: "1998".into(), page: "intbis1998.html".into() }, Link { name: "000-047".into(), page: "game000_047.html".into() }]);
    }

    #[test]
    fn addresses_resolve_on_the_site_only() {
        assert_eq!(resolve("DEMO/a.zip").as_deref(), Some("https://zxaaa.net/DEMO/a.zip"));
        assert_eq!(resolve("./DEMO/a.zip").as_deref(), Some("https://zxaaa.net/DEMO/a.zip"));
        assert_eq!(resolve("/x/a.zip").as_deref(), Some("https://zxaaa.net/x/a.zip"));
        assert_eq!(resolve("https://zxaaa.net/ARHIVE/a.zip").as_deref(), Some("https://zxaaa.net/ARHIVE/a.zip"));
        assert_eq!(resolve("http://www.zxaaa.net/a.zip").as_deref(), Some("https://zxaaa.net/a.zip"));
        for bad in ["https://evil.com/a.zip", "https://zxaaa.net.evil.com/a.zip", "https://zxaaa.net:81/a.zip", "../a.zip", "a/../b.zip", "mailto:x@y", "#top", ""] {
            assert_eq!(resolve(bad), None, "{bad}");
        }
    }

    #[test]
    fn names_are_title_and_extension() {
        let f = File { title: "New Music 1".into(), url: "https://zxaaa.net/DEMO/newmus1.ZIP".into(), ..Default::default() };
        assert_eq!(f.name(), "New Music 1.ZIP");
        assert_eq!(f.server_name(), "newmus1.ZIP");
        let g = File { title: String::new(), url: "https://zxaaa.net/DEMO/a%20b.zip".into(), ..Default::default() };
        assert_eq!(g.name(), "a b.zip");
        let h = File { title: "A/B: x.zip".into(), url: "https://zxaaa.net/DEMO/x.zip".into(), ..Default::default() };
        assert_eq!(h.name(), "A_B_ x.zip");
    }
}
