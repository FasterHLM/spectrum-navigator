//! Writing settings back into `sn.toml` (Save setup, Shift+F9; autosave on
//! exit; Options > Colors): only the keys the program manages are replaced,
//! added or removed, line by line. Comments, blank lines, the key map and keys
//! it does not know stay as they are; the result is checked before it replaces
//! the file, and the file is replaced at once (written beside it, then renamed).

use std::path::Path;

use toml::{Table, Value};

use crate::cfgloc::ConfigLoc;

/// One managed setting: its section, key and new value as TOML text
/// (`"\"full\""`, `"true"`); `None` removes the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub section: &'static str,
    pub key: String,
    pub value: Option<String>,
}

impl Edit {
    pub fn set(section: &'static str, key: &str, value: Value) -> Edit {
        Edit { section, key: key.to_string(), value: Some(value.to_string()) }
    }

    pub fn remove(section: &'static str, key: &str) -> Edit {
        Edit { section, key: key.to_string(), value: None }
    }
}

/// What a line of the file is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// `[name]`; an array of tables (`[[name]]`) never matches a managed section.
    Header(String),
    /// `key = value` in a section (`""` before the first header): the key and
    /// where the text after its `=` starts.
    Key { section: String, key: String, rest: usize },
    Other,
}

/// The key at the start of `t` (bare or in quotes) and the length it takes.
fn key_of(t: &str) -> Option<(String, usize)> {
    let mut it = t.char_indices();
    match it.next()? {
        (_, q @ ('"' | '\'')) => {
            let end = t[1..].find(q)? + 1;
            Some((t[1..end].to_string(), end + 1))
        }
        _ => {
            let end = t.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).unwrap_or(t.len());
            (end > 0).then(|| (t[..end].to_string(), end))
        }
    }
}

/// Sorts the lines; text inside multi-line strings is never a header or key.
fn classify(lines: &[String]) -> Vec<Line> {
    let mut out = Vec::with_capacity(lines.len());
    let mut section = String::new();
    let mut in_multi: Option<&str> = None;
    for l in lines {
        let t = l.trim_start();
        if let Some(q) = in_multi {
            if l.matches(q).count() % 2 == 1 {
                in_multi = None;
            }
            out.push(Line::Other);
            continue;
        }
        let kind = if t.starts_with("[[") {
            section = format!("[{}", t.trim_end());
            Line::Header(section.clone())
        } else if let Some(inner) = t.strip_prefix('[') {
            let name = inner.split(']').next().unwrap_or("").trim().trim_matches('"').to_string();
            section = name.clone();
            Line::Header(name)
        } else if t.starts_with('#') || t.is_empty() {
            Line::Other
        } else {
            match key_of(t) {
                Some((key, n)) if t[n..].trim_start().starts_with('=') => {
                    let eq = l.len() - t.len() + n + t[n..].find('=').unwrap_or(0);
                    Line::Key { section: section.clone(), key, rest: eq + 1 }
                }
                _ => Line::Other,
            }
        };
        // A value that opens a multi-line string: the lines up to its end are text.
        for q in ["\"\"\"", "'''"] {
            if matches!(kind, Line::Key { .. }) && l.matches(q).count() % 2 == 1 {
                in_multi = Some(q);
            }
        }
        out.push(kind);
    }
    out
}

/// The value written as TOML text `v`.
fn value_of(v: &str) -> Option<Value> {
    toml::from_str::<Table>(&format!("v = {v}")).ok()?.remove("v")
}

/// `text` (what follows the `=`) cut into the value and a trailing comment.
fn split_comment(text: &str) -> (&str, &str) {
    for (i, _) in text.match_indices('#') {
        if value_of(&text[..i]).is_some() {
            return (&text[..i], &text[i..]);
        }
    }
    (text, "")
}

/// Line `l` of a key with its value replaced by `v`; its indent, the key as
/// written and a trailing comment (at its column when there is room) stay.
fn replace_value(l: &str, rest: usize, v: &str) -> String {
    let after = &l[rest..];
    let lead = &after[..after.len() - after.trim_start().len()];
    let (old, comment) = split_comment(after.trim_start());
    if comment.is_empty() {
        return format!("{}{lead}{v}", &l[..rest]);
    }
    let pad = old.len().saturating_sub(v.len()).max(1);
    format!("{}{lead}{v}{}{comment}", &l[..rest], " ".repeat(pad))
}

fn find_key(kinds: &[Line], section: &str, key: &str) -> Option<(usize, usize)> {
    kinds.iter().enumerate().find_map(|(i, k)| match k {
        Line::Key { section: s, key: k, rest } if s == section && k == key => Some((i, *rest)),
        _ => None,
    })
}

/// Where a new key of `section` goes: after its last key (or its header);
/// `None` when the file has no such section.
fn insert_at(kinds: &[Line], section: &str) -> Option<usize> {
    let head = kinds.iter().position(|k| *k == Line::Header(section.to_string()))?;
    let mut at = head + 1;
    for (i, k) in kinds.iter().enumerate().skip(head + 1) {
        match k {
            Line::Header(_) => break,
            Line::Key { section: s, .. } if s == section => at = i + 1,
            _ => {}
        }
    }
    Some(at)
}

/// The table without the managed keys (and without sections left empty by that).
fn without(t: &Table, edits: &[Edit]) -> Table {
    let mut t = t.clone();
    for e in edits {
        let empty = match t.get_mut(e.section) {
            Some(Value::Table(s)) => {
                s.remove(&e.key);
                s.is_empty()
            }
            _ => false,
        };
        if empty {
            t.remove(e.section);
        }
    }
    t
}

/// `text` with `edits` made. Fails, changing nothing, when `text` is not valid
/// TOML or the result would not read back as exactly the old settings plus the edits.
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, String> {
    let old: Table = toml::from_str(text).map_err(|e| {
        let first = e.message().lines().next().unwrap_or("syntax error").to_string();
        format!("sn.toml has errors ({first}); not saved")
    })?;
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for e in edits {
        let kinds = classify(&lines);
        let line = |v: &str| format!("{} = {v}", e.key);
        match (find_key(&kinds, e.section, &e.key), &e.value) {
            (Some((i, rest)), Some(v)) => lines[i] = replace_value(&lines[i], rest, v),
            (Some((i, _)), None) => {
                lines.remove(i);
            }
            (None, Some(v)) => match insert_at(&kinds, e.section) {
                Some(at) => lines.insert(at, line(v)),
                None => {
                    if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                        lines.push(String::new());
                    }
                    lines.push(format!("[{}]", e.section));
                    lines.push(line(v));
                }
            },
            (None, None) => {}
        }
    }
    let mut out = lines.join(eol);
    if !out.is_empty() {
        out.push_str(eol);
    }
    // The check: the new text reads back as the old settings with the edits made.
    let new: Table = toml::from_str(&out).map_err(|_| "sn.toml: cannot update it safely; not saved".to_string())?;
    for e in edits {
        let got = new.get(e.section).and_then(Value::as_table).and_then(|s| s.get(&e.key));
        let want = e.value.as_deref().and_then(value_of);
        if got != want.as_ref() {
            return Err(format!("sn.toml: cannot update {}.{}; not saved", e.section, e.key));
        }
    }
    if without(&old, edits) != without(&new, edits) {
        return Err("sn.toml: cannot update it safely; not saved".to_string());
    }
    Ok(out)
}

/// The first line of a new `sn.toml` (no file, no template).
const NEW_FILE: &str = "# sn settings (see sn.toml of the distribution for all of them).\n";

/// The byte order mark some editors put at the start of a UTF-8 file.
const BOM: char = '\u{feff}';

/// Makes `edits` in the settings file of `loc` (`loc.file`). A missing file is
/// made from the old `config.cfg` of the same place, else from the template
/// (their comments kept), else from scratch; its folder is made too. A link is
/// followed: the file it points to is replaced. Returns whether the file was
/// written: an unchanged text is not written again.
pub fn save(loc: &ConfigLoc, edits: &[Edit]) -> Result<bool, String> {
    let read = |p: &Path| match std::fs::read_to_string(p) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", p.display())),
    };
    let target = match std::fs::symlink_metadata(&loc.file) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(&loc.file).map_err(|e| format!("{}: {e}", loc.file.display()))?,
        _ => loc.file.clone(),
    };
    let own = read(&target)?;
    let text = match &own {
        Some(t) => t.clone(),
        None => {
            let mut found = None;
            for p in loc.legacy.iter().chain(&loc.template) {
                if let Some(t) = read(p)? {
                    found = Some(t);
                    break;
                }
            }
            found.unwrap_or_else(|| NEW_FILE.to_string())
        }
    };
    let bom = text.starts_with(BOM);
    let body = text.strip_prefix(BOM).unwrap_or(&text);
    let mut out = apply(body, edits)?;
    if bom {
        out.insert(0, BOM);
    }
    if own.as_deref() == Some(out.as_str()) {
        return Ok(false);
    }
    if let Some(dir) = target.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    write_atomic(&target, &out)?;
    Ok(true)
}

/// Replaces the file at `path` with `text` at once: written to a new file of its
/// own beside it (`sn.toml.<process>.tmp`), then renamed over it. A read-only
/// file is refused.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let meta = std::fs::metadata(path).ok();
    if meta.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(format!("{} is read-only", path.display()));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    // A file left by a crash of this same process number is not ours to keep.
    let _ = std::fs::remove_file(&tmp);
    let mut made = false;
    let r = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        made = true;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if let Some(m) = &meta {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = r {
        if made {
            let _ = std::fs::remove_file(&tmp);
        }
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

/// An exit save failed: the reason waits beside the settings for the next start.
pub fn note_failure(loc: &ConfigLoc, reason: &str) {
    let _ = std::fs::write(loc.failure_note(), reason);
}

/// The reason the last exit save failed, if one is waiting (it is taken).
pub fn take_failure(loc: &ConfigLoc) -> Option<String> {
    let note = loc.failure_note();
    let text = std::fs::read_to_string(&note).ok()?;
    let _ = std::fs::remove_file(&note);
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Value {
        Value::String(v.to_string())
    }

    #[test]
    fn replaces_inserts_and_removes_keeping_the_rest() {
        let text = "# top comment\n[copy]\nauto_move = false           # compact\n\n[keys]  # map\n\"alt+q\" = \"Quit\"\n# \"x\" = \"y\"\n[colors]\npanel_text = \"white on blue\"\n";
        let edits = [
            Edit::set("copy", "auto_move", Value::Boolean(true)),
            Edit::set("ui", "autosave", Value::Boolean(false)),
            Edit::remove("colors", "panel_text"),
            Edit::set("colors", "scheme", s("far")),
        ];
        let out = apply(text, &edits[..2]).unwrap();
        assert!(out.starts_with("# top comment\n[copy]\nauto_move = true            # compact\n"), "{out}");
        assert!(out.contains("[keys]  # map\n\"alt+q\" = \"Quit\"\n# \"x\" = \"y\"\n"));
        assert!(out.ends_with("\n\n[ui]\nautosave = false\n"), "{out}");
        let out = apply(&out, &edits[2..]).unwrap();
        assert!(out.contains("[colors]\nscheme = \"far\"\n") && !out.contains("panel_text"), "{out}");
        // Applying the same edits again changes nothing.
        assert_eq!(apply(&out, &edits[2..]).unwrap(), out);
    }

    #[test]
    fn crlf_and_quoted_keys_and_hash_in_strings() {
        let text = "[panels]\r\n\"left\" = 'C:\\a#b'  # old\r\nright = \"x\"\r\n";
        let out = apply(text, &[Edit::set("panels", "left", s("D:\\games"))]).unwrap();
        // The key as written, the comment after the new value.
        assert!(out.starts_with("[panels]\r\n\"left\" = ") && out.contains(" # old\r\nright"), "{out:?}");
        let t: Table = toml::from_str(&out).unwrap();
        assert_eq!(t["panels"]["left"].as_str(), Some("D:\\games"));
        assert!(out.ends_with("right = \"x\"\r\n"));
    }

    #[test]
    fn a_multiline_string_is_not_read_as_keys() {
        let text = "[ui]\nnote = \"\"\"\n[panels]\nleft = 1\n\"\"\"\n";
        let out = apply(text, &[Edit::set("panels", "left", s("x"))]).unwrap();
        assert!(out.starts_with(text) && out.ends_with("[panels]\nleft = \"x\"\n"), "{out}");
    }

    #[test]
    fn broken_or_conflicting_files_are_refused() {
        assert!(apply("[copy\nx=1\n", &[Edit::set("ui", "autosave", Value::Boolean(true))]).is_err());
        // `ui` made by a dotted key: a `[ui]` header would break the file.
        let r = apply("ui.mouse = true\n", &[Edit::set("ui", "autosave", Value::Boolean(true))]);
        assert!(r.is_err(), "{r:?}");
    }
}
