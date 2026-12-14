//! Kempston Disk Interface (KDI, also sold as Sandy DISCO / FDD; its DOS is
//! "KDOS", Watford's SP-DOS uses the same layout) disk images `.kdi`.
//!
//! No specification was found; the rules below come from four sample
//! images (KDOS disks of games, the Sandy DISCO instructions, an SP-DOS disk)
//! and hold on all of them:
//!
//! - The container is an Extended CPC DSK image (creators SAMdisk, HxCFloppyEmu):
//!   80 tracks, two sides, 10 sectors of 512 bytes, sector numbers R = 0..9 (from
//!   0), C = track, H = side. A few tracks may follow the 80 (one sample has 83).
//! - A block is 1024 bytes, two sectors. The disk is numbered block by block
//!   through the sides of a track, then the next track: track `t`, side `s`
//!   hold blocks `(2t + s) * 5 ..`, block `5i + k` being sectors `2k`, `2k + 1` of
//!   that track side. 800 blocks.
//! - The directory is on track 20, side 0 (blocks 200..=204, always marked used).
//!   Sector 0 is the disk record: bytes 3..13 the label, at 0x1B the geometry
//!   (`A5 32 50 09 01 ..`: 0x50 tracks, 9 = last sector), the **block bitmap** at
//!   0x60 (100 bytes, bit 0 of the first byte is block 0, a set bit marks a used
//!   block; the bits past block 799 are set). Compared with the files of the
//!   four samples it matches exactly: the blocks of the files plus the directory
//!   blocks, plus blocks 0..9 on the SP-DOS disk (system).
//! - Sectors 1..9 hold entries of 32 bytes (16 a sector, 144 in all). A directory
//!   is formatted with `A5`, a never used entry is all `A5`; a used one:
//!   +0..1 `00 00`, +2 type (0 program, 1 number array, 2 character array,
//!   3 code), +3..13 name (10 characters), +13 length, +15 parameter 1 (the
//!   autostart line of a program, the address of code), +17 parameter 2 (the
//!   length of the program without variables), all little-endian words, +19..22
//!   zeros, +22 blocks, +23 first block (a word); the rest zeros.
//! - A file is its blocks one after another (contiguous: all 131 files of the
//!   samples, there is no entry for a block list); the data are the `length`
//!   bytes of its start, there is no header in front of them, the rest of the
//!   last block is zeros. Files are laid out **first fit**: the K48 and SA_IN
//!   disks have the files in the order of the directory and of the blocks; on
//!   K128 the one block loaders sit in the gaps left before the directory
//!   (blocks 189, 197..199) after bigger files went past it, which is what the
//!   first free run of the bitmap gives for the entries in their order (SP-DOS
//!   disks are not in that order).
//! - Free blocks and the unused directory are `A5` (the format filler); the
//!   Track-Info of the EDSK says filler `E5`, gap `0x52` (SAMdisk; `0x4E`
//!   from HxCFloppyEmu). The disk record is: `00 00 00`, label, `00 00 00 80`
//!   (+0x10), zeros, `A5 32 50 09 01 00 00 20 03` at 0x1B, `A5` to 0x60, the
//!   bitmap, `FF` to 0x100, then 144 bytes, one per directory position: the
//!   hash of the name there, 0 for a free position (K-DOS 2.1, ROM `$14D6`:
//!   `C = RLCA(byte XOR C)` over the 10 name bytes, 0 made 1; `AUTO` gives
//!   `93`). ZX-M8XXX's `disk-kdos.js` describes it; it holds on every position
//!   of the five samples.
//! - What SN writes (this part is **not tested on a KDOS machine or in an
//!   emulator**), as K-DOS does: a blank disk as the empty samples (label in
//!   the record, bitmap with blocks 200..=204, the hash table 0, the
//!   container's headers equal to a SAMdisk one), a new file in the first free
//!   run (never past the 64 blocks the length of 65535 bytes needs) and the
//!   first position whose table byte is 0, the entry as above with zeros in
//!   the unused bytes, its table byte the hash of the name. A delete frees the
//!   blocks, fills the entry with `A5` and zeroes its table byte; the other
//!   entries stay where they are. Rename updates the hash. Compact moves
//!   the files down in the order of their blocks (first fit again). Types 1 and
//!   2 (arrays) are written as the tape header gives them (parameter 1 the
//!   array name byte), no sample has one; a program without autostart has
//!   parameter 1 `0x8000` as on tape (the one sample row with 0 might mean
//!   none as well).

use crate::disk::dsk::DskImage;
pub use crate::opus::OpusFile as KdiFile;
mod write;
pub use write::name_hash;

use crate::{zx_name_display, Error, Result};

const SECTOR: usize = 512;
const SECTORS: u8 = 10;
const BLOCK_SECTORS: usize = 2;
/// Blocks on a track side.
const PER_TRACK_SIDE: usize = 5;
const ENTRY: usize = 32;
const DIR_TRACK: u8 = 20;
/// The directory sectors: 1..=9.
const DIR_SECTORS: u8 = 9;
const BITMAP: usize = 0x60;
const BLOCKS: usize = 800;
/// The blocks of the directory track side.
const DIR_BLOCKS: std::ops::RangeInclusive<usize> = 200..=204;

fn bad(msg: &str) -> Error {
    Error::Format(format!("KDI: {msg}"))
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// A directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KdiEntry {
    pub name: [u8; 10],
    /// 0 program, 1 number array, 2 character array, 3 code.
    pub kind: u8,
    /// Bytes of the file.
    pub length: u16,
    pub param1: u16,
    pub param2: u16,
    pub blocks: u8,
    pub first: u16,
    /// Position in the directory (0..144).
    pub slot: usize,
    /// The extent lies inside the disk and holds the length.
    pub ok: bool,
}

impl KdiEntry {
    /// The type letter as a tape shows it: `P`, `N`, `C` (character array), `B`.
    pub fn letter(&self) -> char {
        match self.kind {
            0 => 'P',
            1 => 'N',
            2 => 'C',
            _ => 'B',
        }
    }

    /// The name for the panel, without trailing spaces.
    pub fn display_name(&self) -> String {
        name_text(&self.name)
    }
}

fn name_text(name: &[u8]) -> String {
    let shown: Vec<u8> = name.iter().map(|&c| if c < 0x20 { b' ' } else { c }).collect();
    zx_name_display(&shown).trim_end().to_string()
}

/// A KDI disk.
#[derive(Debug, Clone)]
pub struct Kdi {
    dsk: DskImage,
    label: [u8; 10],
    blocks: usize,
    entries: Vec<KdiEntry>,
}

impl Kdi {
    /// True if the DSK holds a KDOS directory: track 20, side 0 has sectors 0..9 of
    /// 512 bytes, the disk record (a bitmap that marks the directory blocks used,
    /// the bits past the disk set) and sane entries.
    pub fn is_kdi(d: &DskImage) -> bool {
        if d.heads() != 2 || d.cylinders() <= DIR_TRACK {
            return false;
        }
        let Some(ids) = d.track_ids(DIR_TRACK, 0) else { return false };
        if !(0..SECTORS).all(|r| ids.iter().any(|s| s.0 == r && s.1 == SECTOR)) {
            return false;
        }
        let Some(rec) = d.sector(DIR_TRACK, 0, 0) else { return false };
        let bit = |b: usize| rec[BITMAP + b / 8] >> (b % 8) & 1 != 0;
        if rec[..3] != [0, 0, 0] || !DIR_BLOCKS.clone().all(bit) || !(BLOCKS..BLOCKS + 8).all(bit) {
            return false;
        }
        // The entries of the first sector are files, cleared or never used.
        let Some(s) = d.sector(DIR_TRACK, 0, 1) else { return false };
        let sane = s.chunks(ENTRY).all(|e| e.iter().all(|&c| c == 0xA5) || e.iter().all(|&c| c == 0) || e[..2] == [0, 0] && e[2] <= 3);
        sane && (s[..ENTRY].iter().all(|&c| c == 0xA5) || s[2] <= 3)
    }

    pub fn from_dsk(dsk: DskImage) -> Result<Kdi> {
        if !Kdi::is_kdi(&dsk) {
            return Err(bad("no KDOS directory on track 20"));
        }
        let rec = dsk.sector(DIR_TRACK, 0, 0).ok_or_else(|| bad("no disk record"))?;
        let label: [u8; 10] = rec[3..13].try_into().unwrap();
        let tracks = usize::from(dsk.cylinders()).min(80);
        let blocks = (tracks * 2 * PER_TRACK_SIDE).min(BLOCKS);
        let mut kdi = Kdi { dsk, label, blocks, entries: Vec::new() };
        kdi.read_directory();
        Ok(kdi)
    }

    fn read_directory(&mut self) {
        let mut entries = Vec::new();
        for r in 1..=DIR_SECTORS {
            let Some(s) = self.dsk.sector(DIR_TRACK, 0, r) else { continue };
            for (k, e) in s.as_chunks::<ENTRY>().0.iter().enumerate() {
                // Never used (formatted) and cleared entries are not files.
                if e[..2] != [0, 0] || e[2] > 3 || e[3..13].iter().all(|&c| c == 0) {
                    continue;
                }
                let (length, blocks, first) = (word(e, 13), e[22], word(e, 23));
                let ok = usize::from(first) + usize::from(blocks) <= self.blocks && usize::from(blocks) * 1024 >= usize::from(length);
                entries.push(KdiEntry { name: e[3..13].try_into().unwrap(), kind: e[2], length, param1: word(e, 15), param2: word(e, 17), blocks, first, ok, slot: usize::from(r - 1) * 16 + k });
            }
        }
        self.entries = entries;
    }

    pub fn entries(&self) -> &[KdiEntry] {
        &self.entries
    }

    /// The disk label.
    pub fn label(&self) -> String {
        name_text(&self.label)
    }

    /// Tracks of the disk (80 as a rule).
    pub fn tracks(&self) -> usize {
        self.blocks / (2 * PER_TRACK_SIDE)
    }

    /// Blocks of 1024 bytes the disk holds (the directory's included).
    pub fn total_blocks(&self) -> usize {
        self.blocks
    }

    fn block_used(&self, b: usize) -> bool {
        self.dsk.sector(DIR_TRACK, 0, 0).is_none_or(|r| r[BITMAP + b / 8] >> (b % 8) & 1 != 0)
    }

    /// Blocks the bitmap marks free.
    pub fn free_blocks(&self) -> usize {
        (0..self.blocks).filter(|&b| !self.block_used(b)).count()
    }

    pub fn free_bytes(&self) -> usize {
        self.free_blocks() * 1024
    }

    /// Bytes of the image.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.dsk.to_bytes()
    }

    /// The two sectors of block `b`: track, side and the first sector number.
    fn locate(b: usize) -> (u8, u8, u8) {
        let ts = b / PER_TRACK_SIDE;
        ((ts / 2) as u8, (ts % 2) as u8, (b % PER_TRACK_SIDE * BLOCK_SECTORS) as u8)
    }

    fn read_block(&self, b: usize, out: &mut Vec<u8>) -> Result<()> {
        let (t, s, r) = Kdi::locate(b);
        for k in 0..BLOCK_SECTORS as u8 {
            out.extend_from_slice(self.dsk.sector(t, s, r + k).ok_or_else(|| bad("a sector of the file is missing"))?);
        }
        Ok(())
    }

    /// Entry `idx` with its data.
    pub fn load(&self, idx: usize) -> Result<KdiFile> {
        let e = self.entries.get(idx).ok_or_else(|| bad("no such file"))?;
        if !e.ok {
            return Err(bad("the file lies outside the disk"));
        }
        let mut data = Vec::with_capacity(usize::from(e.blocks) * 1024);
        for b in 0..usize::from(e.blocks) {
            self.read_block(usize::from(e.first) + b, &mut data)?;
        }
        data.truncate(usize::from(e.length));
        Ok(KdiFile { name: e.name, kind: e.kind, param1: e.param1, param2: e.param2, data })
    }
}
