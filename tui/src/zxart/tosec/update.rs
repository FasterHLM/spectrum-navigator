//! Where the TOSEC lists come from and where they are kept: the categories
//! (the zips of the item on archive.org, from its file list) and the listing of
//! each category (the contents page of its zip). Both are read when first
//! needed, kept in the cache folder and in memory, and read again on Ctrl+R.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::listing::{encode_component, Listing, MAX_LISTING};
use super::SITE;
use crate::progress::ProgressCtx;
use crate::zxart::cache::{FileCache, TOSEC_DIR};
use crate::zxart::net::{self, NetError, TOSEC_ITEM, TOSEC_MACHINE_ITEMS};
use crate::zxart::ZxArt;

/// Where the lists come from, in the progress window and in errors.
const FROM: &str = "archive.org";
/// Largest file list taken.
const MAX_FILES: u64 = 4 << 20;
/// About how many bytes a row of a listing takes (for the percent: the real size is not asked first).
const BYTES_PER_ROW: u64 = 340;
/// The categories if archive.org does not tell (the zips of the September 2023 set).
const BUILTIN: [&str; 11] =
    ["Applications", "Books", "Compilations", "Covertapes", "Demos", "Documentation", "Educational", "Firmware", "Games", "Magazines", "Music"];

/// The machine whose categories are the zips of [`TOSEC_ITEM`].
pub const SPECTRUM: &str = "ZX Spectrum";
/// The Sinclair machines of the panel, in order, with the item of the one zip
/// of each other than the ZX Spectrum (whose zips are its categories).
pub const MACHINES: [(&str, Option<&str>); 3] =
    [("QL", Some(TOSEC_MACHINE_ITEMS[0])), (SPECTRUM, None), ("ZX81", Some(TOSEC_MACHINE_ITEMS[1]))];

/// The item of machine `m`'s one zip (`None`: the ZX Spectrum, or no such machine).
fn machine_item(m: &str) -> Option<&'static str> {
    MACHINES.iter().find(|(n, _)| *n == m).and_then(|(_, i)| *i)
}

/// The key a category is known by: a ZX Spectrum one by its name (`Games`),
/// another machine's with the machine before it (`ZX81/Games`).
pub fn cat_key(machine: &str, cat: &str) -> String {
    if machine == SPECTRUM {
        cat.to_string()
    } else {
        format!("{machine}/{cat}")
    }
}

/// The machine and category of a key of another machine than the ZX Spectrum.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('/').filter(|(m, _)| machine_item(m).is_some())
}

/// The name of a category as the panel shows it (`Games`).
pub fn cat_name(key: &str) -> &str {
    split_key(key).map_or(key, |(_, c)| c)
}

/// The address of the contents page of machine `m`'s one zip.
fn machine_url(item: &str) -> String {
    format!("https://archive.org/download/{item}/{item}.zip/")
}

/// A category: a zip of the item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    /// `Games` (the zip is `Games.zip`).
    pub name: String,
    /// Entries in the zip, as archive.org counts them (0: not known).
    pub files: u64,
    /// The zip's bytes (0: not known).
    pub size: u64,
}

/// The categories of the set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categories {
    /// The day the list was read.
    pub stamp: String,
    pub list: Vec<Category>,
    /// Made from the names known here, archive.org did not answer.
    pub builtin: bool,
}

impl Categories {
    fn builtin(stamp: String) -> Categories {
        let list = BUILTIN.iter().map(|n| Category { name: (*n).to_string(), files: 0, size: 0 }).collect();
        Categories { stamp, list, builtin: true }
    }

    pub fn get(&self, name: &str) -> Option<&Category> {
        self.list.iter().find(|c| c.name == name)
    }

    /// The categories in the item's file list (`https://archive.org/metadata/<item>/files`):
    /// its zips, by name.
    pub fn from_metadata(json: &[u8], stamp: &str) -> Result<Categories, String> {
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "archive.org gave no list of files".to_string())?;
        let files = v.get("result").and_then(|r| r.as_array()).ok_or("archive.org gave no list of files")?;
        let num = |f: &serde_json::Value, key: &str| f.get(key).and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        let mut list: Vec<Category> = files
            .iter()
            .filter_map(|f| {
                let name = f.get("name")?.as_str()?;
                let stem = name.strip_suffix(".zip").or_else(|| name.strip_suffix(".ZIP"))?;
                (!stem.is_empty() && !stem.contains('/')).then(|| Category { name: stem.to_string(), files: num(f, "filecount"), size: num(f, "size") })
            })
            .collect();
        if list.is_empty() {
            return Err("archive.org lists no zips in the TOSEC set".into());
        }
        list.sort_by_key(|c| c.name.to_lowercase());
        list.dedup_by(|a, b| a.name == b.name);
        Ok(Categories { stamp: stamp.to_string(), list, builtin: false })
    }

    /// The list as the file keeps it: a header, the day, a line per category (`name TAB files TAB bytes`).
    pub fn to_text(&self) -> String {
        let mut out = format!("TOSEC categories 1\n{}\n", self.stamp);
        for c in &self.list {
            out.push_str(&format!("{}\t{}\t{}\n", c.name, c.files, c.size));
        }
        out
    }

    /// Reads [`Categories::to_text`]'s text.
    pub fn from_text(text: &str) -> Option<Categories> {
        let mut lines = text.lines();
        if lines.next()? != "TOSEC categories 1" {
            return None;
        }
        let stamp = lines.next()?.to_string();
        let mut list = Vec::new();
        for l in lines.filter(|l| !l.is_empty()) {
            let mut f = l.split('\t');
            let name = f.next().filter(|n| !n.is_empty() && !n.contains('/'))?.to_string();
            let files = f.next()?.parse().ok()?;
            let size = f.next()?.parse().ok()?;
            list.push(Category { name, files, size });
        }
        (!list.is_empty()).then_some(Categories { stamp, list, builtin: false })
    }
}

/// The address of the item's file list.
pub fn files_url() -> String {
    format!("https://archive.org/metadata/{TOSEC_ITEM}/files")
}

/// The address of the contents page of category `cat`'s zip.
pub fn listing_url(cat: &str) -> String {
    if let Some(item) = split_key(cat).and_then(|(m, _)| machine_item(m)) {
        return machine_url(item);
    }
    format!("https://archive.org/download/{TOSEC_ITEM}/{}.zip/", encode_component(cat))
}

/// The address of the file `inner` (its path in the zip) of category `cat`'s zip.
pub fn file_url(cat: &str, inner: &str) -> String {
    format!("{}{}", listing_url(cat), encode_component(inner))
}

fn dir(cache: &FileCache) -> PathBuf {
    cache.dir.join(TOSEC_DIR)
}

/// The file of the category list.
pub fn categories_path(cache: &FileCache) -> PathBuf {
    dir(cache).join("categories.txt")
}

/// The file of `cat`'s listing.
pub fn listing_path(cache: &FileCache, cat: &str) -> PathBuf {
    dir(cache).join(format!("{}.bin", crate::zxart::pc_safe(&cat.replace('/', " - "))))
}

/// The file of machine `m`'s category list (a machine of one zip).
fn machine_cats_path(cache: &FileCache, m: &str) -> PathBuf {
    dir(cache).join(format!("machine {}.txt", crate::zxart::pc_safe(m)))
}

/// The category list kept on disk, if there is a good one.
pub fn load_categories(cache: &FileCache) -> Option<Categories> {
    Categories::from_text(&fs::read_to_string(categories_path(cache)).ok()?)
}

/// `cat`'s listing kept on disk: `None` when there is none (or a damaged one: it is read again).
pub fn load_listing(cache: &FileCache, cat: &str) -> Option<Listing> {
    let p = listing_path(cache, cat);
    if fs::metadata(&p).ok()?.len() > MAX_LISTING {
        return None;
    }
    Listing::decode(&fs::read(&p).ok()?).ok()
}

/// `data` written to `target` whole (through a part file, so a reader never meets half of it).
fn write_file(target: &std::path::Path, data: &[u8]) -> Result<(), String> {
    let d = target.parent().ok_or("No folder")?;
    fs::create_dir_all(d).map_err(|e| format!("Cannot make {}: {e}", d.display()))?;
    let tmp = target.with_extension(format!("{}.part", std::process::id()));
    fs::write(&tmp, data).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
    let _ = fs::remove_file(target);
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Cannot write {}: {e}", target.display())
    })
}

/// `2026-12-10`: today, in UTC.
pub fn today() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    day_text(secs / 86_400)
}

/// The date of day `days` after 1970-01-01.
fn day_text(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// An error of the network for the status line, naming where it came from.
fn net_error(what: &str, e: NetError, pg: &ProgressCtx) -> String {
    match e {
        NetError::Stopped => pg.cancel_message(),
        NetError::Status(404) => format!("{what}: not in the TOSEC set"),
        NetError::Status(s) | NetError::Busy { status: s, .. } => format!("{FROM} answered HTTP {s}"),
        NetError::TooLarge => format!("Too large to take from {FROM}"),
        other => other.to_string().replace("zxart.ee", FROM),
    }
}

impl ZxArt {
    /// The window of a download of a list (a copy's own window is left alone).
    fn tosec_window(&self, what: &str, size: u64, pg: &ProgressCtx) {
        if !self.batch {
            pg.start("Download", FROM, SITE, 1, size);
            pg.file(what, size);
        }
    }

    /// The categories: from memory, from the cache folder, or asked for now. If
    /// archive.org does not answer, the names known here (the list is left for the
    /// next Ctrl+R to read again).
    pub(in crate::zxart) fn tosec_categories(&mut self, pg: &ProgressCtx) -> Result<Arc<Categories>, String> {
        if let Some(c) = &self.tosec.cats {
            return Ok(Arc::clone(c));
        }
        let c = match load_categories(&self.cache) {
            Some(c) => c,
            None => match self.fetch_categories(pg) {
                Ok(c) => c,
                Err(e) if pg.cancelled() => return Err(e),
                Err(_) => Categories::builtin(today()),
            },
        };
        let c = Arc::new(c);
        self.tosec.cats = Some(Arc::clone(&c));
        Ok(c)
    }

    /// The categories asked for now and kept on disk (not yet in memory).
    fn fetch_categories(&mut self, pg: &ProgressCtx) -> Result<Categories, String> {
        self.tosec_window("list of the set", 0, pg);
        let json = net::get_retrying(&self.fetch, &files_url(), MAX_FILES, pg).map_err(|e| net_error("The set", e, pg))?;
        let c = Categories::from_metadata(&json, &today())?;
        // Not being able to keep it is no reason not to show it.
        let _ = write_file(&categories_path(&self.cache), c.to_text().as_bytes());
        Ok(c)
    }

    /// The listing of `cat`: from memory, from the cache folder, or read now
    /// (the first time a category is opened: the contents page of its zip).
    pub(in crate::zxart) fn tosec_listing(&mut self, cat: &str, pg: &ProgressCtx) -> Result<Arc<Listing>, String> {
        if let Some(l) = self.tosec.listings.get(cat) {
            return Ok(Arc::clone(l));
        }
        if let Some(l) = load_listing(&self.cache, cat) {
            let l = Arc::new(l);
            self.tosec.listings.insert(cat.to_string(), Arc::clone(&l));
            return Ok(l);
        }
        match split_key(cat) {
            Some((m, _)) => {
                self.fetch_machine(m, pg)?;
                self.tosec.listings.get(cat).cloned().ok_or_else(|| "No such category: Ctrl+R reads the lists again".to_string())
            }
            None => self.fetch_listing(cat, pg),
        }
    }

    /// The categories of `machine`: the ZX Spectrum's zips, or another
    /// machine's from its one zip (from memory, the cache folder, or read now).
    pub(in crate::zxart) fn tosec_machine_categories(&mut self, machine: &str, pg: &ProgressCtx) -> Result<Arc<Categories>, String> {
        if machine == SPECTRUM {
            return self.tosec_categories(pg);
        }
        if let Some(c) = self.tosec.mcats.get(machine) {
            return Ok(Arc::clone(c));
        }
        if let Some(c) = fs::read_to_string(machine_cats_path(&self.cache, machine)).ok().and_then(|t| Categories::from_text(&t)) {
            let c = Arc::new(c);
            self.tosec.mcats.insert(machine.to_string(), Arc::clone(&c));
            return Ok(c);
        }
        self.fetch_machine(machine, pg)
    }

    /// The one zip of `machine` read from archive.org: its categories and their
    /// listings, kept on disk and in memory.
    fn fetch_machine(&mut self, machine: &str, pg: &ProgressCtx) -> Result<Arc<Categories>, String> {
        let item = machine_item(machine).ok_or("No such machine")?;
        self.tosec_window(&format!("{machine}: list of files"), 0, pg);
        let bytes = net::get_retrying(&self.fetch, &machine_url(item), MAX_LISTING, pg).map_err(|e| net_error(machine, e, pg))?;
        let stamp = today();
        let cats = Listing::parse_machine(&String::from_utf8_lossy(&bytes), &stamp)?;
        drop(bytes);
        let mut list = Vec::new();
        for (name, l) in cats {
            let key = cat_key(machine, &name);
            let _ = write_file(&listing_path(&self.cache, &key), &l.encode());
            list.push(Category { name, files: l.file_count() as u64, size: 0 });
            self.tosec.listings.insert(key, Arc::new(l));
        }
        let c = Categories { stamp, list, builtin: false };
        let _ = write_file(&machine_cats_path(&self.cache, machine), c.to_text().as_bytes());
        let c = Arc::new(c);
        self.tosec.mcats.insert(machine.to_string(), Arc::clone(&c));
        Ok(c)
    }

    /// The listing of `cat` read from archive.org, kept on disk and in memory.
    fn fetch_listing(&mut self, cat: &str, pg: &ProgressCtx) -> Result<Arc<Listing>, String> {
        let known = self.tosec.cats.as_ref().and_then(|c| c.get(cat)).map_or(0, |c| c.files);
        self.tosec_window(&format!("{cat}.zip: list of files"), known * BYTES_PER_ROW, pg);
        let bytes = net::get_retrying(&self.fetch, &listing_url(cat), MAX_LISTING, pg).map_err(|e| net_error(cat, e, pg))?;
        let l = Listing::parse(&String::from_utf8_lossy(&bytes), &today())?;
        drop(bytes);
        let _ = write_file(&listing_path(&self.cache, cat), &l.encode());
        let l = Arc::new(l);
        self.tosec.listings.insert(cat.to_string(), Arc::clone(&l));
        Ok(l)
    }

    /// Ctrl+R: `cat`'s listing read again; or (`None`) the list of categories read
    /// again and the listings dropped. What was there stays if archive.org does not answer.
    pub(in crate::zxart) fn tosec_refresh(&mut self, cat: Option<&str>, pg: &ProgressCtx) -> Result<(), String> {
        match cat {
            Some(cat) => match split_key(cat) {
                Some((m, _)) => self.fetch_machine(m, pg).map(|_| ()),
                None => self.fetch_listing(cat, pg).map(|_| ()),
            },
            None => {
                let c = self.fetch_categories(pg)?;
                self.tosec.listings.clear();
                self.tosec.mcats.clear();
                if let Ok(rd) = fs::read_dir(dir(&self.cache)) {
                    let stale = |p: &std::path::Path| {
                        p.extension().is_some_and(|x| x == "bin") || p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("machine "))
                    };
                    for e in rd.flatten().filter(|e| stale(&e.path())) {
                        let _ = fs::remove_file(e.path());
                    }
                }
                self.tosec.cats = Some(Arc::new(c));
                Ok(())
            }
        }
    }

    /// True if the category list is on disk (or loaded).
    pub fn tosec_has_categories(&self) -> bool {
        self.tosec.cats.is_some() || categories_path(&self.cache).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(day_text(0), "1970-01-01");
        assert_eq!(day_text(19_723), "2024-01-01");
        assert_eq!(day_text(20_522), "2026-03-10");
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn machine_keys() {
        assert_eq!(cat_key(SPECTRUM, "Games"), "Games");
        assert_eq!(cat_key("ZX81", "Games"), "ZX81/Games");
        assert_eq!(split_key("ZX81/Games"), Some(("ZX81", "Games")));
        assert_eq!(split_key("Games"), None);
        assert_eq!(split_key("Other/Games"), None);
        assert_eq!(cat_name("QL/Demos"), "Demos");
        assert_eq!(cat_name("Music"), "Music");
        assert_eq!(listing_url("ZX81/Games"), "https://archive.org/download/Sinclair_ZX81_TOSEC_2012_04_23/Sinclair_ZX81_TOSEC_2012_04_23.zip/");
        assert_eq!(
            file_url("QL/Games", "Sinclair QL [TOSEC]/a b.zip"),
            "https://archive.org/download/Sinclair_QL_TOSEC_2012_04_23/Sinclair_QL_TOSEC_2012_04_23.zip/Sinclair%20QL%20%5BTOSEC%5D%2Fa%20b.zip"
        );
    }

    #[test]
    fn urls() {
        assert_eq!(listing_url("Music"), "https://archive.org/download/zx_spectrum_tosec_set_september_2023/Music.zip/");
        assert_eq!(
            file_url("Music", "Music/8-Bit Bach/8-Bit Bach (2013).tap"),
            "https://archive.org/download/zx_spectrum_tosec_set_september_2023/Music.zip/Music%2F8-Bit%20Bach%2F8-Bit%20Bach%20%282013%29.tap"
        );
    }

    #[test]
    fn the_file_list_gives_the_zips() {
        let json = br#"{"result":[
            {"name":"Music.zip","size":"205154","filecount":"294","format":"ZIP"},
            {"name":"Games.zip","size":1000,"filecount":"68791"},
            {"name":"zx_spectrum_tosec_set_september_2023_files.xml","size":"1"},
            {"name":"sub/Other.zip","size":"1"},
            {"name":"Games.zip","size":"1"}
        ]}"#;
        let c = Categories::from_metadata(json, "2026-12-10").unwrap();
        assert_eq!(c.list.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Games", "Music"]);
        assert_eq!(c.get("Music").unwrap().files, 294);
        assert_eq!(c.get("Games").unwrap().size, 1000);
        assert!(Categories::from_metadata(b"{\"result\":[]}", "d").is_err());
        assert!(Categories::from_metadata(b"<html>", "d").is_err());
        assert_eq!(Categories::from_text(&c.to_text()), Some(c));
        assert_eq!(Categories::from_text("something else\n"), None);
        assert_eq!(Categories::from_text("TOSEC categories 1\nd\nA/b\t1\t2\n"), None);
        assert_eq!(Categories::builtin("d".into()).list.len(), 11);
    }
}
