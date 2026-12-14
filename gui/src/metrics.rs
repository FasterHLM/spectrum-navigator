//! Cell size from the Hack font and the zoom; pixels <-> cells.

use eframe::egui::{self, FontId, Pos2, Vec2};

/// Font size in points at 100 %.
pub const BASE_FONT_SIZE: f32 = 16.0;
/// Zoom in percent: default, limits and step.
pub const ZOOM_DEFAULT: u16 = 100;
pub const ZOOM_MIN: u16 = 50;
pub const ZOOM_MAX: u16 = 300;
pub const ZOOM_STEP: u16 = 10;

/// Size of one grid cell in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub cell_w: f32,
    pub cell_h: f32,
}

impl Metrics {
    /// The cell of the monospace font (Hack) at `zoom` percent. `ctx` must have run a frame.
    pub fn measure(ctx: &egui::Context, zoom: u16) -> Metrics {
        // Measured at 100 % and scaled, so the cell is exactly proportional to the zoom.
        let id = FontId::monospace(BASE_FONT_SIZE);
        let (w, h) = ctx.fonts(|f| (f.glyph_width(&id, 'M'), f.row_height(&id)));
        let k = f32::from(zoom) / 100.0;
        Metrics { cell_w: w * k, cell_h: h * k }
    }

    /// Whole cells that fit in `avail` (columns, rows).
    pub fn grid(&self, avail: Vec2) -> (u16, u16) {
        (fit(avail.x, self.cell_w), fit(avail.y, self.cell_h))
    }

    /// The cell (column, row) under `p` for a grid drawn from `origin`; `None`
    /// left of or above the grid. Cells past the right or bottom edge are
    /// returned as they are: the app ignores cells outside its screen.
    pub fn cell_at(&self, origin: Pos2, p: Pos2) -> Option<(u16, u16)> {
        let at = |v: f32, cell: f32| {
            let n = (v / cell).floor();
            (n >= 0.0 && n <= f32::from(u16::MAX)).then_some(n as u16)
        };
        Some((at(p.x - origin.x, self.cell_w)?, at(p.y - origin.y, self.cell_h)?))
    }
}

/// Whole cells of size `cell` in `len`; a length a hair short of a whole
/// number of cells (float error) still counts it.
fn fit(len: f32, cell: f32) -> u16 {
    let n = (len / cell + 1e-4).floor();
    if n.is_nan() || n < 0.0 {
        0
    } else {
        n.min(f32::from(u16::MAX)) as u16
    }
}

/// Font size in points at `zoom` percent.
pub fn font_size(zoom: u16) -> f32 {
    BASE_FONT_SIZE * f32::from(zoom) / 100.0
}

/// `zoom` moved by `steps` steps of `ZOOM_STEP`, kept within `ZOOM_MIN..=ZOOM_MAX`.
pub fn zoom_by(zoom: u16, steps: i32) -> u16 {
    let z = i32::from(zoom) + steps.clamp(-100, 100) * i32::from(ZOOM_STEP);
    z.clamp(i32::from(ZOOM_MIN), i32::from(ZOOM_MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    /// A context that has fonts (they appear after the first frame).
    fn ctx() -> egui::Context {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx
    }

    #[test]
    fn measures_hack() {
        let m = Metrics::measure(&ctx(), 100);
        // Hack: advance 1233/2048 em, line 2384/2048 em.
        assert!((m.cell_w - 16.0 * 1233.0 / 2048.0).abs() < 0.5, "{m:?}");
        assert!(m.cell_h > m.cell_w && m.cell_h < 2.5 * m.cell_w, "{m:?}");
    }

    #[test]
    fn zoom_200_doubles_cells() {
        let c = ctx();
        let a = Metrics::measure(&c, 100);
        let b = Metrics::measure(&c, 200);
        assert!((b.cell_w - 2.0 * a.cell_w).abs() < 1e-4, "{a:?} {b:?}");
        assert!((b.cell_h - 2.0 * a.cell_h).abs() < 1e-4, "{a:?} {b:?}");
    }

    #[test]
    fn grid_size_from_window() {
        let m = Metrics::measure(&ctx(), 100);
        let exact = vec2(80.0 * m.cell_w, 25.0 * m.cell_h);
        assert_eq!(m.grid(exact), (80, 25));
        assert_eq!(m.grid(exact - vec2(1.0, 1.0)), (79, 24));
        assert_eq!(m.grid(vec2(0.0, 0.0)), (0, 0));
        assert_eq!(m.grid(vec2(-5.0, f32::NAN)), (0, 0));
        // Odd cell sizes: products must not fall just below a whole cell.
        let odd = Metrics { cell_w: 9.633_333, cell_h: 18.62 };
        for n in [1u16, 7, 80, 133, 250] {
            let v = vec2(f32::from(n) * odd.cell_w, f32::from(n) * odd.cell_h);
            assert_eq!(odd.grid(v), (n, n));
        }
        let small = Metrics::measure(&ctx(), 300);
        assert_eq!(small.grid(exact), (26, 8));
    }

    #[test]
    fn cell_at_maps_points() {
        let m = Metrics { cell_w: 10.0, cell_h: 20.0 };
        let o = pos2(4.0, 6.0);
        assert_eq!(m.cell_at(o, o), Some((0, 0)));
        assert_eq!(m.cell_at(o, pos2(4.0 + 55.0, 6.0 + 70.0)), Some((5, 3)));
        assert_eq!(m.cell_at(o, pos2(4.0 + 9.99, 6.0 + 19.99)), Some((0, 0)));
        assert_eq!(m.cell_at(o, pos2(3.9, 10.0)), None);
        assert_eq!(m.cell_at(o, pos2(10.0, 5.9)), None);
        assert_eq!(m.cell_at(o, pos2(f32::NAN, 10.0)), None);
        assert_eq!(m.cell_at(o, pos2(1e9, 10.0)), None);
    }

    #[test]
    fn zoom_steps_and_limits() {
        assert_eq!(zoom_by(100, 1), 110);
        assert_eq!(zoom_by(100, -1), 90);
        assert_eq!(zoom_by(290, 3), 300);
        assert_eq!(zoom_by(60, -5), 50);
        assert_eq!(zoom_by(300, 1), 300);
        assert_eq!(zoom_by(50, -1), 50);
        assert_eq!(font_size(200), 2.0 * BASE_FONT_SIZE);
    }
}
