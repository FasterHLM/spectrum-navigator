//! SAM Coupé containers of an MGT-layout disk (80 tracks × 2 sides × 10
//! sectors × 512, SAMDOS/MasterDOS directory):
//! - SAD (SimCoupé, "Aley's disk backup"): an 18-byte signature, then
//!   sides, tracks, sectors per track, sector size / 64 (one byte each),
//!   then the sectors side by side: side 0 tracks 0–79, then side 1
//!   (SimCoupé's `SADDisk`: offset `(head * cyls + cyl) * track`, checked
//!   on the zxart samples). Only the 2×80×10×512 geometry is taken.
//! - Extended DSK (CPCEMU) with one or two sides whose directory track has
//!   sectors 1–10 of 512 bytes (`is_sam_dsk`): the sectors are taken out
//!   into an MGT image; saving writes them back into the same container
//!   (its headers, extra tracks and anything else kept). One with a
//!   missing track or sector (one side, copy protection, unformatted
//!   tracks) opens read-only, the missing sectors as zeros.
//!
//! gzip-compressed files are unpacked before they get here
//! (`Image::from_bytes`); they are saved uncompressed.

use super::{bad, Mgt, IMAGE_LEN, SECTOR};
use crate::disk::DskImage;
use crate::Result;

/// The first 18 bytes of a SAD file.
pub const SAD_SIGNATURE: &[u8] = b"Aley's disk backup";
/// Signature and the four geometry bytes.
pub const SAD_HEADER_LEN: usize = 22;
const TRACK: usize = 10 * SECTOR;

/// The file an MGT-layout disk was opened from, as `Mgt::form` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A plain 819200-byte image (`.mgt`, `.dsk`, `.img`).
    Mgt,
    /// SimCoupé SAD.
    Sad,
    /// Extended (or plain) CPCEMU DSK.
    Edsk,
}

#[derive(Debug, Clone, Default)]
pub(crate) enum Holder {
    #[default]
    Plain,
    Sad,
    /// The container as read; `whole` when every sector of 80×2×10 is
    /// there with 512 bytes (only then is the disk writable).
    Edsk { dsk: Box<DskImage>, whole: bool },
}

impl Holder {
    pub(crate) fn read_only(&self) -> bool {
        matches!(self, Holder::Edsk { whole: false, .. })
    }
}

/// `bytes` start with the SAD signature.
pub fn is_sad(bytes: &[u8]) -> bool {
    bytes.starts_with(SAD_SIGNATURE)
}

/// MGT image offset of cylinder `c`, head `h` (tracks interleaved).
fn mgt_track(c: usize, h: usize) -> usize {
    (c * 2 + h) * TRACK
}

/// A track holding sectors with IDs 1–10 of 512 bytes (others may be there
/// too: copy protection).
fn sam_track(d: &DskImage, c: u8, h: u8) -> bool {
    let Some(ids) = d.track_ids(c, h) else { return false };
    (1..=10).all(|r| ids.iter().any(|s| s.0 == r && s.1 == SECTOR))
}

/// SAM's layout, not +3DOS or CPC (9 sectors): one or two sides, an
/// 80-track disk (at least [`SAM_MIN_CYLINDERS`] in the image: a copy may
/// leave out empty tracks at the end) and a directory track (cylinders 0–3,
/// head 0) with sectors 1–10 of 512 bytes. Other tracks may differ (copy
/// protection, unformatted tracks). The track count tells a SAM disk from a
/// copy-protected +3 game laid out 10 × 512 too (Final Fight: 45 tracks).
pub fn is_sam_dsk(d: &DskImage) -> bool {
    (1..=2).contains(&d.heads())
        && (0..4).any(|c| sam_track(d, c, 0))
        && (d.cylinders() >= SAM_MIN_CYLINDERS || directory_starts_well(d))
}

/// The fewest tracks an image of a whole SAM disk (80 tracks) is taken to have.
/// A shorter image (some copies keep only the used tracks) must show a
/// believable directory: [`directory_starts_well`].
pub const SAM_MIN_CYLINDERS: u8 = 70;

/// The first directory sector (cylinder 0, head 0, sector 1: entries 0 and 1)
/// reads as an MGT/SAM directory: each entry is free (type 0) or has a known
/// type (1–31, flag bits 6–7 aside) and a printable 10-character name; and at
/// least one is in use. Code of a +3 game laid out 10 × 512 fails this.
fn directory_starts_well(d: &DskImage) -> bool {
    let Some(s) = d.sector(0, 0, 1) else { return false };
    let mut used = 0;
    for e in s.as_chunks::<256>().0.iter().take(2) {
        let typ = e[0] & 0x3F;
        if typ == 0 {
            continue;
        }
        if typ > 31 || !e[1..11].iter().all(|&b| (0x20..0x80).contains(&b)) {
            return false;
        }
        used += 1;
    }
    used > 0
}

impl Mgt {
    /// The file this disk is saved as.
    pub fn form(&self) -> Form {
        match self.holder {
            Holder::Plain => Form::Mgt,
            Holder::Sad => Form::Sad,
            Holder::Edsk { .. } => Form::Edsk,
        }
    }

    /// A SAD file: signature, geometry 2 × 80 × 10 × 512, then 819200
    /// bytes of sectors side by side.
    pub fn from_sad(bytes: &[u8]) -> Result<Mgt> {
        if !is_sad(bytes) || bytes.len() < SAD_HEADER_LEN {
            return Err(bad("SAD: no header"));
        }
        let g = &bytes[SAD_SIGNATURE.len()..SAD_HEADER_LEN];
        if g != [2, 80, 10, (SECTOR / 64) as u8] {
            return Err(bad(&format!(
                "SAD: {} sides, {} tracks, {} sectors of {} bytes (only 2x80x10x512 is supported)",
                g[0],
                g[1],
                g[2],
                g[3] as usize * 64
            )));
        }
        if bytes.len() != SAD_HEADER_LEN + IMAGE_LEN {
            return Err(bad("SAD: file size does not match its geometry"));
        }
        let data = &bytes[SAD_HEADER_LEN..];
        let mut img = vec![0u8; IMAGE_LEN];
        for h in 0..2 {
            for c in 0..80 {
                let s = (h * 80 + c) * TRACK;
                let d = mgt_track(c, h);
                img[d..d + TRACK].copy_from_slice(&data[s..s + TRACK]);
            }
        }
        let mut m = Mgt::parse(&img)?;
        m.holder = Holder::Sad;
        Ok(m)
    }

    /// A freshly formatted SAM Coupé disk (as [`Mgt::blank`]) that saves as a SAD file.
    pub fn blank_sad() -> Mgt {
        let mut m = Mgt::blank();
        m.holder = Holder::Sad;
        m
    }

    /// The sectors of a SAM-layout DSK (see [`is_sam_dsk`]) as an MGT disk;
    /// absent tracks or sectors read as zeros and make it read-only.
    pub fn from_dsk(d: &DskImage) -> Result<Mgt> {
        if !is_sam_dsk(d) {
            return Err(bad("DSK: not a disk of 10 512-byte sectors per track"));
        }
        let mut img = vec![0u8; IMAGE_LEN];
        let mut whole = true;
        for c in 0..80u8 {
            for h in 0..2u8 {
                for s in 1..=10u8 {
                    let o = mgt_track(c as usize, h as usize) + (s as usize - 1) * SECTOR;
                    match d.sector(c, h, s) {
                        Some(b) if b.len() == SECTOR => img[o..o + SECTOR].copy_from_slice(b),
                        _ => whole = false,
                    }
                }
            }
        }
        let mut m = Mgt::parse(&img)?;
        m.holder = Holder::Edsk { dsk: Box::new(d.clone()), whole };
        Ok(m)
    }

    /// The disk as the file it came in: plain MGT bytes, a SAD (signature,
    /// geometry, sides one after the other) or the DSK with every sector
    /// replaced from the image.
    pub fn file_bytes(&self) -> Vec<u8> {
        match &self.holder {
            Holder::Plain => self.to_bytes(),
            Holder::Sad => {
                let mut out = Vec::with_capacity(SAD_HEADER_LEN + IMAGE_LEN);
                out.extend_from_slice(SAD_SIGNATURE);
                out.extend_from_slice(&[2, 80, 10, (SECTOR / 64) as u8]);
                for h in 0..2 {
                    for c in 0..80 {
                        let o = mgt_track(c, h);
                        out.extend_from_slice(&self.image[o..o + TRACK]);
                    }
                }
                out
            }
            Holder::Edsk { dsk, .. } => {
                let mut d = (**dsk).clone();
                for c in 0..80u8 {
                    for h in 0..2u8 {
                        for s in 1..=10u8 {
                            let o = mgt_track(c as usize, h as usize) + (s as usize - 1) * SECTOR;
                            if let Some(b) = d.sector_mut(c, h, s).filter(|b| b.len() == SECTOR) {
                                b.copy_from_slice(&self.image[o..o + SECTOR]);
                            }
                        }
                    }
                }
                d.to_bytes()
            }
        }
    }
}
