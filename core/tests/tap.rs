use zxsn_core::tap::{Tap, TapBlock};
use zxsn_core::{Error, ZxFile};

fn header(typ: u8, name: &[u8], data_len: u16, p1: u16, p2: u16) -> TapBlock {
    let mut d = vec![typ];
    let mut n = [b' '; 10];
    n[..name.len()].copy_from_slice(name);
    d.extend_from_slice(&n);
    d.extend_from_slice(&data_len.to_le_bytes());
    d.extend_from_slice(&p1.to_le_bytes());
    d.extend_from_slice(&p2.to_le_bytes());
    TapBlock::new(0, d)
}

fn tap_of(blocks: Vec<TapBlock>) -> Vec<u8> {
    Tap { blocks, flaw: None }.to_bytes()
}

#[test]
fn parse_header_and_data() {
    let prog: Vec<u8> = (1..=20).collect();
    let bytes = tap_of(vec![
        header(0, b"hello", 20, 10, 20),
        TapBlock::new(0xFF, prog.clone()),
    ]);
    let t = Tap::parse(&bytes).unwrap();
    assert_eq!(t.blocks.len(), 2);
    assert_eq!(t.to_bytes(), bytes);
    let e = t.entries();
    assert_eq!(e.len(), 2);
    assert!(e[0].is_header);
    assert_eq!(e[0].name, "hello");
    assert_eq!(e[0].cols, ["20", "20", "(  10)"]);
    assert!(!e[1].is_header);
    assert_eq!(e[1].name, "Data");
    assert_eq!(e[1].cols, ["255", "20", ""]);
    let f = t.load(1, 32768).unwrap();
    assert_eq!(f.typ, b'B');
    assert_eq!(f.start, 20);
    assert_eq!(f.line, Some(10));
    assert_eq!(f.length, 20);
    assert_eq!(f.sectors, 1);
    assert_eq!(f.body.len(), 256);
    assert_eq!(&f.body[..20], &prog[..]);
    assert_eq!(&f.body[20..24], &[0x80, 0xAA, 0x0A, 0x00]);
    assert_eq!(&f.name[..], b"hello     ");
}

#[test]
fn code_block() {
    let bytes = tap_of(vec![
        header(3, b"scr", 3, 0x4000, 32768),
        TapBlock::new(0xFF, vec![1, 2, 3]),
    ]);
    let t = Tap::parse(&bytes).unwrap();
    let f = t.load(1, 1234).unwrap();
    assert_eq!(f.typ, b'C');
    assert_eq!(f.start, 0x4000);
    assert_eq!(f.length, 3);
    assert_eq!(f.sectors, 1);
    assert_eq!(&f.body[..3], &[1, 2, 3]);
    assert!(f.body[3..].iter().all(|&b| b == 0));
    assert_eq!(t.entries()[0].cols[0], "16,384");
}

#[test]
fn headerless() {
    let bytes = tap_of(vec![TapBlock::new(0xFF, vec![9; 300])]);
    let t = Tap::parse(&bytes).unwrap();
    let f = t.load(0, 32768).unwrap();
    assert_eq!(&f.name[..], b"less0   ");
    assert_eq!(f.typ, b'C');
    assert_eq!(f.start, 32768);
    assert_eq!(f.sectors, 2);
    assert_eq!(f.body.len(), 512);
}

#[test]
fn save_roundtrip() {
    let mut t = Tap::new();
    let mut body = vec![7u8; 10];
    body.extend_from_slice(&[0x80, 0xAA, 0x14, 0x00, 0, 0]);
    body.resize(256, 0);
    let b = ZxFile {
        name: b"prog".to_vec(),
        typ: b'B',
        start: 10,
        length: 10,
        sectors: 1,
        line: Some(20),
        body,
    };
    t.save(&b).unwrap();
    let c = ZxFile {
        name: b"verylongname123".to_vec(),
        typ: b'C',
        start: 0x8000,
        length: 4,
        sectors: 1,
        line: None,
        body: vec![1, 2, 3, 4].into_iter().chain(std::iter::repeat_n(0, 252)).collect(),
    };
    t.save(&c).unwrap();
    let t2 = Tap::parse(&t.to_bytes()).unwrap();
    assert_eq!(t2.blocks.len(), 4);
    assert_eq!(t2.blocks[0].flag, 0);
    assert_eq!(t2.blocks[1].flag, 0xFF);
    let lb = t2.load(1, 0).unwrap();
    assert_eq!(lb.typ, b'B');
    assert_eq!(lb.line, Some(20));
    assert_eq!(lb.start, 10);
    assert_eq!(&lb.body[..14], &b.body[..14]);
    let lc = t2.load(3, 0).unwrap();
    assert_eq!(lc.typ, b'C');
    assert_eq!(lc.start, 0x8000);
    assert_eq!(&lc.name[..], b"verylongna");
    assert_eq!(&lc.body[..4], &[1, 2, 3, 4]);
}

#[test]
fn truncated_tap() {
    let bytes = tap_of(vec![header(3, b"x", 1, 0, 0), TapBlock::new(0xFF, vec![5])]);
    // Cut in the first block: no TAP.
    for cut in [1, 2, 3, 10, 20] {
        assert!(matches!(Tap::parse(&bytes[..cut]), Err(Error::Format(_))), "cut {cut}");
    }
    assert!(Tap::parse(&[]).unwrap().blocks.is_empty());
    assert!(Tap::parse(&[0, 0]).is_err());
    // Cut after a sound block, zeros or a block of length 1 after it: the
    // blocks before open, read-only.
    let first = 2 + 19;
    let mut zeros = bytes[..first].to_vec();
    zeros.extend_from_slice(&[0; 7]);
    let mut one = bytes[..first].to_vec();
    one.extend_from_slice(&[1, 0, 0xFF, 5, 5]);
    for (b, why) in [(bytes[..bytes.len() - 1].to_vec(), "cut short"), (zeros, "zeros at the end"), (one, "a broken block")] {
        let mut t = Tap::parse(&b).unwrap();
        assert_eq!((t.blocks.len(), t.flaw), (1, Some(why)));
        assert!(matches!(t.delete(&[0]), Err(Error::ReadOnly)));
        assert!(matches!(t.rename(0, b"y"), Err(Error::ReadOnly)));
    }
    assert_eq!(Tap::parse(&bytes).unwrap().flaw, None);
}

#[test]
fn bad_checksum_kept() {
    let mut bytes = tap_of(vec![TapBlock::new(0xFF, vec![1, 2])]);
    let n = bytes.len();
    bytes[n - 1] ^= 0x55;
    let t = Tap::parse(&bytes).unwrap();
    assert!(t.entries()[0].bad_checksum);
    assert_eq!(t.to_bytes(), bytes);
}

#[test]
fn delete_and_rename() {
    let bytes = tap_of(vec![
        header(3, b"a", 1, 0, 0),
        TapBlock::new(0xFF, vec![1]),
        header(3, b"b", 1, 0, 0),
        TapBlock::new(0xFF, vec![2]),
    ]);
    let mut t = Tap::parse(&bytes).unwrap();
    assert!(t.delete(&[0, 9]).is_err());
    assert_eq!(t.blocks.len(), 4);
    t.delete(&[0, 1]).unwrap();
    assert_eq!(t.blocks.len(), 2);
    assert_eq!(t.entries()[0].name, "b");
    t.rename(0, b"renamed_long_name").unwrap();
    assert_eq!(&t.blocks[0].data[1..11], b"renamed_lo");
    assert!(!t.entries()[0].bad_checksum);
    assert!(matches!(t.rename(1, b"x"), Err(Error::Format(_))));
    t.rename(0, b"ab").unwrap();
    assert_eq!(&t.blocks[0].data[1..11], b"ab        ");
}

#[test]
fn too_large() {
    let t = Tap { blocks: vec![TapBlock::new(0xFF, vec![0; 65534])], flaw: None };
    assert!(matches!(t.load(0, 0), Err(Error::TooLarge)));
}
