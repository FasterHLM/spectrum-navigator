//! ZX Spectrum depackers for the streams TS-Config `.spg` blocks use:
//! MegaLZ (`mhmt -mlz`) and Hrust 1 without its header (`mhmt -hst`).
//! Both check every read and copy: a damaged stream is an error, never a
//! panic, and the output stops at `cap` bytes.
//!
//! Sources: Unreal Speccy (TS-Labs) `depack.cpp` (`demlz`, `dehrust`), the
//! Z80 depackers of mhmt (`depack_z80/dehst.asm`, `demlz.asm`) and the
//! bounds-checked port in unreal-ng (`loaders/snapshot/zxdepackers.cpp`).

/// Why a stream did not unpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepackError {
    /// The packed bytes end before the end mark.
    Truncated,
    /// A copy reaches back before the start of the output.
    BadOffset,
    /// The output would pass the room it has.
    TooLong,
    /// A code the depacker does not know.
    BadCode,
}

impl std::fmt::Display for DepackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DepackError::Truncated => "the packed data end before the end mark",
            DepackError::BadOffset => "a copy reaches before the start",
            DepackError::TooLong => "the unpacked data do not fit",
            DepackError::BadCode => "an unknown code",
        })
    }
}

type R<T> = std::result::Result<T, DepackError>;

/// The output with LZ copies, at most `cap` bytes.
struct Out {
    buf: Vec<u8>,
    cap: usize,
}

impl Out {
    fn new(cap: usize) -> Out {
        Out { buf: Vec::new(), cap }
    }

    fn put(&mut self, b: u8) -> R<()> {
        if self.buf.len() >= self.cap {
            return Err(DepackError::TooLong);
        }
        self.buf.push(b);
        Ok(())
    }

    /// `len` bytes from `dist` back (overlapping on purpose).
    fn copy(&mut self, dist: usize, len: usize) -> R<()> {
        if dist == 0 || dist > self.buf.len() {
            return Err(DepackError::BadOffset);
        }
        for _ in 0..len {
            let b = self.buf[self.buf.len() - dist];
            self.put(b)?;
        }
        Ok(())
    }
}

/// Packed bytes read one at a time.
struct In<'a> {
    data: &'a [u8],
    pos: usize,
}

impl In<'_> {
    fn byte(&mut self) -> R<u8> {
        let b = *self.data.get(self.pos).ok_or(DepackError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }
}

/// Unpacks a MegaLZ stream: a literal byte, then a bit stream (bytes read
/// when their bits are needed, high bit first) mixed with bytes:
/// `1 <byte>` a literal; `000 abc` one byte from 8 − abc back; `001 <b>`
/// two bytes from 256 − b back; `010 <disp>` three bytes; `011` then a
/// unary count `i` of length bits (`i` = 9: the end), length
/// 2 + 2^i + bits, then `<disp>`. `<disp>`: `0 <b>` 256 − b, or
/// `1 abcd <b>` 0x1100 − abcd·256 − b.
pub fn megalz(data: &[u8], cap: usize) -> R<Vec<u8>> {
    let mut i = In { data, pos: 0 };
    let mut o = Out::new(cap);
    o.put(i.byte()?)?;
    let mut bits = i.byte()?;
    let mut left = 8u32;
    macro_rules! bit {
        () => {{
            if left == 0 {
                bits = i.byte()?;
                left = 8;
            }
            let b = bits >> 7;
            bits <<= 1;
            left -= 1;
            u32::from(b)
        }};
    }
    macro_rules! bitn {
        ($n:expr) => {{
            let mut v = 0u32;
            for _ in 0..$n {
                v = (v << 1) | bit!();
            }
            v
        }};
    }
    loop {
        if bit!() == 1 {
            o.put(i.byte()?)?;
            continue;
        }
        let code = bitn!(2);
        let (len, dist) = match code {
            0 => (1, 8 - bitn!(3) as usize),
            1 => (2, 256 - usize::from(i.byte()?)),
            _ => {
                let len = if code == 2 {
                    3
                } else {
                    let mut n = 1u32;
                    while bit!() == 0 {
                        n += 1;
                        if n > 9 {
                            return Err(DepackError::BadCode);
                        }
                    }
                    match n {
                        9 => return Ok(o.buf),
                        8 => return Err(DepackError::BadCode),
                        _ => 2 + (1usize << n) + bitn!(n) as usize,
                    }
                };
                let dist = if bit!() == 1 {
                    let hi = bitn!(4) as usize;
                    0x1100 - (hi << 8) - usize::from(i.byte()?)
                } else {
                    256 - usize::from(i.byte()?)
                };
                (len, dist)
            }
        };
        o.copy(dist, len)?;
    }
}

/// The Hrust 1 bit stream: 16-bit little-endian words, high bit first; the
/// next word is read as soon as the last bit of one is used (before any
/// byte after it), and the stream may end right after its last bit.
struct HrustBits<'a> {
    inp: In<'a>,
    word: u16,
    left: u32,
    /// No word followed the last one.
    dry: bool,
}

impl HrustBits<'_> {
    fn load(&mut self) -> R<()> {
        let lo = self.inp.byte()?;
        let hi = self.inp.byte()?;
        self.word = u16::from_le_bytes([lo, hi]);
        self.left = 16;
        Ok(())
    }

    fn bit(&mut self) -> R<u32> {
        if self.dry {
            return Err(DepackError::Truncated);
        }
        let b = u32::from(self.word >> 15);
        self.word <<= 1;
        self.left -= 1;
        if self.left == 0 {
            // Unreal Speccy's `dehrust` stops quietly when the bytes run out
            // (keeping what it has); here the stream must reach its end mark.
            // A missing next word is an error only when one of its bits is
            // asked for (`Truncated`), as in unreal-ng.
            if self.inp.pos + 2 <= self.inp.data.len() {
                self.load()?;
            } else {
                self.dry = true;
            }
        }
        Ok(b)
    }

    fn bits(&mut self, n: u32) -> R<u32> {
        let mut v = 0;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Ok(v)
    }

    fn byte(&mut self) -> R<u8> {
        self.inp.byte()
    }
}

/// The byte after a `b` ≥ 0xE0 of an insertion code: `rlca`, `xor x`, − 15.
fn hrust_insert_disp(b: u8, x: u8) -> usize {
    let r = (b.rotate_left(1) ^ x).wrapping_sub(15);
    256 - usize::from(r)
}

/// Unpacks a Hrust 1 stream without the `HR` header (as `mhmt -hst`
/// writes it): a bit word, a literal byte, then codes until the end mark
/// (`011 00 00 0001111`). The window of long offsets grows by a code
/// (`001 10 <#FE>`), as the Z80 depacker's.
pub fn hrust(data: &[u8], cap: usize) -> R<Vec<u8>> {
    let mut s = HrustBits { inp: In { data, pos: 0 }, word: 0, left: 0, dry: false };
    let mut o = Out::new(cap);
    s.load()?;
    o.put(s.byte()?)?;
    let mut wide = 2u32;
    loop {
        while s.bit()? == 1 {
            o.put(s.byte()?)?;
        }
        // An insertion: a byte from `dist` back, a literal, a byte from `dist` back.
        let insert = |s: &mut HrustBits, o: &mut Out, dist: usize| -> R<()> {
            let mid = s.byte()?;
            o.copy(dist, 1)?;
            o.put(mid)?;
            o.copy(dist, 1)
        };
        let len: usize = match s.bits(2)? {
            // 000 abc: one byte from 8 − abc back.
            0 => {
                let d = 8 - s.bits(3)? as usize;
                o.copy(d, 1)?;
                continue;
            }
            // 001 xx: two bytes, an insertion or a wider window.
            1 => {
                let dist = match s.bits(2)? {
                    0 => 768 - usize::from(s.byte()?),
                    1 => 512 - usize::from(s.byte()?),
                    2 => {
                        let b = s.byte()?;
                        if b < 0xE0 {
                            256 - usize::from(b)
                        } else if b == 0xFE {
                            wide = if wide >= 8 { 1 } else { wide + 1 };
                            continue;
                        } else {
                            insert(&mut s, &mut o, hrust_insert_disp(b, 2))?;
                            continue;
                        }
                    }
                    _ => 32 - s.bits(5)? as usize,
                };
                o.copy(dist, 2)?;
                continue;
            }
            2 => 3,
            _ => match s.bits(2)? {
                0 => {
                    if s.bit()? == 1 {
                        // 011 00 1 abcd: an insertion from 16 − abcd back.
                        let d = 16 - s.bits(4)? as usize;
                        insert(&mut s, &mut o, d)?;
                        continue;
                    }
                    if s.bit()? == 1 {
                        // 011 00 01 abcd: 2 × (abcd + 6) literal bytes.
                        let n = (s.bits(4)? as usize + 6) * 2;
                        for _ in 0..n {
                            o.put(s.byte()?)?;
                        }
                        continue;
                    }
                    match s.bits(7)? {
                        15 => return Ok(o.buf),
                        b if b < 15 => ((b as usize) << 8) | usize::from(s.byte()?),
                        b => b as usize,
                    }
                }
                1 => 4,
                2 => 5,
                _ => {
                    let mut n = 6;
                    loop {
                        let b = s.bits(2)?;
                        n += b as usize;
                        if b != 3 || n >= 15 {
                            break n;
                        }
                    }
                }
            },
        };
        let dist = match s.bits(2)? {
            0 => 512 - usize::from(s.byte()?),
            1 => {
                let b = s.byte()?;
                if b < 0xE0 {
                    256 - usize::from(b)
                } else {
                    if len > 3 {
                        return Err(DepackError::BadCode);
                    }
                    insert(&mut s, &mut o, hrust_insert_disp(b, 3))?;
                    continue;
                }
            }
            2 => 32 - s.bits(5)? as usize,
            _ => {
                // The wide window: the high byte −2^wide + bits, then a byte.
                let hi = (1usize << wide) - s.bits(wide)? as usize;
                (hi << 8) - usize::from(s.byte()?)
            }
        };
        o.copy(dist, len)?;
    }
}
