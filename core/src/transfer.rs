//! What one copy step carries between images and the PC.

use crate::bsdos::BsdosFile;
use crate::cart::CartPart;
use crate::isdos::IsdosFile;
use crate::mdos::MdosFile;
use crate::mgt::MgtFile;
use crate::nex::NexPart;
use crate::opus::OpusFile;
use crate::plus3::{name83, Plus3File};
use crate::pzx::PzxGroup;
use crate::qdos::QdosFile;
use crate::snap::SnapPart;
use crate::zxprog::ProgPart;
use crate::spg::SpgPart;
use crate::tzx::{block_label, TzxBlock};
use crate::{zx_name_display, ZxFile};

/// A file on its way from one place to another, in the form of its source.
/// `Image::accept` turns it into the target's own form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transfer {
    /// TR-DOS, SCL, TAP or a TZX standard speed block.
    Zx(ZxFile),
    /// A +3DOS file.
    Plus3(Plus3File),
    /// An MDOS (Didaktik) file.
    Mdos(MdosFile),
    /// A BS-DOS (MB-02) file.
    Bsdos(BsdosFile),
    /// An MGT (+D/DISCiPLE) file.
    Mgt(MgtFile),
    /// A Sinclair QL (QDOS) file.
    Qdos(QdosFile),
    /// An IS-DOS file, as the bytes on the disk.
    Isdos(IsdosFile),
    /// An Opus Discovery file: tape header fields and the data.
    Opus(OpusFile),
    /// A non-standard TZX block, kept byte for byte.
    Raw(TzxBlock),
    /// The blocks of a PZX row, kept byte for byte (into another PZX, or out as a `.pzx`).
    PzxRaw(PzxGroup),
    /// A row of a ZX Spectrum Next `.nex` file (header, screen, bank …).
    Nex(NexPart),
    /// A row of a cartridge (Interface 2 `.rom`, an 8K chunk of a Timex `.dck`).
    Cart(CartPart),
    /// A row of a TS-Config `.spg` program (header, block …), unpacked.
    Spg(SpgPart),
    /// A row of a memory snapshot (registers, screen, RAM page).
    Snap(SnapPart),
    /// A row of a ZX81 `.p` or ZX80 `.o` program (system variables, BASIC, display, variables).
    Prog(ProgPart),
}

impl Transfer {
    /// Name for messages: the ZX name, `NAME.EXT` or the TZX block label.
    pub fn display_name(&self) -> String {
        match self {
            Transfer::Zx(f) => zx_name_display(&f.name).trim_end().to_string(),
            Transfer::Plus3(p) => name83(&p.name, &p.ext),
            Transfer::Mdos(m) => zx_name_display(&m.name).trim_end().to_string(),
            Transfer::Bsdos(b) => zx_name_display(&b.name).trim_end().to_string(),
            Transfer::Mgt(m) => zx_name_display(&m.name).trim_end().to_string(),
            Transfer::Qdos(q) => crate::qdos::name_text(&q.name),
            Transfer::Isdos(f) => f.display_name(),
            Transfer::Opus(f) => f.display_name(),
            Transfer::Raw(b) => block_label(b.id).to_string(),
            Transfer::PzxRaw(g) => g.label(),
            Transfer::Nex(p) => p.display_name(),
            Transfer::Cart(p) => p.display_name(),
            Transfer::Spg(p) => p.display_name(),
            Transfer::Snap(p) => p.display_name(),
            Transfer::Prog(p) => p.display_name(),
        }
    }
}
