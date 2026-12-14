//! A synthetic +3e IDEDOS disk in an HDF, for tests.
#![allow(dead_code)]


use zxsn_core::hdf::HdfHeader;

const ENTRY: usize = 64;
const TYPE_SYSTEM: u8 = 1;
const TYPE_PLUS3DOS: u8 = 3;

/// One +3DOS file of a synthetic disk.
pub struct F {
    pub name: &'static str,
    pub data: Vec<u8>,
    pub header: Option<zxsn_core::plus3::Plus3Header>,
}

/// An HDF with an IDEDOS table: heads 4, 32 sectors per track (cylinder = 128 sectors of 512
/// bytes), one +3DOS partition `name` of `cyls` cylinders with 4K blocks and `files`.
/// `halved`: the 8-bit form (flag set, 256-byte sectors); `shared`: the table on head 1.
pub fn hdf(parts: &[(&str, &[F])], cyls_each: u16, halved: bool, shared: bool) -> Vec<u8> {
    let heads = 4u64;
    let spt = 32u64;
    let sec = if halved { 256u64 } else { 512 };
    let per_cyl = heads * spt;
    let total_cyl = 1 + u64::from(cyls_each) * parts.len() as u64;
    let mut disk = vec![0u8; (total_cyl * per_cyl * sec) as usize];
    let sys_lba = if shared { spt } else { 0 };
    let put_entry = |disk: &mut Vec<u8>, i: usize, name: &str, typ: u8, sc: u16, sh: u8, ec: u16, eh: u8, last: u32| {
        let at = (sys_lba * sec) as usize + i * ENTRY;
        let e = &mut disk[at..at + ENTRY];
        let mut n = [b' '; 16];
        n[..name.len()].copy_from_slice(name.as_bytes());
        e[..16].copy_from_slice(&n);
        e[0x10] = typ;
        e[0x11..0x13].copy_from_slice(&sc.to_le_bytes());
        e[0x13] = sh;
        e[0x14..0x16].copy_from_slice(&ec.to_le_bytes());
        e[0x16] = eh;
        e[0x17..0x1B].copy_from_slice(&last.to_le_bytes());
    };
    // System partition: head 1 (or 0) of cylinder 0 to the end of cylinder 0.
    let sh = u8::from(shared);
    let sys_secs = (per_cyl - sys_lba) as u32;
    put_entry(&mut disk, 0, "PLUSIDEDOS", TYPE_SYSTEM, 0, sh, 0, (heads - 1) as u8, sys_secs - 1);
    let at = (sys_lba * sec) as usize;
    disk[at + 0x20..at + 0x22].copy_from_slice(&(total_cyl as u16).to_le_bytes());
    disk[at + 0x22] = heads as u8;
    disk[at + 0x23] = spt as u8;
    disk[at + 0x24..at + 0x26].copy_from_slice(&(per_cyl as u16).to_le_bytes());
    disk[at + 0x26..at + 0x28].copy_from_slice(&15u16.to_le_bytes());
    for (n, (name, files)) in parts.iter().enumerate() {
        let c0 = 1 + n as u64 * u64::from(cyls_each);
        let secs = u64::from(cyls_each) * per_cyl;
        put_entry(&mut disk, n + 1, name, TYPE_PLUS3DOS, c0 as u16, 0, (c0 + u64::from(cyls_each) - 1) as u16, (heads - 1) as u8, (secs - 1) as u32);
        let bytes = (secs * sec) as usize;
        let bs = 4096usize;
        let dsm = (bytes / bs - 1) as u16;
        let e = (sys_lba * sec) as usize + (n + 1) * ENTRY;
        let x = &mut disk[e + 0x20..e + 0x3C];
        x[0..2].copy_from_slice(&128u16.to_le_bytes());
        x[2] = 5;
        x[3] = 31;
        x[4] = if dsm > 255 { 1 } else { 3 };
        x[5..7].copy_from_slice(&dsm.to_le_bytes());
        x[7..9].copy_from_slice(&511u16.to_le_bytes());
        x[9] = 0xF0;
        x[10] = 0;
        x[15] = 2;
        x[16] = 3;
        let base = (c0 * per_cyl * sec) as usize;
        let part = &mut disk[base..base + bytes];
        part[..4 * bs].fill(0xE5);
        let mut slot = 0usize;
        let mut next_block = 4usize;
        for f in files.iter() {
            let mut content = Vec::new();
            if let Some(h) = &f.header {
                content.extend_from_slice(&zxsn_core::plus3::header::build(h, f.data.len()));
            }
            content.extend_from_slice(&f.data);
            let nblocks = content.len().div_ceil(bs).max(1);
            let ptrs: Vec<usize> = (next_block..next_block + nblocks).collect();
            part[next_block * bs..next_block * bs + content.len()].copy_from_slice(&content);
            next_block += nblocks;
            // An extent covers 4 logical extents of 16K = 64K = 16 blocks.
            let records = content.len().div_ceil(128);
            for (xi, chunk) in ptrs.chunks(16).enumerate() {
                let d = &mut part[slot * 32..slot * 32 + 32];
                d.fill(0);
                d[0] = 0;
                let (nm, ex) = f.name.split_once('.').unwrap_or((f.name, ""));
                d[1..9].fill(b' ');
                d[1..1 + nm.len()].copy_from_slice(nm.as_bytes());
                d[9..12].fill(b' ');
                d[9..9 + ex.len()].copy_from_slice(ex.as_bytes());
                let last = xi == ptrs.chunks(16).count() - 1;
                let rec_in_ext = if last { records - xi * 512 } else { 512 };
                let logical = (rec_in_ext.saturating_sub(1)) / 128;
                let xn = xi * 4 + logical;
                d[12] = (xn & 0x1F) as u8;
                d[14] = (xn >> 5) as u8;
                d[15] = (rec_in_ext - logical * 128).min(128) as u8;
                for (k, &b) in chunk.iter().enumerate() {
                    d[16 + k] = b as u8;
                }
                slot += 1;
            }
        }
    }
    let mut out = HdfHeader::new_bytes(total_cyl * per_cyl);
    if halved {
        out[8] = 1;
    }
    let mut file = out.to_vec();
    file.extend_from_slice(&disk);
    file
}
