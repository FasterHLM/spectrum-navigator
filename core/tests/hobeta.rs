use zxsn_core::hobeta;
use zxsn_core::ZxFile;

fn sample(typ: u8, name: &[u8]) -> ZxFile {
    ZxFile {
        name: name.to_vec(),
        typ,
        start: 10,
        length: 300,
        sectors: 2,
        line: None,
        body: (0..512).map(|i| (i % 251) as u8).collect(),
    }
}

#[test]
fn checksum_matches_sn() {
    let f = sample(b'B', b"boot    ");
    let h = hobeta::header(&f);
    assert_eq!(&h[0..8], b"boot    ");
    assert_eq!(h[8], b'B');
    assert_eq!(u16::from_le_bytes([h[9], h[10]]), 10);
    assert_eq!(u16::from_le_bytes([h[11], h[12]]), 300);
    assert_eq!(h[13], 0);
    assert_eq!(h[14], 2);
    let sum: u32 = (0..15).map(|i| 257 * h[i] as u32 + i as u32).sum();
    assert_eq!(u16::from_le_bytes([h[15], h[16]]), (sum % 65536) as u16);
    assert_eq!(hobeta::checksum(&h), (sum % 65536) as u16);
}

#[test]
fn parse_roundtrip() {
    let f = sample(b'C', b"boot    ");
    let mut data = hobeta::header(&f).to_vec();
    data.extend_from_slice(&f.body);
    let p = hobeta::parse(&data).expect("parse");
    assert_eq!(p.name, f.name);
    assert_eq!(p.typ, f.typ);
    assert_eq!(p.start, f.start);
    assert_eq!(p.length, f.length);
    assert_eq!(p.sectors, f.sectors);
    assert_eq!(p.line, None);
    assert_eq!(p.body, f.body);

    let mut bad = data.clone();
    bad[15] ^= 1;
    assert!(hobeta::parse(&bad).is_none());
    assert!(hobeta::parse(&data[..16]).is_none());
}

#[test]
fn parse_pads_and_truncates_body() {
    let f = sample(b'C', b"boot    ");
    let mut data = hobeta::header(&f).to_vec();
    data.extend_from_slice(&[7u8; 100]);
    let p = hobeta::parse(&data).unwrap();
    assert_eq!(p.body.len(), 512);
    assert!(p.body[..100].iter().all(|&b| b == 7));
    assert!(p.body[100..].iter().all(|&b| b == 0));

    let mut data = hobeta::header(&f).to_vec();
    data.extend_from_slice(&[9u8; 600]);
    assert_eq!(hobeta::parse(&data).unwrap().body.len(), 512);
}

#[test]
fn pc_name() {
    let f = sample(b'C', b"boot    ");
    assert_eq!(hobeta::pc_file_name(&f, false), "boot.$c");
    assert_eq!(hobeta::pc_file_name(&f, true), "boot.$c!");
    let f = sample(b' ', b"boot    ");
    assert_eq!(hobeta::pc_file_name(&f, false), "boot.$_");
    let f = sample(b'C', b"        ");
    assert_eq!(hobeta::pc_file_name(&f, false), "________.$c");
}

#[test]
fn hob2pc_rules() {
    assert_eq!(hobeta::hob2pc(b"a:b*c   "), "a-b-c");
    assert_eq!(hobeta::hob2pc(b"con     "), "concon");
    assert_eq!(hobeta::hob2pc(&[1, b' ', b' ', b' ', b' ', b' ', b' ', b' ']), "1");
    assert_eq!(hobeta::hob2pc(&[0x0A, 0x1F, b'a', b' ', b'b', b' ', b' ', b' ']), "AVa_b");
}

#[test]
fn name8_pads_and_truncates() {
    let mut f = sample(b'C', b"ab");
    assert_eq!(&f.name8(), b"ab      ");
    f.name = b"0123456789".to_vec();
    assert_eq!(&f.name8(), b"01234567");
}
