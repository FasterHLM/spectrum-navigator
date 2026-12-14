//! SCL container: `"SINCLAIR"`, file count, 14-byte entries, bodies, u32 LE byte sum.

use crate::{Error, Result, ZxFile};

const SIGNATURE: &[u8; 8] = b"SINCLAIR";
const HEADER: usize = 9;
const ENTRY: usize = 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SclEntry {
    pub name: [u8; 8],
    pub typ: u8,
    pub start: u16,
    pub length: u16,
    pub sectors: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scl {
    pub entries: Vec<SclEntry>,
    /// Bodies, parallel to `entries`; each is `sectors * 256` bytes.
    data: Vec<Vec<u8>>,
    /// Why the image is read-only: its files are all there, but the checksum
    /// is wrong or missing, or bytes follow it (emulators take such files).
    /// Writing would drop what does not fit the format, so it is never written.
    pub flaw: Option<&'static str>,
}

fn byte_sum(b: &[u8]) -> u64 {
    b.iter().map(|&x| u64::from(x)).sum()
}

fn fmt(msg: &str) -> Error {
    Error::Format(msg.to_string())
}

impl Scl {
    pub fn new() -> Scl {
        Scl::default()
    }

    pub fn parse(bytes: &[u8]) -> Result<Scl> {
        if bytes.len() < HEADER + 4 || &bytes[..8] != SIGNATURE {
            return Err(fmt("not an SCL file"));
        }
        let n = bytes[8] as usize;
        let dir_end = HEADER + n * ENTRY;
        if bytes.len() < dir_end + 4 {
            return Err(fmt("SCL directory is truncated"));
        }
        let entries: Vec<SclEntry> = bytes[HEADER..dir_end]
            .as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|c| SclEntry {
                name: c[..8].try_into().unwrap(),
                typ: c[8],
                start: u16::from_le_bytes([c[9], c[10]]),
                length: u16::from_le_bytes([c[11], c[12]]),
                sectors: c[13],
            })
            .collect();
        let body_len: usize = entries.iter().map(|e| e.sectors as usize * 256).sum();
        let body_end = dir_end + body_len;
        if bytes.len() < body_end {
            return Err(fmt("SCL data is truncated"));
        }
        // Pascal compares signed 32-bit longints.
        let flaw = match bytes.get(body_end..body_end + 4) {
            None => Some("no checksum"),
            Some(sum) => {
                let stored = i32::from_le_bytes(sum.try_into().unwrap());
                let s = byte_sum(&bytes[..body_end]) as u32 as i32;
                if stored != s && stored != s.wrapping_sub(65536) {
                    Some("checksum mismatch")
                } else if bytes.len() > body_end + 4 {
                    Some("trailing bytes")
                } else {
                    None
                }
            }
        };
        // A flawed file with no files in it proves nothing: no SCL.
        if flaw.is_some() && n == 0 {
            return Err(fmt("SCL checksum mismatch"));
        }
        let mut pos = dir_end;
        let data = entries
            .iter()
            .map(|e| {
                let len = e.sectors as usize * 256;
                let body = bytes[pos..pos + len].to_vec();
                pos += len;
                body
            })
            .collect();
        Ok(Scl { entries, data, flaw })
    }

    /// Never written (see [`Scl::flaw`]).
    pub fn read_only(&self) -> bool {
        self.flaw.is_some()
    }

    fn writable(&self) -> Result<()> {
        if self.read_only() {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.entries.len() * ENTRY + 4);
        out.extend_from_slice(SIGNATURE);
        out.push(self.entries.len() as u8);
        for e in &self.entries {
            out.extend_from_slice(&e.name);
            out.push(e.typ);
            out.extend_from_slice(&e.start.to_le_bytes());
            out.extend_from_slice(&e.length.to_le_bytes());
            out.push(e.sectors);
        }
        for body in &self.data {
            out.extend_from_slice(body);
        }
        let s = byte_sum(&out) as u32;
        out.extend_from_slice(&s.to_le_bytes());
        out
    }

    pub fn load(&self, idx: usize) -> Result<ZxFile> {
        let e = self.entries.get(idx).ok_or_else(|| fmt("no such file"))?;
        Ok(ZxFile {
            name: e.name.to_vec(),
            typ: e.typ,
            start: e.start,
            length: e.length,
            sectors: e.sectors,
            line: None,
            body: self.data[idx].clone(),
        })
    }

    /// Appends the file at the end.
    pub fn save(&mut self, f: &ZxFile) -> Result<()> {
        self.writable()?;
        if self.entries.len() >= 255 {
            return Err(Error::DirFull);
        }
        if f.body.len() != f.sectors as usize * 256 {
            return Err(fmt("body length does not match sectors"));
        }
        self.entries.push(SclEntry {
            name: f.name8(),
            typ: f.typ,
            start: f.start,
            length: f.length,
            sectors: f.sectors,
        });
        self.data.push(f.body.clone());
        Ok(())
    }

    /// Physically removes the files; all indices are validated before any change.
    pub fn delete(&mut self, idxs: &[usize]) -> Result<()> {
        self.writable()?;
        if idxs.iter().any(|&i| i >= self.entries.len()) {
            return Err(fmt("no such file"));
        }
        let mut keep = vec![true; self.entries.len()];
        for &i in idxs {
            keep[i] = false;
        }
        let mut k = keep.iter();
        self.entries.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        self.data.retain(|_| *k.next().unwrap());
        Ok(())
    }

    /// Changes name and type only; start, length and sectors stay as they are.
    pub fn rename(&mut self, idx: usize, name: [u8; 8], typ: u8) -> Result<()> {
        self.writable()?;
        let e = self.entries.get_mut(idx).ok_or_else(|| fmt("no such file"))?;
        e.name = name;
        e.typ = typ;
        Ok(())
    }
}
