//! Settings: key map, copy options, the saved setup and the colours, loaded
//! from `sn.toml` ([`crate::cfgloc`]; written back into it: [`crate::cfgfile`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use toml::{Table, Value};
use zxsn_core::copy::CopyCfg;
use zxsn_core::Encoding;

use crate::app::{Action, Side};
use crate::cfgfile::Edit;
use crate::cfgloc::ConfigLoc;
use crate::keymap::{action_from_name, default_keys, KeySpec};
use crate::panel::{PanelMode, PanelView, SortMode};
use crate::theme::{El, Pair, Palette, Scheme, ELEMENTS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Canonical key name (`"alt+f5"`) -> action.
    pub keys: BTreeMap<String, Action>,
    pub copy: CopyCfg,
    /// `[ui] mouse` of the former console version; the window ignores it. Still read, so
    /// older config files load without a message.
    pub mouse: bool,
    /// `[ui] autosave`: the setup is saved on exit (FAR's Auto save setup).
    pub autosave: bool,
    /// `[ui] find_in_images`: the file search (Alt+F7) also looks inside disk and tape images.
    pub find_in_images: bool,
    /// The panels, viewer and window as saved last (`[panels]`, `[viewer]`, `[window]`).
    pub setup: Setup,
    /// `[colors]`.
    pub colors: Colors,
    /// The file could not be read or parsed (the defaults are in use): nothing is
    /// saved over it, so its settings are not lost.
    pub load_failed: bool,
    /// The keys (`"copy.auto_move"`) whose values were invalid when read.
    pub invalid: BTreeSet<String>,
    /// `[favorites]`: folders of the drive menu (Alt+F1/Alt+F2), name -> folder,
    /// in the order of the file; the first ten get the keys 1..9, 0.
    pub favorites: Vec<(String, PathBuf)>,
    /// `[emulator]`: the program Shift+Enter runs a file in.
    pub emulator: Emulator,
}

/// `[emulator]`: `command`, its `args` (`%f` is the file's full path) and
/// `[emulator.ext]`, a command of its own for an extension (the same `args`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emulator {
    pub command: Option<String>,
    pub args: Vec<String>,
    /// Lowercase extension without the dot -> command.
    pub ext: BTreeMap<String, String>,
}

impl Default for Emulator {
    fn default() -> Self {
        Emulator { command: None, args: vec!["%f".to_string()], ext: BTreeMap::new() }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            keys: default_keys(),
            copy: CopyCfg::default(),
            mouse: true,
            autosave: true,
            find_in_images: true,
            setup: Setup::default(),
            colors: Colors::default(),
            load_failed: false,
            invalid: BTreeSet::new(),
            favorites: Vec::new(),
            emulator: Emulator::default(),
        }
    }
}

/// One panel as saved: its PC folder, layout and sort (`None`: not in the file).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PanelSetup {
    pub dir: Option<PathBuf>,
    pub mode: Option<PanelMode>,
    pub sort: Option<SortMode>,
    /// `left_reverse`, `right_reverse`: the sort order reversed.
    pub reverse: Option<bool>,
}

/// The window as saved: inner size and outer position in points, the zoom in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WindowSetup {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub zoom: Option<u16>,
    pub maximized: Option<bool>,
}

/// What Save setup keeps besides the options: the panels, the active one and
/// what the other one shows (quick view, info), the viewer's encoding, the window.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Setup {
    pub left: PanelSetup,
    pub right: PanelSetup,
    pub active: Option<Side>,
    pub view: Option<PanelView>,
    pub encoding: Option<Encoding>,
    pub window: WindowSetup,
}

impl Setup {
    /// The saved folders of the panels that still exist; the others are `fallback`.
    pub fn start_dirs(&self, fallback: &Path) -> (PathBuf, PathBuf) {
        let pick = |p: &PanelSetup| p.dir.clone().filter(|d| d.is_dir()).unwrap_or_else(|| fallback.to_path_buf());
        (pick(&self.left), pick(&self.right))
    }
}

/// The colours: a scheme and the colours changed over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colors {
    pub scheme: Scheme,
    pub palette: Palette,
}

impl Default for Colors {
    fn default() -> Self {
        Colors::of(Scheme::default())
    }
}

impl Colors {
    /// All colours of `scheme`, none changed.
    pub fn of(scheme: Scheme) -> Colors {
        Colors { scheme, palette: scheme.palette() }
    }

    pub fn get(&self, el: El) -> Pair {
        self.palette[el as usize]
    }

    pub fn set(&mut self, el: El, p: Pair) {
        self.palette[el as usize] = p;
    }

    /// The colours that differ from the scheme's.
    pub fn changed(&self) -> impl Iterator<Item = (El, Pair)> + '_ {
        let base = self.scheme.palette();
        ELEMENTS.iter().map(|e| e.el).filter(move |&el| base[el as usize] != self.palette[el as usize]).map(|el| (el, self.get(el)))
    }
}

/// Names of the values in the file.
const MODES: [(PanelMode, &str); 4] =
    [(PanelMode::Brief, "brief"), (PanelMode::Medium, "medium"), (PanelMode::Full, "full"), (PanelMode::Wide, "wide")];
const SORTS: [(SortMode, &str); 5] = [
    (SortMode::Name, "name"),
    (SortMode::Ext, "ext"),
    (SortMode::Size, "size"),
    (SortMode::Date, "date"),
    (SortMode::Unsorted, "unsorted"),
];
const VIEWS: [(PanelView, &str); 3] = [(PanelView::Files, "files"), (PanelView::QuickView, "quick"), (PanelView::Info, "info")];
const SIDES: [(Side, &str); 2] = [(Side::Left, "left"), (Side::Right, "right")];
const ENCODINGS: [(Encoding, &str); 5] = [
    (Encoding::Cp866, "cp866"),
    (Encoding::Cp1251, "cp1251"),
    (Encoding::Koi8r, "koi8r"),
    (Encoding::Utf8, "utf8"),
    (Encoding::Zx, "zx"),
];

fn name_of<T: PartialEq + Copy>(table: &[(T, &'static str)], v: T) -> &'static str {
    table.iter().find(|(t, _)| *t == v).map_or("", |(_, n)| n)
}

/// The value named `s` (any case; `-` ignored: `KOI8-R`, `UTF-8`).
fn by_name<T: Copy>(table: &[(T, &'static str)], s: &str) -> Option<T> {
    let s = s.trim().to_ascii_lowercase().replace('-', "");
    table.iter().find(|(_, n)| *n == s).map(|(t, _)| *t)
}

/// What [`Config::parse`] could not take: unknown names and bad values.
#[derive(Default)]
struct Problems {
    unknown: Vec<String>,
    invalid: Vec<String>,
}

impl Problems {
    fn message(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.unknown.is_empty() {
            parts.push(format!("unknown {}", self.unknown.join(", ")));
        }
        if !self.invalid.is_empty() {
            parts.push(format!("invalid {}", self.invalid.join(", ")));
        }
        (!parts.is_empty()).then(|| format!("config: ignored {}", parts.join("; ")))
    }

    fn bad<T>(&mut self, at: String) -> Option<T> {
        self.invalid.push(at);
        None
    }
}

/// A string value named by `table`; a bad one is noted as `section.key`.
fn named<T: Copy>(v: &Value, table: &[(T, &'static str)], at: String, p: &mut Problems) -> Option<T> {
    v.as_str().and_then(|s| by_name(table, s)).or_else(|| p.bad(at))
}

/// An integer value in `range`; a bad one is noted as `section.key`.
fn int<T: TryFrom<i64>>(v: &Value, range: std::ops::RangeInclusive<i64>, at: String, p: &mut Problems) -> Option<T> {
    v.as_integer().filter(|n| range.contains(n)).and_then(|n| T::try_from(n).ok()).or_else(|| p.bad(at))
}

fn boolean(v: &Value, at: String, p: &mut Problems) -> Option<bool> {
    v.as_bool().or_else(|| p.bad(at))
}

/// Section `name` of `table` (`empty` when missing; a value that is not a table is invalid).
fn section_of<'a>(table: &'a Table, empty: &'a Table, name: &str, p: &mut Problems) -> &'a Table {
    match table.get(name) {
        Some(Value::Table(t)) => t,
        Some(_) => {
            p.invalid.push(name.to_string());
            empty
        }
        None => empty,
    }
}

/// The sections of the file; anything else at the top is unknown.
const SECTIONS: [&str; 9] = ["ui", "copy", "keys", "panels", "viewer", "window", "colors", "favorites", "emulator"];

impl Config {
    /// Reads the settings of `loc`: its file, else the old `config.cfg`, else the
    /// template, else the defaults (silently). A broken file gives the defaults and
    /// a message for the status line (and nothing is saved over it).
    pub fn load(loc: &ConfigLoc) -> (Config, Option<String>) {
        match loc.source() {
            Some(p) => Config::load_from(&p),
            None => (Config::default(), None),
        }
    }

    /// The settings in the file at `path`.
    pub fn load_from(path: &Path) -> (Config, Option<String>) {
        match std::fs::read(path) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Config::parse(&text),
                Err(_) => Config::failed(format!("config: {}: not UTF-8 text; using defaults", path.display())),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), None),
            Err(e) => Config::failed(format!("config: {}: {e}", path.display())),
        }
    }

    /// The defaults in place of a file that could not be read: never saved over it.
    fn failed(msg: String) -> (Config, Option<String>) {
        (Config { load_failed: true, ..Config::default() }, Some(msg))
    }

    /// Parses a config text over the defaults. A syntax error gives the defaults
    /// (and [`Config::load_failed`]); an unknown name or a bad value (a wrong type,
    /// out of range) skips just that key; either way one message is returned.
    pub fn parse(text: &str) -> (Config, Option<String>) {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let table: Table = match toml::from_str(text) {
            Ok(t) => t,
            Err(e) => {
                let first = e.message().lines().next().unwrap_or("syntax error").to_string();
                return Config::failed(format!("config: {first}; using defaults"));
            }
        };
        let mut cfg = Config::default();
        let mut p = Problems::default();
        let empty = Table::new();
        let section = |name: &str, p: &mut Problems| section_of(&table, &empty, name, p);
        for k in table.keys().filter(|k| !SECTIONS.contains(&k.as_str()) && *k != "mouse") {
            p.unknown.push(format!("setting \"{k}\""));
        }
        // `[ui] mouse` wins; a top-level `mouse` (before any table) is accepted too.
        if let Some(v) = table.get("mouse").and_then(|v| boolean(v, "mouse".into(), &mut p)) {
            cfg.mouse = v;
        }
        for (k, v) in section("ui", &mut p) {
            let at = format!("ui.{k}");
            match k.as_str() {
                "mouse" => cfg.mouse = boolean(v, at, &mut p).unwrap_or(cfg.mouse),
                "autosave" => cfg.autosave = boolean(v, at, &mut p).unwrap_or(cfg.autosave),
                "find_in_images" => cfg.find_in_images = boolean(v, at, &mut p).unwrap_or(cfg.find_in_images),
                // Kept by older versions (F2 opened on it); F2 now always opens on TRD.
                "last_new_image" => {}
                _ => p.unknown.push(format!("setting \"{at}\"")),
            }
        }
        let c = &mut cfg.copy;
        for (k, v) in section("copy", &mut p) {
            let at = format!("copy.{k}");
            match k.as_str() {
                "hobeta_start_addr" => c.hobeta_start_addr = int(v, 0..=0xFFFF, at, &mut p).unwrap_or(c.hobeta_start_addr),
                "no_hob_naming" => c.no_hob_naming = int(v, 0..=0xFF, at, &mut p).unwrap_or(c.no_hob_naming),
                "auto_move" => c.auto_move = boolean(v, at, &mut p).unwrap_or(c.auto_move),
                _ => p.unknown.push(format!("setting \"{at}\"")),
            }
        }
        for (k, a) in section("keys", &mut p) {
            match (KeySpec::parse(k), a.as_str().and_then(action_from_name)) {
                (Some(spec), Some(action)) => {
                    cfg.keys.insert(spec.to_string(), action);
                }
                (None, _) => p.unknown.push(format!("key \"{k}\"")),
                (_, None) => p.unknown.push(format!("action \"{}\"", a.as_str().map_or_else(|| a.to_string(), str::to_string))),
            }
        }
        for (name, v) in section("favorites", &mut p) {
            match v.as_str() {
                Some(path) => cfg.favorites.push((name.clone(), crate::drives::expand_home(path))),
                None => p.invalid.push(format!("favorites.{name}")),
            }
        }
        for (k, v) in section("emulator", &mut p) {
            let at = format!("emulator.{k}");
            match k.as_str() {
                "command" => match v.as_str() {
                    Some(s) => cfg.emulator.command = Some(s.to_string()),
                    None => p.invalid.push(at),
                },
                "args" => match v.as_array().map(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()) {
                    Some(Some(list)) => cfg.emulator.args = list,
                    _ => p.invalid.push(at),
                },
                "ext" => match v.as_table() {
                    Some(t) => {
                        for (e, c) in t {
                            match c.as_str() {
                                Some(c) => {
                                    cfg.emulator.ext.insert(e.trim_start_matches('.').to_ascii_lowercase(), c.to_string());
                                }
                                None => p.invalid.push(format!("emulator.ext.{e}")),
                            }
                        }
                    }
                    None => p.invalid.push(at),
                },
                _ => p.unknown.push(format!("setting \"{at}\"")),
            }
        }
        // The toml map is sorted: put them back in the order of the file.
        let order = section_keys(text, "favorites");
        cfg.favorites.sort_by_key(|(n, _)| order.iter().position(|k| k == n).unwrap_or(usize::MAX));
        cfg.setup = parse_setup(section("panels", &mut p), section("viewer", &mut p), section("window", &mut p), &mut p);
        cfg.colors = parse_colors(section("colors", &mut p), &mut p);
        cfg.invalid = p.invalid.iter().cloned().collect();
        (cfg, p.message())
    }

    /// Whether the user's text of `at` (`"copy.auto_move"`) stays as it is on a
    /// save: it was invalid when read and the value is still the default one.
    fn keeps(&self, at: &str, untouched: bool) -> bool {
        untouched && self.invalid.contains(at)
    }

    /// The edits that save the setup: options, panels, viewer, window and colours.
    pub fn setup_edits(&self) -> Vec<Edit> {
        let s = &self.setup;
        let text = |v: &str| Value::String(v.to_string());
        let d = Config::default();
        let opts = [
            ("ui", "autosave", Value::Boolean(self.autosave), self.autosave == d.autosave),
            ("ui", "find_in_images", Value::Boolean(self.find_in_images), self.find_in_images == d.find_in_images),
            ("copy", "hobeta_start_addr", Value::Integer(self.copy.hobeta_start_addr.into()), self.copy.hobeta_start_addr == d.copy.hobeta_start_addr),
            ("copy", "no_hob_naming", Value::Integer(self.copy.no_hob_naming.into()), self.copy.no_hob_naming == d.copy.no_hob_naming),
            ("copy", "auto_move", Value::Boolean(self.copy.auto_move), self.copy.auto_move == d.copy.auto_move),
        ];
        let mut e: Vec<Edit> = opts
            .into_iter()
            .filter(|(sec, key, _, untouched)| !self.keeps(&format!("{sec}.{key}"), *untouched))
            .map(|(sec, key, v, _)| Edit::set(sec, key, v))
            .collect();
        for (side, p) in [("left", &s.left), ("right", &s.right)] {
            // A folder whose name is not text cannot be kept.
            if let Some(d) = p.dir.as_ref().and_then(|d| d.to_str()) {
                e.push(Edit::set("panels", side, text(d)));
            }
            if let Some(m) = p.mode {
                e.push(Edit::set("panels", &format!("{side}_mode"), text(name_of(&MODES, m))));
            }
            if let Some(m) = p.sort {
                e.push(Edit::set("panels", &format!("{side}_sort"), text(name_of(&SORTS, m))));
            }
            if let Some(r) = p.reverse {
                e.push(Edit::set("panels", &format!("{side}_reverse"), Value::Boolean(r)));
            }
        }
        if let Some(a) = s.active {
            e.push(Edit::set("panels", "active", text(name_of(&SIDES, a))));
        }
        if let Some(v) = s.view {
            e.push(Edit::set("panels", "view", text(name_of(&VIEWS, v))));
        }
        if let Some(enc) = s.encoding {
            e.push(Edit::set("viewer", "encoding", text(name_of(&ENCODINGS, enc))));
        }
        let w = &s.window;
        let ints = [
            ("width", w.width.map(i64::from)),
            ("height", w.height.map(i64::from)),
            ("x", w.x.map(i64::from)),
            ("y", w.y.map(i64::from)),
            ("zoom", w.zoom.map(i64::from)),
        ];
        e.extend(ints.into_iter().filter_map(|(k, v)| v.map(|v| Edit::set("window", k, Value::Integer(v)))));
        if let Some(m) = w.maximized {
            e.push(Edit::set("window", "maximized", Value::Boolean(m)));
        }
        e.extend(self.color_edits());
        e
    }

    /// The edits that save the colours: the scheme, the colours changed over it;
    /// the keys of the colours not changed are removed (an invalid one the user
    /// wrote stays as it is while its colour is the scheme's).
    pub fn color_edits(&self) -> Vec<Edit> {
        let mut e = Vec::new();
        if !self.keeps("colors.scheme", self.colors.scheme == Scheme::default()) {
            e.push(Edit::set("colors", "scheme", Value::String(self.colors.scheme.key().to_string())));
        }
        let changed: Vec<(El, Pair)> = self.colors.changed().collect();
        for info in &ELEMENTS {
            match changed.iter().find(|(el, _)| *el == info.el) {
                Some((_, p)) => e.push(Edit::set("colors", info.key, Value::String(p.name()))),
                None if self.keeps(&format!("colors.{}", info.key), true) => {}
                None => e.push(Edit::remove("colors", info.key)),
            }
        }
        e
    }

    /// Only the `[ui] find_in_images` key (the Find window's box, saved at once).
    pub fn find_in_images_edit(&self) -> Vec<Edit> {
        vec![Edit::set("ui", "find_in_images", Value::Boolean(self.find_in_images))]
    }

    /// Only the `[ui] autosave` key (autosave turned off: nothing else is saved on exit).
    pub fn autosave_edit(&self) -> Vec<Edit> {
        vec![Edit::set("ui", "autosave", Value::Boolean(self.autosave))]
    }
}

/// The panel a `[panels]` key is about (`left...`, `right...`).
fn panel_of<'a>(s: &'a mut Setup, key: &str) -> &'a mut PanelSetup {
    if key.starts_with("left") {
        &mut s.left
    } else {
        &mut s.right
    }
}

fn parse_setup(panels: &Table, viewer: &Table, window: &Table, p: &mut Problems) -> Setup {
    let mut s = Setup::default();
    for (k, v) in panels {
        let at = format!("panels.{k}");
        match k.as_str() {
            "left" | "right" => match v.as_str().filter(|d| !d.is_empty()) {
                Some(d) => panel_of(&mut s, k).dir = Some(PathBuf::from(d)),
                None => p.invalid.push(at),
            },
            "left_mode" | "right_mode" => panel_of(&mut s, k).mode = named(v, &MODES, at, p),
            "left_sort" | "right_sort" => panel_of(&mut s, k).sort = named(v, &SORTS, at, p),
            "left_reverse" | "right_reverse" => panel_of(&mut s, k).reverse = boolean(v, at, p),
            "active" => s.active = named(v, &SIDES, at, p),
            "view" => s.view = named(v, &VIEWS, at, p),
            _ => p.unknown.push(format!("setting \"{at}\"")),
        }
    }
    for (k, v) in viewer {
        match k.as_str() {
            "encoding" => s.encoding = named(v, &ENCODINGS, "viewer.encoding".into(), p),
            _ => p.unknown.push(format!("setting \"viewer.{k}\"")),
        }
    }
    let w = &mut s.window;
    for (k, v) in window {
        let at = format!("window.{k}");
        match k.as_str() {
            "width" => w.width = int(v, 100..=100_000, at, p),
            "height" => w.height = int(v, 100..=100_000, at, p),
            "x" => w.x = int(v, -100_000..=100_000, at, p),
            "y" => w.y = int(v, -100_000..=100_000, at, p),
            "zoom" => w.zoom = int(v, 10..=1000, at, p),
            "maximized" => w.maximized = boolean(v, at, p),
            _ => p.unknown.push(format!("setting \"{at}\"")),
        }
    }
    s
}

/// `[colors]`: `scheme` first, then each colour over it (`panel_text = "lightcyan on blue"`).
fn parse_colors(t: &Table, p: &mut Problems) -> Colors {
    let mut c = Colors::default();
    if let Some(v) = t.get("scheme") {
        match v.as_str().and_then(Scheme::by_key) {
            Some(s) => c = Colors::of(s),
            None => p.invalid.push("colors.scheme".into()),
        }
    }
    for (k, v) in t.iter().filter(|(k, _)| *k != "scheme") {
        match (El::by_key(k), v.as_str().and_then(Pair::parse)) {
            (Some(el), Some(pair)) => c.set(el, pair),
            (Some(_), None) => p.invalid.push(format!("colors.{k}")),
            (None, _) => p.unknown.push(format!("setting \"colors.{k}\"")),
        }
    }
    c
}

/// The keys of table `[section]` in the order they are written in `text`
/// (`"Name" = ...`, `'Name' = ...`, `Name = ...`); the parser's map is sorted.
fn section_keys(text: &str, section: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            let name = l.trim_start_matches('[').split(']').next().unwrap_or("").trim();
            inside = name == section;
            continue;
        }
        if !inside || l.is_empty() || l.starts_with('#') {
            continue;
        }
        let key = if let Some(rest) = l.strip_prefix('"') {
            let mut k = String::new();
            let mut cs = rest.chars();
            while let Some(c) = cs.next() {
                match c {
                    '"' => break,
                    BACKSLASH => k.extend(cs.next()),
                    c => k.push(c),
                }
            }
            k
        } else if let Some(rest) = l.strip_prefix('\'') {
            rest.split('\'').next().unwrap_or("").to_string()
        } else {
            l.split('=').next().unwrap_or("").trim().to_string()
        };
        if !key.is_empty() {
            keys.push(key);
        }
    }
    keys
}

const BACKSLASH: char = '\x5c';
