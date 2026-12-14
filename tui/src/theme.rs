//! SN palette (`PALETTE.PAS`) in the 16 ANSI colours; the colours of the screen
//! can be changed (Options > Colors, `[colors]` in `sn.toml`).

use ratatui::style::{Color, Style};

/// DOS text-mode colour index -> ANSI colour.
pub const fn dos(c: u8) -> Color {
    match c {
        0 => Color::Black,
        1 => Color::Blue,
        2 => Color::Green,
        3 => Color::Cyan,
        4 => Color::Red,
        5 => Color::Magenta,
        6 => Color::Yellow, // brown
        7 => Color::Gray,
        8 => Color::DarkGray,
        9 => Color::LightBlue,
        10 => Color::LightGreen,
        11 => Color::LightCyan,
        12 => Color::LightRed,
        13 => Color::LightMagenta,
        14 => Color::LightYellow,
        _ => Color::White,
    }
}

/// The names of the 16 colours in `sn.toml` (`[colors]`), by DOS index.
pub const COLOR_NAMES: [&str; 16] = [
    "black",
    "blue",
    "green",
    "cyan",
    "red",
    "magenta",
    "brown",
    "lightgray",
    "darkgray",
    "lightblue",
    "lightgreen",
    "lightcyan",
    "lightred",
    "lightmagenta",
    "yellow",
    "white",
];

/// A colour pair: DOS indexes 0..15 of the text and its background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub fg: u8,
    pub bg: u8,
}

impl Pair {
    pub const fn new(fg: u8, bg: u8) -> Pair {
        Pair { fg: fg & 15, bg: bg & 15 }
    }

    pub const fn style(self) -> Style {
        Style::new().bg(dos(self.bg)).fg(dos(self.fg))
    }

    /// `"lightcyan on blue"`, as `sn.toml` keeps it.
    pub fn name(self) -> String {
        format!("{} on {}", COLOR_NAMES[self.fg as usize], COLOR_NAMES[self.bg as usize])
    }

    /// Reads `"fg on bg"`: colour names (any case; spaces, `-` and `_` inside
    /// a name ignored, `grey` for `gray`) or numbers 0..15.
    pub fn parse(s: &str) -> Option<Pair> {
        let s = s.trim().to_ascii_lowercase();
        let (fg, bg) = s.split_once(" on ")?;
        Some(Pair::new(color_index(fg)?, color_index(bg)?))
    }
}

/// The DOS index of colour `name` (see [`Pair::parse`]).
pub fn color_index(name: &str) -> Option<u8> {
    let n: String = name.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect::<String>().replace("grey", "gray");
    if let Ok(i) = n.parse::<u8>() {
        return (i < 16).then_some(i);
    }
    COLOR_NAMES.iter().position(|c| *c == n).map(|i| i as u8)
}

/// A group of the Options > Colors dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Panel,
    Dialog,
    Menu,
    Viewer,
    KeyBar,
    QuickView,
    Progress,
    Help,
    Error,
}

/// The groups in the order the Colors dialog lists them, with their names.
pub const GROUPS: [(Group, &str); 9] = [
    (Group::Panel, "Panel"),
    (Group::Dialog, "Dialog"),
    (Group::Menu, "Menu"),
    (Group::Viewer, "Viewer"),
    (Group::KeyBar, "Key bar"),
    (Group::QuickView, "Info/Quick view"),
    (Group::Progress, "Progress"),
    (Group::Help, "Help"),
    (Group::Error, "Error message"),
];

/// One colour of the screen: its key in `[colors]`, its group and name in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementInfo {
    pub el: El,
    pub key: &'static str,
    pub group: Group,
    pub label: &'static str,
}

/// All colours of the program at once, indexed by [`El`].
pub type Palette = [Pair; COUNT];

macro_rules! elements {
    ($($id:ident $f:ident $key:literal $group:ident $label:literal [$fg:literal $bg:literal];)*) => {
        /// A colour of the screen (see [`ELEMENTS`]).
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum El { $($id),* }

        /// Number of colours ([`El`]).
        pub const COUNT: usize = [$($key),*].len();

        pub const ELEMENTS: [ElementInfo; COUNT] =
            [$(ElementInfo { el: El::$id, key: $key, group: Group::$group, label: $label }),*];

        /// SN's palette (`PALETTE.PAS`): the default scheme.
        pub const SN: Palette = [$(Pair::new($fg, $bg)),*];

        $(
            #[doc = concat!("The style of `", $key, "` now.")]
            pub fn $f() -> Style {
                style(El::$id)
            }
        )*
    };
}

// SN names: `NT`, `SelectedST`, `CurNT`, `CurST`, `Rama`, `NDActive`, `NDPassive`,
// `NameLine`, `DiskInfoNT`/`ST`, `SBarNT`/`ST`, `dRama`/`dLabel`, `dInputNT`.
// Each line: the variant, its style function, its key, group, name, [text background].
elements! {
    PanelText panel_text "panel_text" Panel "Normal text" [11 1];
    PanelSelected panel_selected "panel_selected" Panel "Selected text" [14 1];
    PanelCursor panel_cursor "panel_cursor" Panel "Cursor" [0 3];
    PanelSelectedCursor panel_selected_cursor "panel_selected_cursor" Panel "Selected cursor" [14 3];
    PanelFrame panel_frame "panel_frame" Panel "Frame" [11 1];
    PanelTitle panel_title "panel_title" Panel "Title (active)" [0 3];
    PanelTitlePassive panel_title_passive "panel_title_passive" Panel "Title (passive)" [11 1];
    PanelColumns panel_columns "panel_columns" Panel "Column titles" [14 1];
    PanelInfo panel_info "panel_info" Panel "Info line" [11 1];
    PanelInfoHi panel_info_highlight "panel_info_highlight" Panel "Info line highlight" [14 1];
    DialogText dialog_text "dialog_text" Dialog "Text and frame" [0 7];
    DialogInput dialog_input "dialog_input" Dialog "Input line, focused button" [0 3];
    DialogButton dialog_button "dialog_button" Dialog "Button" [7 0];
    DialogListItem dialog_list_item "dialog_list_item" Dialog "List item name" [4 7];
    DialogListCursor dialog_list_cursor "dialog_list_cursor" Dialog "List cursor" [0 3];
    MenuText menu_text "menu_text" Menu "Normal text" [0 3];
    MenuHotkey menu_hotkey "menu_hotkey" Menu "Highlighted letter" [14 3];
    MenuSelected menu_selected "menu_selected" Menu "Selected item" [15 0];
    MenuSelectedHotkey menu_selected_hotkey "menu_selected_hotkey" Menu "Selected letter" [14 0];
    MenuDisabled menu_disabled "menu_disabled" Menu "Grey item" [8 3];
    MenuSelectedDisabled menu_selected_disabled "menu_selected_disabled" Menu "Selected grey item" [8 0];
    MenuFrame menu_frame "menu_frame" Menu "Frame" [15 3];
    ViewerText viewer_text "viewer_text" Viewer "Text" [11 1];
    ViewerTitle viewer_title "viewer_title" Viewer "Title line" [0 3];
    ViewerStatus viewer_status "viewer_status" Viewer "Hint line" [0 3];
    ViewerStatusHi viewer_status_highlight "viewer_status_highlight" Viewer "Hint line keys" [14 3];
    KeybarNumber keybar_number "keybar_number" KeyBar "Key number" [15 0];
    KeybarLabel keybar_label "keybar_label" KeyBar "Key name" [0 3];
    KeybarMessage keybar_message "keybar_message" KeyBar "Message" [15 4];
    QviewText qview_text "qview_text" QuickView "Text" [11 1];
    QviewFrame qview_frame "qview_frame" QuickView "Frame" [11 1];
    QviewTitle qview_title "qview_title" QuickView "Title (active)" [0 3];
    QviewTitlePassive qview_title_passive "qview_title_passive" QuickView "Title (passive)" [11 1];
    ProgressText progress_text "progress_text" Progress "Text and frame" [0 7];
    ProgressButton progress_button "progress_button" Progress "Button" [0 3];
    HelpText help_text "help_text" Help "Text" [0 3];
    HelpHeader help_header "help_header" Help "Header, hint keys" [15 3];
    HelpLink help_link "help_link" Help "Link" [14 3];
    HelpLinkSelected help_link_selected "help_link_selected" Help "Selected link" [14 0];
    HelpFrame help_frame "help_frame" Help "Frame" [15 3];
    ErrorText error_text "error_text" Error "Text and frame" [15 4];
    ErrorTitle error_title "error_title" Error "Title" [14 4];
    ErrorButton error_button "error_button" Error "Button" [0 7];
}

impl El {
    pub fn info(self) -> &'static ElementInfo {
        &ELEMENTS[self as usize]
    }

    /// The colour by its key in `[colors]`.
    pub fn by_key(key: &str) -> Option<El> {
        ELEMENTS.iter().find(|e| e.key == key).map(|e| e.el)
    }
}

/// A ready-made set of all colours (Options > Colors > Schemes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    /// SN's own colours (the default).
    #[default]
    Sn,
    /// FAR Manager's: blue panels, white on cyan menus, black on grey lists.
    Far,
    /// Light text on black.
    Black,
}

/// The schemes: the value of `[colors] scheme` and the name in the dialog.
pub const SCHEMES: [(Scheme, &str, &str); 3] =
    [(Scheme::Sn, "sn", "SN (default)"), (Scheme::Far, "far", "FAR (blue)"), (Scheme::Black, "black", "Black")];

impl Scheme {
    pub fn key(self) -> &'static str {
        SCHEMES.iter().find(|s| s.0 == self).map_or("sn", |s| s.1)
    }

    pub fn by_key(key: &str) -> Option<Scheme> {
        SCHEMES.iter().find(|s| s.1.eq_ignore_ascii_case(key.trim())).map(|s| s.0)
    }

    /// All colours of the scheme.
    pub fn palette(self) -> Palette {
        let mut p = SN;
        // (colour, text, background)
        let edits: &[(El, u8, u8)] = match self {
            Scheme::Sn => &[],
            // FAR's defaults (far/palette.cpp) where they differ from SN's.
            Scheme::Far => &[
                (El::DialogButton, 0, 7),
                (El::DialogListItem, 0, 7),
                (El::DialogListCursor, 15, 0),
                (El::MenuText, 15, 3),
                (El::MenuDisabled, 8, 3),
                (El::MenuSelectedDisabled, 7, 0),
                (El::KeybarNumber, 7, 0),
                (El::ErrorTitle, 15, 4),
                (El::HelpLinkSelected, 15, 0),
                (El::HelpFrame, 0, 3),
            ],
            Scheme::Black => &[
                (El::PanelText, 7, 0),
                (El::PanelSelected, 14, 0),
                (El::PanelCursor, 0, 7),
                (El::PanelSelectedCursor, 14, 7),
                (El::PanelFrame, 7, 0),
                (El::PanelTitle, 0, 7),
                (El::PanelTitlePassive, 7, 0),
                (El::PanelColumns, 14, 0),
                (El::PanelInfo, 7, 0),
                (El::PanelInfoHi, 14, 0),
                (El::DialogText, 15, 8),
                (El::DialogInput, 0, 7),
                (El::DialogListItem, 14, 8),
                (El::DialogListCursor, 0, 7),
                (El::MenuText, 0, 7),
                (El::MenuHotkey, 4, 7),
                (El::MenuDisabled, 8, 7),
                (El::MenuFrame, 0, 7),
                (El::ViewerText, 7, 0),
                (El::ViewerTitle, 0, 7),
                (El::ViewerStatus, 0, 7),
                (El::ViewerStatusHi, 4, 7),
                (El::KeybarNumber, 7, 0),
                (El::KeybarLabel, 0, 7),
                (El::QviewText, 7, 0),
                (El::QviewFrame, 7, 0),
                (El::QviewTitle, 0, 7),
                (El::QviewTitlePassive, 7, 0),
                (El::ProgressText, 15, 8),
                (El::ProgressButton, 0, 7),
                (El::HelpText, 7, 0),
                (El::HelpHeader, 15, 0),
                (El::HelpLink, 14, 0),
                (El::HelpLinkSelected, 0, 7),
                (El::HelpFrame, 15, 0),
            ],
        };
        for &(el, fg, bg) in edits {
            p[el as usize] = Pair::new(fg, bg);
        }
        p
    }
}

thread_local! {
    /// The colours drawing uses now on this thread; [`crate::app::App::draw`] sets
    /// the app's own before it draws (so a worker thread draws with them too).
    static PALETTE: std::cell::Cell<Palette> = const { std::cell::Cell::new(SN) };
}

/// Makes `p` the colours of the drawing on this thread.
pub fn set_palette(p: &Palette) {
    PALETTE.with(|c| c.set(*p));
}

/// The colours drawing uses now on this thread.
pub fn palette() -> Palette {
    PALETTE.with(|c| c.get())
}

/// The style of colour `el` now.
pub fn style(el: El) -> Style {
    PALETTE.with(|c| c.get()[el as usize]).style()
}

const GROUP1: &str = ";<A>;<H>;<a>;<T>;<X>;pas;asm;inc;c;cpp;sym;a80;db;dw;h;prj;";
const GROUP2: &str = ";.;<d>;<W>;bbs;doc;txt;ctl;diz;ini;hlp;nfo;new;rus;me!;me;now;\
frm;app;his;!!!;lst;cfg;rlz;faq;rul;log;$w;$w!;tic;hdr;lyr;!!!;\
bbs;rtf;m3u;alb;sng;dis;htm;eng;en;ru;";
const GROUP3: &str = ";<!>;<I>;<S>;<M>;<F>;<m>;mod;xm;voc;wav;s3m;mp1;mp2;mp3;mid;mtm;\
dmf;ult;669;nst;wow;okt;ptm;ams;mdl;m15;cda;smp;iff;it;vqf;au;lqt;lqm;wma;aac;raw;vtx;";
const GROUP4: &str = ";tmp;$$$;bak;swp;old;b$$;";
const GROUP5: &str = ";<P>;<+>;<G>;<U>;<$>;<Y>;pcx;bmp;pic;gif;rle;ico;jpg;psd;raw;avi;\
fli;flc;scr;tga;tif;lbm;iff;cel;bbm;pcc;pnm;pbm;pgm;ppm;png;mpe;jpe;mpg;xpc;mov;qt;xpv;";
/// Executables (`gexe`).
pub const GEXE: &str = ";exe;com;bat;<B>;";
/// Archives (`garc`).
pub const GARC: &str = ";<Z>;zxz;$z;arj;zip;rar;lha;ha;arc;cab;$z0;$z1;$z2;$z3;$z4;$z5;$z6;$z7;$z8;$z9;";
/// Images (`pr1`).
pub const GIMG: &str = ";trd;fdi;fdd;scl;tap;";

pub fn in_group(group: &str, ext: &str) -> bool {
    if ext.contains(';') {
        return false;
    }
    group.contains(&format!(";{ext};"))
}

/// Foreground colour of a PC file by extension and size (`Col`); `ext` is lowercase.
/// `None`: the file is in no group and has the panel's own text colour (`panel_text`).
pub fn file_color(ext: &str, size: u64) -> Option<Color> {
    let e = if ext.is_empty() { "." } else { ext };
    let mut c = None;
    for (g, col) in [(GROUP1, 11), (GROUP2, 7), (GROUP3, 13), (GROUP4, 11), (GROUP5, 14), (GEXE, 10)] {
        if in_group(g, e) {
            c = Some(dos(col));
        }
    }
    if size == 6912 {
        c = Some(dos(14));
    }
    if in_group(GARC, e) {
        c = Some(dos(12));
    }
    if in_group(GIMG, e) {
        c = Some(dos(15));
    }
    if (e == "xpc" && size == 18432) || (e == "$c" && (size == 6929 || size == 18449)) {
        c = Some(dos(14));
    }
    c
}
