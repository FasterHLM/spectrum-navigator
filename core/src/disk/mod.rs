//! Sector-level disk abstraction.

use crate::Result;

pub mod dsk;
pub mod fdd;
pub mod fdi;
pub mod lzhuf;
pub mod sec;
pub mod td0;
pub mod udi;
pub mod trd;

pub use dsk::DskImage;
pub use fdd::FddDisk;
pub use fdi::FdiDisk;
pub use sec::SecDisk;
pub use trd::TrdDisk;

/// A disk addressed by linear track (cylinder * 2 + side) and sector 0..15.
pub trait SectorDisk {
    fn read(&self, track: u8, sector: u8) -> Result<[u8; 256]>;
    fn write(&mut self, track: u8, sector: u8, data: &[u8; 256]) -> Result<()>;
    fn tracks(&self) -> u16;
    fn to_bytes(&self) -> Vec<u8>;
}
