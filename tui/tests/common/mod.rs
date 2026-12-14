//! Shared test helpers: a minimal stored-only zip builder.
#![allow(dead_code)]

use std::path::Path;

/// CRC-32 (IEEE), bit by bit.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// DOS date of 2024-03-15 and time 13:45:00.
pub const DOS_DATE: u16 = ((2024 - 1980) << 9) | (3 << 5) | 15;
pub const DOS_TIME: u16 = (13 << 11) | (45 << 5);

/// A zip of stored entries `(name, data)`; a name ending in `/` is a directory entry.
pub fn zip_stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let len = data.len() as u32;
        let mut common = Vec::new();
        common.extend_from_slice(&20u16.to_le_bytes()); // version needed
        common.extend_from_slice(&0u16.to_le_bytes()); // flags
        common.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        common.extend_from_slice(&DOS_TIME.to_le_bytes());
        common.extend_from_slice(&DOS_DATE.to_le_bytes());
        common.extend_from_slice(&crc.to_le_bytes());
        common.extend_from_slice(&len.to_le_bytes());
        common.extend_from_slice(&len.to_le_bytes());
        common.extend_from_slice(&(name.len() as u16).to_le_bytes());
        common.extend_from_slice(&0u16.to_le_bytes()); // extra length

        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&common);
        central.extend_from_slice(&0u16.to_le_bytes()); // comment length
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    std::fs::write(path, zip_stored(entries)).unwrap();
}

/// F2 window: moves the cursor to the row with button `button` whose description
/// contains `desc` (the group headers are skipped by the cursor).
pub fn pick_format(app: &mut zxsn::app::App, button: &str, desc: &str) {
    use zxsn::app::{Action, Mode};
    use zxsn::dialog::Dialog;
    app.handle(Action::Home).unwrap();
    for _ in 0..64 {
        let Mode::Dialog(Dialog::List { items, focus, .. }) = &app.mode else { panic!("no format list") };
        if items[*focus].0 == button && items[*focus].1.contains(desc) {
            return;
        }
        app.handle(Action::Down).unwrap();
    }
    panic!("no format row {button} {desc}");
}

/// The F2 row of the format `name`'s extension makes (`.img`: the SD card image; the
/// extensions `samdsk` and `ql` stand for the SAM `.dsk` and the QL `.img` disk).
pub fn pick_format_ext(app: &mut zxsn::app::App, name: &str) {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_else(|| "trd".into());
    let (button, desc) = match ext.as_str() {
        "dsk" => ("DSK", "+3DOS"),
        "samdsk" => ("DSK", "SAM"),
        "ql" => ("IMG", "QL disk"),
        "img" => ("IMG", "SD card"),
        e => {
            let all = ["TRD", "SCL", "TAP", "TZX", "MDR", "D80", "D40", "MBD", "MBH", "MGT", "SAD", "MDV", "WIN", "OPD", "KDI"];
            (all.into_iter().find(|b| b.eq_ignore_ascii_case(e)).unwrap_or("TRD"), "")
        }
    };
    pick_format(app, button, desc);
}
