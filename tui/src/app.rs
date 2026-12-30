//! Application state and command dispatch.

use std::cell::Cell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use ratatui::layout::{Position, Rect};
use ratatui::Frame;
use zxsn_core::hobeta;
use zxsn_core::image::{Image, MAX_IMAGE_BYTES};
use zxsn_core::loc::ImageLoc;
use zxsn_core::sd;
use zxsn_core::transfer::Transfer;
use zxsn_core::tap::basic_line;
use zxsn_core::zip::{is_zip_file, ZipArchive};
use zxsn_core::{Encoding, ZxFile};

use crate::cfgfile;
use crate::cfgloc::ConfigLoc;
use crate::colors::{ColorsDlg, Effect};
use crate::config::{Colors, Config, PanelSetup};
use crate::dialog::{Dialog, Outcome};
use crate::drives::{self, DriveCache, DriveMenu, DriveOutcome, Row};
use crate::find::global_find;
use crate::help::{self, HelpState};
use crate::layout;
use crate::mouse::{MouseEvent, MouseKind};
use crate::ops::{self, CopySource, PanelPick};
use crate::keybar;
use crate::menu::{self, Cmd, MenuState};
use crate::panel::{split_dir, Item, ItemKind, Panel, PanelMode, PanelSource, PanelView, SortMode};
use crate::progress::ProgressCtx;
use crate::viewer::{self, BasicInfo, ViewSource, Viewer, MAX_VIEW_BYTES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Logical commands; keys are mapped to them outside the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    PgUp,
    PgDn,
    Home,
    End,
    Enter,
    /// Leave the folder or image (Ctrl+PgUp; Enter on `..`).
    Parent,
    /// Re-read the active panel from disk (`REREAD`).
    Reread,
    Tab,
    Mark,
    /// Ctrl+U: the two panels trade places.
    SwapPanels,
    /// Alt+F12: the folders and images visited, a list to go back to.
    History,
    /// Alt+F11: select in each panel the files the other lacks or has in another size.
    ComparePanels,
    /// `*`: select the unselected files and unselect the selected (folders stay as they are).
    MarkInvert,
    /// Ctrl+A: select all files.
    MarkAll,
    /// Shift+Up: select the row under the cursor and move up.
    MarkUp,
    /// Shift+Down: select the row under the cursor and move down (as Ins).
    MarkDown,
    MarkMask,
    UnmarkMask,
    Sort(SortMode),
    /// Recursive search (`GlobalFind`).
    Find,
    /// Search in the current panel (`LocalFind`).
    LocalFind,
    /// Shift+F7 in the viewer: the next match of the F7 search.
    FindNext,
    /// Shift+Enter: the file under the cursor in the emulator of `[emulator]`.
    RunEmulator,
    View,
    ViewAlt,
    Copy,
    CopyRaw,
    /// Move the selected rows into the other panel's folder (F6); never renames.
    Move,
    /// Rename the row under the cursor in its own folder (F9; marks ignored).
    RenameOnly,
    Compact,
    Delete,
    Label,
    EditParams,
    /// A new image file on a PC panel (F2; SN's F9 on the PC).
    NewImage,
    TrdClean,
    TrdPack,
    ToggleHobeta,
    MkDir,
    /// Leave the program (Ctrl+X, Alt+X); in the viewer and windows: close them.
    Quit,
    /// The menu's Exit: leaves the program from any mode.
    ForceQuit,
    /// The help window (F1).
    Help,
    /// The F10 menu.
    Menu,
    /// Quick view of the file under the cursor in the other panel (Ctrl+Q).
    QuickView,
    /// The info panel in the other panel (Ctrl+L).
    InfoPanel,
    /// The panel layout (Ctrl+1..Ctrl+4).
    PanelMode(PanelMode),
    /// The drive menu of a panel (Alt+F1 left, Alt+F2 right); in the help: back.
    Drives(Side),
    /// Save the setup into `sn.toml` now (Shift+F9, FAR's Save setup).
    SaveSetup,
    /// Options > Colors.
    Colors,
    Resize(u16, u16),
    /// Text input in dialogs.
    Char(char),
    Backspace,
    Cancel,
}

/// The modifier held alone in the window: picks the layer of the key bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mods {
    #[default]
    None,
    Shift,
    Alt,
    Ctrl,
}

impl Mods {
    /// The layer for the held modifiers: one of them alone, else the main layer.
    pub fn from_flags(shift: bool, alt: bool, ctrl: bool) -> Mods {
        match (shift, alt, ctrl) {
            (true, false, false) => Mods::Shift,
            (false, true, false) => Mods::Alt,
            (false, false, true) => Mods::Ctrl,
            _ => Mods::None,
        }
    }

    /// The key-name prefix of the layer (`"shift+"`).
    pub fn prefix(self) -> &'static str {
        match self {
            Mods::None => "",
            Mods::Shift => "shift+",
            Mods::Alt => "alt+",
            Mods::Ctrl => "ctrl+",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    LocalFind,
    GlobalFind,
    Mark,
    Unmark,
    /// Alt+F7 on the zxart.ee panel: a title to search for.
    ZxArtSearch,
}

/// Longest text of an input line (a mask, a search), in characters.
const INPUT_MAX: usize = 255;
/// Places the history (Alt+F12) keeps.
pub const HISTORY_MAX: usize = 20;

/// A place of the history: where a panel was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistEntry {
    /// A PC folder.
    Folder(PathBuf),
    /// A disk or tape image file (its first folder).
    Image(PathBuf),
    /// A folder (empty or `a/b/`) of a zip archive.
    Zip(PathBuf, String),
    /// A folder of an SD card image.
    Sd(PathBuf, String),
}

impl HistEntry {
    /// What panel `p` shows, if it is a place to come back to (not find
    /// results, the zxart.ee catalogue or an image in an archive).
    pub fn of(p: &Panel) -> Option<HistEntry> {
        if p.zx_return.is_some() {
            return None;
        }
        match &p.source {
            PanelSource::Pc { dir } => Some(HistEntry::Folder(dir.clone())),
            PanelSource::Image { loc: ImageLoc::File(f), .. } => Some(HistEntry::Image(f.clone())),
            PanelSource::Zip { zip, dir } => Some(HistEntry::Zip(zip.clone(), dir.clone())),
            PanelSource::Sd { img, dir, .. } => Some(HistEntry::Sd(img.clone(), dir.clone())),
            _ => None,
        }
    }

    /// The row of the history window: the place and what it is.
    pub fn row(&self) -> (String, String) {
        match self {
            HistEntry::Folder(d) => (d.display().to_string(), "folder".to_string()),
            HistEntry::Image(f) => (f.display().to_string(), "image".to_string()),
            HistEntry::Zip(z, d) => (z.display().to_string(), format!("zip /{d}")),
            HistEntry::Sd(i, d) => (i.display().to_string(), format!("SD image /{d}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub kind: InputKind,
    pub text: String,
    /// The text cursor: a character index (at the end at first).
    pub pos: usize,
    /// A box under the line (`Inside images` of the file search): its state.
    pub check: Option<bool>,
    /// The focus is on the box, not the line.
    pub on_check: bool,
}

/// The file search window (Alt+F7): the line and the box under it.
fn find_rect(area: Rect) -> Rect {
    Rect::new(area.x + area.width / 2 - 12, area.y + area.height / 2 - 3, 24, 6)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Input(Input),
    /// A modal question or input window (file operations).
    Dialog(Dialog),
    /// A file viewer (F3); it takes all actions until closed.
    Viewer(Viewer),
    /// The help window: the topic, its scroll, the focused link, the way back.
    Help(HelpState),
    /// The F10 menu bar with the list of one title open.
    Menu(MenuState),
    /// The drive menu of a panel (Alt+F1 / Alt+F2).
    Drives(DriveMenu),
    /// Options > Colors.
    Colors(ColorsDlg),
}

pub type AppResult = Result<(), String>;

pub struct App {
    pub left: Panel,
    pub right: Panel,
    pub focus: Side,
    pub mode: Mode,
    pub cfg: Config,
    pub quit: bool,
    /// Folders and images the panels showed this session, the latest first (Alt+F12).
    pub history: Vec<HistEntry>,
    hist_last: [Option<HistEntry>; 2],
    /// Message of the last failed command: an error shows in the error window until it is
    /// closed ([`App::error_window`]); a note ([`crate::errbox::is_note`]) in the status
    /// line until the next action.
    pub last_error: Option<String>,
    plus_mask: String,
    minus_mask: String,
    find_mask: String,
    /// The viewer's encoding (F8), kept for the next F3 until the program ends;
    /// UTF-8 text still opens as UTF-8 (`encoding::auto`).
    view_enc: Encoding,
    /// Size of the last drawn screen; mouse cells refer to it.
    last_area: Cell<Rect>,
    /// The modifier held in the window (the key bar layer); `None` when none is held.
    mods: Mods,
    /// What the inactive panel shows (quick view, info, or its own files).
    other_view: PanelView,
    /// What the quick view or info panel shows now, read for one item.
    quick: Option<QuickCache>,
    /// Items read for the quick view and info panel so far.
    quick_reads: usize,
    /// Bumped by every command that may change what is on disk or in the
    /// panels (anything but cursor moves): the quick view reads again.
    quick_gen: u64,
    /// A click has just closed the menu or a dialog: the window sends the
    /// second release of a double click as a DoubleClick, which must not
    /// open the row now under the pointer. Any other mouse event clears it.
    swallow_double: bool,
    /// Tab went into the quick view or info panel: the movement keys scroll it.
    /// Read through [`App::view_focused`] (no view, no focus there).
    view_focus: bool,
    /// Where a long operation reports its progress and learns of a cancel; a frontend
    /// running it as a [`crate::progress::Job`] shows it.
    pub progress: ProgressCtx,
    /// The system's drives for the drive menu, read in the background.
    drives: DriveCache,
    /// Where Save setup and the colours are written (`None`: nowhere; the
    /// frontend sets it to [`crate::cfgloc::locate`]).
    pub config: Option<ConfigLoc>,
    /// The setup was saved on exit already.
    exit_saved: bool,
    /// The zxart.ee catalogue as read so far (both panels share it), and its file cache.
    pub zxart: crate::zxart::ZxArt,
}

/// The item a quick view or info panel was made for: the view, the active
/// panel and what it shows, the row, its name, size and time.
#[derive(Debug, Clone, PartialEq, Eq)]
struct QuickKey {
    view: PanelView,
    side: Side,
    source: String,
    index: usize,
    name: String,
    size: u64,
    stamp: Option<SystemTime>,
    /// A zip row's DOS date and time.
    zip_stamp: Option<(u16, u16)>,
    /// The text view's encoding (F8 in the viewer changes it).
    enc: Encoding,
    /// [`App::quick_gen`] when read: a command since may have changed the
    /// content under an unchanged row (Ctrl+R, F4, F8 with `..` current).
    gen: u64,
}

/// One item read for the quick view or info panel: the frame title and the
/// viewer that draws it (the info lines are a catalog page).
struct QuickCache {
    key: QuickKey,
    title: String,
    viewer: Viewer,
    /// Width the info boxes were drawn for: the next tick redraws them for a
    /// panel of another width (a resize).
    width: usize,
}

impl App {
    pub fn new(left: PathBuf, right: PathBuf) -> Result<App, String> {
        Ok(App {
            left: Panel::pc(left)?,
            right: Panel::pc(right)?,
            focus: Side::Left,
            mode: Mode::Normal,
            cfg: Config::default(),
            quit: false,
            history: Vec::new(),
            hist_last: [None, None],
            last_error: None,
            plus_mask: "*.*".into(),
            minus_mask: "*.*".into(),
            find_mask: "*.*".into(),
            view_enc: Encoding::default(),
            last_area: Cell::new(Rect::default()),
            mods: Mods::None,
            other_view: PanelView::Files,
            quick: None,
            quick_reads: 0,
            quick_gen: 0,
            swallow_double: false,
            view_focus: false,
            progress: ProgressCtx::new(),
            drives: DriveCache::default(),
            config: None,
            exit_saved: false,
            zxart: crate::zxart::ZxArt::new(),
        })
    }

    /// Stands in for the app while a [`crate::progress::Job`] has it on its worker
    /// thread (never drawn nor given input): empty panels, no disk access.
    pub(crate) fn placeholder() -> App {
        App {
            left: Panel::placeholder(),
            right: Panel::placeholder(),
            focus: Side::Left,
            mode: Mode::Normal,
            cfg: Config::default(),
            quit: false,
            history: Vec::new(),
            hist_last: [None, None],
            last_error: None,
            plus_mask: String::new(),
            minus_mask: String::new(),
            find_mask: String::new(),
            view_enc: Encoding::default(),
            last_area: Cell::new(Rect::default()),
            mods: Mods::None,
            other_view: PanelView::Files,
            quick: None,
            quick_reads: 0,
            quick_gen: 0,
            swallow_double: false,
            view_focus: false,
            progress: ProgressCtx::new(),
            drives: DriveCache::default(),
            config: None,
            exit_saved: false,
            zxart: crate::zxart::ZxArt::new(),
        }
    }

    /// True if action `a` in the current mode may start a long operation (copy, move,
    /// delete, a new image): the frontends run it as a [`crate::progress::Job`]. F5 in
    /// the panels, any key in a dialog (its answer runs the operation), Enter or a hot
    /// letter in the menu.
    pub fn may_be_long(&self, a: Action) -> bool {
        match &self.mode {
            Mode::Dialog(_) => true,
            Mode::Menu(_) => matches!(a, Action::Enter | Action::Char(_)),
            // The zxart.ee panel asks the site: opening, going up, viewing, re-reading.
            Mode::Normal if crate::zxart::busy(self) => {
                use Action::*;
                matches!(a, Copy | CopyRaw | Enter | Parent | Reread | View | ViewAlt)
            }
            Mode::Normal => matches!(a, Action::Copy | Action::CopyRaw),
            // The drive menu's zxart.ee, a search there.
            Mode::Drives(_) => matches!(a, Action::Enter | Action::Char(_)),
            // The file search (Alt+F7, the `Find` window) and a search of zxart.ee.
            Mode::Input(i) => matches!(i.kind, InputKind::ZxArtSearch | InputKind::GlobalFind) && a == Action::Enter,
            _ => false,
        }
    }

    /// [`App::may_be_long`] for mouse event `ev`: a click in a dialog or the menu, or on
    /// the key bar.
    pub fn mouse_may_be_long(&self, ev: MouseEvent) -> bool {
        if !matches!(ev.kind, MouseKind::Click | MouseKind::DoubleClick) || self.error_window().is_some() {
            return false;
        }
        match &self.mode {
            Mode::Dialog(_) | Mode::Menu(_) | Mode::Drives(_) => true,
            // A double click opens a row of the zxart.ee panel.
            Mode::Normal
                if ev.kind == MouseKind::DoubleClick
                    && [&self.left, &self.right]
                        .iter()
                        .any(|p| matches!(p.source, PanelSource::ZxArt { .. }) || p.zx_return.is_some()) =>
            {
                true
            }
            Mode::Normal => layout::split(self.last_area.get()).is_some_and(|s| s.status.contains(Position::new(ev.col, ev.row))),
            _ => false,
        }
    }

    /// A long operation starts (see [`ProgressCtx::start`]); a frontend showing it keeps
    /// a picture of the screen as it is now, to draw the window over.
    pub fn progress_start(&self, title: &str, from: &str, to: &str, files: usize, bytes: u64) {
        if self.progress.is_live() {
            if let Some(b) = self.snapshot() {
                self.progress.set_backdrop(b);
            }
        }
        self.progress.start(title, from, to, files, bytes);
    }

    /// The screen as [`App::draw`] would draw it now, at the size of the last frame
    /// (`None` before the first one).
    pub(crate) fn snapshot(&self) -> Option<ratatui::buffer::Buffer> {
        let area = self.last_area.get();
        if area.is_empty() {
            return None;
        }
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(area.width, area.height)).ok()?;
        t.draw(|f| self.draw(f)).ok()?;
        Some(t.backend().buffer().clone())
    }

    /// True while the focus is in the quick view or info panel (Tab).
    pub fn view_focused(&self) -> bool {
        self.view_focus && self.other_view != PanelView::Files
    }

    /// True while a quick view or info page is held in memory.
    pub fn has_quick_view(&self) -> bool {
        self.quick.is_some()
    }

    /// What panel `side` shows: the active panel always its files.
    pub fn view_of(&self, side: Side) -> PanelView {
        if side == self.focus {
            PanelView::Files
        } else {
            self.other_view
        }
    }

    /// Panel `side` shows `view` of the other panel, which gets the focus
    /// (the F10 menu's Left/Right items). `Files` only turns a view off.
    pub fn set_view(&mut self, side: Side, view: PanelView) {
        // The focus is on a file panel after a menu item.
        self.view_focus = false;
        if view == PanelView::Files {
            if side != self.focus {
                self.other_view = PanelView::Files;
            }
            return;
        }
        self.focus = other(side);
        self.other_view = view;
    }

    /// Items read for the quick view and info panel so far (each is read once
    /// when the cursor stops on it, not on every frame).
    pub fn quick_reads(&self) -> usize {
        self.quick_reads
    }

    /// Ctrl+Q / Ctrl+L: `view` in the inactive panel; the same key again turns it off
    /// (and a focus in it goes back to the files); the other key keeps the focus.
    fn toggle_view(&mut self, view: PanelView) {
        self.other_view = if self.other_view == view { PanelView::Files } else { view };
        if self.other_view == PanelView::Files {
            self.view_focus = false;
        }
    }

    /// A movement key in the focused quick view or info panel: scrolls it as
    /// the viewer does (the page is the panel's body, set by the last draw).
    fn scroll_view(&mut self, a: Action) {
        // The page of the item under the cursor now (read here if no frame read it yet).
        self.refresh_view();
        if let Some(q) = &mut self.quick {
            q.viewer.key(a);
        }
    }

    /// F8 with the focus in the quick view: the next encoding of the shown text or
    /// hex view; it becomes the kept one (F3 and the other files use it).
    fn view_next_encoding(&mut self) {
        self.refresh_view();
        let Some(q) = self.quick.as_mut().filter(|q| !q.viewer.data().is_empty()) else { return };
        let before = q.viewer.encoding();
        q.viewer.key(Action::Delete);
        let enc = q.viewer.encoding();
        if enc != before {
            self.view_enc = enc;
            // The key follows, so that the page is not read again (scroll and mode stay).
            q.key.enc = enc;
            q.title = q.viewer.title();
        }
    }

    /// The modifier held now (the window calls this every frame); the key bar shows its layer.
    pub fn set_modifiers(&mut self, m: Mods) {
        self.mods = m;
    }

    pub fn modifiers(&self) -> Mods {
        self.mods
    }

    pub fn active(&self) -> &Panel {
        match self.focus {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub fn active_mut(&mut self) -> &mut Panel {
        match self.focus {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    /// The error the error window shows now: `last_error` unless it is a note.
    pub fn error_window(&self) -> Option<&str> {
        self.last_error.as_deref().filter(|e| !crate::errbox::is_note(e))
    }

    /// The note the status line shows now (see [`App::error_window`]).
    pub fn status_note(&self) -> Option<&str> {
        self.last_error.as_deref().filter(|e| crate::errbox::is_note(e))
    }

    /// A key while the error window is open (as in FAR): true if it is taken here.
    /// Enter, Esc and Space close it; quitting and a resize go on to [`App::handle`];
    /// any other key does nothing and the window stays. The frontends ask this
    /// before running a key.
    pub fn error_key(&mut self, a: Action) -> bool {
        if self.error_window().is_none() {
            return false;
        }
        match a {
            Action::Enter | Action::Cancel | Action::Char(' ') => {
                self.last_error = None;
                true
            }
            Action::Quit | Action::ForceQuit | Action::Resize(..) => false,
            _ => true,
        }
    }

    /// Runs `a`; a failure is returned and also kept in `last_error` (the error window or
    /// the status line). Enter, Esc and Space only close an open error window; another
    /// action closes it and runs (keys go through [`App::error_key`] first).
    pub fn handle(&mut self, a: Action) -> AppResult {
        let r = self.handle_action(a);
        self.note_history();
        r
    }

    fn handle_action(&mut self, a: Action) -> AppResult {
        if self.error_window().is_some() && matches!(a, Action::Enter | Action::Cancel | Action::Char(' ')) {
            self.last_error = None;
            return Ok(());
        }
        if !matches!(a, Action::Resize(..)) {
            self.last_error = None;
        }
        // Cursor moves, typing, the view toggles, Tab and Esc leave the content as it is
        // (Tab into the quick view and back keeps its page and scroll);
        // any other command may change it under the same row.
        use Action::*;
        let moves = matches!(
            a,
            Up | Down
                | Left
                | Right
                | PgUp
                | PgDn
                | Home
                | End
                | Char(_)
                | Backspace
                | Resize(..)
                | QuickView
                | InfoPanel
                | Tab
                | Cancel
        );
        // F8 and F4 in the focused view only change how it is shown (encoding, mode).
        let shows = self.view_focused() && (a == Delete || a == EditParams);
        if !moves && !shows {
            self.quick_gen += 1;
        }
        let was_quit = self.quit;
        let r = self.dispatch(a);
        if let Err(e) = &r {
            self.last_error = Some(e.clone());
        }
        // The program ends: the setup is saved (Auto save setup).
        if self.quit && !was_quit {
            self.exit_save();
        }
        r
    }

    /// The setup as it is now into `cfg.setup`: each panel's PC folder (the one
    /// holding the image, zip or SD image it shows), layout and sort, the active
    /// panel, what the other one shows, the viewer's encoding. The window part
    /// is the frontend's (it keeps `cfg.setup.window` up to date).
    pub fn capture_setup(&mut self) {
        let panel = |p: &Panel| PanelSetup { dir: Some(p.pc_dir()), mode: Some(p.mode), sort: Some(p.folder_sort()), reverse: Some(p.folder_reverse()) };
        self.cfg.setup.left = panel(&self.left);
        self.cfg.setup.right = panel(&self.right);
        self.cfg.setup.active = Some(self.focus);
        self.cfg.setup.view = Some(self.other_view);
        self.cfg.setup.encoding = Some(self.view_enc);
    }

    /// The saved setup of `cfg.setup` put into effect (at the start; the folders
    /// are the frontend's: it opens the panels in them).
    pub fn apply_setup(&mut self) {
        let s = self.cfg.setup.clone();
        for (side, p) in [(Side::Left, &s.left), (Side::Right, &s.right)] {
            if let Some(m) = p.mode {
                self.panel_mut(side).set_mode(m);
            }
            if let Some(m) = p.sort {
                self.panel_mut(side).set_sort(m);
                if p.reverse == Some(true) {
                    self.panel_mut(side).sort_by(m);
                }
            }
        }
        if let Some(a) = s.active {
            self.focus = a;
        }
        if let Some(v) = s.view {
            self.other_view = v;
        }
        if let Some(e) = s.encoding {
            self.view_enc = e;
        }
    }

    /// Shift+F9: the setup into `sn.toml` now; a failure (a read-only file, a
    /// file that had errors when read) is the message.
    pub fn save_setup(&mut self) -> AppResult {
        self.capture_setup();
        let edits = self.cfg.setup_edits();
        self.save_edits(&edits).map_err(|e| format!("Cannot save setup: {e}"))
    }

    /// `edits` into the settings file; never over a file that could not be read.
    pub(crate) fn save_edits(&self, edits: &[cfgfile::Edit]) -> Result<(), String> {
        let Some(loc) = &self.config else { return Err("sn.toml has no place".into()) };
        if self.cfg.load_failed {
            return Err("sn.toml has errors; not saved".into());
        }
        cfgfile::save(loc, edits).map(|_| ())
    }

    /// The program ends (once; the frontend calls it too when its window closes):
    /// with Auto save setup the setup is saved, without it only `autosave = false`.
    /// Nothing is said now; a failure waits for the next start
    /// ([`cfgfile::take_failure`]). A file that had errors is left alone.
    pub fn exit_save(&mut self) {
        if std::mem::replace(&mut self.exit_saved, true) || self.cfg.load_failed {
            return;
        }
        let Some(loc) = self.config.clone() else { return };
        let edits = if self.cfg.autosave {
            self.capture_setup();
            self.cfg.setup_edits()
        } else {
            self.cfg.autosave_edit()
        };
        if let Err(e) = cfgfile::save(&loc, &edits) {
            cfgfile::note_failure(&loc, &e);
        }
    }

    /// The colours changed (Options > Colors): `[colors]` of `sn.toml` at once.
    fn save_colors(&mut self) -> AppResult {
        if self.config.is_none() {
            return Ok(());
        }
        let edits = self.cfg.color_edits();
        self.save_edits(&edits).map_err(|e| format!("Cannot save colors: {e}"))
    }

    /// What the Colors dialog asked for.
    fn colors_effect(&mut self, e: Effect) -> AppResult {
        match e {
            Effect::Stay => Ok(()),
            Effect::Close => {
                self.mode = Mode::Normal;
                Ok(())
            }
            Effect::Apply(el, p) => {
                self.cfg.colors.set(el, p);
                self.save_colors()
            }
            Effect::Scheme(s) => {
                self.cfg.colors = Colors::of(s);
                self.save_colors()
            }
        }
    }

    /// Reads the item under the cursor for the quick view or info panel when
    /// it changed since the last frame (not while the viewer is open).
    pub fn tick(&mut self, _now: Instant) {
        // The drive list read in the background: an open drive menu shows it.
        if let Some(list) = self.drives.poll() {
            if let Mode::Drives(m) = &self.mode {
                let cur = self.panel(m.side).pc_dir();
                self.mode = Mode::Drives(m.with_drives(&list, &self.cfg.favorites, &cur));
            }
        }
        if matches!(self.mode, Mode::Viewer(_)) {
            return;
        }
        self.refresh_view();
    }

    /// Starts reading the system's drives in the background (the window does it at
    /// start), so that the first drive menu need not wait.
    pub fn prefetch_drives(&mut self) {
        self.drives.start();
    }

    /// Uses `list` as the system's drives in the drive menu (no system query).
    pub fn set_drives(&mut self, list: Vec<drives::Drive>) {
        self.drives.set(list);
    }

    /// Ctrl+U: the panels trade places with everything they show (the focus
    /// stays on its side).
    fn swap_panels(&mut self) {
        std::mem::swap(&mut self.left, &mut self.right);
        self.hist_last.swap(0, 1);
        self.view_focus = false;
        self.quick_gen += 1;
    }

    /// Alt+F11: selects, in each panel, the files whose name (as the panel
    /// shows it, any case) is not in the other panel or is there with another
    /// size; folders are not compared. The selection before is dropped. The
    /// result is a note: "N different" (names, not rows) or "Panels are identical".
    fn compare_panels(&mut self) -> AppResult {
        let (l, r) = crate::panel::compare(&self.left, &self.right);
        let names: std::collections::BTreeSet<String> = l
            .iter()
            .map(|&i| self.left.items[i].mask_name())
            .chain(r.iter().map(|&i| self.right.items[i].mask_name()))
            .map(|n| n.trim_end().to_lowercase())
            .collect();
        self.left.marked = l;
        self.right.marked = r;
        match names.len() {
            0 => Err("Panels are identical".into()),
            n => Err(format!("{n} different")),
        }
    }

    /// Records what the panels show now in the history (a new place goes first,
    /// an old one moves up).
    fn note_history(&mut self) {
        // The active panel last: its place is the latest.
        for side in [other(self.focus), self.focus] {
            let i = usize::from(side == Side::Right);
            let e = HistEntry::of(self.panel(side));
            if e == self.hist_last[i] {
                continue;
            }
            self.hist_last[i].clone_from(&e);
            if let Some(e) = e {
                self.history.retain(|x| *x != e);
                self.history.insert(0, e);
                self.history.truncate(HISTORY_MAX);
            }
        }
    }

    /// Alt+F1 / Alt+F2: the drive menu of panel `side`.
    fn open_drives(&mut self, side: Side) {
        let list = self.drives.get();
        let cur = self.panel(side).pc_dir();
        let (zx, vt, zd, ts, za, qd) = match &self.panel(side).source {
            PanelSource::ZxArt { path, .. } => {
                let qd = crate::zxart::qldist::is_qldist(path);
                let (vt, zd, ts, za) =
                    (crate::zxart::vtrd::is_vtrd(path), crate::zxart::zxdb::is_zxdb(path), crate::zxart::tosec::is_tosec(path), crate::zxart::zxaaa::is_zxaaa(path));
                (!vt && !zd && !ts && !za && !qd, vt, zd, ts, za, qd)
            }
            _ => (false, false, false, false, false, false),
        };
        self.mode = Mode::Drives(
            DriveMenu::build(side, &list, &self.cfg.favorites, &cur).with_zxart(zx).with_vtrd(vt).with_zxaaa(za).with_zxdb(zd).with_tosec(ts).with_qldist(qd),
        );
    }

    /// A key in the drive menu.
    fn drives_key(&mut self, a: Action) -> AppResult {
        let Mode::Drives(m) = &mut self.mode else { return Ok(()) };
        match m.key(a) {
            DriveOutcome::Stay => Ok(()),
            DriveOutcome::Close => {
                self.mode = Mode::Normal;
                Ok(())
            }
            DriveOutcome::Reopen(side) => {
                self.open_drives(side);
                Ok(())
            }
            DriveOutcome::Pick(i) => self.pick_drive(i),
        }
    }

    /// Row `i` of the open drive menu: its panel goes there and gets the focus.
    /// A drive opens the folder the panel last left on it (or the other
    /// panel's, when that is on it), else its root.
    fn pick_drive(&mut self, i: usize) -> AppResult {
        let Mode::Drives(m) = std::mem::replace(&mut self.mode, Mode::Normal) else { return Ok(()) };
        let side = m.side;
        let here = self.panel(side).pc_dir();
        let target = match m.rows.get(i) {
            Some(Row::Drive(d)) => match d.letter() {
                Some(l) => {
                    let other = self.panel(other(side)).pc_dir();
                    let on = |p: &Path| drives::letter_of(p) == Some(l) && p.is_dir();
                    if on(&here) {
                        here.clone()
                    } else if let Some(p) = self.drives.dirs.get(&l).filter(|p| on(p)) {
                        p.clone()
                    } else if on(&other) {
                        other
                    } else {
                        d.path.clone()
                    }
                }
                None => d.path.clone(),
            },
            Some(Row::Fav { path, .. }) => path.clone(),
            Some(Row::ZxArt) => return self.command(|app| app.open_zxart(side)),
            Some(Row::Vtrd) => return self.command(|app| app.open_vtrd(side)),
            Some(Row::Zxdb) => return self.command(|app| app.open_zxdb(side)),
            Some(Row::Tosec) => return self.command(|app| app.open_tosec(side)),
            Some(Row::Zxaaa) => return self.command(|app| app.open_zxaaa(side)),
            Some(Row::QlDist) => return self.command(|app| app.open_qldist(side)),
            _ => return Ok(()),
        };
        // The folder the panel shows now: only the menu closes (cursor and marks stay).
        if matches!(&self.panel(side).source, PanelSource::Pc { dir } if *dir == target) {
            return Ok(());
        }
        if !target.is_dir() {
            return Err(format!("{}: not ready or not found", target.display()));
        }
        if let Some(l) = drives::letter_of(&here) {
            self.drives.dirs.insert(l, here);
        }
        self.command(|app| {
            app.panel_mut(side).open_dir(target, None)?;
            if side != app.focus {
                app.other_view = PanelView::Files;
                app.focus = side;
            }
            app.view_focus = false;
            Ok(())
        })
    }

    /// Panel `side` shows the zxart.ee catalogue and gets the focus (the drive
    /// menu's row, the Left/Right menu item).
    fn open_zxart(&mut self, side: Side) -> AppResult {
        crate::zxart::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// Panel `side` shows the ZXDB catalogue and gets the focus (the drive menu's row).
    pub(crate) fn open_zxdb(&mut self, side: Side) -> AppResult {
        crate::zxart::zxdb::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// Panel `side` shows the TOSEC catalogue and gets the focus (the drive menu's row).
    pub(crate) fn open_tosec(&mut self, side: Side) -> AppResult {
        crate::zxart::tosec::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// Panel `side` shows the zxaaa.net catalogue and gets the focus (the drive menu's row).
    pub(crate) fn open_zxaaa(&mut self, side: Side) -> AppResult {
        crate::zxart::zxaaa::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// Panel `side` shows the sinclairql.net catalogue and gets the focus (the drive menu's row).
    pub(crate) fn open_qldist(&mut self, side: Side) -> AppResult {
        crate::zxart::qldist::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// Panel `side` shows the vtrd.in catalogue and gets the focus (the drive menu's row).
    fn open_vtrd(&mut self, side: Side) -> AppResult {
        crate::zxart::vtrd::open_root(self, side)?;
        if side != self.focus {
            self.other_view = PanelView::Files;
            self.focus = side;
        }
        self.view_focus = false;
        Ok(())
    }

    /// The key of the item the quick view or info panel should show now.
    fn quick_key(&self) -> Option<QuickKey> {
        if self.other_view == PanelView::Files {
            return None;
        }
        let p = self.active();
        let item = p.current()?;
        let (size, stamp, zip_stamp) = match &item.kind {
            ItemKind::File { size, modified }
            | ItemKind::Found { size, modified, .. }
            | ItemKind::SdFile { size, modified } => (*size, *modified, None),
            ItemKind::Dir { modified } | ItemKind::SdDir { modified } => (0, *modified, None),
            ItemKind::ZipFile { size, modified, .. } => (*size, None, *modified),
            ItemKind::Zx { entry, .. } => (entry.length.into(), None, None),
            ItemKind::ZxArt(row) => (row.size().unwrap_or(0), None, None),
            ItemKind::Parent | ItemKind::ZipDir => (0, None, None),
        };
        let source = match &p.source {
            PanelSource::Pc { dir } => format!("pc:{}", dir.display()),
            PanelSource::Image { loc, img } => format!("image:{}:{}", loc.display(), img.dir_path()),
            PanelSource::Found { root, mask, .. } => format!("find:{}:{mask}", root.display()),
            PanelSource::Zip { zip, dir } => format!("zip:{}:{dir}", zip.display()),
            PanelSource::Sd { img, dir, stamp } => format!("sd:{}:{dir}:{stamp:?}", img.display()),
            src @ PanelSource::ZxArt { .. } => format!("zxart:{}", layout::title(src)),
        };
        Some(QuickKey { view: self.other_view, side: self.focus, source, index: p.cursor, name: item.name.clone(),
            size,
            stamp,
            zip_stamp,
            enc: self.view_enc,
            gen: self.quick_gen,
        })
    }

    /// Cells inside the panel the info page is shown in (the other one), for
    /// the width of the info boxes; [`crate::infobox::W`] before the first frame.
    fn info_width(&self) -> usize {
        let Some(s) = layout::split(self.last_area.get()) else { return crate::infobox::W };
        let r = if self.focus == Side::Left { s.right } else { s.left };
        (r.width as usize).saturating_sub(2)
    }

    /// Reads the item for the quick view or info panel unless it is the one shown.
    fn refresh_view(&mut self) {
        let Some(key) = self.quick_key() else {
            self.quick = None;
            return;
        };
        let width = self.info_width();
        // Only the boxes of an image's info page depend on the width: the
        // Info view in an image or on a result found inside one, and the quick
        // view of `..` or a folder in an image (they show the info page too).
        let p = self.active();
        let folder_row = p.current().is_some_and(|i| i.is_parent() || i.is_dir());
        let boxed = match (&p.source, key.view) {
            (PanelSource::Image { .. }, PanelView::Info) => true,
            (PanelSource::Image { .. }, PanelView::QuickView) => folder_row,
            (PanelSource::Found { .. }, PanelView::Info) => {
                p.current().is_some_and(|i| matches!(&i.kind, ItemKind::Found { inner: Some(_), .. }))
            }
            _ => false,
        };
        if self.quick.as_ref().is_some_and(|q| q.key == key && (!boxed || q.width == width)) {
            return;
        }
        // Drop the old one first: at most one file is held.
        self.quick = None;
        self.quick_reads += 1;
        let (title, viewer) = self.make_view(key.view);
        self.quick = Some(QuickCache { key, title, viewer, width });
    }

    /// The quick view or info page of the active panel's current item.
    fn make_view(&self, view: PanelView) -> (String, Viewer) {
        let Some(item) = self.active().current() else { return (String::new(), lines_view(Vec::new())) };
        let name = match (&self.active().source, &item.kind) {
            (PanelSource::Pc { dir }, ItemKind::Parent) => dir.file_name().map_or_else(
                || dir.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            ),
            (PanelSource::Image { loc, .. }, ItemKind::Parent) => loc.display(),
            (_, ItemKind::Parent) => "..".to_string(),
            _ => item.mask_name(),
        };
        // Folders and `..` show their info in the quick view too.
        if view == PanelView::Info || item.is_parent() || item.is_dir() {
            return (format!("Info: {name}"), lines_view(self.info_lines(item)));
        }
        match self.source_of(item) {
            Ok(Some(src)) => {
                let enc = zxsn_core::encoding::auto(self.view_enc, &src.data);
                let v = viewer::open_in(src, enc, false);
                (v.title(), v)
            }
            Ok(None) => (name, lines_view(self.info_lines(item))),
            Err(e) => (name.clone(), lines_view(vec![format!("Cannot read {name}"), String::new(), e])),
        }
    }

    /// The info panel lines for `item` of the active panel.
    fn info_lines(&self, item: &Item) -> Vec<String> {
        // An entry found inside an image: its file info there, or the image's.
        if let ItemKind::Found { path, inner: Some(inner), .. } = &item.kind {
            return match inner_row(path, inner) {
                Ok((PanelSource::Image { img, loc }, row)) => match &row.kind {
                    ItemKind::Zx { entry, idx, .. } => {
                        let shown = if entry.is_dir { entry.name.clone() } else { row.mask_name() };
                        image_info_lines(&img, &loc, zxsn_core::catalog::file_info(&img, *idx, &shown), self.info_width())
                    }
                    _ => image_info_lines(&img, &loc, None, self.info_width()),
                },
                Ok(_) => Vec::new(),
                Err(e) => cannot_read(&item.name, e),
            };
        }
        match (&self.active().source, &item.kind) {
            (PanelSource::ZxArt { .. }, _) => crate::zxart::info_lines(self, item),
            (PanelSource::Pc { dir }, ItemKind::Parent) => folder_info(dir),
            (PanelSource::Pc { dir }, ItemKind::Dir { .. }) => folder_info(&dir.join(&item.name)),
            (PanelSource::Pc { dir }, ItemKind::File { size, modified }) => {
                pc_file_info(&dir.join(&item.name), &item.name, *size, *modified)
            }
            (PanelSource::Found { root, .. }, ItemKind::Parent) => folder_info(root),
            (PanelSource::Found { .. }, ItemKind::Found { path, is_dir: true, .. }) => folder_info(path),
            (PanelSource::Found { .. }, ItemKind::Found { path, size, modified, .. }) => {
                pc_file_info(path, &item.mask_name(), *size, *modified)
            }
            (PanelSource::Image { img, loc }, ItemKind::Parent) => image_info_lines(img, loc, None, self.info_width()),
            (PanelSource::Image { img, loc }, ItemKind::Zx { entry, idx, .. }) => {
                let shown = if entry.is_dir { entry.name.clone() } else { item.mask_name() };
                image_info_lines(img, loc, zxsn_core::catalog::file_info(img, *idx, &shown), self.info_width())
            }
            (PanelSource::Sd { img, dir, .. }, ItemKind::Parent) => sd_folder_info(img, dir, true),
            (PanelSource::Sd { img, dir, .. }, ItemKind::SdDir { .. }) => {
                sd_folder_info(img, &format!("{dir}{}/", item.name), false)
            }
            (PanelSource::Sd { img, dir, .. }, ItemKind::SdFile { size, modified }) => {
                let mut out = vec![field("Name:", &item.name), field("Size:", &format!("{} bytes", layout::thousands(*size)))];
                if let Some(t) = modified {
                    let (d, t) = layout::date_time(*t);
                    out.push(field("Date:", &format!("{d} {t}")));
                }
                match read_sd_file(img, dir, &item.name) {
                    Ok((data, whole)) => out.extend(type_lines(&item.name, &data, whole)),
                    Err(e) => out.extend(cannot_read(&item.name, e)),
                }
                out
            }
            (PanelSource::Zip { zip, dir }, ItemKind::Parent) => zip_folder_info(zip, dir),
            (PanelSource::Zip { zip, dir }, ItemKind::ZipDir) => zip_folder_info(zip, &format!("{dir}{}/", item.name)),
            (PanelSource::Zip { zip, dir }, ItemKind::ZipFile { size, modified, .. }) => {
                let mut out = vec![field("Name:", &item.name), field("Size:", &format!("{} bytes", layout::thousands(*size)))];
                if let Some((d, t)) = modified {
                    let (d, t) = layout::dos_date_time(*d, *t);
                    out.push(field("Date:", &format!("{d} {t}")));
                }
                match ops::zip_entry(zip, dir, item) {
                    Ok(data) => out.extend(type_lines(&item.name, &data, true)),
                    Err(e) => out.extend(cannot_read(&item.name, e)),
                }
                out
            }
            _ => Vec::new(),
        }
    }

    fn dispatch(&mut self, a: Action) -> AppResult {
        if a == Action::ForceQuit {
            self.quit = true;
            return Ok(());
        }
        if let Mode::Viewer(v) = &mut self.mode {
            let before = v.encoding();
            let close = v.key(a);
            // Only F8 changes the kept encoding, not the one picked on opening.
            if v.encoding() != before {
                self.view_enc = v.encoding();
            }
            if close {
                self.mode = Mode::Normal;
            }
            return Ok(());
        }
        if let Mode::Help(h) = &mut self.mode {
            if !h.key(&self.cfg, a) {
                self.mode = Mode::Normal;
            }
            return Ok(());
        }
        if let Mode::Drives(_) = self.mode {
            return self.drives_key(a);
        }
        if let Mode::Menu(st) = self.mode {
            return self.menu_key(st, a);
        }
        if let Mode::Colors(d) = &mut self.mode {
            let e = d.key(a, &self.cfg.colors);
            return self.colors_effect(e);
        }
        if let Mode::Dialog(_) = self.mode {
            return self.handle_dialog(a);
        }
        if let Mode::Input(_) = self.mode {
            return self.handle_input(a);
        }
        // The focus in the quick view or info panel: the movement keys scroll it,
        // Tab and Esc go back to the files; keys that would move the file cursor
        // or open a row do nothing; the rest acts on the file panel as usual.
        if self.view_focused() {
            match a {
                Action::Tab | Action::Cancel => {
                    self.view_focus = false;
                    return Ok(());
                }
                Action::Up | Action::Down | Action::PgUp | Action::PgDn | Action::Home | Action::End => {
                    self.scroll_view(a);
                    return Ok(());
                }
                Action::Left | Action::Right | Action::Enter | Action::Parent | Action::Mark => return Ok(()),
                Action::MarkInvert | Action::MarkAll | Action::MarkUp | Action::MarkDown => return Ok(()),
                Action::SwapPanels | Action::History | Action::ComparePanels => return Ok(()),
                // Ctrl+1..Ctrl+4 act on the panel with the focus, as in FAR: the view
                // there becomes its file panel again, in that mode, and stays active.
                Action::PanelMode(m) => {
                    let side = other(self.focus);
                    self.set_view(side, PanelView::Files);
                    self.focus = side;
                    self.panel_mut(side).set_mode(m);
                    return Ok(());
                }
                // F8 (`Delete`) is the viewer's next encoding, F4 (`EditParams`) the next
                // mode (quick view only); neither acts on the file panel.
                Action::Delete => {
                    self.view_next_encoding();
                    return Ok(());
                }
                // The info panel and an info page (folder, `..`, unreadable item) have no data: inert.
                Action::EditParams => {
                    self.refresh_view();
                    if let Some(q) = self.quick.as_mut().filter(|q| self.other_view == PanelView::QuickView && !q.viewer.data().is_empty()) {
                        q.viewer.key(a);
                        q.title = q.viewer.title();
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
        // A zip folder is read-only; find starts from PC folders only.
        if matches!(self.active().source, PanelSource::Zip { .. }) {
            match a {
                Action::Move
                | Action::RenameOnly
                | Action::Compact
                | Action::Delete
                | Action::Label
                | Action::EditParams
                | Action::NewImage
                | Action::MkDir
                | Action::TrdClean
                | Action::TrdPack
                | Action::ToggleHobeta => return Err(ops::READ_ONLY.into()),
                Action::Find => return Err("Not available in an archive".into()),
                _ => {}
            }
        }
        // An image opened from the zxart.ee cache is a copy: read-only.
        if crate::zxart::cache_copy(self.active()) && crate::menu::changes(a) {
            return Err(crate::zxart::CACHE_COPY.into());
        }
        // The zxart.ee catalogue is read-only; Alt+F7 searches it by title, Ctrl+R asks again.
        if matches!(self.active().source, PanelSource::ZxArt { .. }) {
            match a {
                Action::Move
                | Action::RenameOnly
                | Action::Compact
                | Action::Delete
                | Action::Label
                | Action::EditParams
                | Action::NewImage
                | Action::MkDir
                | Action::TrdClean
                | Action::TrdPack
                | Action::ToggleHobeta => return Err(crate::zxart::read_only(&self.active().source).into()),
                Action::Find => {
                    self.open_input(InputKind::ZxArtSearch, String::new());
                    return Ok(());
                }
                Action::Reread => return crate::zxart::reread(self),
                _ => {}
            }
        }
        // F7 is MkDir on a PC panel, in an SD image and in a BS-DOS image, Move on another
        // image (`sBar`).
        let pc = crate::keybar::makes_folders(&self.active().source);
        let a = match a {
            Action::Compact if pc => Action::MkDir,
            a => a,
        };
        // An SD image: rename, delete, folders and new images work.
        if matches!(self.active().source, PanelSource::Sd { .. }) {
            match a {
                Action::Label
                | Action::EditParams
                | Action::TrdClean
                | Action::TrdPack
                | Action::ToggleHobeta
                | Action::Find => return Err(ops::SD_NOT_AVAILABLE.into()),
                _ => {}
            }
        }
        let page = {
            let (rows, cols) = self.active().page();
            (rows * cols) as isize
        };
        let rows = self.active().page().0 as isize;
        match a {
            Action::Up => self.active_mut().move_by(-1),
            Action::Down => self.active_mut().move_by(1),
            Action::Left => self.active_mut().move_by(-rows),
            Action::Right => self.active_mut().move_by(rows),
            Action::PgUp => self.active_mut().move_by(-page),
            Action::PgDn => self.active_mut().move_by(page),
            Action::Home => self.active_mut().move_to(0),
            Action::End => self.active_mut().move_to(usize::MAX),
            Action::Enter => return self.enter(),
            Action::Parent => return self.enter_item(Item { name: "..".into(), kind: ItemKind::Parent }),
            Action::Reread => return self.active_mut().reload(),
            // Into the quick view or info panel when the other panel shows one
            // (it stays on; Tab again comes back), else into the other panel.
            Action::Tab if self.other_view != PanelView::Files => self.view_focus = true,
            Action::Tab => self.focus = other(self.focus),
            Action::SwapPanels => self.swap_panels(),
            Action::ComparePanels => return self.compare_panels(),
            Action::History => return ops::history(self),
            Action::Mark | Action::MarkDown => self.active_mut().toggle_mark(),
            Action::MarkUp => self.active_mut().toggle_mark_up(),
            Action::MarkInvert => self.active_mut().invert_marks(),
            Action::MarkAll => self.active_mut().mark_all(),
            Action::MarkMask => self.open_input(InputKind::Mark, self.plus_mask.clone()),
            Action::UnmarkMask => self.open_input(InputKind::Unmark, self.minus_mask.clone()),
            Action::Find => {
                self.open_input(InputKind::GlobalFind, self.find_mask.clone());
                if let Mode::Input(i) = &mut self.mode {
                    i.check = Some(self.cfg.find_in_images);
                }
            }
            Action::LocalFind => self.open_input(InputKind::LocalFind, String::new()),
            Action::FindNext => {}
            Action::RunEmulator => return self.run_emulator(),
            Action::Sort(m) => self.active_mut().sort_by(m),
            Action::Quit | Action::ForceQuit => self.quit = true,
            Action::Help => self.mode = Mode::Help(HelpState::new()),
            Action::Drives(side) => self.open_drives(side),
            // Layout is recomputed from the frame size on every draw.
            Action::Resize(..) => {}
            Action::Copy => return ops::copy(self, false),
            Action::CopyRaw => return ops::copy(self, true),
            Action::Move => return ops::move_files(self),
            Action::RenameOnly => return ops::rename_only(self),
            Action::Compact => return ops::compact(self),
            Action::Delete => return ops::delete(self),
            Action::Label => return ops::label(self),
            Action::EditParams => return ops::edit_params(self),
            Action::NewImage => return ops::new_trd(self),
            Action::PanelMode(m) => self.active_mut().set_mode(m),
            Action::QuickView => self.toggle_view(PanelView::QuickView),
            Action::InfoPanel => self.toggle_view(PanelView::Info),
            Action::Menu => self.mode = Mode::Menu(menu::open(self, self.focus)),
            Action::TrdClean => return ops::trd_clean(self),
            Action::TrdPack => return ops::trd_pack(self),
            Action::ToggleHobeta => return ops::toggle_hobeta(self),
            Action::MkDir => return ops::mkdir(self),
            Action::SaveSetup => return self.save_setup(),
            Action::Colors => self.mode = Mode::Colors(ColorsDlg::new()),
            Action::View => return self.view(false),
            Action::ViewAlt => return self.view(true),
            Action::Char(_) | Action::Backspace | Action::Cancel => {}
        }
        Ok(())
    }

    /// A mouse action at a cell of the last drawn screen. Ignored before the
    /// first draw and while the screen is below 80x25.
    pub fn mouse(&mut self, ev: MouseEvent) -> AppResult {
        let r = self.mouse_event(ev);
        self.note_history();
        r
    }

    fn mouse_event(&mut self, ev: MouseEvent) -> AppResult {
        let area = self.last_area.get();
        // The error window: a click anywhere closes it (its double click's second half
        // too); the wheel does nothing.
        if self.error_window().is_some() {
            if !matches!(ev.kind, MouseKind::Wheel(_)) {
                self.last_error = None;
                self.swallow_double = ev.kind == MouseKind::Click;
            }
            return Ok(());
        }
        let Some(s) = layout::split(area) else { return Ok(()) };
        if std::mem::take(&mut self.swallow_double) && ev.kind == MouseKind::DoubleClick {
            return Ok(());
        }
        let overlay = |m: &Mode| matches!(m, Mode::Menu(_) | Mode::Dialog(_) | Mode::Viewer(_) | Mode::Help(_) | Mode::Colors(_) | Mode::Drives(_));
        let in_window = overlay(&self.mode);
        let r = self.mouse_at(ev, area, &s);
        // A click that closed the menu, a dialog, the viewer or help (or ran an item).
        if in_window && ev.kind == MouseKind::Click && !overlay(&self.mode) {
            self.swallow_double = true;
        }
        r
    }

    /// [`App::mouse`] for a left button press that may begin a drag. Returns whether a drag
    /// from this press is allowed: only a plain click that left the mode (Normal before and
    /// after) and both panel listings as they were, so the drop copies the row that was pressed.
    pub fn press(&mut self, ev: MouseEvent) -> bool {
        let before = self.drag_signature();
        let _ = self.mouse(ev);
        ev.kind == MouseKind::Click && before.is_some() && before == self.drag_signature()
    }

    /// Row names of both panels while in Normal mode (`None` in any other mode).
    fn drag_signature(&self) -> Option<Vec<String>> {
        if self.mode != Mode::Normal {
            return None;
        }
        let rows = |p: &Panel| p.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        let mut sig = rows(&self.left);
        sig.push(String::new());
        sig.extend(rows(&self.right));
        Some(sig)
    }

    /// [`App::mouse`] in the current mode.
    fn mouse_at(&mut self, ev: MouseEvent, area: Rect, s: &layout::Screen) -> AppResult {
        let at = Position::new(ev.col, ev.row);
        match &self.mode {
            Mode::Viewer(_) | Mode::Help(_) => match ev.kind {
                MouseKind::Click | MouseKind::DoubleClick => {
                    let hit = match &mut self.mode {
                        // The F7 window takes the clicks while it is open.
                        Mode::Viewer(v) if v.searching() => v.search_click(area, ev.col, ev.row),
                        Mode::Viewer(v) => v.hint_click(area, ev.col, ev.row),
                        Mode::Help(h) => h.click(&self.cfg, area, ev.col, ev.row),
                        _ => None,
                    };
                    match hit {
                        Some(a) => self.handle(a),
                        None => Ok(()),
                    }
                }
                // The wheel scrolls the text (in the help too: the arrows walk its links).
                MouseKind::Wheel(n) => {
                    if let Mode::Help(h) = &mut self.mode {
                        h.scroll_by(&self.cfg, -3 * n as isize);
                        return Ok(());
                    }
                    if matches!(&self.mode, Mode::Viewer(v) if v.searching()) {
                        return Ok(());
                    }
                    let a = if n > 0 { Action::Up } else { Action::Down };
                    for _ in 0..3 * i32::from(n).unsigned_abs() {
                        self.handle(a)?;
                    }
                    Ok(())
                }
                _ => Ok(()),
            },
            Mode::Dialog(d) => {
                let g = d.geometry(area);
                if let Some(i) = g.rows.iter().position(|r| r.contains(at)) {
                    if matches!(ev.kind, MouseKind::Click | MouseKind::DoubleClick) {
                        let on_row = match &mut self.mode {
                            Mode::Dialog(d) => d.focus_row(g.first + i),
                            _ => false,
                        };
                        if ev.kind == MouseKind::DoubleClick && on_row {
                            return self.handle(Action::Enter);
                        }
                    }
                    return Ok(());
                }
                if ev.kind != MouseKind::Click {
                    return Ok(());
                }
                if g.accept.contains(at) {
                    return self.handle(Action::Enter);
                }
                if g.cancel.contains(at) {
                    return self.handle(Action::Cancel);
                }
                if let Some(i) = g.buttons.iter().position(|r| r.contains(at)) {
                    if let Mode::Dialog(d) = &mut self.mode {
                        d.focus_button(i);
                    }
                    return self.handle(Action::Enter);
                }
                if let Some(i) = g.fields.iter().position(|r| r.contains(at)) {
                    if let Mode::Dialog(d) = &mut self.mode {
                        d.focus_field_click(i);
                    }
                }
                Ok(())
            }
            Mode::Menu(st) => {
                let st = *st;
                self.mouse_menu(st, ev, area)
            }
            Mode::Drives(m) => {
                // Over its panel: a click on a row picks it, the wheel moves, a
                // click outside the frame closes the menu.
                let panel = if m.side == Side::Left { s.left } else { s.right };
                let (frame, rows, first) = m.geometry(panel);
                match ev.kind {
                    MouseKind::Wheel(n) => {
                        let a = if n > 0 { Action::Up } else { Action::Down };
                        for _ in 0..i32::from(n).unsigned_abs() {
                            self.drives_key(a)?;
                        }
                        Ok(())
                    }
                    MouseKind::Click | MouseKind::DoubleClick => {
                        if let Some(k) = rows.iter().position(|r| r.contains(at)) {
                            if matches!(m.rows.get(first + k), Some(Row::Sep) | None) {
                                return Ok(());
                            }
                            return self.command(|app| app.pick_drive(first + k));
                        }
                        if !frame.contains(at) {
                            self.mode = Mode::Normal;
                        }
                        Ok(())
                    }
                    MouseKind::RightClick => Ok(()),
                }
            }
            Mode::Colors(d) => {
                let mut d = *d;
                let e = match ev.kind {
                    MouseKind::Click | MouseKind::DoubleClick => d.click(at, ev.kind == MouseKind::DoubleClick, area, &self.cfg.colors),
                    MouseKind::Wheel(n) => d.key(if n > 0 { Action::Up } else { Action::Down }, &self.cfg.colors),
                    MouseKind::RightClick => Effect::Stay,
                };
                self.mode = Mode::Colors(d);
                self.last_error = None;
                self.colors_effect(e).inspect_err(|e| self.last_error = Some(e.clone()))
            }
            Mode::Normal => self.mouse_panels(ev, s),
            // A click on the box of the file search toggles it.
            Mode::Input(i) => {
                if i.check.is_some() && matches!(ev.kind, MouseKind::Click | MouseKind::DoubleClick) {
                    let r = find_rect(area);
                    let hit = Rect::new(r.x + 2, r.y + r.height - 2, layout::CHECK_TEXT.chars().count() as u16, 1);
                    if hit.contains(at) {
                        if let Mode::Input(i) = &mut self.mode {
                            i.check = i.check.map(|c| !c);
                            i.on_check = true;
                        }
                    }
                }
                Ok(())
            }
        }
    }

    /// Keys in the F10 menu: arrows move, Enter or a hot letter runs the
    /// item, Esc or F10 closes.
    fn menu_key(&mut self, st: MenuState, a: Action) -> AppResult {
        let st = match a {
            Action::Left => menu::step_top(self, st, -1),
            Action::Right | Action::Tab => menu::step_top(self, st, 1),
            Action::Up => menu::step_item(self, st, -1),
            Action::Down => menu::step_item(self, st, 1),
            Action::Home | Action::PgUp => menu::edge(self, st, false),
            Action::End | Action::PgDn => menu::edge(self, st, true),
            Action::Enter => return self.menu_run(st.top, st.item),
            Action::Char(c) => match menu::by_letter(self, st.top, c) {
                Some(i) => return self.menu_run(st.top, i),
                None => st,
            },
            Action::Cancel | Action::Menu | Action::Quit => {
                self.mode = Mode::Normal;
                return Ok(());
            }
            _ => st,
        };
        self.mode = Mode::Menu(st);
        Ok(())
    }

    /// Runs item `item` of list `top` as its key would; a grey item (or a
    /// separator) only becomes the current one, and the menu stays.
    fn menu_run(&mut self, top: usize, item: usize) -> AppResult {
        let cmd = menu::visible_entries(self, top).get(item).and_then(|e| e.cmd);
        let Some(cmd) = cmd.filter(|_| menu::enabled(self, top, item)) else {
            if cmd.is_some() {
                self.mode = Mode::Menu(MenuState { top, item });
            }
            return Ok(());
        };
        self.mode = Mode::Normal;
        match cmd {
            Cmd::Run(a) => self.handle(a),
            Cmd::Side(a) => self.side_command(menu::side_of(top).unwrap_or(self.focus), a),
            Cmd::CopySettings => {
                let c = &self.cfg.copy;
                self.mode = Mode::Dialog(crate::dialog::copy_settings(c.no_hob_naming == 1, c.auto_move, c.hobeta_start_addr));
                Ok(())
            }
            Cmd::AutoSave => {
                self.cfg.autosave = !self.cfg.autosave;
                Ok(())
            }
            Cmd::About => {
                self.mode = Mode::Dialog(crate::dialog::about());
                Ok(())
            }
        }
    }

    /// A Left/Right item done to panel `side`: on the active panel exactly
    /// as its key; the info panel and quick view show on `side` (the same
    /// item again turns them off).
    fn side_command(&mut self, side: Side, a: Action) -> AppResult {
        let view = match a {
            Action::InfoPanel => PanelView::Info,
            Action::QuickView => PanelView::QuickView,
            // The item names its panel already.
            a @ Action::Drives(_) => return self.handle(a),
            a if side == self.focus => return self.handle(a),
            a => {
                // A panel mode brings the panel's files back.
                if matches!(a, Action::PanelMode(_)) {
                    self.set_view(side, PanelView::Files);
                }
                return self.command(|app| match a {
                    Action::PanelMode(m) => {
                        app.panel_mut(side).set_mode(m);
                        Ok(())
                    }
                    Action::Sort(m) => {
                        app.panel_mut(side).sort_by(m);
                        Ok(())
                    }
                    Action::Reread => app.panel_mut(side).reload(),
                    _ => Ok(()),
                });
            }
        };
        let view = if self.view_of(side) == view { PanelView::Files } else { view };
        self.set_view(side, view);
        Ok(())
    }

    /// Mouse in the F10 menu: a title opens its list, an item runs, a click
    /// anywhere else closes the menu.
    fn mouse_menu(&mut self, st: MenuState, ev: MouseEvent, area: Rect) -> AppResult {
        if !matches!(ev.kind, MouseKind::Click | MouseKind::DoubleClick) {
            return Ok(());
        }
        let at = Position::new(ev.col, ev.row);
        let g = menu::geometry(self, st, area);
        if let Some(top) = g.tops.iter().position(|r| r.contains(at)) {
            if top != st.top {
                self.mode = Mode::Menu(MenuState { top, item: menu::first(self, top) });
            }
            return Ok(());
        }
        if g.frame.contains(at) {
            if let Some(i) = g.rows.iter().position(|r| r.contains(at)) {
                return self.command(|app| app.menu_run(st.top, i));
            }
            return Ok(());
        }
        self.mode = Mode::Normal;
        Ok(())
    }

    /// The quick view or info read for the item under the cursor now; `None`
    /// before the next tick reads it.
    fn current_quick(&self) -> Option<&QuickCache> {
        let key = self.quick_key()?;
        self.quick.as_ref().filter(|q| q.key == key)
    }

    /// The panel under cell (`col`, `row`) of the last drawn screen and its area.
    fn panel_at(&self, (col, row): (u16, u16)) -> Option<(Side, Rect)> {
        let s = layout::split(self.last_area.get())?;
        let at = Position::new(col, row);
        if s.left.contains(at) {
            Some((Side::Left, s.left))
        } else if s.right.contains(at) {
            Some((Side::Right, s.right))
        } else {
            None
        }
    }

    pub fn panel(&self, side: Side) -> &Panel {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub fn panel_mut(&mut self, side: Side) -> &mut Panel {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    /// Runs `f` as a command: a failure is also kept in `last_error`.
    fn command(&mut self, f: impl FnOnce(&mut App) -> AppResult) -> AppResult {
        self.last_error = None;
        self.quick_gen += 1;
        let r = f(self);
        if let Err(e) = &r {
            self.last_error = Some(e.clone());
        }
        r
    }

    /// A drag from cell `from` to cell `to` of the last drawn screen: a file
    /// row of one panel dropped over the other copies, as F5, the marked rows
    /// of that panel if the row is marked, else just that row. Marks and cursor
    /// of the source panel stay. Ignored before the first draw, below 80x25,
    /// outside the panel view and on `..`.
    pub fn drag(&mut self, from: (u16, u16), to: (u16, u16)) -> AppResult {
        if self.mode != Mode::Normal {
            return Ok(());
        }
        let (Some((a, ra)), Some((b, _))) = (self.panel_at(from), self.panel_at(to)) else { return Ok(()) };
        // A quick view or info panel is neither a source nor a target.
        if a == b || self.view_of(a) != PanelView::Files || self.view_of(b) != PanelView::Files {
            return Ok(());
        }
        let p = self.panel(a);
        let Some(i) = layout::row_at(p, ra, from.0, from.1) else { return Ok(()) };
        let Some(item) = p.items.get(i).filter(|it| !it.is_parent()) else { return Ok(()) };
        let items = if p.marked.contains(&i) {
            p.marked.iter().filter_map(|&m| p.items.get(m)).filter(|it| !it.is_parent()).map(PanelPick::of).collect()
        } else {
            vec![PanelPick::of(item)]
        };
        self.command(|app| ops::copy_with(app, CopySource::Panel { side: a, items }, b, false, true))
    }

    /// Files dropped from outside at cell `at`: copied, as F5 from a PC
    /// folder, into the panel there, or into the active panel when `at` is
    /// `None` or not over a panel. Missing paths are skipped; folders go (with
    /// everything in them) only into an SD image and are skipped elsewhere.
    pub fn drop_files(&mut self, paths: Vec<PathBuf>, at: Option<(u16, u16)>) -> AppResult {
        if self.mode != Mode::Normal {
            return Ok(());
        }
        // Over a quick view or info panel: into the active panel.
        let to = at
            .and_then(|c| self.panel_at(c))
            .map(|(side, _)| side)
            .filter(|&side| self.view_of(side) == PanelView::Files)
            .unwrap_or(self.focus);
        self.command(|app| ops::copy_from(app, CopySource::PcFiles(paths), to, false))
    }

    /// Mouse on the panels and the key bar.
    fn mouse_panels(&mut self, ev: MouseEvent, s: &layout::Screen) -> AppResult {
        let at = Position::new(ev.col, ev.row);
        if s.status.contains(at) {
            if ev.kind != MouseKind::Click {
                return Ok(());
            }
            // A note covers the keys: the click only clears it.
            if self.last_error.take().is_some() {
                return Ok(());
            }
            let Some(key) = keybar::hit(s.status, ev.col, self.mods) else { return Ok(()) };
            let Some(&a) = self.cfg.keys.get(&key) else { return Ok(()) };
            return self.handle(a);
        }
        let (side, r) = if s.left.contains(at) {
            (Side::Left, s.left)
        } else if s.right.contains(at) {
            (Side::Right, s.right)
        } else {
            return Ok(());
        };
        // The quick view and info panel: the wheel there scrolls the view
        // (3 rows a notch, with or without the focus), a click puts the focus
        // in it (as Tab), other clicks do nothing.
        if self.view_of(side) != PanelView::Files {
            match ev.kind {
                MouseKind::Wheel(n) => {
                    self.last_error = None;
                    let a = if n > 0 { Action::Up } else { Action::Down };
                    for _ in 0..3 * i32::from(n).unsigned_abs() {
                        self.scroll_view(a);
                    }
                }
                MouseKind::Click => {
                    self.last_error = None;
                    self.view_focus = true;
                }
                MouseKind::DoubleClick | MouseKind::RightClick => {}
            }
            return Ok(());
        }
        // Any wheel or click on a file panel takes the focus out of the view.
        self.view_focus = false;
        let p = match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        };
        if let MouseKind::Wheel(n) = ev.kind {
            // The inactive panel draws no cursor: wheeling it focuses it, as a click does.
            self.last_error = None;
            self.focus = side;
            p.move_by(-3 * n as isize);
            return Ok(());
        }
        let Some(i) = layout::row_at(p, r, ev.col, ev.row) else { return Ok(()) };
        self.last_error = None;
        self.focus = side;
        match ev.kind {
            MouseKind::Click => p.move_to(i),
            MouseKind::DoubleClick => {
                p.move_to(i);
                return self.handle(Action::Enter);
            }
            // As Ins, but the cursor stays.
            MouseKind::RightClick => p.toggle_mark_at(i),
            MouseKind::Wheel(_) => {}
        }
        Ok(())
    }

    /// Shift+Enter: starts the emulator of `[emulator]` on the file under the
    /// cursor, or on the image file the panel shows (a plain PC file only).
    fn run_emulator(&mut self) -> AppResult {
        let path = self.emulator_file()?;
        let (program, args) = crate::emulator::command_for(&self.cfg.emulator, &path).ok_or(crate::emulator::NOT_SET)?;
        crate::emulator::spawn(&program, &args)
    }

    /// The PC file Shift+Enter runs; errors tell what to do instead.
    pub fn emulator_file(&self) -> Result<PathBuf, String> {
        let p = self.active();
        if self.cfg.emulator.command.is_none() && self.cfg.emulator.ext.is_empty() {
            return Err(crate::emulator::NOT_SET.into());
        }
        match (&p.source, p.current().map(|i| &i.kind)) {
            (PanelSource::Pc { dir }, Some(ItemKind::File { .. })) => Ok(dir.join(p.current().map(|i| i.name.clone()).unwrap_or_default())),
            (PanelSource::Pc { .. }, _) => Err("Not a file".into()),
            (PanelSource::Found { .. }, Some(ItemKind::Found { path, is_dir: false, .. })) => Ok(path.clone()),
            (PanelSource::Found { .. }, _) => Err("Not a file".into()),
            (PanelSource::Image { loc: ImageLoc::File(f), .. }, _) => Ok(f.clone()),
            _ => Err(crate::emulator::COPY_FIRST.into()),
        }
    }

    /// F3 / Alt+F3: opens the file under the cursor in the viewer (Alt+F3 always as text).
    fn view(&mut self, force_text: bool) -> AppResult {
        let Some(item) = self.active().current() else { return Ok(()) };
        // A zxart.ee file: downloaded (once) for the viewer.
        if matches!(self.active().source, PanelSource::ZxArt { .. }) {
            let Some((name, data)) = crate::zxart::file_data(self, item, true)? else { return Ok(()) };
            self.quick = None;
            let src = view_source(&name, data, true);
            let enc = zxsn_core::encoding::auto(self.view_enc, &src.data);
            self.mode = Mode::Viewer(viewer::open_in(src, enc, force_text));
            return Ok(());
        }
        match self.source_of(item) {
            Ok(Some(src)) => {
                // Only one file is held: the quick view reads again after the viewer.
                self.quick = None;
                let enc = zxsn_core::encoding::auto(self.view_enc, &src.data);
                self.mode = Mode::Viewer(viewer::open_in(src, enc, force_text));
            }
            Ok(None) => {}
            Err(e) => {
                // The archive may have changed or gone: show what is on disk now.
                if matches!(self.active().source, PanelSource::Zip { .. } | PanelSource::Sd { .. }) {
                    let _ = self.active_mut().reload();
                }
                return Err(e);
            }
        }
        Ok(())
    }

    /// What F3 shows for `item` of the active panel; `None` for rows it
    /// does not open (folders, `..`, deleted entries).
    fn source_of(&self, item: &Item) -> Result<Option<ViewSource>, String> {
        // An entry found inside an image: viewed as F3 does in that image.
        if let ItemKind::Found { path, inner: Some(inner), .. } = &item.kind {
            let (source, row) = inner_row(path, inner)?;
            return self.source_in(&source, &row);
        }
        self.source_in(&self.active().source, item)
    }

    /// [`App::source_of`] for `item` of a panel showing `source`.
    fn source_in(&self, source: &PanelSource, item: &Item) -> Result<Option<ViewSource>, String> {
        let src = match (source, &item.kind) {
            (PanelSource::Pc { dir }, ItemKind::File { .. }) => read_pc_file(&dir.join(&item.name), &item.name)?,
            // The quick view of a zxart.ee file: only one already downloaded (no network here).
            (PanelSource::ZxArt { .. }, ItemKind::ZxArt(_)) => match crate::zxart::file_data(self, item, false)? {
                Some((name, data)) => view_source(&name, data, true),
                None => return Ok(None),
            },
            (PanelSource::Found { .. }, ItemKind::Found { path, is_dir: false, .. }) => {
                read_pc_file(path, &path.file_name().unwrap_or_default().to_string_lossy())?
            }
            (PanelSource::Zip { zip, dir }, ItemKind::ZipFile { .. }) => {
                view_source(&item.name, ops::zip_entry(zip, dir, item)?, true)
            }
            (PanelSource::Sd { img, dir, .. }, ItemKind::SdFile { .. }) => {
                let (data, whole) = read_sd_file(img, dir, &item.name)?;
                view_source(&item.name, data, whole)
            }
            // A NEX row: the header as text, the rest (screens too) as data.
            (PanelSource::Image { img: Image::Nex(n), .. }, ItemKind::Zx { idx, .. }) => {
                nex_view(n, *idx, item.mask_name()).ok_or("No such row")?
            }
            // A cartridge row: what it is as text, F4 its bytes.
            (PanelSource::Image { img: Image::Cart(c), .. }, ItemKind::Zx { idx, .. }) => {
                cart_view(c, *idx, item.mask_name()).ok_or("No such row")?
            }
            // An SPG row: the header or the row as text, F4 its data (unpacked).
            (PanelSource::Image { img: Image::Spg(s), .. }, ItemKind::Zx { idx, .. }) => {
                spg_view(s, *idx, item.mask_name()).ok_or("No such row")?
            }
            // A ZX81 or ZX80 program row: the BASIC as a listing, the sysvars and display as text, F4 the bytes.
            (PanelSource::Image { img: Image::Prog(p), .. }, ItemKind::Zx { idx, .. }) => {
                prog_view(p, *idx, item.mask_name()).ok_or("No such row")?
            }
            // A snapshot row: the registers as text, the screen and pages as data (text and hex).
            (PanelSource::Image { img: Image::Snap(s), .. }, ItemKind::Zx { idx, .. }) => {
                snap_view(s, *idx, item.mask_name()).ok_or("No such row")?
            }
            (PanelSource::Image { img, .. }, ItemKind::Zx { idx, entry, .. }) if !entry.deleted && !entry.is_dir => {
                // DSK: the data without the `PLUS3DOS` header; MDOS: the data; a non-standard TZX block: its body.
                // A BASIC program: TR-DOS/SCL/TAP/TZX type `B`, +3DOS Program header.
                // A ZX81 `.p` copied in goes as code at 16393 (`zxsn_core::zx81::ORIGIN`): `code_at`.
                let mut code_at = None;
                let (mut data, mut basic) = match img.load_transfer(*idx, &self.cfg.copy).map_err(|e| e.to_string())? {
                    Transfer::Zx(f) => {
                        let basic = zx_basic(&f);
                        code_at = (f.typ == b'C').then_some(f.start);
                        let n = f.data_len();
                        let mut d = f.body;
                        d.truncate(n);
                        (d, basic)
                    }
                    Transfer::Plus3(p) => {
                        let basic = p.header.filter(|h| h.typ == 0).map(|h| BasicInfo::new(h.param2.into(), h.param1));
                        code_at = p.header.filter(|h| h.typ == 3).map(|h| h.param1);
                        (p.data, basic)
                    }
                    // MDOS `P`: param1 the autostart line, param2 the length without variables.
                    Transfer::Mdos(m) => {
                        let basic = (m.typ == b'P').then(|| BasicInfo::new(m.param2.into(), m.param1));
                        code_at = (m.typ == b'B').then_some(m.param1);
                        (m.data, basic)
                    }
                    // BS-DOS program: param1 the autostart line, param2 the length without variables.
                    Transfer::Bsdos(b) => {
                        let basic = (b.has_header && b.typ == 0).then(|| BasicInfo::new(b.param2.into(), b.param1));
                        code_at = (b.has_header && b.typ == 3).then_some(b.param1);
                        (b.data, basic)
                    }
                    // MGT program: param1 the autostart line, param2 the length without variables;
                    // a SAM BASIC program: its data without the 9-byte header.
                    Transfer::Mgt(m) => match m.sam_basic() {
                        Some((prog, line)) => (prog.to_vec(), Some(BasicInfo::sam(line))),
                        None => {
                            let basic = (m.typ & 0x1F == 1).then(|| BasicInfo::new(m.param2().into(), m.param1()));
                            (m.data, basic)
                        }
                    },
                    // QL: the data without the 64-byte header.
                    Transfer::Qdos(q) => (q.data, None),
                    Transfer::Raw(b) => (b.body, None),
                    // A PZX row: the bodies of its blocks one after another.
                    // A PZX row: the bodies of its blocks one after another.
                    Transfer::PzxRaw(g) => (g.blocks.into_iter().flat_map(|b| b.body).collect(), None),
                    Transfer::Nex(p) => (p.data, None),
                    Transfer::Cart(p) => (p.data, None),
                    Transfer::Spg(p) => (p.data, None),
                    Transfer::Snap(p) => (p.data, None),
                    Transfer::Prog(p) => (p.data, None),
                    // IS-DOS: the bytes as they are on the disk.
                    Transfer::Isdos(f) => (f.data, None),
                    // Opus Discovery: a program is BASIC (param1 the autostart line, param2 the
                    // length without variables), code at its address; a data file as it is.
                    Transfer::Opus(o) => {
                        let basic = (o.kind == 0).then(|| BasicInfo::new(o.param2.into(), o.param1));
                        code_at = (o.kind == 3).then_some(o.param1);
                        (o.data, basic)
                    }
                };
                if basic.is_none() && code_at == Some(zxsn_core::zx81::ORIGIN) {
                    basic = zx81_basic(&data);
                }
                let truncated = data.len() > MAX_VIEW_BYTES;
                data.truncate(MAX_VIEW_BYTES);
                ViewSource { name: item.mask_name(), data, truncated, basic, catalog: None, catalog_header: 0 }
            }
            _ => return Ok(None),
        };
        Ok(Some(src))
    }

    fn handle_dialog(&mut self, a: Action) -> AppResult {
        let Mode::Dialog(d) = &mut self.mode else { return Ok(()) };
        match d.key(a) {
            Outcome::Stay => Ok(()),
            Outcome::Close => {
                self.mode = Mode::Normal;
                Ok(())
            }
            Outcome::Accept => {
                let Mode::Dialog(d) = std::mem::replace(&mut self.mode, Mode::Normal) else { return Ok(()) };
                let values = d.values();
                ops::run(self, d.op().clone(), values)
            }
        }
    }

    fn open_input(&mut self, kind: InputKind, text: String) {
        let pos = text.chars().count();
        self.mode = Mode::Input(Input { kind, text, pos, check: None, on_check: false });
    }

    fn handle_input(&mut self, a: Action) -> AppResult {
        let Mode::Input(input) = &mut self.mode else { return Ok(()) };
        let kind = input.kind;
        // `+` and `-` come as the mask commands; here they are characters.
        let a = match a {
            Action::MarkMask => Action::Char('+'),
            Action::UnmarkMask => Action::Char('-'),
            a => a,
        };
        // With a box under the line: Tab and the arrows move between them, Space on the box toggles.
        if let (Some(check), true) = (&mut input.check, matches!(a, Action::Tab | Action::Up | Action::Down | Action::Char(' '))) {
            match a {
                Action::Char(' ') if input.on_check => *check = !*check,
                Action::Char(' ') => {
                    crate::dialog::edit_text(&mut input.text, &mut input.pos, INPUT_MAX, &a);
                }
                Action::Tab => input.on_check = !input.on_check,
                Action::Down => input.on_check = true,
                _ => input.on_check = false,
            }
            return Ok(());
        }
        if input.on_check && matches!(a, Action::Char(_) | Action::Backspace | Action::Delete | Action::Left | Action::Right | Action::Home | Action::End) {
            return Ok(());
        }
        match a {
            Action::Char(_) | Action::Backspace | Action::Delete | Action::Left | Action::Right | Action::Home | Action::End => {
                crate::dialog::edit_text(&mut input.text, &mut input.pos, INPUT_MAX, &a);
            }
            Action::Cancel => {
                self.mode = Mode::Normal;
                return Ok(());
            }
            Action::Enter => {
                let text = input.text.clone();
                let check = input.check;
                self.mode = Mode::Normal;
                // The box of the search is kept in `sn.toml` at once.
                if let Some(c) = check.filter(|c| *c != self.cfg.find_in_images) {
                    self.cfg.find_in_images = c;
                    if self.config.is_some() {
                        let edits = self.cfg.find_in_images_edit();
                        let _ = self.save_edits(&edits);
                    }
                }
                return self.finish_input(kind, text);
            }
            // Repeating the find command jumps to the next match.
            Action::LocalFind if kind == InputKind::LocalFind => {
                let text = input.text.clone();
                let p = self.active_mut();
                if let Some(i) = p.find_prefix(&text, p.cursor + 1) {
                    p.move_to(i);
                }
                return Ok(());
            }
            Action::Quit => self.quit = true,
            _ => {}
        }
        if kind == InputKind::LocalFind && matches!(a, Action::Char(_) | Action::Backspace | Action::Delete) {
            let Mode::Input(input) = &self.mode else { return Ok(()) };
            let text = input.text.clone();
            let p = self.active_mut();
            if let Some(i) = p.find_prefix(&text, p.cursor) {
                p.move_to(i);
            }
        }
        Ok(())
    }

    fn finish_input(&mut self, kind: InputKind, text: String) -> AppResult {
        match kind {
            InputKind::LocalFind => {}
            InputKind::Mark => {
                self.active_mut().mark_mask(&text, true);
                self.plus_mask = text;
            }
            InputKind::Unmark => {
                self.active_mut().mark_mask(&text, false);
                self.minus_mask = text;
            }
            InputKind::GlobalFind => {
                let text = text.trim().to_string();
                if text.is_empty() {
                    return Ok(());
                }
                self.find_mask = text.clone();
                // A mask without `*` or `?` finds names containing it.
                let mask = crate::find::search_mask(&text);
                let root = self.active().pc_dir();
                // In the `Find` window when run as a job (`may_be_long`); Esc stops it.
                self.progress_start(crate::progress::FIND, &mask, "", 0, 0);
                let pg = self.progress.clone();
                let found = global_find(&root, &mask, self.cfg.find_in_images, &pg);
                if found.hits.is_empty() {
                    // The panel stays as it was: say what was looked for, and where.
                    if found.cancelled {
                        return Err("Find cancelled".into());
                    }
                    return Err(format!("Nothing found: {mask} in {}", root.display()));
                }
                let note = if found.cancelled {
                    "cancelled".to_string()
                } else if found.full {
                    format!("showing first {}", crate::find::MAX_FOUND)
                } else {
                    String::new()
                };
                self.active_mut().open_found_hits(root, mask, note, found.hits);
            }
            InputKind::ZxArtSearch => return crate::zxart::search(self, &text),
        }
        Ok(())
    }

    fn enter(&mut self) -> AppResult {
        let Some(item) = self.active().current().cloned() else { return Ok(()) };
        self.enter_item(item)
    }

    /// Enter on `item` (a real row, or the `..` row for Ctrl+PgUp).
    fn enter_item(&mut self, item: Item) -> AppResult {
        if matches!(self.active().source, PanelSource::ZxArt { .. }) {
            return crate::zxart::enter(self, &item);
        }
        // `<<` / `..` at the top of a copy from the cache (an image, zip or SD
        // image from zxart.ee or from an SD image): back where it came from.
        if item.is_parent() && crate::zxart::at_copy_top(self.active()) {
            return crate::zxart::back(self);
        }
        // An SD image or zip in an SD image: opened read-only from a copy.
        if let (PanelSource::Sd { img, dir, .. }, ItemKind::SdFile { .. }) = (&self.active().source, &item.kind) {
            let (img, dir) = (img.clone(), dir.clone());
            if crate::zxart::enter_sd_file(self, &img, &dir, &item.name)? {
                return Ok(());
            }
        }
        let p = self.active_mut();
        let name_of = |path: &Path| path.file_name().map(|n| n.to_string_lossy().into_owned());
        let parent_of = |path: &Path| path.parent().map(Path::to_path_buf).unwrap_or_else(|| path.to_path_buf());
        if let PanelSource::Sd { img, dir, .. } = &p.source {
            let (img, dir) = (img.clone(), dir.clone());
            return match item.kind {
                // `..` at the root: its PC folder, cursor on the image.
                ItemKind::Parent if dir.is_empty() => p.open_dir(parent_of(&img), name_of(&img).as_deref()),
                ItemKind::Parent => {
                    let (up, last) = split_dir(&dir);
                    p.open_sd_or_leave(img, up, Some(&last))
                }
                ItemKind::SdDir { .. } => p.open_sd_or_leave(img, format!("{dir}{}/", item.name), None),
                // An image opens; any other file does nothing.
                ItemKind::SdFile { size, .. } if size <= MAX_IMAGE_BYTES => match sd_image(&img, &dir, &item.name) {
                    Ok(Some((loc, image))) => {
                        p.open_image(loc, image);
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(e) => {
                        // The image may have changed or gone: show what is on disk now.
                        let _ = p.reload();
                        Err(e)
                    }
                },
                _ => Ok(()),
            };
        }
        if let PanelSource::Zip { zip, dir } = &p.source {
            let (zip, dir) = (zip.clone(), dir.clone());
            return match item.kind {
                // `..` at the archive root: its PC folder, cursor on the archive.
                ItemKind::Parent if dir.is_empty() => p.open_dir(parent_of(&zip), name_of(&zip).as_deref()),
                ItemKind::Parent => {
                    let inner = dir.strip_suffix('/').unwrap_or(&dir);
                    let (up, last) = match inner.rsplit_once('/') {
                        Some((up, last)) => (format!("{up}/"), last),
                        None => (String::new(), inner),
                    };
                    p.open_zip_or_leave(zip, up, Some(last))
                }
                ItemKind::ZipDir => p.open_zip_or_leave(zip, format!("{dir}{}/", item.name), None),
                // An image opens; any other file does nothing.
                ItemKind::ZipFile { .. } => match ops::zip_image(&zip, &dir, &item) {
                    Ok(Some((loc, img))) => {
                        p.open_image(loc, img);
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(e) => {
                        // The archive may have changed or gone: show what is on disk now.
                        let _ = p.reload();
                        Err(e)
                    }
                },
                _ => Ok(()),
            };
        }
        // (folder to show, item to put the cursor on)
        let go: (PathBuf, Option<String>) = match (&p.source, &item.kind) {
            (PanelSource::Pc { dir }, ItemKind::Parent) => (parent_of(dir), name_of(dir)),
            (PanelSource::Pc { dir }, ItemKind::Dir { .. }) => (dir.join(&item.name), None),
            // A zip by its name or its first bytes (zxart has zips named `.dsk`).
            (PanelSource::Pc { dir }, ItemKind::File { .. }) if is_zip_file(&dir.join(&item.name)) => {
                let path = dir.join(&item.name);
                return p.open_zip_or_leave(path, String::new(), None);
            }
            (PanelSource::Pc { dir }, ItemKind::File { .. }) => {
                let path = dir.join(&item.name);
                if sd::is_sd_name(&item.name) && sd::probe(&path).is_some() {
                    return p.open_sd(path, String::new(), None);
                }
                // Not an image: Enter does nothing.
                if let Ok(img) = Image::open(&path) {
                    p.open_image(ImageLoc::File(path), img);
                }
                return Ok(());
            }
            // In a BS-DOS folder `<<` goes up a folder; at the top it leaves the image.
            (PanelSource::Image { .. }, ItemKind::Parent) => {
                let PanelSource::Image { loc, img } = &mut p.source else { return Ok(()) };
                return match img.dir_up() {
                    Ok(Some(name)) => {
                        p.relist_image(Some(&name));
                        Ok(())
                    }
                    Ok(None) => {
                        let loc = loc.clone();
                        p.leave_image(&loc)
                    }
                    Err(e) => Err(e.to_string()),
                };
            }
            (PanelSource::Image { .. }, ItemKind::Zx { idx, entry, .. }) if entry.is_dir => {
                let PanelSource::Image { img, .. } = &mut p.source else { return Ok(()) };
                img.enter_dir(*idx).map_err(|e| e.to_string())?;
                p.relist_image(None);
                return Ok(());
            }
            (PanelSource::Found { root, .. }, ItemKind::Parent) => (root.clone(), None),
            (PanelSource::Found { .. }, ItemKind::Found { path, inner: Some(inner), .. }) => {
                return p.open_inner(path, inner);
            }
            (PanelSource::Found { .. }, ItemKind::Found { path, .. }) => (parent_of(path), name_of(path)),
            _ => return Ok(()),
        };
        p.open_dir(go.0, go.1.as_deref())
    }

    pub fn draw(&self, f: &mut Frame) {
        let area = f.area();
        // This app's colours on whatever thread draws it.
        crate::theme::set_palette(&self.cfg.colors.palette);
        self.last_area.set(area);
        let buf = f.buffer_mut();
        if let Mode::Viewer(v) = &self.mode {
            v.draw(buf, area);
            if let Some(pos) = v.cursor() {
                f.set_cursor_position(pos);
            }
            self.draw_error(f);
            return;
        }
        let Some(s) = layout::split(area) else {
            layout::draw_too_small(buf, area);
            self.draw_error(f);
            return;
        };
        for (side, r) in [(Side::Left, s.left), (Side::Right, s.right)] {
            // With the focus in the view, the view's title is the active one and
            // the file panel draws no cursor (its row stays where it was).
            if self.view_of(side) == PanelView::Files {
                layout::draw_panel(buf, r, self.panel(side), self.focus == side && !self.view_focused());
                continue;
            }
            // Read on the next tick when the cursor has moved: a frame until then.
            let q = self.current_quick();
            let title = q.map_or("", |q| q.title.as_str());
            if let Some(body) = layout::draw_view_frame(buf, r, title, self.view_focused()) {
                if let Some(q) = q {
                    q.viewer.draw_body_in(buf, body, crate::theme::qview_text());
                }
            }
        }
        let mut labels = keybar::panel_labels(&self.cfg, self.active(), self.mods);
        // Only a quick view of file data (not the info panel or an info page) has F8 and F4.
        let file_view = self.other_view == PanelView::QuickView && self.current_quick().is_some_and(|q| !q.viewer.data().is_empty());
        if self.view_focused() && file_view {
            keybar::view_labels(&self.cfg, self.mods, &mut labels);
        }
        keybar::draw(buf, s.status, &labels, self.status_note());
        if let Mode::Input(input) = &self.mode {
            let pr = match self.focus {
                Side::Left => s.left,
                Side::Right => s.right,
            };
            let pos = match input.kind {
                InputKind::LocalFind => {
                    let r = Rect::new(pr.x + 9, pr.y + pr.height - 3, 24, 3);
                    layout::draw_input(buf, r, "", "Find:", &input.text, input.pos)
                }
                kind => {
                    let (caption, label) = match kind {
                        InputKind::Mark => ("Select", "Mask"),
                        InputKind::Unmark => ("Unselect", "Mask"),
                        InputKind::ZxArtSearch => {
                            let (vtrd, zxdb, tosec, zxaaa) = match &self.active().source {
                                PanelSource::ZxArt { path, .. } => (
                                    crate::zxart::vtrd::is_vtrd(path),
                                    crate::zxart::zxdb::is_zxdb(path),
                                    crate::zxart::tosec::is_tosec(path),
                                    crate::zxart::zxaaa::is_zxaaa(path),
                                ),
                                _ => (false, false, false, false),
                            };
                            let ql = matches!(&self.active().source, PanelSource::ZxArt { path, .. } if crate::zxart::qldist::is_qldist(path));
                            let caption = if ql {
                                "Search sinclairql.net"
                            } else if vtrd {
                                "Search vtrd.in"
                            } else if zxdb {
                                "Search ZXDB"
                            } else if tosec {
                                "Search TOSEC"
                            } else if zxaaa {
                                "Search zxaaa.net"
                            } else {
                                "Search zxart.ee"
                            };
                            (caption, "Title")
                        }
                        _ => ("Find file", "Mask"),
                    };
                    if let Some(check) = input.check {
                        layout::draw_input_check(buf, find_rect(area), caption, label, &input.text, input.pos, (check, input.on_check))
                    } else {
                        let r = Rect::new(area.x + area.width / 2 - 12, area.y + area.height / 2 - 3, 24, 5);
                        layout::draw_input(buf, r, caption, label, &input.text, input.pos)
                    }
                }
            };
            f.set_cursor_position(pos);
        }
        if let Mode::Help(h) = &self.mode {
            help::draw(f.buffer_mut(), area, &self.cfg, h);
        }
        if let Mode::Drives(m) = &self.mode {
            let panel = if m.side == Side::Left { s.left } else { s.right };
            drives::draw(f.buffer_mut(), panel, m);
        }
        if let Mode::Dialog(d) = &self.mode {
            if let Some(pos) = d.draw(f.buffer_mut(), area) {
                f.set_cursor_position(pos);
            }
        }
        if let Mode::Menu(st) = &self.mode {
            menu::draw(f.buffer_mut(), area, self, *st);
        }
        if let Mode::Colors(d) = &self.mode {
            d.draw(f.buffer_mut(), area, &self.cfg.colors);
        }
        self.draw_error(f);
    }

    /// The error window over everything.
    fn draw_error(&self, f: &mut Frame) {
        if let Some(e) = self.error_window() {
            let area = f.area();
            crate::errbox::draw(f.buffer_mut(), area, e);
        }
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// A viewer showing `lines` as a page (the info panel, a reason).
fn lines_view(lines: Vec<String>) -> Viewer {
    viewer::open(ViewSource { name: String::new(), data: Vec::new(), truncated: false, basic: None, catalog: Some(lines), catalog_header: 0 })
}

/// The info panel of image `img` opened from `loc`: file group (if any), name,
/// length, groups; the boxes `w` cells wide.
fn image_info_lines(img: &Image, loc: &ImageLoc, file: Option<zxsn_core::catalog::InfoGroup>, w: usize) -> Vec<String> {
    let last = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or(s).to_string();
    let (name, length) = match loc {
        ImageLoc::File(p) => (
            p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned()),
            std::fs::metadata(p).ok().map(|m| m.len()),
        ),
        ImageLoc::Zip { name, size, .. } => (last(name), Some(*size)),
        ImageLoc::Sd { path, .. } => (last(path), None),
    };
    crate::infobox::lines_in(&name, length, &zxsn_core::catalog::image_info(img), file.as_ref(), w)
}

/// `Label:` padded to a column, then `value`.
fn field(label: &str, value: &str) -> String {
    format!("{label:<8} {value}")
}

/// The image behind a find result inside it, as a panel source in the entry's
/// folder, and the entry's row there (an error if it is gone from it).
fn inner_row(path: &Path, inner: &crate::find::Inner) -> Result<(PanelSource, Item), String> {
    let img = crate::find::load_inner(path, inner)?;
    let items = crate::panel::image_items(&img);
    let row = crate::find::inner_item(&items, inner)
        .and_then(|i| items.into_iter().nth(i))
        .ok_or_else(|| format!("{} is no longer in {}", inner.name, path.display()))?;
    Ok((PanelSource::Image { loc: ImageLoc::File(path.to_path_buf()), img }, row))
}

fn cannot_read(name: &str, reason: String) -> Vec<String> {
    vec![format!("Cannot read {name}"), reason]
}

/// Files, folders and bytes right in folder `dir` (not below).
fn folder_info(dir: &Path) -> Vec<String> {
    let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => return cannot_read(&name, e.to_string()),
    };
    let (mut files, mut dirs, mut bytes) = (0u64, 0u64, 0u64);
    for de in rd.flatten() {
        match std::fs::metadata(de.path()).or_else(|_| de.metadata()) {
            Ok(m) if m.is_dir() => dirs += 1,
            Ok(m) => {
                files += 1;
                bytes += m.len();
            }
            Err(_) => files += 1,
        }
    }
    folder_lines(&name, files, dirs, bytes)
}

fn folder_lines(name: &str, files: u64, dirs: u64, bytes: u64) -> Vec<String> {
    vec![
        field("Folder:", name),
        field("Files:", &layout::thousands(files)),
        field("Folders:", &layout::thousands(dirs)),
        field("Bytes:", &layout::thousands(bytes)),
    ]
}

/// Folder `dir` (`""` or `"a/b/"`) of archive `zip`, as [`folder_info`].
fn zip_folder_info(zip: &Path, dir: &str) -> Vec<String> {
    let name = match dir.trim_end_matches('/').rsplit_once('/') {
        Some((_, last)) => last.to_string(),
        None if dir.is_empty() => zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        None => dir.trim_end_matches('/').to_string(),
    };
    let z = match ZipArchive::open(zip) {
        Ok(z) => z,
        Err(e) => return cannot_read(&name, e.to_string()),
    };
    let (mut files, mut dirs, mut bytes) = (0u64, 0u64, 0u64);
    for it in z.list(dir) {
        if it.is_dir {
            dirs += 1;
        } else {
            files += 1;
            bytes += it.size;
        }
    }
    folder_lines(&name, files, dirs, bytes)
}

/// Name, size, date and type of a PC file.
fn pc_file_info(path: &Path, name: &str, size: u64, modified: Option<SystemTime>) -> Vec<String> {
    let mut out = vec![field("Name:", name), field("Size:", &format!("{} bytes", layout::thousands(size)))];
    if let Some(t) = modified {
        let (d, t) = layout::date_time(t);
        out.push(field("Date:", &format!("{d} {t}")));
    }
    if is_zip_file(path) {
        let kind = ZipArchive::open(path).map_or("Archive", |z| z.kind_name());
        out.push(field("Type:", kind));
        return out;
    }
    if let Some(lines) = zxsn_core::hdf::describe_file(path) {
        out.push(field("Type:", "HDF hard disk image"));
        out.push(String::new());
        out.extend(lines);
        return out;
    }
    if sd::is_sd_name(name) && sd::probe(path).is_some() {
        out.push(field("Type:", "SD image"));
        out.push(String::new());
        out.extend(sd_volume_lines(path));
        return out;
    }
    let read = std::fs::File::open(path).and_then(|f| {
        let len = f.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
        read_for_view(f, len, &ext_of(name))
    });
    match read {
        Ok((data, whole)) => out.extend(type_lines(name, &data, whole)),
        Err(e) => out.extend(cannot_read(name, e.to_string())),
    }
    out
}

/// `Basic: <program length> bytes, LINE n` (or `no autostart`).
fn basic_field(b: &BasicInfo) -> String {
    let auto = b.autostart.map_or_else(|| "no autostart".to_string(), |l| format!("LINE {l}"));
    field("Basic:", &format!("{} bytes, {auto}", layout::thousands(b.prog_len as u64)))
}

/// What a file is: Hobeta (name, type, start, length, BASIC), a `PLUS3DOS`
/// file (start of code, length, BASIC), an image (its
/// catalog without files), a ZX screen, or just a file. `whole`: `data` is all of it.
fn type_lines(name: &str, data: &[u8], whole: bool) -> Vec<String> {
    if data.len() <= HOBETA_MAX {
        if let Some(f) = hobeta::parse(data) {
            let zx = format!("{}.{}", zxsn_core::zx_name_display(&f.name).trim_end(), zxsn_core::zx_name_display(&[f.typ]));
            let mut out = vec![
                field("Type:", "Hobeta"),
                field("File:", &zx),
                field("Start:", &layout::thousands(f.start.into())),
                field("Length:", &layout::thousands(f.length.into())),
            ];
            out.extend(zx_basic(&f).map(|b| basic_field(&b)));
            return out;
        }
    }
    // A `PLUS3DOS` file (as +3 tools and emulators save them): its header.
    if let Some((h, _)) = zxsn_core::plus3::header::parse(data) {
        let mut out = vec![field("Type:", "+3DOS file")];
        if h.typ == 3 {
            out.push(field("Start:", &layout::thousands(h.param1.into())));
        }
        out.push(field("Length:", &layout::thousands(h.length.into())));
        out.extend(pc_basic(name, data).map(|(b, _)| basic_field(&b)));
        return out;
    }
    if whole {
        if let Some(lines) = zxsn_core::catalog::summary(data, &ext_of(name)) {
            let mut out = vec![field("Type:", "Image"), String::new()];
            out.extend(lines);
            return out;
        }
    }
    let kind = match (whole, data.len()) {
        (true, 6912) => "ZX screen (SCR)",
        (true, 18432) => "ZX screen (XPC)",
        _ => "File",
    };
    vec![field("Type:", kind)]
}

/// Reads a PC file for the viewer, see [`read_for_view`].
fn read_pc_file(path: &Path, name: &str) -> Result<ViewSource, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let len = file.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
    let (data, whole) =
        read_for_view(file, len, &ext_of(name)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(view_source(name, data, whole))
}

fn ext_of(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The first `MAX_VIEW_BYTES` of a file `len` bytes long; the rest, up to
/// `MAX_IMAGE_BYTES`, only when that head may be an image (its catalog needs
/// the whole file). `true` when the whole file was read.
fn read_for_view(mut r: impl Read, len: u64, ext: &str) -> std::io::Result<(Vec<u8>, bool)> {
    let mut data = Vec::new();
    (&mut r).take(MAX_VIEW_BYTES as u64).read_to_end(&mut data)?;
    if data.len() < MAX_VIEW_BYTES {
        return Ok((data, true));
    }
    if len > MAX_IMAGE_BYTES || !zxsn_core::catalog::may_be_image(&data, ext) {
        return Ok((data, false));
    }
    r.take(MAX_IMAGE_BYTES - data.len() as u64).read_to_end(&mut data)?;
    Ok((data, true))
}

/// File contents for the viewer: a Hobeta-wrapped file (`pic.$c`) is shown by
/// its contents, without the header; so is a BASIC program with a `PLUS3DOS`
/// header. A raw TR-DOS BASIC dump (`prog.$b!`: data and the `0x80 0xAA
/// line` tail) and a SAM BASIC file (`.sambasic`, as F5 writes it) list as
/// BASIC too. An image file (`whole` data only) gets its catalog; at most
/// `MAX_VIEW_BYTES` are kept for the text and hex views.
pub(crate) fn view_source(name: &str, mut data: Vec<u8>, whole: bool) -> ViewSource {
    let mut basic = None;
    let mut hobeta_file = false;
    if data.len() <= HOBETA_MAX {
        if let Some(f) = hobeta::parse(&data) {
            hobeta_file = true;
            basic = zx_basic(&f);
            let n = f.data_len().min(f.body.len());
            data = f.body;
            data.truncate(n);
        }
    }
    if !hobeta_file {
        if let Some((b, range)) = pc_basic(name, &data) {
            data.truncate(range.end);
            data.drain(..range.start);
            return ViewSource { name: name.to_string(), truncated: !whole, data, basic: Some(b), catalog: None, catalog_header: 0 };
        }
    }
    // A ZX81 program (`.p` / `.z81`) or a ZX80 one (`.o`) with sane system variables lists as BASIC.
    if basic.is_none() && !hobeta_file {
        if zxsn_core::zx81::has_ext(name) {
            basic = zx81_basic(&data);
        } else if zxsn_core::zx80::has_ext(name) {
            basic = zxsn_core::zx80::Program::parse(&data).map(|_| BasicInfo::zx80());
        }
    }
    let (catalog, catalog_header) = match whole && !hobeta_file && basic.is_none() {
        true => zxsn_core::catalog::catalog_parts(&data, &ext_of(name)).map_or((None, 0), |(l, h)| (Some(l), h)),
        false => (None, 0),
    };
    let truncated = if whole { data.len() > MAX_VIEW_BYTES } else { data.len() >= MAX_VIEW_BYTES };
    data.truncate(MAX_VIEW_BYTES);
    ViewSource { name: name.to_string(), truncated, data, basic, catalog, catalog_header }
}

/// Row `idx` of a NEX file for the viewer: the header with its fields as the
/// catalog page, anything else (a loading screen too) as data.
fn nex_view(n: &zxsn_core::nex::Nex, idx: usize, name: String) -> Option<ViewSource> {
    let part = n.parts.get(idx)?;
    let data = n.data(idx)?.to_vec();
    let catalog = (part.kind == zxsn_core::nex::PartKind::Header).then(|| n.header_lines());
    Some(ViewSource { name, data, truncated: false, basic: None, catalog, catalog_header: 0 })
}

/// Row `idx` of a cartridge for the viewer: what it is as the catalog page
/// (F4: text and hex of its bytes).
fn cart_view(c: &zxsn_core::cart::Cart, idx: usize, name: String) -> Option<ViewSource> {
    let data = c.data(idx)?.to_vec();
    let catalog = c.row_lines(idx);
    Some(ViewSource { name, data, truncated: false, basic: None, catalog, catalog_header: 0 })
}

/// Row `idx` of an SPG file for the viewer: the header (on the header row)
/// or the row as the catalog page; F4: text and hex of its data (a packed
/// block unpacked, the header as it is in the file).
fn spg_view(s: &zxsn_core::spg::Spg, idx: usize, name: String) -> Option<ViewSource> {
    let data = s.data(idx)?.to_vec();
    let catalog = s.row_lines(idx);
    Some(ViewSource { name, data, truncated: false, basic: None, catalog, catalog_header: 0 })
}

/// Row `idx` of a snapshot for the viewer: the registers as the catalog page
/// (and as text), the screen or a page as data.
fn snap_view(s: &zxsn_core::snap::Snap, idx: usize, name: String) -> Option<ViewSource> {
    let data = s.data(idx)?;
    let catalog = s.row_lines(idx);
    Some(ViewSource { name, data, truncated: false, basic: None, catalog, catalog_header: 0 })
}

/// Row `idx` of a ZX81 or ZX80 program for the viewer: `program` as a BASIC listing
/// (F4: its bytes), the system variables and the display as text, any row as data.
fn prog_view(p: &zxsn_core::zxprog::Prog, idx: usize, name: String) -> Option<ViewSource> {
    let data = p.data(idx)?;
    let kind = p.rows.get(idx)?.kind;
    let (basic, catalog) = match kind {
        zxsn_core::zxprog::RowKind::Program => {
            (Some(BasicInfo::lines(p.machine == zxsn_core::zxprog::Machine::Zx81, p.autostart())), None)
        }
        _ => (None, p.row_lines(idx)),
    };
    Some(ViewSource { name, data, truncated: false, basic, catalog, catalog_header: 0 })
}

/// A BASIC program in a PC file that is not Hobeta, with its data: a
/// `PLUS3DOS` file of type Program (param1 the autostart line, param2 the
/// length without variables; the data after the 128-byte header), a raw
/// TR-DOS dump named `*.$b!` ending with the `0x80 0xAA line` tail (the data
/// before it), a SAM BASIC file named `*.sambasic`.
fn pc_basic(name: &str, data: &[u8]) -> Option<(BasicInfo, std::ops::Range<usize>)> {
    use zxsn_core::plus3::header::{parse, HEADER_LEN};
    if let Some((h, total)) = parse(data) {
        let end = (total as usize).min(data.len()).min(HEADER_LEN + usize::from(h.length)).max(HEADER_LEN);
        return (h.typ == 0).then(|| (BasicInfo::new(h.param2.into(), h.param1), HEADER_LEN..end));
    }
    let ext = ext_of(name).to_ascii_lowercase();
    if ext == "sambasic" {
        return Some((BasicInfo::sam(None), 0..data.len()));
    }
    let n = data.len().checked_sub(4)?;
    match &data[n..] {
        [0x80, 0xAA, lo, hi] if ext == "$b!" => Some((BasicInfo::new(n, u16::from_le_bytes([*lo, *hi])), 0..n)),
        _ => None,
    }
}

/// The listing info of `data` when it is a ZX81 program (see `zxsn_core::zx81::Program`).
fn zx81_basic(data: &[u8]) -> Option<BasicInfo> {
    zxsn_core::zx81::Program::parse(data).map(|p| BasicInfo::zx81(p.autostart()))
}

/// A type `B` file is a BASIC program: the TR-DOS start is its whole length
/// (program and variables, the data shown), the length the program without
/// the variables; the autostart line is the `0x80 0xAA line` tail after the
/// data (else the file's line).
fn zx_basic(f: &ZxFile) -> Option<BasicInfo> {
    (f.typ == b'B').then(|| BasicInfo::new(f.prog_len(), basic_line(f)))
}

/// File `name` of folder `dir` in SD image `img` opened as an image, or `None`
/// when it is not one (or too large). A file that cannot be read is an error.
fn sd_image(img: &Path, dir: &str, name: &str) -> Result<Option<(ImageLoc, Image)>, String> {
    let stamp = sd::stamp(img).map_err(|e| format!("Cannot read {}: {e}", img.display()))?;
    let loc = ImageLoc::Sd { img: img.to_path_buf(), path: format!("{dir}{name}"), stamp };
    match sd::read_file(img, &format!("{dir}{name}"), MAX_IMAGE_BYTES) {
        Ok(bytes) => Ok(Image::from_bytes(bytes, &loc.ext_hint()).ok().map(|i| (loc, i))),
        Err(zxsn_core::Error::TooLarge) => Ok(None),
        Err(e) => Err(format!("Cannot read {}: {e}", loc.display())),
    }
}

/// File `name` of folder `dir` in SD image `img` for the viewer, as
/// [`read_for_view`]: the head, or all of a file that may be an image.
fn read_sd_file(img: &Path, dir: &str, name: &str) -> Result<(Vec<u8>, bool), String> {
    let path = format!("{dir}{name}");
    let err = |e: zxsn_core::Error| format!("{}/{path}: {e}", img.display());
    let (head, size) = sd::read_head(img, &path, MAX_VIEW_BYTES as u64).map_err(err)?;
    if size <= head.len() as u64 {
        return Ok((head, true));
    }
    if size > MAX_IMAGE_BYTES || !zxsn_core::catalog::may_be_image(&head, &ext_of(name)) {
        return Ok((head, false));
    }
    drop(head);
    Ok((sd::read_file(img, &path, MAX_IMAGE_BYTES).map_err(err)?, true))
}

/// The folder lines of `dir` of SD image `img`, then its volume.
fn sd_folder_info(img: &Path, dir: &str, vol: bool) -> Vec<String> {
    let name = match dir.trim_end_matches('/').rsplit_once('/') {
        Some((_, last)) => last.to_string(),
        None if dir.is_empty() => img.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        None => dir.trim_end_matches('/').to_string(),
    };
    let list = match sd::list(img, dir) {
        Ok(l) => l,
        Err(e) => return cannot_read(&name, e.to_string()),
    };
    let dirs = list.iter().filter(|e| e.is_dir).count() as u64;
    let bytes = list.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
    let mut out = folder_lines(&name, list.len() as u64 - dirs, dirs, bytes);
    if vol {
        out.push(String::new());
        out.extend(sd_volume_lines(img));
    }
    out
}

/// Label, FAT type, size and free space of SD image `img`.
fn sd_volume_lines(img: &Path) -> Vec<String> {
    match sd::info(img) {
        Ok(i) => vec![
            field("Label:", &i.label),
            field("FAT:", i.fat),
            field("Total:", &format!("{} bytes", layout::thousands(i.total))),
            field("Free:", &format!("{} bytes", layout::thousands(i.free))),
        ],
        Err(e) => cannot_read(&img.file_name().unwrap_or_default().to_string_lossy(), e.to_string()),
    }
}

/// Largest Hobeta file: 17-byte header and 255 sectors.
const HOBETA_MAX: usize = 17 + 65280;

#[cfg(test)]
mod tests {
    use super::*;

    /// `len` zero bytes; counts what was read.
    struct Zeros {
        len: u64,
        pos: u64,
    }

    impl Read for Zeros {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = (buf.len() as u64).min(self.len - self.pos) as usize;
            buf[..n].fill(0);
            self.pos += n as u64;
            Ok(n)
        }
    }

    #[test]
    fn big_non_image_is_read_only_up_to_the_view_cap() {
        let len = 10 * 1024 * 1024;
        let mut z = Zeros { len, pos: 0 };
        let (data, whole) = read_for_view(&mut z, len, "bin").unwrap();
        assert_eq!((data.len(), whole), (MAX_VIEW_BYTES, false));
        assert_eq!(z.pos, MAX_VIEW_BYTES as u64);
        // A possible image (here: by the `tap` extension) is read whole.
        let mut z = Zeros { len, pos: 0 };
        let (data, whole) = read_for_view(&mut z, len, "tap").unwrap();
        assert_eq!((data.len() as u64, whole), (len, true));
        // Over MAX_IMAGE_BYTES: only the head, whatever it is.
        let len = MAX_IMAGE_BYTES + 1;
        let mut z = Zeros { len, pos: 0 };
        let (data, whole) = read_for_view(&mut z, len, "tap").unwrap();
        assert_eq!((data.len(), whole), (MAX_VIEW_BYTES, false));
        // A small file is whole.
        let (data, whole) = read_for_view(&b"abc"[..], 3, "txt").unwrap();
        assert_eq!((data, whole), (b"abc".to_vec(), true));
    }
}
