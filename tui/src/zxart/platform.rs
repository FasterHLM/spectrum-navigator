//! The platform folders of the panel's root and the names of the dump layout
//! (`Platform/Category/Letter/Title (year)(credits)/files`).
//!
//! The platforms group the site's machine codes (its hardware catalogue,
//! `https://zxart.ee/hardware-data/`, category `computers`); a program is
//! under every platform any of its releases runs on. The file names follow
//! the user's dump of the site (TOSEC-like): `version(lang)(hardware)(Tape 1
//! of 2, Side A)[flag year credits].ext`, from what the API tells of each release.

use std::collections::HashSet;

use super::api::{self, Prod, Release};

/// A folder of the root: its name and the site's hardware codes it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub name: &'static str,
    pub codes: &'static [&'static str],
}

/// The platforms, in the root's order. The ZX Spectrum takes its models and
/// the clones that run its software; machines of their own (Next, ATM,
/// TS-Config...) have their own folder.
pub const PLATFORMS: &[Platform] = &[
    Platform {
        name: "ZX Spectrum",
        codes: &[
            "zx48", "zx16", "zx128", "zx+2", "zx+2b", "zx+3", "pentagon128", "pentagon512", "pentagon1024", "pentagon2666",
            "scorpion", "scorpion1024", "profi", "byte", "zxmphoenix", "baseconf", "zxevolution", "timex2048", "timex2068",
            "tk9x", "didaktik80", "hc2000", "alf",
        ],
    },
    Platform { name: "ZX Spectrum Next", codes: &["zxnext"] },
    Platform { name: "SAM Coup\u{e9}", codes: &["samcoupe"] },
    Platform { name: "Sinclair QL", codes: &["sinclairql"] },
    Platform { name: "ZX80", codes: &["zx80"] },
    Platform { name: "ZX81", codes: &["zx811", "zx812", "zx8116", "zx8132", "zx8164", "lambda8300"] },
    Platform { name: "TS-Config", codes: &["tsconf"] },
    Platform { name: "ATM", codes: &["atm", "atm2"] },
    Platform { name: "eLeMeNt ZX", codes: &["elementzxmb"] },
    Platform { name: "GMX", codes: &["gmx"] },
    Platform { name: "ZX-Uno", codes: &["zxuno"] },
    Platform { name: "Sprinter", codes: &["sprinter"] },
];

/// The API filter of platform `i` (`zxProdHardware=atm,atm2`).
pub fn filter(i: usize) -> Option<String> {
    PLATFORMS.get(i).map(|p| api::hardware_filter(p.codes))
}

/// Platform `i` by its name (tests, the live check).
pub fn by_name(name: &str) -> Option<usize> {
    PLATFORMS.iter().position(|p| p.name == name)
}

/// The ids whose names make a program's credit: its groups, else its
/// publishers, else its authors.
pub fn credit_ids(p: &Prod) -> &[u64] {
    if !p.group_ids.is_empty() {
        &p.group_ids
    } else if !p.publisher_ids.is_empty() {
        &p.publisher_ids
    } else {
        &p.author_ids
    }
}

/// The ids whose names a release's flag gives: its publishers, then its authors.
pub fn release_credit_ids(r: &Release) -> Vec<u64> {
    let mut seen = HashSet::new();
    r.publisher_ids.iter().chain(&r.author_ids).copied().filter(|i| seen.insert(*i)).collect()
}

/// Names a program folder gives at most (the rest as `…`: paths stay short).
const MAX_CREDITS: usize = 3;

/// A program's folder: `Title (year)(credits)`, `19xx` for no year, `-` for
/// no one, at most [`MAX_CREDITS`] names.
pub fn program_name(p: &Prod, credit: &[String]) -> String {
    let year = p.year.map_or_else(|| "19xx".to_string(), |y| y.to_string());
    let who = match credit.len() {
        0 => "-".to_string(),
        n if n > MAX_CREDITS => format!("{}, \u{2026}", credit[..MAX_CREDITS].join(", ")),
        _ => credit.join(", "),
    };
    let title = if p.title.trim().is_empty() { "(untitled)" } else { p.title.trim() };
    dump_safe(&format!("{title} ({year})({who})"))
}

/// A name as the dump writes it: `: * ? " < > |` and control characters
/// dropped (`Q*Bert` → `QBert`), `/` and `\` as `_`, runs of spaces as one.
pub fn dump_safe(s: &str) -> String {
    let kept: String = s
        .chars()
        .filter(|c| !c.is_control() && !":*?\"<>|".contains(*c))
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect();
    kept.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Documentation and pictures: left out of a program folder, as in the dump.
/// Everything else is kept (a black-list: loaders, data, Hobeta files...).
const DOC_EXTS: &[&str] = &[
    "txt", "nfo", "diz", "doc", "docx", "rtf", "pdf", "htm", "html", "md", "jpg", "jpeg", "png", "gif", "bmp", "scr",
];
/// Self-contained images, tapes and snapshots: a release made only of these
/// is flattened into the program folder under the dump's names.
const IMAGE_EXTS: &[&str] = &[
    "tap", "tzx", "pzx", "csw", "wav", "trd", "scl", "fdi", "fdd", "udi", "td0", "dsk", "d80", "d40", "mbd", "mgt", "sad", "opd",
    "mdr", "mdv", "img", "win", "sna", "snx", "z80", "szx", "slt", "sp", "p", "81", "o", "80", "z81", "nex", "spg", "rom", "dck", "hdf",
    "7z", "rar", "zip", "tar",
];
/// `Tape i of n` for tapes, `Disk i of n` for TR-DOS disks, `File i of n` else (as the dump).
const TAPE_EXTS: &[&str] = &["tap", "tzx", "pzx", "csw", "wav"];
const DISK_EXTS: &[&str] = &["trd", "scl"];

/// The extension of `name`, lower case (`""` for none; Hobeta's `$b`, `!c` kept).
pub fn ext_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() && !e.is_empty() && e.len() <= 5 && !e.contains(' ') => e.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// True for a Hobeta file (`name.$b`, `name.!c`): a TR-DOS file, not an image.
pub fn is_hobeta(name: &str) -> bool {
    let e = ext_of(name);
    e.len() == 2 && e.starts_with(['$', '!'])
}

/// True for documentation or a picture (left out of a flattened release).
pub fn is_doc(name: &str) -> bool {
    DOC_EXTS.contains(&ext_of(name).as_str())
}

/// True for a self-contained image (gets a dump name when its release is flattened).
pub fn is_image(name: &str) -> bool {
    !is_hobeta(name) && IMAGE_EXTS.contains(&ext_of(name).as_str())
}

/// The kind a file is numbered in: `Tape`, `Disk` or `File`.
pub fn kind_of(name: &str) -> &'static str {
    let e = ext_of(name);
    if TAPE_EXTS.contains(&e.as_str()) {
        "Tape"
    } else if DISK_EXTS.contains(&e.as_str()) {
        "Disk"
    } else {
        "File"
    }
}

/// Hardware a file name notes, as the dump writes it, when the platform is not that already.
const HW_TAGS: &[(&str, &str)] = &[
    ("atm", "ATM"),
    ("atm2", "ATM2"),
    ("tsconf", "TSConf"),
    ("baseconf", "BaseConf"),
    ("zxnext", "Next"),
    ("gs", "GS"),
    ("ngs", "NeoGS"),
    ("ts", "TS"),
    ("tsfm", "TSFM"),
    ("saa", "SAA"),
    ("kempstonmouse", "KM"),
];
/// Models with 128K or more: `(128K)` when no 16K/48K model is listed too.
const BIG_MODELS: &[&str] = &[
    "zx128", "zx+2", "zx+2b", "zx+3", "pentagon128", "pentagon512", "pentagon1024", "pentagon2666", "scorpion", "scorpion1024",
    "profi",
];

/// What a file name is made of, before repeated names are told apart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parts {
    /// Version, `(demo)`, `(EN)`, `(128K, KM)`, `(Tape 1 of 2, Side A)`.
    pub head: String,
    /// The flag letter (`a`, `h`, `tr`) and its text (`1995 Joker's Club`), if any.
    pub flag: Option<(String, String)>,
    /// The flag's text for a release that has none (when its name is repeated).
    pub detail: String,
    pub ext: String,
    /// The name when there is nothing else: the program's title.
    pub title: String,
}

/// `Side A`, `Part 2` from a file name (`Game - Side 1.tzx`).
fn side_of(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    for (word, label, digits_only) in [("side", "Side", false), ("part", "Part", true)] {
        let mut from = 0;
        while let Some(i) = lower[from..].find(word).map(|i| i + from) {
            from = i + word.len();
            let before_ok = i == 0 || !lower[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric());
            if !before_ok {
                continue;
            }
            let rest = name[from..].trim_start_matches([' ', '_', '-', '.']);
            let token: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let ok = !token.is_empty() && token.len() <= 2 && (!digits_only || token.chars().all(|c| c.is_ascii_digit()));
            if ok && (token.len() == 1 || token.chars().all(|c| c.is_ascii_digit())) {
                return Some(format!("{label} {}", token.to_ascii_uppercase()));
            }
        }
    }
    None
}

fn upper_langs(l: &[String]) -> String {
    l.iter().map(|s| s.to_ascii_uppercase()).collect::<Vec<_>>().join(", ")
}

/// The short name of machine `code` in a file name: `48K`, `128K`, else its platform.
fn machine_tag(code: &str) -> Option<String> {
    match code {
        "zx48" => Some("48K".into()),
        "zx16" => Some("16K".into()),
        c if BIG_MODELS.contains(&c) => Some("128K".into()),
        c => HW_TAGS
            .iter()
            .find(|(code, _)| *code == c)
            .map(|(_, t)| (*t).to_string())
            .or_else(|| PLATFORMS.iter().find(|p| p.codes.contains(&c)).map(|p| p.name.to_string())),
    }
}

/// The parts of the name of file `file` (`i` of `n` files of its kind —
/// [`kind_of`] — in release `r` of program `p`); `credit` names the release's
/// publishers and authors, `plat` the codes of the platform shown (not noted
/// again; a release only for another machine says which, `(48K)`).
pub fn file_parts(p: &Prod, r: &Release, credit: &[String], plat: &[&str], file: &str, i: usize, n: usize) -> Parts {
    let mut head = String::new();
    let version: String = r.version.trim().chars().take(32).collect();
    head.push_str(version.trim_end());
    let kind = r.release_type.to_ascii_lowercase();
    if kind == "demoversion" {
        head.push_str("(demo)");
    }
    let localized = kind == "localization";
    let langs = if localized || r.languages.is_empty() { &p.languages } else { &r.languages };
    if !langs.is_empty() {
        head.push_str(&format!("({})", upper_langs(langs)));
    }
    let hw: Vec<String> = r.hardware.iter().map(|h| h.to_ascii_lowercase()).collect();
    let mut tags = Vec::new();
    let small = hw.iter().any(|h| h == "zx48" || h == "zx16");
    if !small && hw.iter().any(|h| BIG_MODELS.contains(&h.as_str())) {
        tags.push("128K".to_string());
    }
    // Under a platform, a release that names machines, none of them its own.
    let machines: Vec<&String> = hw.iter().filter(|h| PLATFORMS.iter().any(|p| p.codes.contains(&h.as_str()))).collect();
    if !plat.is_empty() && !machines.is_empty() && !machines.iter().any(|h| plat.contains(&h.as_str())) {
        if let Some(t) = machine_tag(machines[0]).filter(|t| !tags.contains(t)) {
            tags.push(t);
        }
    }
    for (code, tag) in HW_TAGS {
        if hw.iter().any(|h| h == code) && !plat.contains(code) && !tags.iter().any(|t| t == tag) {
            tags.push((*tag).to_string());
        }
    }
    if !tags.is_empty() {
        head.push_str(&format!("({})", tags.join(", ")));
    }
    let ext = ext_of(file);
    if n > 1 {
        let mut t = format!("{} {} of {n}", kind_of(file), i + 1);
        if let Some(s) = side_of(file) {
            t.push_str(&format!(", {s}"));
        }
        head.push_str(&format!("({t})"));
    }
    let mut detail = String::new();
    if let Some(y) = r.year {
        detail.push_str(&y.to_string());
    }
    if !credit.is_empty() {
        if !detail.is_empty() {
            detail.push(' ');
        }
        let mut who = credit.iter().take(MAX_CREDITS).cloned().collect::<Vec<_>>().join(", ");
        if credit.len() > MAX_CREDITS {
            who.push_str(", …");
        }
        detail.push_str(&who);
    }
    let flag = match kind.as_str() {
        "rerelease" => Some(("a".to_string(), detail.clone())),
        "adaptation" | "crack" | "mod" | "bugfix" => Some(("h".to_string(), detail.clone())),
        "localization" => {
            let l = upper_langs(&r.languages);
            let t = [l, detail.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            Some(("tr".to_string(), t))
        }
        _ => None,
    };
    Parts { head, flag, detail, ext, title: p.title.trim().to_string() }
}

/// The name of `p`; `alt` > 0 tells a repeated name apart (`[a ...]`,
/// `[a2 ...]`; a flagged one `[h2 ...]`).
pub fn build(p: &Parts, alt: usize) -> String {
    let flag = match (&p.flag, alt) {
        (f, 0) => f.clone(),
        (Some((l, d)), k) => Some((format!("{l}{}", k + 1), d.clone())),
        (None, 1) => Some(("a".to_string(), p.detail.clone())),
        (None, k) => Some((format!("a{k}"), p.detail.clone())),
    };
    let mut stem = p.head.clone();
    if let Some((l, d)) = flag {
        if d.is_empty() {
            stem.push_str(&format!("[{l}]"));
        } else {
            stem.push_str(&format!("[{l} {d}]"));
        }
    }
    if stem.is_empty() {
        stem = if p.title.is_empty() { "(untitled)".to_string() } else { p.title.clone() };
    }
    if p.ext.is_empty() {
        dump_safe(&stem)
    } else {
        dump_safe(&format!("{stem}.{}", p.ext))
    }
}

/// The names of all `parts`, a repeated one told apart by [`build`]'s `alt`.
pub fn unique_names(parts: &[Parts]) -> Vec<String> {
    let mut used = HashSet::new();
    parts
        .iter()
        .map(|p| {
            let mut name = build(p, 0);
            // Each `alt` gives another name: this ends.
            let mut k = 1;
            while used.contains(&name.to_lowercase()) {
                name = build(p, k);
                k += 1;
            }
            used.insert(name.to_lowercase());
            name
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prod() -> Prod {
        Prod { title: "Budgeter".into(), year: Some(1983), languages: vec!["en".into()], ..Prod::default() }
    }

    fn rel(kind: &str, year: Option<u32>) -> Release {
        Release { release_type: kind.into(), year, ..Release::default() }
    }

    #[test]
    fn program_folders() {
        let mut p = prod();
        assert_eq!(program_name(&p, &["Timex Computer Corporation".into()]), "Budgeter (1983)(Timex Computer Corporation)");
        p.year = None;
        assert_eq!(program_name(&p, &[]), "Budgeter (19xx)(-)");
        assert_eq!(program_name(&p, &["eYe-Q".into(), "Power of Sound".into()]), "Budgeter (19xx)(eYe-Q, Power of Sound)");
        p.title = "Arkanoid: Revenge of Q*Bert 1/2".into();
        assert_eq!(program_name(&p, &[]), "Arkanoid Revenge of QBert 1_2 (19xx)(-)");
        p.publisher_ids = vec![2];
        p.author_ids = vec![3];
        assert_eq!(credit_ids(&p), [2]);
        p.group_ids = vec![1];
        assert_eq!(credit_ids(&p), [1]);
    }

    #[test]
    fn repeated_releases_get_alternate_flags() {
        let p = prod();
        let credit = vec!["Timex Computer Corporation".to_string()];
        let parts: Vec<Parts> =
            (0..3).map(|_| file_parts(&p, &rel("original", Some(1983)), &credit, &["zx48"], "budgeter.dck", 0, 1)).collect();
        assert_eq!(
            unique_names(&parts),
            ["(EN).dck", "(EN)[a 1983 Timex Computer Corporation].dck", "(EN)[a2 1983 Timex Computer Corporation].dck"]
        );
        // Hacks: `[h ...]`, repeated `[h2 ...]`.
        let h = file_parts(&p, &rel("crack", Some(1997)), &["Flash".into()], &["zx48"], "Q10.scl", 0, 1);
        assert_eq!(unique_names(&[h.clone(), h]), ["(EN)[h 1997 Flash].scl", "(EN)[h2 1997 Flash].scl"]);
    }

    #[test]
    fn tags_of_a_file() {
        let p = prod();
        let mut r = rel("localization", Some(1995));
        r.languages = vec!["ru".into()];
        let n = build(&file_parts(&p, &r, &["Joker's Club".into(), "Joker".into()], &["zx48"], "z.scl", 0, 1), 0);
        assert_eq!(n, "(EN)[tr RU 1995 Joker's Club, Joker].scl");
        // 128K only, a mouse, a version; two tapes with their sides.
        let mut r = rel("original", None);
        r.hardware = vec!["zx128".into(), "kempstonmouse".into()];
        r.version = "v2.1".into();
        let a = file_parts(&p, &r, &[], &["zx48", "zx128"], "Game - Side A.tzx", 0, 2);
        assert_eq!(build(&a, 0), "v2.1(EN)(128K, KM)(Tape 1 of 2, Side A).tzx");
        let b = file_parts(&p, &r, &[], &["zx48", "zx128"], "GAME_PART_2.TAP", 1, 2);
        assert_eq!(build(&b, 0), "v2.1(EN)(128K, KM)(Tape 2 of 2, Part 2).tap");
        // Nothing to say: the title.
        let mut q = prod();
        q.languages.clear();
        assert_eq!(build(&file_parts(&q, &rel("unknown", None), &[], &["zx48"], "x.scl", 0, 1), 0), "Budgeter.scl");
        // The platform's own machine is not noted.
        let mut r = rel("original", None);
        r.hardware = vec!["tsconf".into(), "gs".into()];
        assert_eq!(build(&file_parts(&q, &r, &[], &["tsconf"], "x.spg", 0, 1), 0), "(GS).spg");
        assert_eq!(build(&file_parts(&q, &r, &[], &["zx48"], "x.spg", 0, 1), 0), "(TSConf, GS).spg");
    }

    #[test]
    fn platform_filters() {
        assert_eq!(filter(by_name("ATM").unwrap()).unwrap(), "zxProdHardware=atm,atm2");
        assert!(filter(0).unwrap().contains("zx%2B3"));
        assert_eq!(filter(99), None);
        assert!(is_image("A.TZX") && is_image("a.pzx") && is_image("a.wav") && !is_image("tap") && !is_image("x.$b"));
        assert!(is_hobeta("GAME.$B") && is_hobeta("x.!c") && !is_hobeta("x.tap"));
        assert!(is_doc("readme.TXT") && is_doc("inlay.jpg") && !is_doc("x.$b") && !is_doc("QLGAME_exe") && !is_doc("a.bas"));
        assert_eq!((kind_of("a.tap"), kind_of("a.scl"), kind_of("a.dsk"), kind_of("a.z80")), ("Tape", "Disk", "File", "File"));
    }
}
