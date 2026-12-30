//! CSW tapes in the panels: the files found in the signal, read only.

use std::fs;

use zxsn::app::{Action, App, Mode, Side};
use zxsn::layout::read_only_mark;
use zxsn_core::image::Image;
use zxsn_core::tap::Tap;
use zxsn_core::ZxFile;

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name.trim_end() == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

/// A CSW 1.01 at 44100 Hz with the ROM's blocks of `tap`.
fn csw_file(tap: &[u8]) -> Vec<u8> {
    let mut out = b"Compressed Square Wave\x1A\x01\x01\x44\xAC\x01\0\0\0\0".to_vec();
    let mut pulse = |t: u32| out.push((t * 441 / 35000) as u8);
    let mut i = 0;
    while i < tap.len() {
        let n = usize::from(u16::from_le_bytes([tap[i], tap[i + 1]]));
        (0..3223).for_each(|_| pulse(2168));
        pulse(667);
        pulse(735);
        for b in &tap[i + 2..i + 2 + n] {
            for k in (0..8).rev() {
                let t = if b >> k & 1 == 1 { 1710 } else { 855 };
                pulse(t);
                pulse(t);
            }
        }
        (0..10).for_each(|_| pulse(20000));
        i += 2 + n;
    }
    out
}

/// The action and Enter in the window it opens.
fn ask(app: &mut App, a: Action) -> Result<(), String> {
    app.handle(a)?;
    match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    }
}

#[test]
fn files_are_copied_out_and_nothing_is_written() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    let mut tap = Tap::default();
    let f = ZxFile { name: b"game      ".to_vec(), typ: b'C', start: 32768, length: 256, sectors: 1, line: None, body: (0..=255).collect() };
    tap.save(&f).unwrap();
    let bytes = csw_file(&tap.to_bytes());
    let path = d.path().join("a.csw");
    fs::write(&path, &bytes).unwrap();
    fs::write(pc.path().join("x.bin"), [1u8; 100]).unwrap();
    let mut to = Tap::default();
    to.save(&ZxFile { name: b"other     ".to_vec(), ..f.clone() }).unwrap();
    fs::write(pc.path().join("to.tap"), to.to_bytes()).unwrap();
    let mut app = App::new(pc.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    app.focus = Side::Right;
    go_to(&mut app, "a.csw");
    app.handle(Action::Enter).unwrap();
    assert_eq!(read_only_mark(&app.right), Some("read-only"));

    // Nothing goes in or away.
    app.focus = Side::Left;
    go_to(&mut app, "x.bin");
    assert_eq!(ask(&mut app, Action::Copy).unwrap_err(), "Image is read-only");
    app.mode = Mode::Normal;
    app.focus = Side::Right;
    go_to(&mut app, "game");
    assert_eq!(app.handle(Action::Move).unwrap_err(), "Image is read-only");
    assert_eq!(ask(&mut app, Action::Delete).unwrap_err(), "Image is read-only");
    app.mode = Mode::Normal;
    assert_eq!(fs::read(&path).unwrap(), bytes);

    // F5 into a TAP: the file as it was saved. (An open error window would take the Enter.)
    app.last_error = None;
    app.focus = Side::Left;
    go_to(&mut app, "to.tap");
    app.handle(Action::Enter).unwrap();
    app.focus = Side::Right;
    ask(&mut app, Action::Copy).unwrap();
    let got = Image::open(&pc.path().join("to.tap")).unwrap();
    assert_eq!(got.to_bytes(), [to.to_bytes(), tap.to_bytes()].concat());
}
