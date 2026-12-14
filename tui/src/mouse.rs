//! Mouse input in grid cells. The window feeds it from egui; [`MouseTranslator`]
//! turns crossterm mouse events into the same actions (a terminal cell is a grid cell).

use std::time::{Duration, Instant};

use crossterm::event::{MouseButton, MouseEventKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Click,
    DoubleClick,
    RightClick,
    /// Wheel notches: above 0 up, below 0 down.
    Wheel(i8),
}

/// A mouse action at cell (`col`, `row`) of the last drawn screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    pub col: u16,
    pub row: u16,
}

/// What a crossterm mouse event means for the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Click(u16, u16),
    DoubleClick(u16, u16),
    RightClick(u16, u16),
    /// Notches (above 0 up) at (col, row).
    Wheel(i8, u16, u16),
    /// Files dragged from cell `from` and dropped on cell `to` (`App::drag`).
    Drag { from: (u16, u16), to: (u16, u16) },
}

impl MouseAction {
    /// The `App::mouse` event, or `None` for a drag (which goes to `App::drag`).
    pub fn event(self) -> Option<MouseEvent> {
        let (kind, col, row) = match self {
            MouseAction::Click(c, r) => (MouseKind::Click, c, r),
            MouseAction::DoubleClick(c, r) => (MouseKind::DoubleClick, c, r),
            MouseAction::RightClick(c, r) => (MouseKind::RightClick, c, r),
            MouseAction::Wheel(n, c, r) => (MouseKind::Wheel(n), c, r),
            MouseAction::Drag { .. } => return None,
        };
        Some(MouseEvent { kind, col, row })
    }
}

/// Longest gap between two presses that make a double click.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Turns crossterm mouse events into [`MouseAction`]s: double click detection
/// (same cell, within [`DOUBLE_CLICK`]) and drag vs click.
#[derive(Debug, Default)]
pub struct MouseTranslator {
    /// Cell and time of the last left press that was a plain click.
    last_click: Option<((u16, u16), Instant)>,
    /// Cell where the left button went down and is still held.
    press: Option<(u16, u16)>,
}

impl MouseTranslator {
    pub fn feed(&mut self, ev: crossterm::event::MouseEvent, now: Instant) -> Option<MouseAction> {
        let cell = (ev.column, ev.row);
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.press = Some(cell);
                let double = matches!(self.last_click, Some((c, t)) if c == cell && now.saturating_duration_since(t) <= DOUBLE_CLICK);
                if double {
                    self.last_click = None;
                    Some(MouseAction::DoubleClick(cell.0, cell.1))
                } else {
                    self.last_click = Some((cell, now));
                    Some(MouseAction::Click(cell.0, cell.1))
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let from = self.press.take()?;
                if from == cell {
                    return None;
                }
                // The press began a drag: it is not the first half of a double click.
                self.last_click = None;
                Some(MouseAction::Drag { from, to: cell })
            }
            MouseEventKind::Down(MouseButton::Right) => Some(MouseAction::RightClick(cell.0, cell.1)),
            MouseEventKind::ScrollUp => Some(MouseAction::Wheel(1, cell.0, cell.1)),
            MouseEventKind::ScrollDown => Some(MouseAction::Wheel(-1, cell.0, cell.1)),
            _ => None,
        }
    }
}
