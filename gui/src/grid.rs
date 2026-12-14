//! The ratatui screen in egui: a `Backend` that keeps the drawn cells, and
//! painting of those cells (background rectangles, Hack glyphs, the cursor).

use std::io;

use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect};
use ratatui::backend::{Backend, WindowSize};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Size};
use ratatui::style::{Color, Modifier};

use crate::metrics::Metrics;

/// A ratatui backend whose "screen" is a buffer the window paints.
pub struct GridBackend {
    buf: Buffer,
    cursor: Position,
    cursor_shown: bool,
}

impl GridBackend {
    pub fn new(cols: u16, rows: u16) -> GridBackend {
        GridBackend { buf: Buffer::empty(ratatui::layout::Rect::new(0, 0, cols, rows)), cursor: Position::ORIGIN, cursor_shown: false }
    }

    /// Changes the screen size; the next `Terminal::draw` sees it and redraws all.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.buf.resize(ratatui::layout::Rect::new(0, 0, cols, rows));
        self.buf.reset();
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buf
    }

    /// The input-field cursor, when the last frame showed one inside the screen.
    pub fn cursor(&self) -> Option<(u16, u16)> {
        let a = self.buf.area;
        (self.cursor_shown && self.cursor.x < a.width && self.cursor.y < a.height).then_some((self.cursor.x, self.cursor.y))
    }
}

impl Backend for GridBackend {
    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let area = self.buf.area;
        for (x, y, c) in content {
            if x < area.width && y < area.height {
                self.buf[(x, y)] = c.clone();
            }
        }
        Ok(())
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.cursor_shown = false;
        Ok(())
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.cursor_shown = true;
        Ok(())
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.cursor = position.into();
        Ok(())
    }

    fn clear(&mut self) -> io::Result<()> {
        self.buf.reset();
        Ok(())
    }

    fn size(&self) -> io::Result<Size> {
        Ok(self.buf.area.as_size())
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        Ok(WindowSize { columns_rows: self.buf.area.as_size(), pixels: Size::default() })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The 16 DOS text-mode colours (SN's palette is defined in them).
const DOS: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (0, 0, 170),
    (0, 170, 0),
    (0, 170, 170),
    (170, 0, 0),
    (170, 0, 170),
    (170, 85, 0),
    (170, 170, 170),
    (85, 85, 85),
    (85, 85, 255),
    (85, 255, 85),
    (85, 255, 255),
    (255, 85, 85),
    (255, 85, 255),
    (255, 255, 85),
    (255, 255, 255),
];

/// Background and text colour for `Color::Reset`.
pub const RESET_BG: Color32 = Color32::BLACK;
pub const RESET_FG: Color32 = Color32::from_rgb(170, 170, 170);

/// The egui colour of a ratatui colour; `Reset` is `reset`.
pub fn to_color32(c: Color, reset: Color32) -> Color32 {
    let dos = |i: usize| {
        let (r, g, b) = DOS[i];
        Color32::from_rgb(r, g, b)
    };
    match c {
        Color::Reset => reset,
        Color::Black => dos(0),
        Color::Blue => dos(1),
        Color::Green => dos(2),
        Color::Cyan => dos(3),
        Color::Red => dos(4),
        Color::Magenta => dos(5),
        Color::Yellow => dos(6),
        Color::Gray => dos(7),
        Color::DarkGray => dos(8),
        Color::LightBlue => dos(9),
        Color::LightGreen => dos(10),
        Color::LightCyan => dos(11),
        Color::LightRed => dos(12),
        Color::LightMagenta => dos(13),
        Color::LightYellow => dos(14),
        Color::White => dos(15),
        Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        Color::Indexed(i) => match i {
            0..=15 => dos(usize::from(i)),
            16..=231 => {
                let i = i - 16;
                let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
                Color32::from_rgb(level(i / 36), level(i / 6 % 6), level(i % 6))
            }
            _ => {
                let v = 8 + 10 * (i - 232);
                Color32::from_rgb(v, v, v)
            }
        },
    }
}

/// Background and text colour of a cell, with `REVERSED` applied.
fn cell_colors(c: &Cell) -> (Color32, Color32) {
    let bg = to_color32(c.bg, RESET_BG);
    let fg = to_color32(c.fg, RESET_FG);
    if c.modifier.contains(Modifier::REVERSED) {
        (fg, bg)
    } else {
        (bg, fg)
    }
}

/// The edge of cell `n` (cell size `cell`) from `origin`, on a whole pixel.
fn edge(origin: f32, n: u16, cell: f32, ppp: f32) -> f32 {
    ((origin + f32::from(n) * cell) * ppp).round() / ppp
}

/// Paints `buf` with its top-left cell at `origin`. `font` is the monospace
/// font at the current zoom; `cursor` is drawn as an underline when given.
pub fn paint(painter: &Painter, origin: Pos2, m: &Metrics, font: &FontId, buf: &Buffer, cursor: Option<(u16, u16)>) {
    let a = buf.area;
    let ppp = painter.ctx().pixels_per_point();
    // Cell edges on whole pixels: neighbouring rectangles meet without seams.
    let snap = |v: f32| (v * ppp).round() / ppp;
    let x_at = |col: u16| edge(origin.x, col, m.cell_w, ppp);
    let y_at = |row: u16| edge(origin.y, row, m.cell_h, ppp);
    for row in 0..a.height {
        let (y0, y1) = (y_at(row), y_at(row + 1));
        // Backgrounds: one rectangle per run of the same colour.
        let mut col = 0;
        while col < a.width {
            let bg = cell_colors(&buf[(col, row)]).0;
            let start = col;
            while col < a.width && cell_colors(&buf[(col, row)]).0 == bg {
                col += 1;
            }
            painter.rect_filled(Rect::from_min_max(egui::pos2(x_at(start), y0), egui::pos2(x_at(col), y1)), 0.0, bg);
        }
        for col in 0..a.width {
            let c = &buf[(col, row)];
            let sym = c.symbol();
            if sym.trim().is_empty() || c.modifier.contains(Modifier::HIDDEN) {
                continue;
            }
            let fg = cell_colors(c).1;
            let p = egui::pos2(x_at(col), y0);
            // A bar's cell filled in part: the grid, and over it the filled part
            // from the left, to the pixel (no gap between the two).
            if let Some(n) = sym.chars().next().and_then(|ch| zxsn::progress::EIGHTHS.iter().position(|&e| e == ch)) {
                painter.text(p, egui::Align2::LEFT_TOP, "░", font.clone(), fg);
                let x1 = snap(x_at(col) + m.cell_w * (n as f32 + 1.0) / 8.0).max(x_at(col) + 1.0 / ppp);
                painter.rect_filled(Rect::from_min_max(egui::pos2(x_at(col), y0), egui::pos2(x1, y1)), 0.0, fg);
                continue;
            }
            painter.text(p, egui::Align2::LEFT_TOP, sym, font.clone(), fg);
            if c.modifier.contains(Modifier::BOLD) {
                // Hack ships regular only: bold is the glyph again, one pixel right.
                painter.text(p + egui::vec2(1.0 / ppp, 0.0), egui::Align2::LEFT_TOP, sym, font.clone(), fg);
            }
        }
    }
    if let Some((col, row)) = cursor {
        // DOS-style underline cursor in the cell's text colour.
        let fg = cell_colors(&buf[(col, row)]).1;
        let y1 = y_at(row + 1);
        let h = snap((m.cell_h / 8.0).max(2.0 / ppp));
        painter.rect_filled(Rect::from_min_max(egui::pos2(x_at(col), y1 - h), egui::pos2(x_at(col + 1), y1)), 0.0, fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;
    use ratatui::Terminal;

    #[test]
    fn colors() {
        assert_eq!(to_color32(Color::Reset, RESET_BG), Color32::BLACK);
        assert_eq!(to_color32(Color::Reset, RESET_FG), Color32::from_rgb(170, 170, 170));
        assert_eq!(to_color32(Color::Blue, RESET_BG), Color32::from_rgb(0, 0, 170));
        assert_eq!(to_color32(Color::LightCyan, RESET_BG), Color32::from_rgb(85, 255, 255));
        assert_eq!(to_color32(Color::Yellow, RESET_BG), Color32::from_rgb(170, 85, 0));
        assert_eq!(to_color32(Color::Rgb(1, 2, 3), RESET_BG), Color32::from_rgb(1, 2, 3));
        assert_eq!(to_color32(Color::Indexed(9), RESET_BG), Color32::from_rgb(85, 85, 255));
        assert_eq!(to_color32(Color::Indexed(16), RESET_BG), Color32::BLACK);
        assert_eq!(to_color32(Color::Indexed(231), RESET_BG), Color32::WHITE);
        assert_eq!(to_color32(Color::Indexed(255), RESET_BG), Color32::from_rgb(238, 238, 238));
        let mut c = Cell::default();
        c.set_style(Style::new().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::REVERSED));
        assert_eq!(cell_colors(&c), (Color32::BLACK, Color32::from_rgb(0, 170, 170)));
    }

    #[test]
    fn backend_keeps_frame_and_cursor() {
        let mut t = Terminal::new(GridBackend::new(10, 3)).unwrap();
        t.draw(|f| {
            f.buffer_mut().set_string(1, 1, "ab", Style::new());
            f.set_cursor_position((2, 1));
        })
        .unwrap();
        assert_eq!(t.backend().buffer()[(1, 1)].symbol(), "a");
        assert_eq!(t.backend().cursor(), Some((2, 1)));
        t.draw(|f| f.buffer_mut().set_string(0, 0, "x", Style::new())).unwrap();
        assert_eq!(t.backend().cursor(), None);
        assert_eq!(t.backend().buffer()[(1, 1)].symbol(), " ");
        t.backend_mut().resize(20, 4);
        t.draw(|f| assert_eq!(f.area().width, 20)).unwrap();
        assert_eq!(t.backend().buffer().area.height, 4);
    }

    /// Every character `zxsn` itself draws: CP866 (ZX names, viewer), the
    /// viewer encodings (CP1251, KOI8-R, ZX), and the
    /// non-ASCII characters in the `tui` sources outside their tests (frames,
    /// half blocks). PC file names may hold any character and are not covered.
    fn drawn_chars() -> Vec<char> {
        use zxsn_core::encoding::{decode_cell, Encoding};
        let mut out: Vec<char> = (0..=255u8).map(zxsn_core::cp866_to_char).collect();
        for enc in [Encoding::Cp1251, Encoding::Koi8r, Encoding::Zx] {
            out.extend((0..=255u8).map(|b| decode_cell(enc, b)));
        }
        let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../tui/src"))];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let src = std::fs::read_to_string(&p).unwrap();
                    let code = src.split("#[cfg(test)]").next().unwrap_or_default();
                    out.extend(code.chars().filter(|c| !c.is_ascii()));
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    #[test]
    fn glyph_coverage() {
        use ab_glyph::Font;
        let defs = egui::FontDefinitions::default();
        let data = &defs.font_data["Hack"];
        assert_eq!(defs.families[&egui::FontFamily::Monospace].first().map(String::as_str), Some("Hack"));
        let hack = ab_glyph::FontRef::try_from_slice_and_index(&data.font, data.index).unwrap();
        let chars = drawn_chars();
        assert!(chars.contains(&'╔') && chars.contains(&'▀') && chars.contains(&'ж'));
        let missing: Vec<String> =
            chars.iter().filter(|&&c| hack.glyph_id(c).0 == 0).map(|c| format!("{c} U+{:04X}", u32::from(*c))).collect();
        assert!(missing.is_empty(), "not in Hack: {missing:?}");
    }
}
