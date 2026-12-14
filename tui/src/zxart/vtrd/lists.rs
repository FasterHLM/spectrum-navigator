//! The other pages of vtrd.in as data: the list pages (`system.php`: headings and
//! `<li>` rows; `gs.php`: rows) and the demo pages.
//! Nothing here touches the network.

use super::parse::{attr, cells, find_ci, release_id, rows, text, Prog};

/// A heading of a list page with its programs (`Group::name` is empty on a
/// page without headings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub items: Vec<Prog>,
}

/// A site path as an absolute one: `demoz/a.ZIP` and `../demoz/a.ZIP` become `/demoz/a.ZIP`.
fn norm_path(h: &str) -> String {
    let h = h.trim();
    if h.starts_with("http://") || h.starts_with("https://") {
        return h.to_string();
    }
    let mut s = h;
    while let Some(r) = s.strip_prefix("../").or_else(|| s.strip_prefix("./")) {
        s = r;
    }
    format!("/{}", s.trim_start_matches('/'))
}

/// True if `href` names a file of the site's downloads (not a page, a picture or an anchor).
fn is_file_href(href: &str) -> bool {
    let h = href.trim();
    let l = h.to_ascii_lowercase();
    if h.is_empty() || h.starts_with('#') || l.starts_with("mailto:") || l.contains(".php") || l.contains(".htm") {
        return false;
    }
    if (l.starts_with("http://") || l.starts_with("https://")) && !l.contains("vtrd.in") {
        return false;
    }
    let name = l.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    match name.rsplit_once('.') {
        Some((stem, ext)) => {
            !stem.is_empty()
                && (1..=5).contains(&ext.len())
                && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                && !matches!(ext, "png" | "gif" | "jpg" | "jpeg" | "json" | "css" | "js" | "ico" | "svg")
        }
        None => false,
    }
}

/// The first link to a download in `s`: (the path, the text of the link, where the link ends).
fn file_link(s: &str) -> Option<(String, String, usize)> {
    let mut at = 0;
    while let Some(i) = find_ci(s, "<a ", at) {
        let gt = s[i..].find('>')?;
        let href = attr(&s[i..i + gt], "href").unwrap_or("");
        let end = find_ci(s, "</a>", i + gt).unwrap_or(s.len());
        if is_file_href(href) {
            return Some((norm_path(href), text(&s[i + gt + 1..end]), (end + 4).min(s.len())));
        }
        at = i + gt + 1;
    }
    None
}

/// What stands after a title in `by Author'YY - description`: fills `p`.
fn fill_tail(p: &mut Prog, tail: &str) {
    let t = tail.trim().trim_end_matches('.').trim();
    if let Some(rest) = t.strip_prefix("by ") {
        match rest.split_once(" - ") {
            Some((a, d)) => {
                p.publisher = a.trim().to_string();
                p.desc = d.trim().to_string();
            }
            None => p.publisher = rest.trim().to_string(),
        }
    } else {
        p.desc = t.to_string();
    }
}

/// The program of one `<li>`: the first download link, what follows it up to a line break.
fn li_prog(item: &str) -> Option<Prog> {
    let (path, title, end) = file_link(item)?;
    if title.is_empty() {
        return None;
    }
    let after = &item[end..];
    let upto = find_ci(after, "<br", 0).unwrap_or(after.len());
    let mut p = Prog { title, path, release: release_id(item), ..Default::default() };
    fill_tail(&mut p, &text(&after[..upto]));
    Some(p)
}

/// Headings of the system page as (position, name): the anchors `<a id="s3">Name:</a>`.
fn headings(html: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = find_ci(html, "<a id=\"s", at) {
        at = i + 8;
        let Some(gt) = html[i..].find('>') else { break };
        let end = find_ci(html, "</a>", i).unwrap_or(html.len());
        out.push((i, text(&html[i + gt + 1..end])));
    }
    for h in &mut out {
        h.1 = h.1.trim().trim_end_matches(':').trim().to_string();
    }
    out
}

/// The first entry of the table of contents (`href='#s0'>Name</a>`): the name of what stands before the first heading.
fn first_toc(html: &str) -> Option<String> {
    let i = find_ci(html, "href='#s0'>", 0)?;
    let rest = &html[i + 11..];
    Some(text(&rest[..find_ci(rest, "</a>", 0)?]))
}

/// The programs of a list page with their headings, in the page's order.
pub fn parse_groups(html: &str) -> Vec<Group> {
    let heads = headings(html);
    let first = first_toc(html).unwrap_or_default();
    let mut out: Vec<Group> = Vec::new();
    let mut at = 0;
    while let Some(i) = find_ci(html, "<li", at) {
        at = i + 3;
        match html.as_bytes().get(i + 3) {
            Some(b'>') => {}
            Some(b) if b.is_ascii_whitespace() => {}
            _ => continue,
        }
        let end = [find_ci(html, "</li>", i), find_ci(html, "<li", i + 3)].into_iter().flatten().min().unwrap_or(html.len());
        let Some(p) = li_prog(&html[i..end]) else { continue };
        at = end;
        let name = heads.iter().rev().find(|(pos, _)| *pos < i).map_or_else(|| first.clone(), |h| h.1.clone());
        match out.last_mut().filter(|g| g.name == name) {
            Some(g) => g.items.push(p),
            None => out.push(Group { name, items: vec![p] }),
        }
    }
    // A heading met again later (the page splits a list): one group.
    let mut merged: Vec<Group> = Vec::new();
    for g in out {
        match merged.iter_mut().find(|m| m.name == g.name) {
            Some(m) => m.items.extend(g.items),
            None => merged.push(g),
        }
    }
    merged
}

// ---------------------------------------------------------------- demoz

/// The years of the demo parties (`party.php?year=1995`) on the page `demos_top.php`.
pub fn parse_demo_years(html: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = html[at..].find("party.php?year=") {
        let s = at + i + 15;
        let n: String = html[s..].chars().take_while(char::is_ascii_digit).collect();
        at = s;
        if let Ok(y) = n.parse::<u16>() {
            if !out.contains(&y) {
                out.push(y);
            }
        }
    }
    out
}

/// The parties of a year (`../demo.php?party=63`, the text of the link): (id, name).
pub fn parse_parties(html: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = html[at..].find("demo.php?party=") {
        let s = at + i + 15;
        let n: String = html[s..].chars().take_while(char::is_ascii_digit).collect();
        let Some(gt) = html[s..].find('>') else { break };
        let end = find_ci(html, "</a>", s).unwrap_or(html.len());
        at = s;
        if let Ok(id) = n.parse::<u32>() {
            let name = text(&html[s + gt + 1..end.max(s + gt + 1)]);
            if !name.is_empty() && !out.iter().any(|(i, _)| *i == id) {
                out.push((id, name));
            }
        }
    }
    out
}

/// The zip of a party page (`demo.php?party=N`): all its works in one file.
pub fn parse_party(html: &str) -> Vec<Prog> {
    let Some((path, title, end)) = file_link(html) else { return Vec::new() };
    if title.is_empty() {
        return Vec::new();
    }
    // Its details link follows the file link.
    let near = &html[end..(end + 400).min(html.len())];
    vec![Prog { title, path, release: release_id(near), ..Default::default() }]
}

/// The demo lists `russian.php`, `other.php`: rows `<td>..<a href="demoz/x/Y.ZIP">Title</a></td><td>Author'YY</td>[<td>Release'YY</td>]`.
pub fn parse_demos(html: &str) -> Vec<Prog> {
    let mut out = Vec::new();
    for row in rows(html) {
        let c = cells(row);
        if c.len() < 2 {
            continue;
        }
        let Some((path, title, _)) = file_link(c[0]) else { continue };
        if title.is_empty() {
            continue;
        }
        out.push(Prog {
            title,
            path,
            publisher: text(c[1]),
            version: c.get(2).map(|s| text(s)).unwrap_or_default(),
            release: release_id(row),
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(norm_path("../demoz/demoz/A.ZIP"), "/demoz/demoz/A.ZIP");
        assert!(is_file_href("/system/A.ZIP") && is_file_href("gs/x.lha"));
        assert!(!is_file_href("/release.php?r=1") && !is_file_href("#s1") && !is_file_href("/pix/a.png") && !is_file_href("https://zxart.ee/x.zip"));
    }

    #[test]
    fn tails_of_rows() {
        let mut p = Prog::default();
        fill_tail(&mut p, "by Triumph'00 - электронная книга");
        assert_eq!((p.publisher.as_str(), p.desc.as_str()), ("Triumph'00", "электронная книга"));
        let mut p = Prog::default();
        fill_tail(&mut p, "(win)");
        assert_eq!(p.desc, "(win)");
    }
}
