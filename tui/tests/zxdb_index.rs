//! The index of ZXDB built from a dump (tests/fixtures/zxdb/tiny.sql, written
//! as the real dump is): the tables joined, the filters, the file format. One
//! ignored test builds the index from the real dump (run it by hand: `cargo
//! test -p zxsn --release --test zxdb_index -- --ignored --nocapture`).

use std::fs;
use std::path::PathBuf;

use zxsn::zxart::zxdb::build;
use zxsn::zxart::zxdb::index::Index;

fn sql() -> Vec<u8> {
    fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zxdb/tiny.sql")).unwrap()
}

fn tiny() -> Index {
    build::build(&sql()[..], "2026-11-26", &mut |_| true).unwrap()
}

#[test]
fn programs_are_software_with_their_year_publishers_and_authors() {
    let ix = tiny();
    // Not a book (10) and not hardware (11).
    let ids: Vec<u32> = ix.entries.iter().map(|e| e.id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 8, 9, 12]);
    let e = ix.entry(1).unwrap();
    assert_eq!(e.title, "Head over Heels");
    assert_eq!(e.year, 1987);
    assert_eq!(ix.names(&e.publishers), ["Ocean Software Ltd"]);
    // Authors in their order (author_seq), not the dump's.
    assert_eq!(ix.names(&e.authors), ["Jon Ritman", "Bernie Drummond"]);
    assert_eq!((ix.str(e.machine), ix.str(e.genre), ix.str(e.avail)), ("ZX-Spectrum 48K/128K", "Arcade Game: Adventure", "Available"));
    assert_eq!(ix.entry(3).unwrap().title, "Hard Drivin'");
    let e = ix.entry(4).unwrap();
    assert_eq!((e.year, e.publishers.len(), e.authors.len()), (1984, 0, 0));
    assert_eq!(ix.entry(2).unwrap().year, 0);
    // The year of the first release that has one.
    assert_eq!(ix.entry(12).unwrap().year, 1990);
    // The string with `;` and an INSERT in it did not make entry 99.
    assert!(ix.entry(99).is_none());
}

#[test]
fn files_are_downloads_of_the_hosts_and_of_software_kinds() {
    let ix = tiny();
    let e = ix.entry(1).unwrap();
    let paths: Vec<&str> = e.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/pub/sinclair/games/h/HeadOverHeels.tap.zip",
            "/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
            "/zxdb/sinclair/entries/0000001/HeadOverHeels%20disk.dsk.zip",
        ]
    );
    let f = &e.files[1];
    assert_eq!((f.size, ix.str(f.kind), ix.str(f.release), ix.str(f.machine)), (38570, "Tape image", "Ocean Software Ltd, 1987", "ZX-Spectrum 48K"));
    let f = &e.files[2];
    assert_eq!((f.size, ix.str(f.kind), ix.str(f.release), ix.str(f.machine)), (0, "Disk image", "Erbe Software S.A., 1988", ""));
    // The /denied/ link is left out, the /pub/ one stays.
    assert_eq!(ix.entry(3).unwrap().files.len(), 1);
    assert_eq!(ix.file_count(), 8);
}

#[test]
fn machine_folders_and_letters() {
    let ix = tiny();
    let ids = |g: usize, l: Option<&str>| ix.programs(g, l).iter().map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(ids(0, None), [6, 3, 1, 5, 2, 4]);
    assert_eq!(ids(1, None), [1]);
    assert_eq!(ids(2, None), [9]);
    assert_eq!(ids(5, None), [8]);
    assert_eq!(ids(6, None), [7, 12]);
    assert_eq!(ix.letters(0), [("0-9".to_string(), 1), ("H".to_string(), 5)]);
    assert_eq!(ix.letters(6), [("#".to_string(), 1), ("J".to_string(), 1)]);
    assert_eq!(ids(0, Some("H")), [3, 1, 5, 2, 4]);
}

#[test]
fn the_file_reads_back() {
    let ix = tiny();
    let back = Index::decode(&ix.encode()).unwrap();
    assert_eq!((back.stamp.as_str(), back.entries.len(), back.file_count()), ("2026-11-26", 10, 8));
    assert_eq!(back.entries, ix.entries);
}

#[test]
fn bad_dumps_are_refused_with_the_table_named() {
    let e = build::build(&b"INSERT INTO `entries` (`id`) VALUES (1);"[..], "x", &mut |_| true).unwrap_err();
    assert!(e.contains("title") && e.contains("entries"), "{e}");
    let e = build::build(&b"not sql at all"[..], "x", &mut |_| true).unwrap_err();
    assert!(e.contains("not the ZXDB dump"), "{e}");
}

/// The real dump (downloaded by hand into `emuls/Soft/zxdb_dump`): counts.
#[test]
#[ignore]
fn real_dump_counts() {
    let zip = PathBuf::from(r"C:\zxdev\tools\emuls\Soft\zxdb_dump\ZXDB_mysql.sql.zip");
    let z = zxsn_core::zip::ZipArchive::open(&zip).unwrap();
    let i = z.entries.iter().position(|e| e.name.ends_with(".sql")).unwrap();
    let t = std::time::Instant::now();
    let ix = build::build(z.entry_reader(i).unwrap(), "real", &mut |_| true).unwrap();
    let built = t.elapsed();
    let bytes = ix.encode();
    println!("built in {built:?}, index {} bytes", bytes.len());
    println!("entries {}, files {}", ix.entries.len(), ix.file_count());
    for (g, n) in build::counts(&ix) {
        println!("  {g}: {n}");
    }
    let t = std::time::Instant::now();
    let back = Index::decode(&bytes).unwrap();
    println!("decoded in {:?}", t.elapsed());
    assert_eq!(back.entries.len(), ix.entries.len());
    assert!(ix.entries.len() > 20_000 && ix.file_count() > 20_000);
}
