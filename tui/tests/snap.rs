//! Memory snapshots (`.sna` here): a read-only image of rows (registers, screen,
//! RAM pages), F3 on the registers, copies to the PC, refused writes.

use std::fs;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::panel::PanelSource;
use zxsn::viewer::{ViewMode, Viewer};
use zxsn_core::image::Image;

mod common;

/// A 48K SNA: banks 5, 2, 0 filled with 5, 2, 0 (the second byte of each #AA),
/// the stack at #5FFD holds PC #8000.
fn sna() -> Vec<u8> {
    let mut b = vec![0u8; 27];
    b[23..25].copy_from_slice(&0x5FFDu16.to_le_bytes());
    b[25] = 1;
    b[26] = 1;
    let mut ram = Vec::new();
    for f in [5u8, 2, 0] {
        let mut v = vec![f; 16384];
        v[1] = 0xAA;
        ram.extend(v);
    }
    ram[0x5FFD - 0x4000..0x5FFF - 0x4000].copy_from_slice(&0x8000u16.to_le_bytes());
    b.extend(ram);
    b
}

fn go_to(app: &mut App, name: &str) {
    let i = app.active().items.iter().position(|it| it.name.trim_end() == name).unwrap_or_else(|| panic!("{name} not in panel"));
    app.active_mut().move_to(i);
}

fn render(app: &App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn viewer(app: &App) -> &Viewer {
    match &app.mode {
        Mode::Viewer(v) => v,
        _ => panic!("viewer is not open"),
    }
}

#[test]
fn rows_registers_and_copy_to_the_pc() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.sna"), sna()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.sna");
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Snap(_), .. }));
    let names: Vec<String> = app.active().items.iter().skip(1).map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["registers", "screen", "page 5 (#4000)", "page 2 (#8000)", "page 0 (#C000)"]);
    let s = render(&app, 200, 25);
    for want in ["Address", "screen", "#4000", "6,912", "page 0 (#C000)", "[read-only]"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    // F3 on the registers: text.
    go_to(&mut app, "registers");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    assert!(render(&app, 100, 40).contains("PC  #8000"));
    app.handle(Action::Cancel).unwrap();
    // F3 on the screen: its bytes.
    go_to(&mut app, "screen");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).data().len(), 6912);
    app.handle(Action::Cancel).unwrap();
    // To the PC.
    go_to(&mut app, "screen");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    let scr = fs::read(pc.path().join("screen.scr")).unwrap();
    assert_eq!(scr.len(), 6912);
    assert_eq!((scr[0], scr[1]), (5, 0xAA));
    go_to(&mut app, "page 2 (#8000)");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(pc.path().join("page2_8000.bin")).unwrap().len(), 16384);
    go_to(&mut app, "registers");
    app.handle(Action::Copy).unwrap();
    assert!(String::from_utf8(fs::read(pc.path().join("registers.txt")).unwrap()).unwrap().contains("SP  #5FFD"));
}

#[test]
fn delete_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("game.sna");
    fs::write(&path, sna()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.sna");
    app.handle(Action::Enter).unwrap();
    go_to(&mut app, "screen");
    app.handle(Action::Delete).unwrap();
    let r = match app.mode {
        Mode::Dialog(_) => app.handle(Action::Enter),
        _ => Ok(()),
    };
    assert_eq!(r.unwrap_err(), "Image is read-only");
    assert_eq!(fs::read(&path).unwrap(), sna());
}
