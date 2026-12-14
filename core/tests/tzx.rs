use zxsn_core::tap::{Tap, TapBlock};
use zxsn_core::tzx::{block_label, is_flow_control, Tzx, TzxBlock};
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

/// `flag..xor` of a TAP block.
fn raw(b: &TapBlock) -> Vec<u8> {
    Tap { blocks: vec![b.clone()], flaw: None }.to_bytes()[2..].to_vec()
}

fn std_block(pause: u16, b: &TapBlock) -> TzxBlock {
    let r = raw(b);
    let mut body = pause.to_le_bytes().to_vec();
    body.extend_from_slice(&(r.len() as u16).to_le_bytes());
    body.extend_from_slice(&r);
    TzxBlock { id: 0x10, body }
}

fn file_of(blocks: &[TzxBlock]) -> Vec<u8> {
    let mut out = b"ZXTape!\x1A\x01\x14".to_vec();
    for b in blocks {
        out.push(b.id);
        out.extend_from_slice(&b.body);
    }
    out
}

fn blk(id: u8, body: Vec<u8>) -> TzxBlock {
    TzxBlock { id, body }
}

fn u32le(n: u32, tail: usize) -> Vec<u8> {
    let mut v = n.to_le_bytes().to_vec();
    v.extend((0..tail).map(|i| i as u8));
    v
}

fn all_blocks() -> Vec<TzxBlock> {
    let mut v = vec![std_block(1000, &TapBlock::new(0xFF, vec![1, 2, 3]))];
    // 0x11: 0x12 bytes, u24 at 0x0F.
    let mut b = vec![0u8; 0x12];
    b[0x0F] = 2;
    b.extend([9, 9]);
    v.push(blk(0x11, b));
    v.push(blk(0x12, vec![1, 2, 3, 4]));
    v.push(blk(0x13, vec![2, 1, 2, 3, 4]));
    let mut b = vec![0u8; 0x0A];
    b[7] = 1;
    b.push(0x55);
    v.push(blk(0x14, b));
    let mut b = vec![0u8; 8];
    b[5] = 2;
    b.extend([1, 2]);
    v.push(blk(0x15, b));
    for id in [0x16, 0x17, 0x18, 0x19] {
        v.push(blk(id, u32le(3, 3)));
    }
    v.push(blk(0x2A, u32le(0, 0)));
    v.push(blk(0x2B, u32le(1, 1)));
    v.push(blk(0x20, vec![0xE8, 0x03]));
    v.push(blk(0x21, vec![3, b'a', b'b', b'c']));
    for id in [0x22, 0x25, 0x27] {
        v.push(blk(id, vec![]));
    }
    v.push(blk(0x23, vec![1, 0]));
    v.push(blk(0x24, vec![5, 0]));
    v.push(blk(0x26, vec![2, 0, 1, 0, 2, 0]));
    v.push(blk(0x28, vec![5, 0, 1, 1, 0, 1, b'x']));
    v.push(blk(0x30, vec![2, b'h', b'i']));
    v.push(blk(0x31, vec![5, 2, b'h', b'i']));
    v.push(blk(0x32, vec![3, 0, 1, 1, b'z']));
    v.push(blk(0x33, vec![2, 0, 1, 2, 0, 3, 4]));
    v.push(blk(0x34, vec![0; 8]));
    let mut b = vec![b'X'; 0x10];
    b.extend(u32le(2, 2));
    v.push(blk(0x35, b));
    v.push(blk(0x40, vec![0, 2, 0, 0, 7, 8]));
    v.push(blk(0x5A, b"XTape!\x1A\x01\x14".to_vec()));
    v.push(blk(0x4B, u32le(4, 4)));
    v
}

#[test]
fn roundtrip_all_ids() {
    let blocks = all_blocks();
    let bytes = file_of(&blocks);
    let t = Tzx::parse(&bytes).unwrap();
    assert_eq!((t.major, t.minor), (1, 20));
    assert_eq!(t.blocks, blocks);
    assert_eq!(t.to_bytes(), bytes);
    assert_eq!(t.entries().len(), blocks.len());
    let mut e = Tzx::new();
    e.push_raw(blk(0x20, vec![0, 0]));
    assert_eq!(e.to_bytes(), file_of(&[blk(0x20, vec![0, 0])]));
}

#[test]
fn labels_and_flow() {
    assert_eq!(block_label(0x11), "Turbo");
    assert_eq!(block_label(0x23), "Jump");
    assert_eq!(block_label(0x5A), "Glue");
    assert_eq!(block_label(0x4B), "Unknown");
    let named = [(0x10, "Standard"), (0x16, "C64 ROM"), (0x17, "C64 turbo"), (0x34, "Emulation"), (0x40, "Snapshot")];
    for (id, label) in named {
        assert_eq!(block_label(id), label);
    }
    assert!(is_flow_control(0x21) && is_flow_control(0x28));
    assert!(!is_flow_control(0x20) && !is_flow_control(0x2A));
    let t = Tzx::parse(&file_of(&[blk(0x12, vec![1, 2, 3, 4])])).unwrap();
    let e = &t.entries()[0];
    assert_eq!(e.name, "Pure tone");
    assert_eq!(e.kind, ' ');
    assert_eq!(e.cols, ["#12", "4", ""]);
}

#[test]
fn standard_like_tap() {
    let prog: Vec<u8> = (1..=20).collect();
    let tb = vec![header(0, b"hello", 20, 10, 20), TapBlock::new(0xFF, prog)];
    let tap = Tap { blocks: tb.clone(), flaw: None };
    let tzx = Tzx::parse(&file_of(&[std_block(1000, &tb[0]), std_block(1000, &tb[1])])).unwrap();
    assert_eq!(tzx.entries(), tap.entries());
    assert_eq!(tzx.load(1, 32768).unwrap(), tap.load(1, 32768).unwrap());
    assert_eq!(tzx.load(0, 32768).unwrap(), tap.load(0, 32768).unwrap());
}

#[test]
fn load_non_standard_refused() {
    let t = Tzx::parse(&file_of(&[blk(0x12, vec![1, 2, 3, 4])])).unwrap();
    assert!(matches!(t.load(0, 0), Err(Error::Format(m)) if m == "not a standard block"));
    assert!(t.load(5, 0).is_err());
}

#[test]
fn headerless_after_non_standard() {
    // A data block preceded by a non-standard block loads as headerless.
    let t = Tzx::parse(&file_of(&[
        blk(0x20, vec![0, 0]),
        std_block(0, &TapBlock::new(0xFF, vec![7; 5])),
    ]))
    .unwrap();
    let f = t.load(1, 4321).unwrap();
    assert_eq!(&f.name[..], b"less1   ");
    assert_eq!(f.start, 4321);
}

#[test]
fn save_appends_pair() {
    let f = ZxFile {
        name: b"code".to_vec(),
        typ: b'C',
        start: 0x8000,
        length: 4,
        sectors: 1,
        line: None,
        body: [1, 2, 3, 4].into_iter().chain(std::iter::repeat_n(0, 252)).collect(),
    };
    let mut tap = Tap::new();
    tap.save(&f).unwrap();
    let mut t = Tzx::new();
    assert_eq!((t.major, t.minor), (1, 20));
    assert!(t.blocks.is_empty());
    t.save(&f).unwrap();
    assert_eq!(t.blocks.len(), 2);
    let tap_bytes = tap.to_bytes();
    let mut tzx_raw = Vec::new();
    for b in &t.blocks {
        assert_eq!(b.id, 0x10);
        assert_eq!(&b.body[..2], &1000u16.to_le_bytes());
        tzx_raw.extend_from_slice(&b.body[2..]);
    }
    assert_eq!(tzx_raw, tap_bytes);
    let t2 = Tzx::parse(&t.to_bytes()).unwrap();
    assert_eq!(t2.load(1, 0).unwrap(), tap.load(1, 0).unwrap());
}

#[test]
fn rename_header_only() {
    let mut t = Tzx::parse(&file_of(&[
        std_block(1000, &header(3, b"a", 1, 0, 0)),
        std_block(1000, &TapBlock::new(0xFF, vec![1])),
        blk(0x12, vec![1, 2, 3, 4]),
    ]))
    .unwrap();
    t.rename(0, b"renamed").unwrap();
    assert_eq!(t.entries()[0].name, "renamed");
    assert!(!t.entries()[0].bad_checksum);
    let t2 = Tzx::parse(&t.to_bytes()).unwrap();
    assert_eq!(t2.entries()[0].name, "renamed");
    assert!(matches!(t.rename(1, b"x"), Err(Error::Format(_))));
    assert!(matches!(t.rename(2, b"x"), Err(Error::Format(_))));
    assert!(t.rename(9, b"x").is_err());
}

#[test]
fn stop_and_signal_have_fixed_lengths() {
    // The spec fixes #2A at 4 bytes and #2B at 5, whatever their length field
    // says; some tapes put 4 in #2A's (Fuse and Xpeccy+ read them so).
    let blocks = vec![blk(0x2A, u32le(4, 0)), a(), blk(0x2B, vec![7, 0, 0, 0, 1]), b()];
    let bytes = file_of(&blocks);
    let t = Tzx::parse(&bytes).unwrap();
    assert_eq!(t.blocks, blocks);
    assert_eq!(t.to_bytes(), bytes);
    assert!(Tzx::parse(&file_of(&[blk(0x2B, u32le(1, 0))])).is_err());
}

#[test]
fn truncated_block_is_err() {
    let mut b = vec![0u8; 0x12];
    b[0x0F] = 5;
    b.extend([1, 2]);
    assert!(Tzx::parse(&file_of(&[blk(0x11, b)])).is_err());
    assert!(Tzx::parse(&file_of(&[blk(0x11, vec![0; 4])])).is_err());
    assert!(Tzx::parse(&file_of(&[blk(0x4B, u32le(100, 3))])).is_err());
    assert!(Tzx::parse(&file_of(&[blk(0x4B, vec![1, 0])])).is_err());
    assert!(Tzx::parse(&file_of(&[blk(0x4B, u32le(u32::MAX, 0))])).is_err());
    assert!(Tzx::parse(b"ZXTape!\x1A\x01").is_err());
    assert!(Tzx::parse(b"").is_err());
    assert!(Tzx::parse(b"NOTTAPE!\x01\x14").is_err());
    // 0x10 with data shorter than 2 bytes.
    assert!(Tzx::parse(&file_of(&[blk(0x10, vec![0, 0, 1, 0, 0xFF])])).is_err());
    // Every cut of a valid tape inside a block is an error, never a panic.
    let bytes = file_of(&all_blocks());
    let t = Tzx::parse(&bytes).unwrap();
    let mut ends = std::collections::HashSet::new();
    let mut p = 10;
    for b in &t.blocks {
        p += 1 + b.body.len();
        ends.insert(p);
    }
    for cut in 0..bytes.len() {
        let r = Tzx::parse(&bytes[..cut]);
        assert_eq!(r.is_ok(), cut == 10 || ends.contains(&cut), "cut {cut}");
    }
}

fn a() -> TzxBlock {
    blk(0x12, vec![1, 0, 1, 0])
}
fn b() -> TzxBlock {
    blk(0x12, vec![2, 0, 2, 0])
}
fn c() -> TzxBlock {
    blk(0x20, vec![3, 0])
}
fn d() -> TzxBlock {
    blk(0x30, vec![1, b'd'])
}

fn i16b(n: i16) -> [u8; 2] {
    n.to_le_bytes()
}

#[test]
fn delete_fixes_jump() {
    // Jump at 1 -> +3 = D (index 4); delete B (2) -> +2.
    let mut t = Tzx::parse(&file_of(&[a(), blk(0x23, i16b(3).to_vec()), b(), c(), d()])).unwrap();
    t.delete(&[2]).unwrap();
    assert_eq!(t.blocks, vec![a(), blk(0x23, i16b(2).to_vec()), c(), d()]);

    // Call sequence at 1: +3 -> D, +2 -> C, -1 -> A, +100 outside the tape (kept).
    let call = |o: &[i16]| {
        let mut v = (o.len() as u16).to_le_bytes().to_vec();
        for &x in o {
            v.extend_from_slice(&i16b(x));
        }
        blk(0x26, v)
    };
    let mut t = Tzx::parse(&file_of(&[a(), call(&[3, 2, -1, 100]), b(), c(), d()])).unwrap();
    t.delete(&[2]).unwrap();
    assert_eq!(t.blocks, vec![a(), call(&[2, 1, -1, 100]), c(), d()]);

    // Select at 1: entries (offset, len, text).
    let select = |o: &[(i16, &[u8])]| {
        let mut e = vec![o.len() as u8];
        for (x, s) in o {
            e.extend_from_slice(&i16b(*x));
            e.push(s.len() as u8);
            e.extend_from_slice(s);
        }
        let mut v = (e.len() as u16).to_le_bytes().to_vec();
        v.extend(e);
        blk(0x28, v)
    };
    let mut t =
        Tzx::parse(&file_of(&[a(), select(&[(3, b"go d"), (2, b"c"), (-1, b"")]), b(), c(), d()]))
            .unwrap();
    t.delete(&[2]).unwrap();
    assert_eq!(t.blocks, vec![a(), select(&[(2, b"go d"), (1, b"c"), (-1, b"")]), c(), d()]);

    // A backward jump across a deleted block, and deleting the jump block itself.
    let mut t = Tzx::parse(&file_of(&[a(), b(), c(), blk(0x23, i16b(-3).to_vec()), d()])).unwrap();
    t.delete(&[1]).unwrap();
    assert_eq!(t.blocks, vec![a(), c(), blk(0x23, i16b(-2).to_vec()), d()]);
    let mut t = Tzx::parse(&file_of(&[a(), blk(0x23, i16b(1).to_vec()), b()])).unwrap();
    t.delete(&[1, 2]).unwrap();
    assert_eq!(t.blocks, vec![a()]);
}

#[test]
fn delete_jump_target_refused() {
    let bytes = file_of(&[a(), blk(0x23, i16b(3).to_vec()), b(), c(), d()]);
    let mut t = Tzx::parse(&bytes).unwrap();
    assert!(matches!(t.delete(&[4]), Err(Error::Format(m)) if m == "block is a jump target"));
    assert_eq!(t.to_bytes(), bytes);
    assert!(t.delete(&[2, 9]).is_err());
    assert_eq!(t.to_bytes(), bytes);
    let call = blk(0x26, vec![1, 0, 2, 0]);
    let bytes = file_of(&[call, a(), b()]);
    let mut t = Tzx::parse(&bytes).unwrap();
    assert!(t.delete(&[1, 2]).is_err());
    assert_eq!(t.to_bytes(), bytes);
}

#[test]
fn sample_files() {
    for dir in [
        r"C:\zxdev\tools\emuls\unreal-ng\testdata\loaders\tzx",
        r"C:\zxdev\tools\emuls\Unreal\soft",
    ] {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("tzx")) {
                continue;
            }
            let bytes = std::fs::read(&p).unwrap();
            let t = Tzx::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            assert_eq!(t.to_bytes(), bytes, "{}", p.display());
            let _ = t.entries();
        }
    }
}
