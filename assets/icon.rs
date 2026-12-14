//! Application icon of Spectrum Navigator: ZX Spectrum style pixel art (black
//! background, the Spectrum rainbow stripe in the corner, "SN" in bright white) on a
//! rounded square as macOS draws app icons (the same picture on every system), and
//! the encoders that turn it into RGBA, ICO, PNG and a Windows `.res` file.
//!
//! The file has no dependencies and is shared through `#[path]` modules by
//! `gui/build.rs` (Windows resource), `gui/src/main.rs` (window icon) and
//! `gui/examples/icon.rs` (writes `assets/sn.ico`, `assets/sn.png`).

/// Pixel map colours: the bright ZX Spectrum palette.
pub const PALETTE: &[(u8, [u8; 3])] = &[
    (b'.', [0x00, 0x00, 0x00]),
    (b'W', [0xFF, 0xFF, 0xFF]),
    (b'R', [0xFF, 0x00, 0x00]),
    (b'Y', [0xFF, 0xFF, 0x00]),
    (b'G', [0x00, 0xFF, 0x00]),
    (b'C', [0x00, 0xFF, 0xFF]),
];

/// The 32×32 icon.
pub const ICON_32: &[&str] = &[
    "................................",
    "................................",
    "................................",
    "....WWWWWWWWW....WWWW....WWW....",
    "...WWWWWWWWWWW...WWWW....WWW....",
    "...WWW.....WWW...WWWWW...WWW....",
    "...WWW...........WWWWW...WWW....",
    "...WWW...........WWW.WW..WWW....",
    "...WWWWWWWWWW....WWW.WW..WWW....",
    "....WWWWWWWWWW...WWW..WW.WWW....",
    "...........WWW...WWW..WW.WWW....",
    "...........WWW...WWW...WWWWW....",
    "...WWW.....WWW...WWW...WWWWW....",
    "...WWWWWWWWWWW...WWW....WWWW...R",
    "....WWWWWWWWW....WWW....WWWW..RR",
    ".............................RRR",
    "............................RRRY",
    "...........................RRRYY",
    "..........................RRRYYY",
    ".........................RRRYYYG",
    "........................RRRYYYGG",
    ".......................RRRYYYGGG",
    "......................RRRYYYGGGC",
    ".....................RRRYYYGGGCC",
    "....................RRRYYYGGGCCC",
    "...................RRRYYYGGGCCC.",
    "..................RRRYYYGGGCCC..",
    ".................RRRYYYGGGCCC...",
    "................RRRYYYGGGCCC....",
    "...............RRRYYYGGGCCC.....",
    "..............RRRYYYGGGCCC......",
    ".............RRRYYYGGGCCC.......",
];

/// The 16×16 icon (drawn separately: thinner strokes, narrower stripe).
pub const ICON_16: &[&str] = &[
    "................",
    "..WWWWW..WW..WW.",
    ".WW......WWW.WW.",
    ".WW......WWW.WW.",
    "..WWWW...WWWWWW.",
    ".....WW..WW.WWW.",
    ".....WW..WW.WWW.",
    ".WWWWW...WW..WW.",
    "..............RR",
    ".............RRY",
    "............RRYY",
    "...........RRYYG",
    "..........RRYYGG",
    ".........RRYYGGC",
    "........RRYYGGCC",
    ".......RRYYGGCC.",
];

/// Sizes of the images in the ICO file and the Windows resource. The 256-pixel one is
/// stored as PNG (Windows Vista and later), the others as 32-bit DIBs.
pub const SIZES: &[usize] = &[16, 32, 48, 64, 128, 256];

/// Apple's icon grid on a 1024-pixel canvas: the rounded square (side, offset, corner
/// radius), the 32-pixel picture enlarged to 800 px in its middle (the rounded corners
/// cut only its black border) and the shadow under the square (drop, fade-out, opacity).
const GRID: f32 = 1024.0;
const SQUARE: f32 = 824.0;
const AT: f32 = 100.0;
const RADIUS: f32 = 185.0;
const ART: f32 = 800.0;
const DROP: f32 = 12.0;
const FADE: f32 = 28.0;
const SHADOW: f32 = 0.35;
/// Samples per pixel along each axis (anti-aliasing).
const SS: usize = 4;

/// Signed distance from (x, y) to a rounded square `side` across at (`at`, `at`)
/// with corner radius `r` (negative inside).
fn rounded(x: f32, y: f32, at: f32, side: f32, r: f32) -> f32 {
    let half = side / 2.0;
    let c = at + half;
    let qx = (x - c).abs() - (half - r);
    let qy = (y - c).abs() - (half - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// The application icon `side` pixels across as RGBA (row-major, top row first): the
/// pixel picture on a black rounded square with a soft shadow, as macOS draws app icons.
/// Up to 32 pixels the square fills the canvas without a shadow and holds the picture
/// pixel for pixel ([`ICON_16`] up to 16 px, [`ICON_32`] above), so it stays sharp.
pub fn app_icon(side: usize) -> Vec<u8> {
    let small = side <= 32;
    let map = if side <= 16 { ICON_16 } else { ICON_32 };
    let n = map.len();
    let colours: Vec<[u8; 3]> = map
        .iter()
        .flat_map(|row| row.bytes())
        .map(|ch| {
            let rgb = PALETTE.iter().find(|(c, _)| *c == ch).map(|(_, rgb)| *rgb);
            rgb.unwrap_or_else(|| panic!("unknown icon colour {:?}", ch as char))
        })
        .collect();
    assert_eq!(colours.len(), n * n, "icon map must be square");
    let s = side as f32;
    let k = s / GRID;
    let (at, square, radius, art) =
        if small { (0.0, s, s * RADIUS / SQUARE, s) } else { (AT * k, SQUARE * k, RADIUS * k, ART * k) };
    let art_at = at + (square - art) / 2.0;
    let cell = art / n as f32;
    let mut out = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let (mut sum, mut alpha) = ([0f32; 3], 0f32);
            for j in 0..SS {
                for i in 0..SS {
                    let sx = x as f32 + (i as f32 + 0.5) / SS as f32;
                    let sy = y as f32 + (j as f32 + 0.5) / SS as f32;
                    if rounded(sx, sy, at, square, radius) <= 0.0 {
                        let (cx, cy) = (((sx - art_at) / cell).floor(), ((sy - art_at) / cell).floor());
                        if cx >= 0.0 && cy >= 0.0 && (cx as usize) < n && (cy as usize) < n {
                            let rgb = colours[cy as usize * n + cx as usize];
                            for c in 0..3 {
                                sum[c] += rgb[c] as f32;
                            }
                        }
                        alpha += 1.0;
                    } else if !small {
                        // The shadow: the square moved down, fading out; it is black.
                        let d = rounded(sx, sy - DROP * k, at, square, radius);
                        alpha += if d <= 0.0 { SHADOW } else { SHADOW * (1.0 - d / (FADE * k)).max(0.0).powi(2) };
                    }
                }
            }
            let o = (y * side + x) * 4;
            if alpha > 0.0 {
                for c in 0..3 {
                    out[o + c] = (sum[c] / alpha).round() as u8;
                }
                out[o + 3] = (alpha / (SS * SS) as f32 * 255.0).round() as u8;
            }
        }
    }
    out
}

/// One icon image the way ICO and RT_ICON store it: PNG at 256 px; below, a DIB —
/// BITMAPINFOHEADER with doubled height, 32-bit BGRA rows bottom-up, then an all-zero
/// AND mask (the alpha channel does the transparency).
fn image(side: usize) -> Vec<u8> {
    let px = app_icon(side);
    if side >= 256 {
        return png_rgba(&px, side as u32);
    }
    let mask_row = side.div_ceil(32) * 4;
    let mut out = Vec::new();
    for v in [40u32, side as u32, 2 * side as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    let size = (side * side * 4 + mask_row * side) as u32;
    for v in [0u32, size, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..side).rev() {
        for p in px[y * side * 4..(y + 1) * side * 4].chunks(4) {
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    out.resize(out.len() + mask_row * side, 0);
    out
}

/// Directory entry fields shared by ICO and RT_GROUP_ICON:
/// width, height, colours, reserved, planes, bits per pixel, data size.
fn dir_entry(side: usize, size: usize) -> Vec<u8> {
    let b = if side >= 256 { 0 } else { side as u8 };
    let mut e = vec![b, b, 0, 0];
    e.extend_from_slice(&1u16.to_le_bytes());
    e.extend_from_slice(&32u16.to_le_bytes());
    e.extend_from_slice(&(size as u32).to_le_bytes());
    e
}

/// ICONDIR / GRPICONDIR header: reserved, type 1 (icon), image count.
fn dir_header(count: usize) -> Vec<u8> {
    let mut h = vec![0, 0, 1, 0];
    h.extend_from_slice(&(count as u16).to_le_bytes());
    h
}

/// The `.ico` file with all [`SIZES`].
pub fn ico() -> Vec<u8> {
    let dibs: Vec<_> = SIZES.iter().map(|&side| (side, image(side))).collect();
    let mut out = dir_header(dibs.len());
    let mut offset = 6 + 16 * dibs.len();
    for (side, d) in &dibs {
        out.extend(dir_entry(*side, d.len()));
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += d.len();
    }
    for (_, d) in &dibs {
        out.extend_from_slice(d);
    }
    out
}

/// One `.res` record with numeric type and name, language neutral.
fn res_record(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes()); // header size
    for v in [0xFFFFu16, kind, 0xFFFF, id] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // data version
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // language
    out.extend_from_slice(&[0; 8]); // version, characteristics
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

/// A compiled Windows resource file (`.res`): every image as RT_ICON 1..n and the
/// RT_GROUP_ICON 1 that Explorer shows as the application icon. `windres -J res`
/// converts it to a COFF object without needing a C preprocessor.
pub fn res() -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let mut out = Vec::new();
    res_record(&mut out, 0, 0, 0, &[]); // the empty record every .res file starts with
    let mut group = dir_header(SIZES.len());
    for (i, &side) in SIZES.iter().enumerate() {
        let d = image(side);
        res_record(&mut out, RT_ICON, i as u16 + 1, 0x1010, &d);
        group.extend(dir_entry(side, d.len()));
        group.extend_from_slice(&(i as u16 + 1).to_le_bytes());
    }
    res_record(&mut out, RT_GROUP_ICON, 1, 0x1030, &group);
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A PNG of a square RGBA picture `side` pixels across (row-major, top row first).
pub fn png_rgba(px: &[u8], side: u32) -> Vec<u8> {
    let mut raw = Vec::new();
    for line in px.chunks(side as usize * 4) {
        raw.push(0); // filter: none
        raw.extend_from_slice(line);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<_> = raw.chunks(0xFFFF).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, no interlace
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &z);
    png_chunk(&mut out, b"IEND", &[]);
    out
}
