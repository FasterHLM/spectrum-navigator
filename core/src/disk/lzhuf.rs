//! LZHUF (Okumura, Yoshizaki): adaptive Huffman over an LZSS stream with a
//! 4 KiB window, as TeleDisk "advanced compression" uses it (window
//! pre-filled with spaces, bits read most significant first).

const N: usize = 4096;
const F: usize = 60;
const THRESHOLD: usize = 2;
const N_CHAR: usize = 256 - THRESHOLD + F;
const T: usize = N_CHAR * 2 - 1;
const R: usize = T - 1;
const MAX_FREQ: u16 = 0x8000;

/// The adaptive Huffman model (shared by the decoder and the test encoder).
struct Model {
    freq: [u16; T + 1],
    prnt: [u16; T + N_CHAR],
    son: [u16; T],
}

impl Model {
    fn new() -> Self {
        let mut m = Model { freq: [0; T + 1], prnt: [0; T + N_CHAR], son: [0; T] };
        for i in 0..N_CHAR {
            m.freq[i] = 1;
            m.son[i] = (i + T) as u16;
            m.prnt[i + T] = i as u16;
        }
        let (mut i, mut j) = (0, N_CHAR);
        while j <= R {
            m.freq[j] = m.freq[i] + m.freq[i + 1];
            m.son[j] = i as u16;
            m.prnt[i] = j as u16;
            m.prnt[i + 1] = j as u16;
            i += 2;
            j += 1;
        }
        m.freq[T] = 0xFFFF;
        m.prnt[R] = 0;
        m
    }

    fn reconst(&mut self) {
        let mut j = 0;
        for i in 0..T {
            if self.son[i] as usize >= T {
                self.freq[j] = self.freq[i].div_ceil(2);
                self.son[j] = self.son[i];
                j += 1;
            }
        }
        let (mut i, mut j) = (0, N_CHAR);
        while j < T {
            let f = self.freq[i] + self.freq[i + 1];
            self.freq[j] = f;
            let mut k = j - 1;
            while f < self.freq[k] {
                k -= 1;
            }
            k += 1;
            self.freq.copy_within(k..j, k + 1);
            self.freq[k] = f;
            self.son.copy_within(k..j, k + 1);
            self.son[k] = i as u16;
            i += 2;
            j += 1;
        }
        for i in 0..T {
            let k = self.son[i] as usize;
            if k >= T {
                self.prnt[k] = i as u16;
            } else {
                self.prnt[k] = i as u16;
                self.prnt[k + 1] = i as u16;
            }
        }
    }

    fn update(&mut self, c: usize) {
        if self.freq[R] == MAX_FREQ {
            self.reconst();
        }
        let mut c = self.prnt[c + T] as usize;
        loop {
            self.freq[c] += 1;
            let k = self.freq[c];
            let mut l = c + 1;
            if k > self.freq[l] {
                l += 1;
                while k > self.freq[l] {
                    l += 1;
                }
                l -= 1;
                self.freq[c] = self.freq[l];
                self.freq[l] = k;
                let i = self.son[c] as usize;
                self.prnt[i] = l as u16;
                if i < T {
                    self.prnt[i + 1] = l as u16;
                }
                let j = self.son[l] as usize;
                self.son[l] = i as u16;
                self.prnt[j] = c as u16;
                if j < T {
                    self.prnt[j + 1] = c as u16;
                }
                self.son[c] = j as u16;
                c = l;
            }
            c = self.prnt[c] as usize;
            if c == 0 {
                break;
            }
        }
    }
}

/// Position codes: `(index 0..63, code length)` for each leading byte.
fn pos_tables() -> ([u8; 256], [u8; 256]) {
    const COUNTS: [(u8, usize); 6] = [(3, 1), (4, 3), (5, 8), (6, 12), (7, 24), (8, 16)];
    let (mut code, mut len) = ([0u8; 256], [0u8; 256]);
    let (mut idx, mut cur) = (0u8, 0usize);
    for (l, n) in COUNTS {
        for _ in 0..n {
            let span = 1usize << (8 - l);
            for b in cur..cur + span {
                code[b] = idx;
                len[b] = l;
            }
            cur += span;
            idx += 1;
        }
    }
    (code, len)
}

struct Bits<'a> {
    src: &'a [u8],
    pos: usize,
    bit: u8,
    /// Bits requested past the end of the input.
    over: usize,
}

impl Bits<'_> {
    fn get(&mut self) -> usize {
        let Some(&b) = self.src.get(self.pos) else {
            self.over += 1;
            return 0;
        };
        let v = (b >> (7 - self.bit)) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.pos += 1;
        }
        v as usize
    }

    fn byte(&mut self) -> usize {
        (0..8).fold(0, |a, _| (a << 1) | self.get())
    }
}

/// Unpacks `src` until it runs out (at most `max` bytes). The length is not
/// stored: the caller's own format says where the data end.
pub fn decompress(src: &[u8], max: usize) -> Vec<u8> {
    let (d_code, d_len) = pos_tables();
    let mut m = Model::new();
    let mut bits = Bits { src, pos: 0, bit: 0, over: 0 };
    let mut win = vec![b' '; N];
    let mut r = N - F;
    let mut out = Vec::new();
    while out.len() < max && bits.over == 0 {
        let mut c = m.son[R] as usize;
        while c < T {
            c = m.son[c + bits.get()] as usize;
        }
        c -= T;
        m.update(c);
        if c < 256 {
            out.push(c as u8);
            win[r] = c as u8;
            r = (r + 1) & (N - 1);
        } else {
            let mut i = bits.byte();
            let hi = (d_code[i] as usize) << 6;
            for _ in 2..d_len[i] {
                i = (i << 1) | bits.get();
            }
            let pos = hi | (i & 0x3F);
            let start = r.wrapping_sub(pos + 1) & (N - 1);
            for k in 0..c - 255 + THRESHOLD {
                let b = win[(start + k) & (N - 1)];
                out.push(b);
                win[r] = b;
                r = (r + 1) & (N - 1);
            }
        }
    }
    out.truncate(max);
    out
}

/// Literal-only encoder, to build test vectors (no matches are emitted).
#[doc(hidden)]
pub fn compress_literals(data: &[u8]) -> Vec<u8> {
    let mut m = Model::new();
    let mut out = Vec::new();
    let (mut acc, mut n) = (0u8, 0);
    let mut put = |b: usize, out: &mut Vec<u8>| {
        acc = (acc << 1) | b as u8;
        n += 1;
        if n == 8 {
            out.push(acc);
            acc = 0;
            n = 0;
        }
    };
    for &ch in data {
        let mut path = Vec::new();
        // Nodes 0..N_CHAR hold a leaf each (son = code + T); the bit at a parent
        // is whether the node is its second child.
        let mut x = m.prnt[ch as usize + T] as usize;
        loop {
            let k = m.prnt[x] as usize;
            path.push(usize::from(m.son[k] as usize != x));
            if k == R {
                break;
            }
            x = k;
        }
        for &b in path.iter().rev() {
            put(b, &mut out);
        }
        m.update(ch as usize);
    }
    for _ in 0..16 {
        put(0, &mut out);
    }
    out
}
