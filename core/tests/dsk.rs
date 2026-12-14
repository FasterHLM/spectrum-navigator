use zxsn_core::disk::DskImage;

const SPEC: [u8; 16] = [
    0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[test]
fn blank_roundtrip() {
    let blank = DskImage::blank_plus3();
    let bytes = blank.to_bytes();
    assert_eq!(bytes.len(), 0x100 + 40 * 0x1300);
    let again = DskImage::from_bytes(&bytes).unwrap();
    assert_eq!(again.to_bytes(), bytes);
    assert_eq!(again.cylinders(), 40);
    assert_eq!(again.heads(), 1);
    assert_eq!(&again.sector(0, 0, 1).unwrap()[..16], &SPEC);
    // Not bootable: DOS BOOT runs a boot sector whose bytes sum to 3 (mod 256).
    let sum = again.sector(0, 0, 1).unwrap().iter().fold(0u8, |s, &b| s.wrapping_add(b));
    assert_ne!(sum, 3);
    assert!(again.sector(5, 0, 9).unwrap().iter().all(|&b| b == 0xE5));
    assert!(again.sector(0, 0, 10).is_none());
    assert!(again.sector(40, 0, 1).is_none());
    assert!(again.sector(0, 1, 1).is_none());
    assert_eq!(
        again.track_ids(3, 0).unwrap(),
        (1..=9).map(|r| (r, 512, 2)).collect::<Vec<_>>()
    );
    assert!(again.track_ids(40, 0).is_none());
}

fn track_info(cyl: u8, head: u8, n: u8, secs: &[(u8, u16)], fill: u8) -> Vec<u8> {
    let mut t = vec![0u8; 0x100];
    t[..12].copy_from_slice(b"Track-Info\r\n");
    t[0x10] = cyl;
    t[0x11] = head;
    t[0x14] = n;
    t[0x15] = secs.len() as u8;
    t[0x16] = 0x4E;
    t[0x17] = fill;
    for (i, &(r, len)) in secs.iter().enumerate() {
        let e = 0x18 + i * 8;
        t[e] = cyl;
        t[e + 1] = head;
        t[e + 2] = r;
        t[e + 3] = n;
        t[e + 6..e + 8].copy_from_slice(&len.to_le_bytes());
    }
    for &(r, len) in secs {
        t.extend((0..len).map(|i| r.wrapping_mul(16).wrapping_add(i as u8)));
    }
    t
}

fn edsk() -> Vec<u8> {
    let mut h = vec![0u8; 0x100];
    h[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    h[0x22..0x22 + 4].copy_from_slice(b"test");
    h[0x30] = 3;
    h[0x31] = 1;
    let t0 = track_info(0, 0, 2, &(1..=9).map(|r| (r, 512)).collect::<Vec<_>>(), 0xE5);
    let t1 = track_info(1, 0, 6, &[(0xC1, 6144)], 0xE5);
    h[0x34] = (t0.len() / 256) as u8;
    h[0x35] = (t1.len() / 256) as u8;
    h[0x36] = 0;
    let mut v = h;
    v.extend(t0);
    v.extend(t1);
    v
}

#[test]
fn edsk_roundtrip() {
    let raw = edsk();
    let mut img = DskImage::from_bytes(&raw).unwrap();
    assert_eq!(img.to_bytes(), raw);
    assert_eq!(img.cylinders(), 3);
    assert_eq!(img.track_ids(1, 0).unwrap(), vec![(0xC1, 6144, 6)]);
    assert!(img.track_ids(2, 0).is_none());
    assert!(img.sector(2, 0, 1).is_none());
    assert_eq!(img.sector(0, 0, 3).unwrap().len(), 512);

    img.sector_mut(0, 0, 3).unwrap()[5] = 0x77;
    img.sector_mut(1, 0, 0xC1).unwrap()[6143] = 0x99;
    let out = img.to_bytes();
    let diff: Vec<usize> = (0..raw.len()).filter(|&i| raw[i] != out[i]).collect();
    assert_eq!(out.len(), raw.len());
    let s3 = 0x100 + 0x100 + 2 * 512 + 5;
    let last = raw.len() - 1;
    let mut want = vec![s3, last];
    want.retain(|&i| raw[i] != out[i]);
    assert_eq!(diff, want);
    assert_eq!(out[s3], 0x77);
    assert_eq!(out[last], 0x99);
}

#[test]
fn truncated_track_is_err() {
    let bytes = DskImage::blank_plus3().to_bytes();
    assert!(DskImage::from_bytes(&bytes[..bytes.len() - 100]).is_err());
    assert!(DskImage::from_bytes(&bytes[..0x80]).is_err());

    let mut big = bytes.clone();
    big[0x32..0x34].copy_from_slice(&0x2000u16.to_le_bytes());
    assert!(DskImage::from_bytes(&big).is_err());

    let mut bad = bytes.clone();
    bad[0x100 + 5] = b'X';
    assert!(DskImage::from_bytes(&bad).is_err());

    let mut e = edsk();
    e.truncate(e.len() - 1);
    assert!(DskImage::from_bytes(&e).is_err());
    assert!(DskImage::from_bytes(b"not a dsk").is_err());
}
