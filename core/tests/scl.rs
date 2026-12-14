use zxsn_core::scl::Scl;
use zxsn_core::{Error, ZxFile};

fn file(name: &[u8], typ: u8, sectors: u8, fill: u8) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 0x6000,
        length: (sectors as u16 * 256).wrapping_sub(10),
        sectors,
        line: None,
        body: vec![fill; sectors as usize * 256],
    }
}

fn sum(b: &[u8]) -> u32 {
    b.iter().map(|&x| x as u32).sum()
}

fn tail(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap())
}

fn three() -> Scl {
    let mut s = Scl::new();
    s.save(&file(b"one", b'C', 1, 0x11)).unwrap();
    s.save(&file(b"two", b'B', 2, 0x22)).unwrap();
    s.save(&file(b"three", b'D', 3, 0x33)).unwrap();
    s
}

fn fix_sum(b: &mut Vec<u8>, minus: bool) {
    b.truncate(b.len() - 4);
    let mut s = sum(b);
    if minus {
        s = s.wrapping_sub(65536);
    }
    b.extend_from_slice(&s.to_le_bytes());
}

#[test]
fn roundtrip() {
    let mut s = Scl::new();
    s.save(&file(b"alpha", b'C', 2, 0xAA)).unwrap();
    s.save(&file(b"beta", b'B', 1, 0xBB)).unwrap();
    let b = s.to_bytes();
    assert_eq!(&b[..8], b"SINCLAIR");
    assert_eq!(b[8], 2);
    assert_eq!(b.len(), 9 + 28 + 3 * 256 + 4);
    assert_eq!(tail(&b), sum(&b[..b.len() - 4]));
    let p = Scl::parse(&b).unwrap();
    assert_eq!(p.entries, s.entries);
    assert_eq!(p.to_bytes(), b);
    let f = p.load(0).unwrap();
    assert_eq!(f.name, b"alpha   ");
    assert_eq!(f.typ, b'C');
    assert_eq!(f.sectors, 2);
    assert_eq!(f.line, None);
    assert_eq!(f.body, vec![0xAA; 512]);
    assert_eq!(p.load(1).unwrap().body, vec![0xBB; 256]);
    assert!(p.load(2).is_err());
}

#[test]
fn empty_is_valid() {
    let b = Scl::new().to_bytes();
    assert_eq!(b.len(), 13);
    assert_eq!(Scl::parse(&b).unwrap().entries.len(), 0);
}

#[test]
fn bad_checksum() {
    // A wrong or missing checksum, or bytes after it: the files are all there,
    // so it opens (as emulators take it), read-only.
    let good = three().to_bytes();
    let n = good.len();
    let mut bad = good.clone();
    bad[n - 1] ^= 1;
    let mut tail = good.clone();
    tail.extend_from_slice(&[0, 0, 0, 0]);
    for (b, why) in [(bad, "checksum mismatch"), (good[..n - 4].to_vec(), "no checksum"), (tail, "trailing bytes")] {
        let mut s = Scl::parse(&b).unwrap();
        assert_eq!((s.entries.len(), s.flaw), (3, Some(why)));
        assert_eq!(s.load(2).unwrap().body, vec![0x33; 768]);
        assert!(s.read_only());
        assert!(matches!(s.delete(&[0]), Err(Error::ReadOnly)));
        assert!(matches!(s.rename(0, *b"x       ", b'C'), Err(Error::ReadOnly)));
        assert!(matches!(s.save(&file(b"new", b'C', 1, 1)), Err(Error::ReadOnly)));
    }
    assert_eq!(Scl::parse(&good).unwrap().flaw, None);
    // A file's data cut short: no SCL.
    assert!(matches!(Scl::parse(&good[..n - 5]), Err(Error::Format(_))));
}

#[test]
fn bad_signature() {
    let mut b = three().to_bytes();
    b[0] = b'X';
    fix_sum(&mut b, false);
    assert!(Scl::parse(&b).is_err());
}

#[test]
fn accepts_sn_minus_65536() {
    let mut b = three().to_bytes();
    fix_sum(&mut b, true);
    let s = Scl::parse(&b).unwrap();
    assert_eq!(s.entries.len(), 3);
    assert_eq!(tail(&s.to_bytes()), sum(&s.to_bytes()[..s.to_bytes().len() - 4]));
}

#[test]
fn delete_middle() {
    let mut s = three();
    s.delete(&[1]).unwrap();
    let b = s.to_bytes();
    assert_eq!(b[8], 2);
    assert_eq!(tail(&b), sum(&b[..b.len() - 4]));
    let p = Scl::parse(&b).unwrap();
    assert_eq!(p.load(0).unwrap().body, vec![0x11; 256]);
    assert_eq!(p.load(1).unwrap().body, vec![0x33; 768]);
    assert_eq!(&p.entries[1].name, b"three   ");
}

#[test]
fn delete_validates_all_first() {
    let mut s = three();
    let before = s.to_bytes();
    assert!(s.delete(&[0, 7]).is_err());
    assert_eq!(s.to_bytes(), before);
    s.delete(&[2, 0, 2]).unwrap();
    assert_eq!(s.entries.len(), 1);
    assert_eq!(&s.entries[0].name, b"two     ");
}

#[test]
fn truncated() {
    let b = three().to_bytes();
    // Data cut short: no SCL.
    for cut in [b.len() - 4 - 100, 9 + 14, 9, 8, 3, 0] {
        assert!(Scl::parse(&b[..cut]).is_err(), "cut {cut}");
    }
    // Only the checksum cut: opens read-only.
    for cut in [b.len() - 1, b.len() - 4] {
        assert_eq!(Scl::parse(&b[..cut]).unwrap().flaw, Some("no checksum"), "cut {cut}");
    }
}

#[test]
fn trailing_bytes_read_only() {
    let mut b = three().to_bytes();
    b.push(0);
    assert_eq!(Scl::parse(&b).unwrap().flaw, Some("trailing bytes"));
    // An empty SCL with junk proves nothing.
    let mut e = Scl::new().to_bytes();
    e.push(1);
    assert!(Scl::parse(&e).is_err());
}

#[test]
fn rename_changes_name_and_type_only() {
    let mut s = three();
    s.rename(1, *b"newname1", b'#').unwrap();
    let p = Scl::parse(&s.to_bytes()).unwrap();
    let e = &p.entries[1];
    assert_eq!(&e.name, b"newname1");
    assert_eq!(e.typ, b'#');
    assert_eq!((e.start, e.length, e.sectors), (0x6000, 2 * 256 - 10, 2));
    assert!(s.rename(3, *b"x       ", b'C').is_err());
}

#[test]
fn save_rules() {
    let mut s = Scl::new();
    let mut bad = file(b"bad", b'C', 2, 0);
    bad.body.pop();
    assert!(matches!(s.save(&bad), Err(Error::Format(_))));
    for i in 0..255 {
        s.save(&file(format!("f{i}").as_bytes(), b'C', 0, 0)).unwrap();
    }
    let before = s.to_bytes();
    assert!(matches!(s.save(&file(b"x", b'C', 0, 0)), Err(Error::DirFull)));
    assert_eq!(s.to_bytes(), before);
    assert_eq!(Scl::parse(&before).unwrap().entries.len(), 255);
}

#[test]
fn no_panic_on_garbage() {
    let mut b = b"SINCLAIR".to_vec();
    b.push(255);
    assert!(Scl::parse(&b).is_err());
    b.extend(std::iter::repeat_n(0xFF, 255 * 14));
    assert!(Scl::parse(&b).is_err());
}
