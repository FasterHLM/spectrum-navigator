//! ZX81 `.p` and ZX80 `.o` programs: Enter opens the rows, F3 on `program`
//! lists the BASIC, F3 on a PC file lists it too, copies to the PC.

use std::fs;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode};
use zxsn::panel::PanelSource;
use zxsn::viewer::{ViewMode, Viewer};
use zxsn_core::image::Image;

mod common;

/// A ZX81 `.p`: `10 PRINT "A"`, `20 GOTO 10`, a display with `HI`, one variable.
fn p81() -> Vec<u8> {
    let line10 = [0x00, 0x0A, 0x05, 0x00, 0xF5, 0x0B, 0x26, 0x0B, 0x76];
    let line20 = [0x00, 0x14, 0x0A, 0x00, 0xEC, 0x1D, 0x1C, 0x7E, 0x84, 0x20, 0, 0, 0, 0x76];
    let mut prog = line10.to_vec();
    let l20 = 0x407D + prog.len() as u16;
    prog.extend(line20);
    let d_file = 0x407D + prog.len() as u16;
    let mut display = vec![0x76, 0x2D, 0x2E, 0x76];
    display.extend([0x76; 23]);
    let vars = d_file + display.len() as u16;
    let e_line = vars + 1;
    let mut sys = vec![0u8; 116];
    sys[3..5].copy_from_slice(&d_file.to_le_bytes());
    sys[7..9].copy_from_slice(&vars.to_le_bytes());
    sys[11..13].copy_from_slice(&e_line.to_le_bytes());
    sys[32..34].copy_from_slice(&l20.to_le_bytes());
    [sys, prog, display, vec![0x80]].concat()
}

/// A ZX80 `.o`: `10 PRINT "A"`, `20 GO TO 10`.
fn o80() -> Vec<u8> {
    let prog = [0x00, 0x0A, 0xF4, 0x01, 0x26, 0x01, 0x76, 0x00, 0x14, 0xEC, 0x1D, 0x1C, 0x76];
    let vars = 0x4028 + prog.len() as u16;
    let mut sys = vec![0u8; 40];
    sys[8..10].copy_from_slice(&vars.to_le_bytes());
    sys[10..12].copy_from_slice(&(vars + 1).to_le_bytes());
    [sys, prog.to_vec(), vec![0x80]].concat()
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
fn zx81_rows_and_listing() {
    let d = tempfile::tempdir().unwrap();
    let pc = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.p"), p81()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), pc.path().to_path_buf()).unwrap();
    // F3 on the PC file: the listing.
    go_to(&mut app, "game.p");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    assert!(render(&app, 100, 30).contains("  10 PRINT \"A\""));
    app.handle(Action::Cancel).unwrap();
    // Enter: the rows.
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { img: Image::Prog(_), .. }));
    let names: Vec<String> = app.active().items.iter().skip(1).map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["system variables", "program", "display", "variables"]);
    let s = render(&app, 200, 25);
    for want in ["Address", "#407D", "[read-only]"] {
        assert!(s.contains(want), "{want} in\n{s}");
    }
    // F3 on program: the listing of its lines.
    go_to(&mut app, "program");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let s = render(&app, 100, 30);
    assert!(s.contains("ZX81 Basic") && s.contains("  10 PRINT \"A\"") && s.contains("  20 GOTO 10"), "{s}");
    app.handle(Action::Cancel).unwrap();
    // F3 on the sysvars and the display: text.
    go_to(&mut app, "system variables");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Catalog);
    assert!(render(&app, 100, 50).contains("NXTLIN"));
    app.handle(Action::Cancel).unwrap();
    go_to(&mut app, "display");
    app.handle(Action::View).unwrap();
    assert!(render(&app, 100, 30).contains("HI"));
    app.handle(Action::Cancel).unwrap();
    // To the PC.
    go_to(&mut app, "program");
    app.handle(Action::Copy).unwrap();
    assert_eq!(app.last_error, None);
    assert_eq!(fs::read(pc.path().join("program.bin")).unwrap().len(), 23);
    go_to(&mut app, "display");
    app.handle(Action::Copy).unwrap();
    assert_eq!(fs::read(pc.path().join("display.bin")).unwrap().len(), 27);
}

#[test]
fn zx80_rows_and_listing() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("game.o"), o80()).unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    go_to(&mut app, "game.o");
    app.handle(Action::View).unwrap();
    assert_eq!(viewer(&app).mode, ViewMode::Basic);
    let s = render(&app, 100, 30);
    assert!(s.contains("ZX80 Basic") && s.contains("  20 GO TO 10"), "{s}");
    app.handle(Action::Cancel).unwrap();
    app.handle(Action::Enter).unwrap();
    let names: Vec<String> = app.active().items.iter().skip(1).map(|i| i.name.trim_end().to_string()).collect();
    assert_eq!(names, ["system variables", "program", "variables"]);
    assert!(render(&app, 200, 25).contains("[read-only]"));
    go_to(&mut app, "program");
    app.handle(Action::View).unwrap();
    let s = render(&app, 100, 30);
    assert!(s.contains("ZX80 Basic") && s.contains("  10 PRINT \"A\""), "{s}");
}
