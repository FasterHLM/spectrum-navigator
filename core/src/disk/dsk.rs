//! DSK / Extended DSK (CPCEMU) container. Headers and track data are kept
//! verbatim, so an unmodified image serialises back byte for byte.

use crate::image::MAX_IMAGE_BYTES;
use crate::{Error, Result};

const HDR_LEN: usize = 0x100;
const TRK_HDR_LEN: usize = 0x100;
const SIG_STD: &[u8] = b"MV - CPC";
/// "EXTENDED CPC DSK File" by the spec; some tools write "FILE".
const SIG_EXT: &[u8] = b"EXTENDED CPC DSK";
const TRACK_SIG: &[u8] = b"Track-Info\r\n";

#[derive(Debug, Clone)]
struct Sector {
    r: u8,
    n: u8,
    /// Offset into `Track::data` and length of the sector body.
    off: usize,
    len: usize,
}

#[derive(Debug, Clone)]
struct Track {
    /// Verbatim Track-Info block (0x100 bytes).
    info: Vec<u8>,
    /// Everything after the Track-Info block (sector bodies, padding).
    data: Vec<u8>,
    sectors: Vec<Sector>,
}

#[derive(Debug, Clone)]
pub struct DskImage {
    /// Verbatim Disk-Info block (0x100 bytes).
    header: Vec<u8>,
    extended: bool,
    cyls: u8,
    heads: u8,
    /// Index cyl * heads + head; `None` for an absent (unformatted) track.
    tracks: Vec<Option<Track>>,
    /// Bytes after the last track, preserved as is.
    tail: Vec<u8>,
}

fn bad(msg: &str) -> Error {
    Error::Format(format!("DSK: {msg}"))
}

fn parse_track(info: Vec<u8>, data: Vec<u8>, extended: bool) -> Result<Track> {
    if !info.starts_with(TRACK_SIG) {
        return Err(bad("bad Track-Info signature"));
    }
    let nsec = info[0x15] as usize;
    if 0x18 + nsec * 8 > TRK_HDR_LEN {
        return Err(bad("too many sectors in track"));
    }
    let mut sectors = Vec::with_capacity(nsec);
    let mut off = 0usize;
    for i in 0..nsec {
        let e = 0x18 + i * 8;
        let (r, n) = (info[e + 2], info[e + 3]);
        let len = if extended {
            u16::from_le_bytes([info[e + 6], info[e + 7]]) as usize
        } else if n <= 8 {
            128usize << n
        } else {
            return Err(bad("bad sector size code"));
        };
        let end = off + len;
        if end > data.len() {
            return Err(bad("sector data beyond track"));
        }
        sectors.push(Sector { r, n, off, len });
        off = end;
    }
    Ok(Track { info, data, sectors })
}

impl DskImage {
    /// True if `bytes` start with a DSK or Extended DSK signature.
    pub fn has_signature(bytes: &[u8]) -> bool {
        bytes.starts_with(SIG_STD) || bytes.starts_with(SIG_EXT)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<DskImage> {
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err(Error::TooLarge);
        }
        if bytes.len() < HDR_LEN {
            return Err(bad("file shorter than header"));
        }
        let extended = if bytes.starts_with(SIG_EXT) {
            true
        } else if bytes.starts_with(SIG_STD) {
            false
        } else {
            return Err(bad("missing DSK signature"));
        };
        let (cyls, heads) = (bytes[0x30], bytes[0x31]);
        let count = cyls as usize * heads as usize;
        // Per-track sizes (whole track including its Track-Info block).
        let mut sizes = Vec::with_capacity(count);
        if extended {
            if count > HDR_LEN - 0x34 {
                return Err(bad("too many tracks"));
            }
            for i in 0..count {
                sizes.push(bytes[0x34 + i] as usize * 256);
            }
        } else {
            let sz = u16::from_le_bytes([bytes[0x32], bytes[0x33]]) as usize;
            sizes.resize(count, sz);
        }
        let mut pos = HDR_LEN;
        let mut tracks = Vec::with_capacity(count);
        for sz in sizes {
            if sz == 0 && extended {
                tracks.push(None);
                continue;
            }
            if sz < TRK_HDR_LEN {
                return Err(bad("track size too small"));
            }
            let end = pos + sz;
            let chunk = bytes
                .get(pos..end)
                .ok_or_else(|| bad("track beyond file"))?;
            let (info, data) = chunk.split_at(TRK_HDR_LEN);
            tracks.push(Some(parse_track(info.to_vec(), data.to_vec(), extended)?));
            pos = end;
        }
        Ok(DskImage {
            header: bytes[..HDR_LEN].to_vec(),
            extended,
            cyls,
            heads,
            tracks,
            tail: bytes[pos..].to_vec(),
        })
    }

    /// Blank +3 disk: 40 tracks, 1 side, 9 x 512-byte sectors, filler 0xE5.
    /// The boot sector holds the disk specification with its checksum byte
    /// (15) 0: the sector then sums to 0x65, not to 3, which would make
    /// +3DOS's DOS BOOT run it (+3 manual, chapter 8 part 27) though it
    /// holds no bootstrap.
    pub fn blank_plus3() -> DskImage {
        const CYLS: u8 = 40;
        let mut header = vec![0u8; HDR_LEN];
        header[..0x22].copy_from_slice(b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n");
        header[0x22..0x30].copy_from_slice(b"zxsn          ");
        header[0x30] = CYLS;
        header[0x31] = 1;
        header[0x32..0x34].copy_from_slice(&0x1300u16.to_le_bytes());
        let mut tracks = Vec::new();
        for c in 0..CYLS {
            let mut info = vec![0u8; TRK_HDR_LEN];
            info[..TRACK_SIG.len()].copy_from_slice(TRACK_SIG);
            info[0x10] = c;
            info[0x14] = 2;
            info[0x15] = 9;
            info[0x16] = 0x2A;
            info[0x17] = 0xE5;
            let mut sectors = Vec::new();
            for i in 0..9usize {
                let e = 0x18 + i * 8;
                info[e] = c;
                info[e + 2] = i as u8 + 1;
                info[e + 3] = 2;
                sectors.push(Sector {
                    r: i as u8 + 1,
                    n: 2,
                    off: i * 512,
                    len: 512,
                });
            }
            tracks.push(Some(Track {
                info,
                data: vec![0xE5; 9 * 512],
                sectors,
            }));
        }
        let spec = [
            0x00, 0x00, 0x28, 0x09, 0x02, 0x01, 0x03, 0x02, 0x2A, 0x52, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ];
        if let Some(Some(t)) = tracks.first_mut() {
            t.data[..16].copy_from_slice(&spec);
        }
        DskImage {
            header,
            extended: false,
            cyls: CYLS,
            heads: 1,
            tracks,
            tail: Vec::new(),
        }
    }

    /// A blank Extended DSK as SAMdisk writes it: `cyls` x `heads` tracks of
    /// `sectors` sectors of 512 bytes, numbered from `first_id`, gap byte `gap`, the filler byte of the Track-Info `format_fill`,
    /// the sector data `fill`.
    /// The creator field reads `SN`.
    pub fn blank_extended(cyls: u8, heads: u8, sectors: u8, first_id: u8, gap: u8, format_fill: u8, fill: u8) -> DskImage {
        let track_len = TRK_HDR_LEN + sectors as usize * 512;
        let mut header = vec![0u8; HDR_LEN];
        header[..0x22].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
        header[0x22..0x24].copy_from_slice(b"SN");
        header[0x30] = cyls;
        header[0x31] = heads;
        for i in 0..cyls as usize * heads as usize {
            header[0x34 + i] = (track_len / 256) as u8;
        }
        let mut tracks = Vec::new();
        for c in 0..cyls {
            for h in 0..heads {
                let mut info = vec![0u8; TRK_HDR_LEN];
                info[..TRACK_SIG.len()].copy_from_slice(TRACK_SIG);
                info[0x10] = c;
                info[0x11] = h;
                info[0x12] = 1;
                info[0x14] = 2;
                info[0x15] = sectors;
                info[0x16] = gap;
                info[0x17] = format_fill;
                let mut list = Vec::new();
                for i in 0..sectors as usize {
                    let e = 0x18 + i * 8;
                    let r = first_id.wrapping_add(i as u8);
                    info[e] = c;
                    info[e + 1] = h;
                    info[e + 2] = r;
                    info[e + 3] = 2;
                    info[e + 6..e + 8].copy_from_slice(&512u16.to_le_bytes());
                    list.push(Sector { r, n: 2, off: i * 512, len: 512 });
                }
                tracks.push(Some(Track { info, data: vec![fill; sectors as usize * 512], sectors: list }));
            }
        }
        DskImage { header, extended: true, cyls, heads, tracks, tail: Vec::new() }
    }

    pub fn cylinders(&self) -> u8 {
        self.cyls
    }

    pub fn heads(&self) -> u8 {
        self.heads
    }

    /// True for an Extended DSK image.
    pub fn is_extended(&self) -> bool {
        self.extended
    }

    fn track_index(&self, cyl: u8, head: u8) -> Option<usize> {
        if cyl >= self.cyls || head >= self.heads {
            return None;
        }
        Some(cyl as usize * self.heads as usize + head as usize)
    }

    /// First sector with this R on the track.
    pub fn sector(&self, cyl: u8, head: u8, id: u8) -> Option<&[u8]> {
        let t = self.tracks.get(self.track_index(cyl, head)?)?.as_ref()?;
        let s = t.sectors.iter().find(|s| s.r == id)?;
        t.data.get(s.off..s.off + s.len)
    }

    pub fn sector_mut(&mut self, cyl: u8, head: u8, id: u8) -> Option<&mut [u8]> {
        let i = self.track_index(cyl, head)?;
        let t = self.tracks.get_mut(i)?.as_mut()?;
        let s = t.sectors.iter().find(|s| s.r == id)?;
        let (off, len) = (s.off, s.len);
        t.data.get_mut(off..off + len)
    }

    /// (R, data length, N) for every sector of the track, in track order.
    pub fn track_ids(&self, cyl: u8, head: u8) -> Option<Vec<(u8, usize, u8)>> {
        let t = self.tracks.get(self.track_index(cyl, head)?)?.as_ref()?;
        Some(t.sectors.iter().map(|s| (s.r, s.len, s.n)).collect())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.header.clone();
        for t in self.tracks.iter().flatten() {
            out.extend_from_slice(&t.info);
            out.extend_from_slice(&t.data);
        }
        out.extend_from_slice(&self.tail);
        out
    }
}
