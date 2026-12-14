//! ZX Spectrum Navigator in a window: the `App` of the `zxsn` library,
//! drawn into a cell grid that egui paints.

// No console window in the release build.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[allow(dead_code)] // the encoders are for the build scripts and the example
#[path = "../../assets/icon.rs"]
mod icon;
mod grid;
mod keys;
mod metrics;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, FontId, PointerButton, Pos2};
use ratatui::Terminal;
use zxsn::app::{Action, App, Mods};
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::progress::Job;

use grid::GridBackend;
use keys::{Input, Zoom};
use metrics::{Metrics, ZOOM_DEFAULT};

/// Start size of the window in cells at 100 %.
const START_GRID: (u16, u16) = (100, 32);
/// Repaint period when idle (the app ticks once a frame).
const TICK: Duration = Duration::from_millis(100);
/// How long (s) files dropped with no pointer position wait for one before
/// they go to the active panel.
const DROP_WAIT: f64 = 0.3;
/// Repaint period while an operation runs in the background (its window).
const BUSY_TICK: Duration = Duration::from_millis(50);

/// The pointer in this frame (what `App` takes of it).
struct Pointer {
    clicked: bool,
    double: bool,
    right: bool,
    /// The primary button went down.
    pressed: bool,
    /// The primary button went up.
    released: bool,
    /// A drag (not a click) of the primary button is going on or just ended.
    dragging: bool,
    press: Option<Pos2>,
    latest: Option<Pos2>,
    dropped: Vec<PathBuf>,
    /// Input time of this frame (s).
    time: f64,
}

struct Window {
    app: App,
    term: Terminal<GridBackend>,
    keys: KeyResolver,
    zoom: u16,
    metrics: Metrics,
    /// Where cell (0, 0) was painted; with `metrics` it maps the pointer to cells.
    origin: egui::Pos2,
    /// Ctrl+wheel distance not yet turned into zoom steps.
    wheel: f32,
    /// Wheel distance (no Ctrl) not yet turned into scroll steps.
    scroll: f32,
    /// The cell where the current drag of the primary button started.
    drag_from: Option<(u16, u16)>,
    /// Files dropped while egui had no pointer position (on Windows the
    /// cursor is not reported during an OLE drag) and when that was.
    pending_drop: Option<(Vec<PathBuf>, f64)>,
    closing: bool,
    /// A long operation (copy, delete, a new image) running on its worker thread; `app`
    /// is a stand-in until it is back.
    job: Option<Job>,
    /// The saved size and place were given to the window: checked against the monitor
    /// in the first frame that knows it.
    check_place: bool,
}

impl Window {
    /// `metrics`: the cell at 100 % until the first frame measures it (the
    /// fonts of `ctx` appear only then).
    fn new(ctx: &egui::Context, app: App, metrics: Metrics) -> Window {
        // Ctrl+`+`/`-`/`0` and Ctrl+wheel are the grid's zoom, not egui's.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // Pixel-aligned cell rectangles must meet without anti-aliased seams.
        ctx.tessellation_options_mut(|t| t.feathering = false);
        Window {
            app,
            term: Terminal::new(GridBackend::new(1, 1)).expect("the grid backend does not fail"),
            keys: KeyResolver::new(),
            zoom: ZOOM_DEFAULT,
            metrics,
            origin: egui::Pos2::ZERO,
            wheel: 0.0,
            scroll: 0.0,
            drag_from: None,
            pending_drop: None,
            closing: false,
            job: None,
            check_place: false,
        }
    }

    /// Runs `f` on the app as a [`Job`] (it is back at once when quick).
    fn start(&mut self, f: impl FnOnce(&mut App) + Send + 'static) {
        self.job = Job::start(&mut self.app, f);
    }

    /// The cell of the last drawn grid under `p`.
    fn cell(&self, p: Option<Pos2>) -> Option<(u16, u16)> {
        self.metrics.cell_at(self.origin, p?)
    }

    /// Keys, wheel and zoom of this frame's events.
    fn input(&mut self, ctx: &egui::Context) {
        let (events, mods, hover) = ctx.input(|i| (i.events.clone(), i.modifiers, i.pointer.latest_pos()));
        for ev in &events {
            if let Some(z) = keys::zoom_key(ev) {
                self.zoom = match z {
                    Zoom::In => metrics::zoom_by(self.zoom, 1),
                    Zoom::Out => metrics::zoom_by(self.zoom, -1),
                    Zoom::Reset => ZOOM_DEFAULT,
                };
                continue;
            }
            match ev {
                Event::MouseWheel { unit, delta, modifiers } if modifiers.ctrl => {
                    // Ctrl+wheel zooms; it is never passed to the app as scrolling.
                    let steps = keys::wheel_steps(&mut self.wheel, *unit, delta.y);
                    self.zoom = metrics::zoom_by(self.zoom, steps);
                }
                Event::MouseWheel { unit, delta, .. } => {
                    let steps = keys::wheel_steps(&mut self.scroll, *unit, delta.y);
                    if let (Some((col, row)), true) = (self.cell(hover), steps != 0) {
                        let n = steps.clamp(-127, 127) as i8;
                        self.mouse(MouseEvent { kind: MouseKind::Wheel(n), col, row });
                    }
                }
                // A text event may hold several characters (input methods).
                Event::Text(s) if s.chars().nth(1).is_some() => {
                    for c in s.chars() {
                        self.key(&Event::Text(c.to_string()), mods);
                    }
                }
                ev => match keys::to_input(ev, mods, keys::MAC) {
                    Some(Input::Key(k)) => self.key_event(k),
                    // As the close button: an operation running stops first.
                    Some(Input::Quit) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    None => {}
                },
            }
        }
    }

    fn key(&mut self, ev: &Event, mods: egui::Modifiers) {
        if let Some(k) = keys::to_key_events(ev, mods) {
            self.key_event(k);
        }
    }

    fn key_event(&mut self, k: crossterm::event::KeyEvent) {
        let now = Instant::now();
        // While an operation runs only its window takes keys (Esc at once, as in a dialog).
        if let Some(job) = &mut self.job {
            if let Some(a) = self.keys.feed(k, job.cfg(), Ctx::Modal, now) {
                job.key(a);
            }
            return;
        }
        if let Some(a) = self.keys.feed(k, &self.app.cfg, Ctx::of(&self.app), now) {
            // The error window takes the keys while it is open (as in FAR).
            if self.app.error_key(a) {
                return;
            }
            // A failure opens the error window (`App::last_error`).
            if self.app.may_be_long(a) {
                self.start(move |app| {
                    let _ = app.handle(a);
                });
            } else {
                let _ = self.app.handle(a);
            }
        }
    }

    /// A mouse action drops a pending Esc prefix; failures go to the status line.
    fn mouse(&mut self, ev: MouseEvent) {
        self.keys.reset();
        if let Some(job) = &mut self.job {
            job.mouse(ev, self.term.backend().buffer().area);
            return;
        }
        if self.app.mouse_may_be_long(ev) {
            self.start(move |app| {
                let _ = app.mouse(ev);
            });
        } else {
            let _ = self.app.mouse(ev);
        }
    }

    /// Clicks, drags and files dropped from outside in this frame.
    fn pointer(&mut self, ctx: &egui::Context) {
        let p = ctx.input(|i| {
            let s = &i.pointer;
            Pointer {
                clicked: s.primary_clicked(),
                double: s.button_double_clicked(PointerButton::Primary),
                right: s.secondary_clicked(),
                pressed: s.primary_pressed(),
                released: s.primary_released(),
                dragging: s.is_decidedly_dragging() && (s.primary_down() || s.primary_released()),
                press: s.press_origin(),
                latest: s.latest_pos(),
                dropped: i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect(),
                time: i.time,
            }
        });
        // A new press starts afresh: a drag whose release was lost (capture
        // lost mid-drag) is forgotten.
        if p.pressed {
            self.drag_from = None;
        }
        // No drag starts while an operation runs (its release would be lost).
        if p.dragging && self.drag_from.is_none() && self.job.is_none() {
            self.keys.reset();
            // Pressed outside the grid: a cell no panel has, so the drop is ignored.
            self.drag_from = Some(self.cell(p.press).unwrap_or((u16::MAX, u16::MAX)));
        }
        if p.released {
            // Only the release that ends a drag drops; a click's release does not.
            if let (Some(from), true) = (self.drag_from.take(), p.dragging) {
                if let (Some(to), None) = (self.cell(p.latest), &self.job) {
                    self.start(move |app| {
                        let _ = app.drag(from, to);
                    });
                }
            }
        }
        // The second release of a double click is also a click: the first
        // release has moved the cursor already, so only Enter is left.
        let kind = if p.double {
            Some(MouseKind::DoubleClick)
        } else if p.clicked {
            Some(MouseKind::Click)
        } else if p.right {
            Some(MouseKind::RightClick)
        } else {
            None
        };
        if let (Some(kind), Some((col, row))) = (kind, self.cell(p.latest)) {
            self.mouse(MouseEvent { kind, col, row });
        }
        // Dropped files go into the panel under the pointer. Without a
        // position they wait for the first one inside the window, and after
        // `DROP_WAIT` go to the active panel.
        if !p.dropped.is_empty() {
            let mut paths = p.dropped;
            if let Some((older, _)) = self.pending_drop.take() {
                paths.splice(0..0, older);
            }
            self.pending_drop = Some((paths, p.time));
        }
        let ready = match (&self.pending_drop, p.latest) {
            // Files dropped while an operation runs wait for it.
            _ if self.job.is_some() => None,
            (Some(_), Some(pos)) => Some(self.cell(Some(pos))),
            (Some((_, since)), None) if p.time - since >= DROP_WAIT => Some(None),
            _ => None,
        };
        if let Some(at) = ready {
            if let Some((paths, _)) = self.pending_drop.take() {
                self.keys.reset();
                self.start(move |app| {
                    let _ = app.drop_files(paths, at);
                });
            }
        }
    }
}

impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }

    /// The window closes (any way): the setup is saved (Auto save setup).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.app.exit_save();
    }
}

impl Window {
    /// The window's size, place and zoom into the setup the app saves: the size
    /// and place of the last frame that was neither minimized nor maximized.
    fn keep_window_setup(&mut self, ctx: &egui::Context) {
        let (inner, outer, min, max, full) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.outer_rect, v.minimized, v.maximized, v.fullscreen)
        });
        let w = &mut self.app.cfg.setup.window;
        w.zoom = Some(self.zoom);
        if min == Some(true) || full == Some(true) {
            return;
        }
        if max.is_some() {
            w.maximized = max;
        }
        if max == Some(true) {
            return;
        }
        if let Some(r) = inner.filter(|r| r.width() >= 100.0 && r.height() >= 100.0) {
            (w.width, w.height) = (Some(r.width().round() as u32), Some(r.height().round() as u32));
        }
        if let Some(r) = outer.filter(|r| r.min.x.abs() < 100_000.0 && r.min.y.abs() < 100_000.0) {
            (w.x, w.y) = (Some(r.min.x.round() as i32), Some(r.min.y.round() as i32));
        }
    }

    /// The saved size and place on this monitor: a window larger than the monitor is
    /// made smaller, one off it is put in its middle (once, when the monitor is known).
    fn check_place(&mut self, ctx: &egui::Context) {
        let (inner, outer, mon, max) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.outer_rect, v.monitor_size, v.maximized)
        });
        let (Some(inner), Some(outer), Some(mon)) = (inner, outer, mon) else { return };
        self.check_place = false;
        if max == Some(true) {
            return;
        }
        let (size, pos) = fit_on_monitor(outer, inner.size(), mon);
        if let Some(s) = size {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(s));
        }
        if let Some(p) = pos {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(p));
        }
    }

    /// One frame: input, layout, drawing.
    fn frame(&mut self, ctx: &egui::Context) {
        if self.closing {
            return;
        }
        // The key bar shows the layer of the modifier held now; a click on it runs that layer's key.
        let m = ctx.input(|i| i.modifiers);
        self.app.set_modifiers(Mods::from_flags(m.shift, m.alt, m.ctrl));
        self.input(ctx);
        self.pointer(ctx);
        // Closing the window while an operation runs: it stops at its next safe point
        // (nothing half written is left), then the window closes. Checked after this
        // frame's keys and clicks, which may have started the operation.
        if self.job.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if let Some(job) = &mut self.job {
                job.close();
            }
        }
        if let Some(job) = &mut self.job {
            if job.finish(&mut self.app, Duration::ZERO) {
                self.job = None;
                self.keys.reset();
            }
        }
        if self.check_place {
            self.check_place(ctx);
        }
        if self.job.is_none() {
            self.keep_window_setup(ctx);
        }
        if self.app.quit {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Measured every frame: the zoom or the monitor's pixel density may have changed.
        self.metrics = Metrics::measure(ctx, self.zoom);
        let screen = ctx.screen_rect();
        let (cols, rows) = self.metrics.grid(screen.size());
        // A minimized window has no size: the grid and the app keep the last one.
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true)) || cols == 0 || rows == 0;
        let area = self.term.backend().buffer().area;
        if !minimized && (cols, rows) != (area.width, area.height) {
            self.term.backend_mut().resize(cols, rows);
            if self.job.is_none() {
                let _ = self.app.handle(Action::Resize(cols, rows));
            }
        }
        // The grid backend has no I/O to fail.
        if let Some(job) = &self.job {
            // The panels as they were when the operation started, its window over them.
            let _ = self.term.draw(|f| {
                let a = f.area();
                job.draw(f.buffer_mut(), a, Instant::now());
            });
        } else {
            self.app.tick(Instant::now());
            let _ = self.term.draw(|f| self.app.draw(f));
        }

        let font = FontId::monospace(metrics::font_size(self.zoom));
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(screen, 0.0, grid::RESET_BG);
        self.origin = screen.min;
        let backend = self.term.backend();
        grid::paint(&painter, self.origin, &self.metrics, &font, backend.buffer(), backend.cursor());
        if self.job.is_some() {
            ctx.request_repaint_after(BUSY_TICK);
            return;
        }
        ctx.request_repaint_after(TICK);
    }
}

/// A program started from Finder or a desktop menu runs in `/`; with no folders
/// given it then opens the home folder instead.
fn start_dir(cwd: PathBuf, args: &[String]) -> PathBuf {
    if cfg!(unix) && args.is_empty() && cwd == std::path::Path::new("/") {
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            return PathBuf::from(home);
        }
    }
    cwd
}

/// Panels from the command line: `sn [left [right]]`; a missing left is
/// the current folder, a missing right is the left one.
fn panel_dirs(cwd: &std::path::Path, args: &[String]) -> (PathBuf, PathBuf) {
    let left = args.first().map_or_else(|| cwd.to_path_buf(), |a| cwd.join(a));
    let right = args.get(1).map_or_else(|| left.clone(), |a| cwd.join(a));
    (left, right)
}

/// The folders of the panels: those of the command line; without any, the
/// saved ones (Save setup) that still exist, else `cwd`.
fn start_dirs(cwd: &std::path::Path, args: &[String], setup: &zxsn::config::Setup) -> (PathBuf, PathBuf) {
    if args.is_empty() {
        setup.start_dirs(cwd)
    } else {
        panel_dirs(cwd, args)
    }
}

/// The window as saved: its zoom, inner size (else `START_GRID` cells at that
/// zoom), place and whether it was maximized.
fn start_window(b: egui::ViewportBuilder, w: &zxsn::config::WindowSetup, m: Metrics) -> (egui::ViewportBuilder, u16) {
    let zoom = w.zoom.map_or(ZOOM_DEFAULT, |z| z.clamp(metrics::ZOOM_MIN, metrics::ZOOM_MAX));
    let k = f32::from(zoom) / f32::from(ZOOM_DEFAULT);
    let size = match (w.width, w.height) {
        (Some(x), Some(y)) => [x as f32, y as f32],
        _ => [f32::from(START_GRID.0) * m.cell_w * k, f32::from(START_GRID.1) * m.cell_h * k],
    };
    let mut b = b.with_inner_size(size);
    if let (Some(x), Some(y)) = (w.x, w.y) {
        b = b.with_position([x as f32, y as f32]);
    }
    if w.maximized == Some(true) {
        b = b.with_maximized(true);
    }
    (b, zoom)
}

/// Points a window may stick out past the monitor's edge and still count as on
/// it (Windows counts its invisible borders in the window's place).
const EDGE_SLACK: f32 = 16.0;

/// What a window at `outer` with an inner size `inner` needs to be shown on a
/// monitor of size `mon` (points): a smaller inner size when it is larger than
/// the monitor, a place in the monitor's middle when its top left corner is not
/// on it. The monitor is taken as the one at (0, 0): the size is all egui tells
/// of it, so a place on another monitor is not kept.
fn fit_on_monitor(outer: egui::Rect, inner: egui::Vec2, mon: egui::Vec2) -> (Option<egui::Vec2>, Option<Pos2>) {
    let deco = (outer.size() - inner).max(egui::Vec2::ZERO);
    let room = (mon - deco).max(egui::vec2(100.0, 100.0));
    let size = (inner.x > room.x || inner.y > room.y).then(|| inner.min(room));
    let whole = size.unwrap_or(inner) + deco;
    let p = outer.min;
    let corner_on = p.x >= -EDGE_SLACK && p.y >= -EDGE_SLACK && p.x + 100.0 <= mon.x && p.y + 30.0 <= mon.y;
    let fits = p.x + whole.x <= mon.x + EDGE_SLACK && p.y + whole.y <= mon.y + EDGE_SLACK;
    let pos = (!corner_on || (size.is_some() && !fits))
        .then(|| egui::pos2(((mon.x - whole.x) / 2.0).max(0.0), ((mon.y - whole.y) / 2.0).max(0.0)));
    (size, pos)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = start_dir(std::env::current_dir()?, &args);
    let loc = zxsn::cfgloc::locate();
    let (cfg, warning) = loc.as_ref().map_or_else(|| (zxsn::config::Config::default(), None), zxsn::config::Config::load);
    // An exit save that failed last time is told now.
    let unsaved = loc.as_ref().and_then(zxsn::cfgfile::take_failure).map(|e| format!("Setup was not saved on exit: {e}"));
    let (left, right) = start_dirs(&cwd, &args, &cfg.setup);
    // The window has no console to print to: a bad folder is reported in the
    // status line and the panels show the current folder.
    let (mut app, open_error) = match App::new(left, right) {
        Ok(app) => (app, None),
        Err(e) => (App::new(cwd.clone(), cwd)?, Some(e)),
    };
    let window = cfg.setup.window;
    app.cfg = cfg;
    app.prefetch_drives();
    app.config = loc;
    app.apply_setup();
    app.last_error = open_error.or(warning).or(unsaved);

    // The start size needs the cell size before the window exists.
    let probe = egui::Context::default();
    let _ = probe.run(egui::RawInput::default(), |_| {});
    let m = Metrics::measure(&probe, ZOOM_DEFAULT);
    let builder = egui::ViewportBuilder::default().with_title("Spectrum Navigator").with_icon(window_icon());
    let (viewport, zoom) = start_window(builder, &window, m);

    let options = eframe::NativeOptions { viewport, event_loop_builder: mac_event_loop(), ..Default::default() };
    eframe::run_native(
        "Spectrum Navigator",
        options,
        Box::new(move |cc| {
            let mut w = Window::new(&cc.egui_ctx, app, m);
            w.zoom = zoom;
            w.check_place = window.width.is_some() || window.x.is_some();
            Ok(Box::new(w))
        }),
    )?;
    Ok(())
}

/// The window icon (title bar, taskbar): the same picture as the exe resource.
#[cfg(not(target_os = "macos"))]
fn window_icon() -> egui::IconData {
    egui::IconData { rgba: icon::app_icon(128), width: 128, height: 128 }
}

/// On macOS no window icon: eframe would put any icon it is given into the Dock
/// for as long as the program runs, over the app's own `sn.icns`. An empty one
/// (`IconData::default()`) tells it to leave the Dock alone (and not to show
/// egui's own icon either).
#[cfg(target_os = "macos")]
fn window_icon() -> egui::IconData {
    egui::IconData::default()
}

/// On macOS: no default app menu. Its Quit item (Cmd+Q) would end the program
/// at once, past the safe stop of a running operation; without it Cmd+Q comes
/// to the window as a key (`keys::to_input`) and closes it as its close button
/// does. Hide (Cmd+H) and the other items of that menu go with it.
#[cfg(target_os = "macos")]
fn mac_event_loop() -> Option<eframe::EventLoopBuilderHook> {
    use winit::platform::macos::EventLoopBuilderExtMacOS;
    Some(Box::new(|b| {
        b.with_default_menu(false);
    }))
}

#[cfg(not(target_os = "macos"))]
fn mac_event_loop() -> Option<eframe::EventLoopBuilderHook> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn window_icon_is_128_rgba() {
        let i = window_icon();
        assert_eq!((i.width, i.height, i.rgba.len()), (128, 128, 128 * 128 * 4));
        assert!(icon::ICON_16.len() == 16 && icon::ICON_16.iter().all(|r| r.len() == 16));
    }

    // An empty icon is what keeps eframe off the Dock icon (see `window_icon`).
    #[cfg(target_os = "macos")]
    #[test]
    fn window_icon_on_macos_is_empty() {
        assert!(window_icon() == egui::IconData::default());
        assert!(icon::ICON_16.len() == 16 && icon::ICON_16.iter().all(|r| r.len() == 16));
    }

    // Regenerate with `cargo run -p zxsn-gui --example icon`.
    #[test]
    fn committed_icon_files_are_up_to_date() {
        assert!(include_bytes!("../../assets/sn.ico")[..] == icon::ico()[..], "assets/sn.ico is stale");
        assert!(include_bytes!("../../assets/sn.png")[..] == icon::png_rgba(&icon::app_icon(256), 256)[..], "assets/sn.png is stale");
    }

    #[test]
    fn panel_dirs_from_args() {
        let cwd = PathBuf::from("/w");
        assert_eq!(panel_dirs(&cwd, &[]), (cwd.clone(), cwd.clone()));
        assert_eq!(panel_dirs(&cwd, &["a".into()]), (cwd.join("a"), cwd.join("a")));
        assert_eq!(panel_dirs(&cwd, &["a".into(), "b".into()]), (cwd.join("a"), cwd.join("b")));
    }

    /// Without folders on the command line the saved ones (that exist) open.
    #[test]
    fn saved_folders_unless_given() {
        let d = Dir::new("saved");
        let mut s = zxsn::config::Setup::default();
        s.left.dir = Some(d.0.clone());
        s.right.dir = Some(d.0.join("gone"));
        let cwd = PathBuf::from("/w");
        assert_eq!(start_dirs(&cwd, &[], &s), (d.0.clone(), cwd.clone()));
        assert_eq!(start_dirs(&cwd, &["a".into()], &s), (cwd.join("a"), cwd.join("a")));
    }

    #[test]
    fn saved_window_size_place_and_zoom() {
        let m = Metrics { cell_w: 10.0, cell_h: 20.0 };
        let w = zxsn::config::WindowSetup { width: Some(900), height: Some(600), x: Some(-8), y: Some(30), zoom: Some(1000), maximized: Some(true) };
        let (b, zoom) = start_window(egui::ViewportBuilder::default(), &w, m);
        assert_eq!((b.inner_size, b.position, b.maximized, zoom), (Some(vec2(900.0, 600.0)), Some(pos2(-8.0, 30.0)), Some(true), metrics::ZOOM_MAX));
        let w = zxsn::config::WindowSetup { zoom: Some(200), ..Default::default() };
        let (b, zoom) = start_window(egui::ViewportBuilder::default(), &w, m);
        let size = vec2(f32::from(START_GRID.0) * 20.0, f32::from(START_GRID.1) * 40.0);
        assert_eq!((b.inner_size, b.position, b.maximized, zoom), (Some(size), None, None, 200));
    }

    #[test]
    fn saved_place_is_checked_against_the_monitor() {
        let mon = vec2(1920.0, 1080.0);
        let rect = |x: f32, y: f32, w: f32, h: f32| egui::Rect::from_min_size(pos2(x, y), vec2(w, h));
        // On the monitor (Windows' invisible border a little off the edge): kept.
        assert_eq!(fit_on_monitor(rect(-7.0, 0.0, 1016.0, 739.0), vec2(1000.0, 700.0), mon), (None, None));
        // On a monitor that is gone: into the middle of this one.
        assert_eq!(fit_on_monitor(rect(2500.0, 100.0, 1016.0, 739.0), vec2(1000.0, 700.0), mon), (None, Some(pos2(452.0, 170.5))));
        assert!(fit_on_monitor(rect(-3000.0, -50.0, 816.0, 639.0), vec2(800.0, 600.0), mon).1.is_some());
        // Larger than the monitor: smaller, and moved where it fits.
        let (size, pos) = fit_on_monitor(rect(100.0, 100.0, 3016.0, 2039.0), vec2(3000.0, 2000.0), mon);
        assert_eq!((size, pos), (Some(vec2(1904.0, 1041.0)), Some(pos2(0.0, 0.0))));
    }

    /// The zoom goes into the setup the app saves; Save setup writes it.
    #[test]
    fn window_setup_follows_the_zoom() {
        let (l, r, out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let plus = Event::Key { key: egui::Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL };
        h.step(vec![plus], vec![]);
        h.step(vec![], vec![]);
        assert_eq!(h.w.app.cfg.setup.window.zoom, Some(110));
        h.w.app.config = Some(zxsn::cfgloc::ConfigLoc::at(out.0.join("sn.toml")));
        h.w.app.handle(Action::SaveSetup).unwrap();
        let (cfg, msg) = zxsn::config::Config::load_from(&out.0.join("sn.toml"));
        assert_eq!((msg, cfg.setup.window.zoom), (None, Some(110)));
    }

    use eframe::egui::{pos2, vec2, DroppedFile, Modifiers, MouseWheelUnit, RawInput};
    use std::fs;
    use std::path::Path;
    use zxsn::app::Mode;

    /// A folder removed when dropped (no temp-file crate in this one).
    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Dir {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("zxsn-gui-{tag}-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    /// The window driven frame by frame without a real one.
    struct Harness {
        ctx: egui::Context,
        w: Window,
        t: f64,
        size: egui::Vec2,
    }

    impl Harness {
        fn new(left: &Path, right: &Path) -> Harness {
            let ctx = egui::Context::default();
            let _ = ctx.run(RawInput::default(), |_| {});
            let m = Metrics::measure(&ctx, ZOOM_DEFAULT);
            let app = App::new(left.to_path_buf(), right.to_path_buf()).unwrap();
            let mut h = Harness { w: Window::new(&ctx, app, m), ctx, t: 0.0, size: vec2(1000.0, 700.0) };
            h.step(vec![], vec![]);
            h.step(vec![], vec![]);
            h
        }

        fn step(&mut self, events: Vec<Event>, dropped_files: Vec<DroppedFile>) {
            self.t += 0.05;
            let input = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.t),
                events,
                dropped_files,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            let _ = ctx.run(input, |c| self.w.frame(c));
        }

        /// The middle of the cell where `name` is drawn in the left or right half.
        fn at(&self, name: &str, left: bool) -> Pos2 {
            let b = self.w.term.backend().buffer();
            let half = b.area.width / 2;
            for y in 0..b.area.height {
                let row: String = (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect();
                let chars: Vec<char> = row.chars().collect();
                let n: Vec<char> = name.chars().collect();
                for x in 0..chars.len().saturating_sub(n.len()) {
                    if chars[x..x + n.len()] == n[..] && ((x as u16) < half) == left {
                        let m = &self.w.metrics;
                        return pos2((x as f32 + 0.5) * m.cell_w, (f32::from(y) + 0.5) * m.cell_h);
                    }
                }
            }
            panic!("{name} not drawn");
        }

        fn button(&mut self, p: Pos2, button: PointerButton, pressed: bool) {
            let ev = Event::PointerButton { pos: p, button, pressed, modifiers: Modifiers::NONE };
            self.step(vec![Event::PointerMoved(p), ev], vec![]);
        }

        fn click(&mut self, p: Pos2, button: PointerButton) {
            self.button(p, button, true);
            self.button(p, button, false);
        }
    }

    fn fixture() -> (Dir, Dir, Dir) {
        let (l, r, out) = (Dir::new("l"), Dir::new("r"), Dir::new("out"));
        fs::write(l.0.join("a.txt"), "a").unwrap();
        fs::write(l.0.join("b.txt"), "b").unwrap();
        fs::create_dir(l.0.join("sub")).unwrap();
        fs::write(out.0.join("drop.txt"), "d").unwrap();
        let mut scr = vec![0xAAu8; 6144];
        scr.extend(std::iter::repeat_n(0b1000_0111u8, 768));
        fs::write(l.0.join("pic.scr"), scr).unwrap();
        (l, r, out)
    }

    fn cursor_name(app: &App) -> String {
        app.left.items[app.left.cursor].name.trim_end().to_string()
    }

    #[test]
    fn clicks_wheel_and_double_click() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        h.click(h.at("b.txt", true), PointerButton::Primary);
        assert_eq!(cursor_name(&h.w.app), "b.txt");
        h.click(h.at("a.txt", true), PointerButton::Secondary);
        assert_eq!(cursor_name(&h.w.app), "b.txt", "right click keeps the cursor");
        let a = h.w.app.left.items.iter().position(|i| i.name.trim_end() == "a.txt").unwrap();
        assert!(h.w.app.left.marked.contains(&a));
        // Wheel over the right panel focuses it.
        let over_right = pos2(h.size.x * 0.75, h.size.y / 2.0);
        let wheel = Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, -1.0), modifiers: Modifiers::NONE };
        h.step(vec![Event::PointerMoved(over_right), wheel], vec![]);
        assert_eq!(h.w.app.focus, zxsn::app::Side::Right);
        // Double click on `sub` enters it (after a pause: egui counts a third
        // quick click as a triple click).
        h.t += 1.0;
        let p = h.at("sub", true);
        h.click(p, PointerButton::Primary);
        h.click(p, PointerButton::Primary);
        assert_eq!(h.w.app.left.pc_dir(), l.0.join("sub"));
        // Clicks outside the window's grid do nothing and do not panic.
        h.click(pos2(-5.0, 3.0), PointerButton::Primary);
        h.click(pos2(5000.0, 5000.0), PointerButton::Primary);
    }

    #[test]
    fn drag_between_panels_and_drop_from_outside() {
        let (l, r, out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let from = h.at("a.txt", true);
        let to = pos2(h.size.x * 0.75, h.size.y / 3.0);
        h.button(from, PointerButton::Primary, true);
        for k in 1..=5 {
            let p = from + (to - from) * (k as f32 / 5.0);
            h.step(vec![Event::PointerMoved(p)], vec![]);
        }
        h.button(to, PointerButton::Primary, false);
        assert_eq!(names(&r.0), ["a.txt"]);
        assert_eq!(cursor_name(&h.w.app), "..", "the drag does not move the cursor");
        // Files from the file manager: into the panel under the pointer.
        let file = DroppedFile { path: Some(out.0.join("drop.txt")), ..Default::default() };
        h.step(vec![Event::PointerMoved(to)], vec![file]);
        assert_eq!(names(&r.0), ["a.txt", "drop.txt"]);
        assert!(matches!(h.w.app.mode, Mode::Normal));
    }

    #[test]
    fn screen_file_as_text_and_minimized_window() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        h.click(h.at("pic.scr", true), PointerButton::Primary);
        let f3 = Event::Key { key: egui::Key::F3, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        h.step(vec![f3], vec![]);
        h.step(vec![], vec![]);
        // A 6912-byte SCR is data like any other: text (CP866 #AA is `к`).
        assert!(matches!(&h.w.app.mode, Mode::Viewer(v) if v.mode == zxsn::viewer::ViewMode::Text));
        assert!(grid_text(&h.w).contains("кккк"));
        // Window too small for 80x25, then minimized: no panic; the grid keeps its last size.
        h.size = vec2(300.0, 200.0);
        h.step(vec![], vec![]);
        let small = h.w.term.backend().buffer().area;
        h.size = vec2(0.0, 0.0);
        h.step(vec![], vec![]);
        assert_eq!(h.w.term.backend().buffer().area, small);
        h.size = vec2(1000.0, 700.0);
        h.step(vec![], vec![]);
        let esc = Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        h.step(vec![esc], vec![]);
        assert!(matches!(h.w.app.mode, Mode::Normal));
    }

    #[test]
    fn quick_view_of_a_screen_file_is_text() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        h.click(h.at("pic.scr", true), PointerButton::Primary);
        let ctrl_q = Event::Key { key: egui::Key::Q, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::CTRL };
        h.step(vec![ctrl_q], vec![]);
        h.step(vec![], vec![]);
        assert!(grid_text(&h.w).contains("кккк"), "the quick view shows the bytes as text");
    }

    /// Windows drops files with no pointer position (it left the window for
    /// egui): they wait for the first position inside the window.
    #[test]
    fn drop_without_pointer_waits_for_its_position() {
        let (l, r, out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let file = DroppedFile { path: Some(out.0.join("drop.txt")), ..Default::default() };
        h.step(vec![Event::PointerGone], vec![file]);
        assert_eq!(names(&r.0), Vec::<String>::new(), "no position yet: nothing copied");
        assert!(!names(&l.0).contains(&"drop.txt".to_string()));
        let over_right = pos2(h.size.x * 0.75, h.size.y / 3.0);
        h.step(vec![Event::PointerMoved(over_right)], vec![]);
        assert_eq!(names(&r.0), ["drop.txt"]);
        assert!(!names(&l.0).contains(&"drop.txt".to_string()));
    }

    #[test]
    fn drop_without_pointer_falls_back_to_the_active_panel() {
        let (l, r, out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let file = DroppedFile { path: Some(out.0.join("drop.txt")), ..Default::default() };
        h.step(vec![Event::PointerGone], vec![file]);
        assert!(!names(&l.0).contains(&"drop.txt".to_string()));
        // 0.05 s a frame: past the wait after 7 frames.
        for _ in 0..7 {
            h.step(vec![], vec![]);
        }
        assert!(names(&l.0).contains(&"drop.txt".to_string()), "copied into the active (left) panel");
        assert_eq!(names(&r.0), Vec::<String>::new());
        // A later position does not copy it again.
        h.step(vec![Event::PointerMoved(pos2(h.size.x * 0.75, h.size.y / 3.0))], vec![]);
        assert_eq!(names(&r.0), Vec::<String>::new());
    }

    #[test]
    fn drop_with_known_pointer_is_immediate() {
        let (l, r, out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let over_right = pos2(h.size.x * 0.75, h.size.y / 3.0);
        h.step(vec![Event::PointerMoved(over_right)], vec![]);
        let file = DroppedFile { path: Some(out.0.join("drop.txt")), ..Default::default() };
        h.step(vec![], vec![file]);
        assert_eq!(names(&r.0), ["drop.txt"]);
    }

    fn key_event(key: egui::Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    fn grid_text(w: &Window) -> String {
        let b = w.term.backend().buffer();
        (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect()
    }

    /// An operation that runs on: the window draws its progress over the panels, Esc
    /// asks, Enter (Yes) stops it, and the app comes back.
    #[test]
    fn long_operation_shows_its_window_and_esc_cancels() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        h.w.job = Job::start_after(&mut h.w.app, Duration::ZERO, |app| {
            let pg = app.progress.clone();
            app.progress_start("Copy", "here", "there", 3, 0);
            pg.file("a.txt", 0);
            while !pg.cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
            app.last_error = Some(pg.cancel_message());
        });
        assert!(h.w.job.is_some());
        std::thread::sleep(zxsn::progress::SHOW_AFTER);
        h.step(vec![], vec![]);
        let s = grid_text(&h.w);
        assert!(s.contains("Files 1 of 3") && s.contains("a.txt"), "{s}");
        assert!(s.contains("b.txt"), "the panels stay behind the window: {s}");
        // Keys other than Esc do nothing; Esc asks.
        h.step(vec![key_event(egui::Key::F5)], vec![]);
        h.step(vec![key_event(egui::Key::Escape)], vec![]);
        assert!(grid_text(&h.w).contains("Cancel the operation?"));
        h.step(vec![key_event(egui::Key::Enter)], vec![]);
        for _ in 0..100 {
            if h.w.job.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            h.step(vec![], vec![]);
        }
        assert!(h.w.job.is_none());
        assert_eq!(h.w.app.last_error.as_deref(), Some("Cancelled: copied 0 of 3"));
        assert_eq!(h.w.app.left.pc_dir(), l.0);
        assert!(!grid_text(&h.w).contains("Cancel the operation?"));
    }

    /// No drag starts while an operation runs (its drop would be lost).
    #[test]
    fn no_drag_while_an_operation_runs() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let from = h.at("a.txt", true);
        let go = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let g = go.clone();
        h.w.job = Job::start_after(&mut h.w.app, Duration::ZERO, move |_| {
            while !g.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        assert!(h.w.job.is_some());
        let to = pos2(h.size.x * 0.75, h.size.y / 3.0);
        h.button(from, PointerButton::Primary, true);
        for k in 1..=5 {
            h.step(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 5.0))], vec![]);
        }
        assert!(h.w.drag_from.is_none());
        go.store(true, std::sync::atomic::Ordering::SeqCst);
        for _ in 0..100 {
            if h.w.job.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            h.step(vec![], vec![]);
        }
        h.button(to, PointerButton::Primary, false);
        assert_eq!(names(&r.0), Vec::<String>::new(), "nothing dropped");
    }

    /// Closing the window during an operation stops it first, then closes.
    #[test]
    fn closing_during_an_operation_waits_for_it() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        h.w.job = Job::start_after(&mut h.w.app, Duration::ZERO, |app| {
            let pg = app.progress.clone();
            app.progress_start("Delete", "here", "", 1, 0);
            while !pg.cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        let close = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, h.size)),
            viewports: std::iter::once((egui::ViewportId::ROOT, egui::ViewportInfo { events: vec![egui::ViewportEvent::Close], ..Default::default() })).collect(),
            ..Default::default()
        };
        let ctx = h.ctx.clone();
        let _ = ctx.run(close, |c| h.w.frame(c));
        for _ in 0..100 {
            if h.w.closing {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            h.step(vec![], vec![]);
        }
        assert!(h.w.closing && h.w.app.quit);
    }

    /// A drag whose release was lost (capture lost) must not turn the next
    /// click into a copy.
    #[test]
    fn lost_drag_release_does_not_copy_on_next_click() {
        let (l, r, _out) = fixture();
        let mut h = Harness::new(&l.0, &r.0);
        let from = h.at("a.txt", true);
        let to = pos2(h.size.x * 0.75, h.size.y / 3.0);
        h.button(from, PointerButton::Primary, true);
        for k in 1..=5 {
            let p = from + (to - from) * (k as f32 / 5.0);
            h.step(vec![Event::PointerMoved(p)], vec![]);
        }
        assert!(h.w.drag_from.is_some(), "the drag has started");
        // No release: the pointer leaves, later a separate click.
        h.step(vec![Event::PointerGone], vec![]);
        h.t += 1.0;
        h.click(to, PointerButton::Primary);
        assert_eq!(names(&r.0), Vec::<String>::new(), "a click copies nothing");
    }

    /// Ctrl+1..Ctrl+4 change the active panel: after Tab, after a click on the right
    /// panel, and back on the left.
    #[test]
    fn ctrl_digits_change_the_active_panel() {
        use zxsn::app::Side;
        use zxsn::panel::PanelMode;
        let (l, r, _out) = fixture();
        fs::write(r.0.join("r.txt"), "r").unwrap();
        let mut h = Harness::new(&l.0, &r.0);
        let ctrl = |key| Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::CTRL };
        h.step(vec![key_event(egui::Key::Tab)], vec![]);
        assert_eq!(h.w.app.focus, Side::Right);
        h.step(vec![ctrl(egui::Key::Num1)], vec![]);
        assert_eq!((h.w.app.left.mode, h.w.app.right.mode), (PanelMode::Full, PanelMode::Brief));
        h.click(h.at("a.txt", true), PointerButton::Primary);
        assert_eq!(h.w.app.focus, Side::Left);
        h.step(vec![ctrl(egui::Key::Num4)], vec![]);
        assert_eq!((h.w.app.left.mode, h.w.app.right.mode), (PanelMode::Wide, PanelMode::Brief));
        h.t += 1.0;
        h.click(h.at("r.txt", false), PointerButton::Primary);
        assert_eq!(h.w.app.focus, Side::Right);
        h.step(vec![ctrl(egui::Key::Num2)], vec![]);
        assert_eq!((h.w.app.left.mode, h.w.app.right.mode), (PanelMode::Wide, PanelMode::Medium));
        h.step(vec![ctrl(egui::Key::Num3)], vec![]);
        assert_eq!(h.w.app.right.mode, PanelMode::Full);
    }
}

#[cfg(test)]
mod version_tests {
    /// The help and the About window name the version of this program (gui/Cargo.toml),
    /// as it is published: 2.0.0 as 2.0.
    #[test]
    fn help_names_the_program_version() {
        let v = env!("CARGO_PKG_VERSION");
        let short = v.strip_suffix(".0").filter(|s| s.matches('.').count() == 1).unwrap_or(v);
        assert_eq!(zxsn::help::version(), short);
        assert!(zxsn::help::about_lines()[0].ends_with(short));
    }
}
