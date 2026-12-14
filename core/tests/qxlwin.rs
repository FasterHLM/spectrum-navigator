//! QLWA hard disks (`QXL.WIN`): the header, the group chains, directories as
//! folders, a file read where it lies, damaged (read-only) and random bytes.
//! The images are built here; `samples` reads real ones (`ZXSN_QXLWIN`).

use std::path::Path;

use zxsn_core::copy::CopyCfg;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::qdos::win::{self, QlWin};
use zxsn_core::qdos::{QdosFile, QlMedium};
use zxsn_core::transfer::Transfer;
use zxsn_core::Error;

const SPG: usize = 4;
const GB: usize = SPG * 512;

/// A QLWA image under construction: group 0 is the header and map; groups
/// are given out from 1 up, or from the top down (`frag`) so chains jump.
struct Build {
    b: Vec<u8>,
    map: Vec<u16>,
    next: usize,
    top: usize,
}

fn entry(name: &[u8], typ: u8, len: usize, first: u16, data_space: u32) -> [u8; 64] {
    let mut e = [0u8; 64];
    e[0..4].copy_from_slice(&(len as u32).to_be_bytes());
    e[5] = typ;
    e[6..10].copy_from_slice(&data_space.to_be_bytes());
    e[0x0E..0x10].copy_from_slice(&(name.len() as u16).to_be_bytes());
    e[0x10..0x10 + name.len()].copy_from_slice(name);
    e[0x34..0x38].copy_from_slice(&0x7000_0000u32.to_be_bytes());
    e[0x3A..0x3C].copy_from_slice(&first.to_be_bytes());
    e
}

impl Build {
    fn new(groups: usize) -> Build {
        assert!(0x40 + 2 * groups <= GB, "the map fits group 0");
        Build { b: vec![0u8; groups * GB], map: vec![0; groups], next: 1, top: groups - 1 }
    }

    fn group(&mut self, frag: bool) -> usize {
        let g = if frag { self.top } else { self.next };
        if frag {
            self.top -= 1;
        } else {
            self.next += 1;
        }
        assert!(self.next <= self.top + 1, "image full");
        g
    }

    /// Stores `bytes` (a header slot and data) in a new chain; its first group.
    fn put(&mut self, bytes: &[u8], frag: bool) -> u16 {
        let n = bytes.len().div_ceil(GB).max(1);
        let gs: Vec<usize> = (0..n).map(|_| self.group(frag)).collect();
        for (i, &g) in gs.iter().enumerate() {
            let part = &bytes[(i * GB).min(bytes.len())..((i + 1) * GB).min(bytes.len())];
            self.b[g * GB..g * GB + part.len()].copy_from_slice(part);
            self.map[g] = gs.get(i + 1).map_or(0, |&n| n as u16);
        }
        gs[0] as u16
    }

    /// A file: its entry named `name`.
    fn file(&mut self, name: &[u8], typ: u8, data: &[u8], frag: bool) -> [u8; 64] {
        let mut stored = vec![0u8; 64];
        stored.extend_from_slice(data);
        let first = self.put(&stored, frag);
        entry(name, typ, stored.len(), first, if typ == 1 { 5000 } else { 0 })
    }

    /// A directory holding `entries`: its entry named `name`.
    fn dir(&mut self, name: &[u8], entries: &[[u8; 64]]) -> [u8; 64] {
        let bytes = dir_bytes(entries);
        let first = self.put(&bytes, false);
        entry(name, 255, bytes.len(), first, 0)
    }

    fn finish(mut self, label: &[u8], root: &[[u8; 64]]) -> Vec<u8> {
        let bytes = dir_bytes(root);
        let first = self.put(&bytes, false);
        let groups = self.map.len();
        let b = &mut self.b;
        b[0..4].copy_from_slice(b"QLWA");
        b[4..6].copy_from_slice(&(label.len() as u16).to_be_bytes());
        b[6..26].fill(b' ');
        b[6..6 + label.len()].copy_from_slice(label);
        b[0x1C..0x1E].copy_from_slice(&0x1234u16.to_be_bytes());
        b[0x1E..0x20].copy_from_slice(&7u16.to_be_bytes());
        b[0x22..0x24].copy_from_slice(&(SPG as u16).to_be_bytes());
        b[0x2A..0x2C].copy_from_slice(&(groups as u16).to_be_bytes());
        let free = self.top + 1 - self.next;
        b[0x2C..0x2E].copy_from_slice(&(free as u16).to_be_bytes());
        let spm = (0x40 + 2 * groups).div_ceil(512) as u16;
        b[0x2E..0x30].copy_from_slice(&spm.to_be_bytes());
        b[0x30..0x32].copy_from_slice(&1u16.to_be_bytes());
        b[0x32..0x34].copy_from_slice(&(self.next as u16).to_be_bytes());
        b[0x34..0x36].copy_from_slice(&first.to_be_bytes());
        b[0x36..0x3A].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
        // The free groups chained from the first free one.
        for g in self.next..=self.top {
            self.map[g] = if g < self.top { g as u16 + 1 } else { 0 };
        }
        for (g, &n) in self.map.iter().enumerate() {
            b[0x40 + 2 * g..0x42 + 2 * g].copy_from_slice(&n.to_be_bytes());
        }
        self.b
    }
}

fn dir_bytes(entries: &[[u8; 64]]) -> Vec<u8> {
    let mut d = vec![0u8; 64];
    for e in entries {
        d.extend_from_slice(e);
    }
    d
}

fn text(n: usize) -> Vec<u8> {
    (0..n).map(|i| b"QL hard disk text\n"[i % 18]).collect()
}

/// Root: `boot`, `prog_exe` (type 1), a deleted slot, folder `docs` with
/// `docs_readme_txt` (3 groups, fragmented), `stray` (no prefix) and folder
/// `docs_old` with `docs_old_a`.
fn sample() -> Vec<u8> {
    let mut b = Build::new(64);
    let boot = b.file(b"boot", 0, b"10 PRINT \"HI\"\n", false);
    let prog = b.file(b"prog_exe", 1, &[0x4A, 0xFB, 0, 1, 2, 3], false);
    let readme = b.file(b"docs_readme_txt", 0, &text(5000), true);
    let stray = b.file(b"stray", 0, b"x", false);
    let old_a = b.file(b"docs_old_a", 0, &[9; 70], false);
    let old = b.dir(b"docs_old", &[old_a]);
    let docs = b.dir(b"docs", &[readme, stray, old]);
    let deleted = entry(b"gone", 0, 0, 0, 0);
    b.finish(b"Test Volume", &[boot, prog, deleted, docs])
}

fn win_of(img: &Image) -> &QlWin {
    match img {
        Image::Qdos(QlMedium::Win(w)) => w,
        _ => panic!("not a QLWA disk"),
    }
}

fn names(img: &Image) -> Vec<String> {
    img.entries().into_iter().map(|e| e.name).collect()
}

#[test]
fn header_and_root() {
    let b = sample();
    assert!(win::is_win(&b));
    for ext in ["win", "img", ""] {
        let img = Image::from_bytes(b.clone(), ext).unwrap();
        let w = win_of(&img);
        assert_eq!(w.label(), b"Test Volume");
        assert_eq!((w.groups(), w.group_bytes(), w.update_count(), w.random()), (64, GB, 7, 0x1234));
        assert_eq!(w.dir_count(), 3);
        assert!(w.in_memory());
        assert_eq!(names(&img), ["boot", "prog_exe", "docs"]);
        let e = img.entries();
        assert_eq!((e[0].ext.as_str(), e[1].ext.as_str(), e[2].ext.as_str()), ("DAT", "EXE", "DIR"));
        assert_eq!(e[1].cols[0], "5,000");
        assert!(e[2].is_dir && !e[0].is_dir);
        assert_eq!(img.dir_path(), "");
        assert_eq!(img.folder(), None);
    }
}

#[test]
fn reads_files_through_chains() {
    let img = Image::from_bytes(sample(), "win").unwrap();
    let cfg = CopyCfg::default();
    let Transfer::Qdos(f) = img.load_transfer(0, &cfg).unwrap() else { panic!() };
    assert_eq!(f.data, b"10 PRINT \"HI\"\n");
    let Transfer::Qdos(f) = img.load_transfer(1, &cfg).unwrap() else { panic!() };
    assert_eq!((f.name.as_slice(), f.typ, f.data_space), (&b"prog_exe"[..], 1, 5000));
    assert_eq!(f.data, [0x4A, 0xFB, 0, 1, 2, 3]);
    // To the PC: the Q-emuLator header for an executable.
    assert!(f.to_pc().starts_with(b"]!QDOS File Header"));
    assert_eq!(img.copy_skip(2), None, "a folder goes its own way");
}

#[test]
fn folders_in_and_out() {
    let mut img = Image::from_bytes(sample(), "win").unwrap();
    assert!(!img.enter_dir(0).unwrap(), "a file is no folder");
    let docs = img.sub_folder(2).expect("docs is a folder");
    assert!(img.enter_dir(2).unwrap());
    assert_eq!(img.folder(), Some(docs));
    assert_eq!(img.dir_path(), "docs/");
    assert_eq!(names(&img), ["readme_txt", "stray", "old"]);
    let w = win_of(&img);
    assert_eq!(w.read(0).unwrap(), text(5000), "fragmented chain");
    assert_eq!(w.load(0).unwrap().name, b"readme_txt", "copied under its short name");
    assert!(img.enter_dir(2).unwrap());
    assert_eq!(img.dir_path(), "docs/old/");
    assert_eq!(names(&img), ["a"]);
    assert_eq!(win_of(&img).read(0).unwrap(), vec![9; 70]);
    // `<<`: up, the cursor on the folder it came from.
    assert_eq!(img.dir_up().unwrap().as_deref(), Some("old"));
    assert_eq!(img.dir_path(), "docs/");
    assert_eq!(img.dir_up().unwrap().as_deref(), Some("docs"));
    assert_eq!(img.dir_up().unwrap(), None, "the root leaves the image");
    // A folder found again after a reload.
    let mut again = Image::from_bytes(sample(), "win").unwrap();
    again.set_folder(Some(docs)).unwrap();
    assert_eq!(names(&again), ["readme_txt", "stray", "old"]);
    assert!(again.set_folder(Some(zxsn_core::bsdos::Loc { disk: 0, dir: 63 })).is_err());
    assert_eq!(again.dir_path(), "docs/", "a refused folder leaves the view");
    again.set_folder(None).unwrap();
    assert_eq!(names(&again), ["boot", "prog_exe", "docs"]);
}

/// The sample's free count one too many: the opening check fails.
fn damaged_sample() -> Vec<u8> {
    let mut b = sample();
    let free = u16::from_be_bytes([b[0x2C], b[0x2D]]) + 1;
    b[0x2C..0x2E].copy_from_slice(&free.to_be_bytes());
    b
}

#[test]
fn writes_into_a_disk_made_elsewhere() {
    // The sample (fragmented chain, a name without its folder's prefix, a
    // deleted slot) checks whole: it is written.
    let mut img = Image::from_bytes(sample(), "win").unwrap();
    let w = win_of(&img);
    assert!(!w.read_only() && w.read_only_why().is_none());
    let use0 = w.group_use().unwrap();
    let cfg = CopyCfg::default();
    let f = QdosFile::data(b"new", vec![1; 3000]);
    img.check_room(&[Transfer::Qdos(f.clone())]).unwrap();
    img.save_transfer(&Transfer::Qdos(f)).unwrap();
    assert_eq!(names(&img), ["boot", "prog_exe", "new", "docs"], "the deleted slot taken");
    assert!(img.enter_dir(3).unwrap());
    img.delete(&[0], &cfg).unwrap();
    assert_eq!(names(&img), ["stray", "old"]);
    img.rename(1, b"older", None).unwrap();
    assert!(img.enter_dir(1).unwrap());
    assert_eq!(img.dir_path(), "docs/older/");
    let use1 = win_of(&img).group_use().unwrap();
    assert_eq!((use1.lost, use1.used + use1.free), (use0.lost, use0.used + use0.free));
    let again = Image::from_bytes(img.to_bytes(), "win").unwrap();
    assert!(!win_of(&again).read_only());
    // A damaged one is read only: nothing changes.
    let mut img = Image::from_bytes(damaged_sample(), "win").unwrap();
    assert!(win_of(&img).read_only());
    let f = QdosFile::data(b"new", vec![1; 10]);
    assert!(matches!(img.save_transfer(&Transfer::Qdos(f.clone())), Err(Error::ReadOnly)));
    assert!(matches!(img.check_room(&[Transfer::Qdos(f)]), Err(Error::ReadOnly)));
    assert!(matches!(img.delete(&[0], &cfg), Err(Error::ReadOnly)));
    assert!(matches!(img.rename(0, b"x", None), Err(Error::ReadOnly)));
    assert!(matches!(img.set_qdos_label(b"x"), Err(Error::ReadOnly)));
    assert!(matches!(img.set_qdos_params(0, 1, 9), Err(Error::ReadOnly)));
    assert!(matches!(img.mkdir(b"x"), Err(Error::ReadOnly)));
    assert_eq!(img.to_bytes(), damaged_sample());
}

#[test]
fn large_file_is_read_where_it_lies() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("QXL.WIN");
    std::fs::write(&p, sample()).unwrap();
    let w = QlWin::open_file(&p).unwrap();
    assert!(!w.in_memory());
    assert_eq!(w.read(0).unwrap(), b"10 PRINT \"HI\"\n");
    // Past the image limit: Image::open reads it where it lies.
    std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(MAX_IMAGE_BYTES + 512).unwrap();
    let mut img = Image::open(&p).unwrap();
    assert!(!win_of(&img).in_memory());
    assert!(img.enter_dir(2).unwrap());
    assert_eq!(win_of(&img).read(0).unwrap(), text(5000));
    // The file changed: refused.
    std::fs::write(&p, b"QLWA and something else entirely").unwrap();
    assert!(matches!(win_of(&img).read(0), Err(Error::Changed)));
}

fn set_map(b: &mut [u8], g: usize, next: u16) {
    b[0x40 + 2 * g..0x42 + 2 * g].copy_from_slice(&next.to_be_bytes());
}

fn first_of(b: &[u8], name: &[u8]) -> (usize, u16) {
    let at = (0..b.len() - 64).step_by(64).find(|&o| b[o + 0x0E..o + 0x10] == (name.len() as u16).to_be_bytes() && &b[o + 0x10..o + 0x10 + name.len()] == name).unwrap();
    (at, u16::from_be_bytes([b[at + 0x3A], b[at + 0x3B]]))
}

#[test]
fn damaged_chains_and_entries() {
    let good = sample();
    let (at, first) = first_of(&good, b"docs_readme_txt");
    let in_docs = |b: Vec<u8>| {
        let mut img = Image::from_bytes(b, "win").unwrap();
        img.enter_dir(2).unwrap();
        img
    };
    // A chain that loops.
    let mut b = good.clone();
    set_map(&mut b, first as usize, first);
    let img = in_docs(b);
    assert!(matches!(win_of(&img).read(0), Err(Error::Format(m)) if m.contains("loops")));
    assert_eq!(win_of(&img).read(1).unwrap(), b"x", "the others still read");
    // A chain that ends early, one that leaves the disk.
    let mut b = good.clone();
    set_map(&mut b, first as usize, 0);
    assert!(win_of(&in_docs(b)).read(0).is_err());
    let mut b = good.clone();
    set_map(&mut b, first as usize, 9999);
    assert!(win_of(&in_docs(b)).read(0).is_err());
    // A first group past the disk: a damaged row, listed.
    let mut b = good.clone();
    b[at + 0x3A..at + 0x3C].copy_from_slice(&500u16.to_be_bytes());
    let img = in_docs(b);
    assert_eq!(img.entries()[0].ext, "?");
    assert_eq!(img.copy_skip(0), Some("damaged"));
    // A folder pointing at the root: not followed, a damaged row.
    let mut b = good.clone();
    let (at, _) = first_of(&good, b"docs");
    let root = u16::from_be_bytes([good[0x34], good[0x35]]);
    b[at + 0x3A..at + 0x3C].copy_from_slice(&root.to_be_bytes());
    let mut img = Image::from_bytes(b, "win").unwrap();
    assert_eq!(img.entries()[2].ext, "?");
    assert!(!img.entries()[2].is_dir);
    assert!(!img.enter_dir(2).unwrap());
    // A bad header: refused, as is a broken root.
    for (off, v) in [(0x22usize, 0u16), (0x2A, 1), (0x2A, 0xFFFF), (0x34, 0), (0x34, 64)] {
        let mut b = good.clone();
        b[off..off + 2].copy_from_slice(&v.to_be_bytes());
        assert!(QlWin::parse(b).is_err(), "header word {off:#x} = {v}");
    }
    let mut b = good.clone();
    set_map(&mut b, root as usize, 0);
    b[0x36..0x3A].copy_from_slice(&(10 * 2048u32).to_be_bytes());
    assert!(QlWin::parse(b).is_err(), "root chain too short");
}

/// xorshift; no new dependencies.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Lists every folder and reads every file; (folders, files read, errors).
fn walk(img: &mut Image, depth: usize, out: &mut (usize, usize, usize), log: bool) {
    out.0 += 1;
    let rows = img.entries();
    for (i, e) in rows.iter().enumerate() {
        if let Some(sub) = img.sub_folder(i) {
            let back = img.folder();
            if depth < 80 && img.set_folder(Some(sub)).is_ok() {
                walk(img, depth + 1, out, log);
            } else {
                out.2 += 1;
            }
            img.set_folder(back).unwrap();
            continue;
        }
        let Image::Qdos(q) = &*img else { unreachable!() };
        match q.load(i) {
            Ok(f) => {
                assert_eq!(f.data.len(), e.length as usize);
                let _ = f.to_pc();
                out.1 += 1;
            }
            Err(err) => {
                if log {
                    eprintln!("  {}{}: {err}", img.dir_path(), e.name);
                }
                out.2 += 1;
            }
        }
    }
    let _ = (img.dir_path(), img.free_kb(), zxsn_core::catalog::image_summary(img));
}

#[test]
fn random_bytes_never_panic() {
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    let good = sample();
    for round in 0..3000u32 {
        let mut b = if round.is_multiple_of(3) {
            let n = (r.next() % 9000) as usize;
            let mut v: Vec<u8> = (0..n).map(|_| r.next() as u8).collect();
            if v.len() >= 4 {
                v[..4].copy_from_slice(b"QLWA");
            }
            v
        } else {
            good.clone()
        };
        let flips = 1 + r.next() % 40;
        for _ in 0..flips {
            if b.is_empty() {
                break;
            }
            // Mostly the header, map and directories (the first groups).
            let span = if r.next().is_multiple_of(2) { b.len().min(0x200) } else { b.len() };
            let i = (r.next() as usize) % span;
            b[i] = r.next() as u8;
        }
        if round.is_multiple_of(5) {
            b.truncate((r.next() as usize) % (b.len() + 1));
        }
        let _ = win::is_win(&b);
        if let Ok(mut img) = Image::from_bytes(b, "win") {
            let mut out = (0, 0, 0);
            if matches!(img, Image::Qdos(QlMedium::Win(_))) {
                walk(&mut img, 0, &mut out, false);
            }
        }
    }
}

fn win_files(p: &Path, out: &mut Vec<std::path::PathBuf>) {
    if p.is_dir() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            win_files(&e.path(), out);
        }
    } else if win::probe_file(p) {
        out.push(p.to_path_buf());
    }
}

/// `ZXSN_QXLWIN`: a QLWA file or a folder searched for them (any name; files
/// starting with `QLWA`). Each is opened, every folder walked, every file read.
#[test]
#[ignore]
fn samples() {
    let Ok(root) = std::env::var("ZXSN_QXLWIN") else {
        eprintln!("ZXSN_QXLWIN not set, skipped");
        return;
    };
    let mut files = Vec::new();
    for p in std::env::split_paths(&root) {
        win_files(&p, &mut files);
    }
    assert!(!files.is_empty(), "no QLWA files under {root}");
    for p in files {
        let t = std::time::Instant::now();
        let mut img = match Image::open(&p) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("{}: not opened: {e}", p.display());
                continue;
            }
        };
        let w = win_of(&img);
        let head = format!(
            "{}: '{}', {} bytes, {} groups x {}, {}K free, {} folders, {}",
            p.display(),
            zxsn_core::qdos::name_text(&w.label()),
            w.image_len(),
            w.groups(),
            w.group_bytes(),
            w.free_bytes() / 1024,
            w.dir_count(),
            if w.in_memory() { "in memory" } else { "read in place" }
        );
        let mut out = (0, 0, 0);
        walk(&mut img, 0, &mut out, true);
        eprintln!("{head}: {} folders listed, {} files read, {} errors, {:?}", out.0, out.1, out.2, t.elapsed());
    }
}


#[test]
fn the_map_fits_its_sectors() {
    let b = Build::new(300).finish(b"M", &[]);
    assert_eq!(u16::from_be_bytes([b[0x2E], b[0x2F]]), 2);
    assert!(QlWin::parse(b.clone()).is_ok());
    let mut bad = b.clone();
    bad[0x2E..0x30].copy_from_slice(&1u16.to_be_bytes());
    assert!(matches!(QlWin::parse(bad), Err(Error::Format(m)) if m.contains("map")));
    // 0: not given, not checked.
    let mut none = b;
    none[0x2E..0x30].copy_from_slice(&0u16.to_be_bytes());
    assert!(QlWin::parse(none).is_ok());
}

#[test]
fn folders_past_the_depth_limit_are_not_indexed() {
    // 70 folders one in another, a file at the bottom.
    let mut b = Build::new(200);
    let mut inner = b.file(b"deep_file", 0, b"bottom", false);
    for level in (0..70).rev() {
        let name = format!("d{level}");
        inner = b.dir(name.as_bytes(), &[inner]);
    }
    let mut img = Image::from_bytes(b.finish(b"Deep", &[inner]), "win").unwrap();
    for level in 0..64 {
        assert_eq!(img.copy_skip(0), None, "level {level}");
        assert!(img.enter_dir(0).unwrap(), "level {level}");
    }
    // The 64th level is listed when entered; what is in it was never indexed.
    assert_eq!(names(&img), ["d64"]);
    assert!(img.entries()[0].is_dir, "a folder, not a damaged row");
    assert_eq!(img.copy_skip(0), Some("not indexed"));
    assert!(matches!(img.enter_dir(0), Err(Error::Format(m)) if m.contains("not indexed")));
}

#[test]
fn damaged_commits_are_refused_and_bytes_never_cut() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("QXL.WIN");
    std::fs::write(&p, damaged_sample()).unwrap();
    let img = Image::from_bytes(damaged_sample(), "win").unwrap();
    assert!(matches!(img.commit(&p), Err(Error::ReadOnly)));
    assert!(matches!(img.commit_loc(&zxsn_core::loc::ImageLoc::File(p.clone())), Err(Error::ReadOnly)));
    std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(MAX_IMAGE_BYTES + 512).unwrap();
    let img = Image::open(&p).unwrap();
    let Image::Qdos(q) = &img else { panic!() };
    assert_eq!(q.to_bytes().unwrap().len() as u64, MAX_IMAGE_BYTES + 512);
    assert!(matches!(img.commit(&p), Err(Error::ReadOnly)));
    // A whole one read in place and not changed: a commit writes nothing.
    std::fs::write(&p, sample()).unwrap();
    std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_len(MAX_IMAGE_BYTES + 512).unwrap();
    let before = std::fs::read(&p).unwrap();
    let img = Image::open(&p).unwrap();
    img.commit(&p).unwrap();
    assert!(std::fs::read(&p).unwrap() == before);
    let Image::Qdos(q) = &img else { panic!() };
    std::fs::write(&p, b"QLWA, shorter now").unwrap();
    assert!(matches!(q.to_bytes(), Err(Error::Changed)));
    assert!(matches!(img.try_to_bytes(), Err(Error::Changed)));
    assert_eq!(std::fs::read(&p).unwrap(), b"QLWA, shorter now", "nothing written");
}
