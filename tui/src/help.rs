//! The help window (F1), as FAR's: topics with links between them. The
//! contents page starts with the program's name, version and copyrights, then
//! the help file index; the keyboard reference is generated from the key map.
//!
//! Topic text is kept here; `~text~@topic@` in a line is a link to `topic`.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::Action;
use crate::config::Config;
use crate::keymap::{self, KeySpec};
use crate::layout::{self, truncate, width};
use crate::panel::{PanelMode, SortMode};
use crate::theme;

/// Text rows of the window (the window is `ROWS + 3` high: borders and the hint line).
pub const ROWS: usize = 20;
const WIDTH: u16 = 78;
/// Widest text line of a topic.
pub const TEXT_WIDTH: usize = 74;
const KEY_COL: usize = 24;

/// The years of the original ZX Spectrum Navigator (its about screen).
const SN_YEARS: &str = "1997-2003";


/// The program's version as it is published: `2.0` for 2.0.0, `2.0.10` as it is.
pub fn version() -> String {
    let v = env!("CARGO_PKG_VERSION");
    match v.strip_suffix(".0") {
        Some(s) if s.matches('.').count() == 1 => s.to_string(),
        _ => v.to_string(),
    }
}

/// The program, its version and copyrights (the help's header, the About window).
pub fn about_lines() -> Vec<String> {
    vec![
        format!("Spectrum Navigator {}", version()),
        "File manager for Sinclair and compatible computer images".to_string(),
        String::new(),
        "Copyright \u{a9} 2026 Faster".to_string(),
        format!("Based on ZX Spectrum Navigator (zxsn.ru) \u{a9} RomanRom2 {SN_YEARS}"),
    ]
}

const DESCRIPTIONS: &[(Action, &str)] = &[
    (Action::Help, "This help"),
    (Action::Menu, "Menu bar: Left, Files, Commands, Options, Right"),
    (Action::Quit, "Exit (in the viewer, windows: close)"),
    (Action::Drives(crate::app::Side::Left), "Drive menu of the left panel"),
    (Action::Drives(crate::app::Side::Right), "Drive menu of the right panel"),
    (Action::Up, "Cursor up"),
    (Action::Down, "Cursor down"),
    (Action::Left, "Previous column"),
    (Action::Right, "Next column"),
    (Action::PgUp, "Page up"),
    (Action::PgDn, "Page down"),
    (Action::Home, "First item"),
    (Action::End, "Last item"),
    (Action::Enter, "Open folder or image / go to found file"),
    (Action::Parent, "Leave folder or image"),
    (Action::Reread, "Re-read the panel from disk"),
    (Action::Tab, "Switch panel"),
    (Action::Mark, "Select file and move down"),
    (Action::SwapPanels, "Swap the two panels"),
    (Action::History, "History of folders and images"),
    (Action::ComparePanels, "Compare panels: select the files that differ"),
    (Action::MarkInvert, "Invert the selection of the files"),
    (Action::MarkAll, "Select all files"),
    (Action::MarkUp, "Select file and move up"),
    (Action::MarkDown, "Select file and move down"),
    (Action::MarkMask, "Select by mask"),
    (Action::UnmarkMask, "Unselect by mask"),
    (Action::Sort(SortMode::Name), "Sort by name (again: reversed)"),
    (Action::Sort(SortMode::Ext), "Sort by extension"),
    (Action::Sort(SortMode::Size), "Sort by size"),
    (Action::Sort(SortMode::Date), "Sort by date, newest first"),
    (Action::Sort(SortMode::Unsorted), "Unsorted"),
    (Action::Find, "Find files in subfolders"),
    (Action::LocalFind, "Find in the panel"),
    (Action::FindNext, "Viewer: find next (F7 searches)"),
    (Action::RunEmulator, "Run the file in the emulator ([emulator])"),
    (Action::View, "View file"),
    (Action::ViewAlt, "View file as text"),
    (Action::EditParams, "File parameters / +3DOS header (viewer: next mode)"),
    (Action::Copy, "Copy"),
    (Action::CopyRaw, "Copy without Hobeta header (DSK: as on disk)"),
    (Action::Move, "Move to the other panel (names kept)"),
    (Action::RenameOnly, "Rename the file under the cursor in place"),
    (Action::Compact, "Move files in image / make folder (PC, SD, BS-DOS)"),
    (Action::Delete, "Delete"),
    (Action::Label, "Disk label"),
    (Action::NewImage, "New image (TRD, TAP, DSK, MGT, SAD, MDV and more)"),
    (Action::QuickView, "Quick view in the other panel (again: off)"),
    (Action::InfoPanel, "Info panel in the other panel (again: off)"),
    (Action::PanelMode(PanelMode::Brief), "Panel mode: Brief"),
    (Action::PanelMode(PanelMode::Medium), "Panel mode: Medium"),
    (Action::PanelMode(PanelMode::Full), "Panel mode: Full"),
    (Action::PanelMode(PanelMode::Wide), "Panel mode: Wide"),
    (Action::MkDir, "Make folder"),
    (Action::TrdClean, "TRD: zero unused sectors"),
    (Action::TrdPack, "TRD: pack and truncate"),
    (Action::ToggleHobeta, "Hobeta <-> raw file"),
    (Action::SaveSetup, "Save setup to sn.toml (FAR's Save setup)"),
    (Action::Colors, "Colors of the screen (Options > Colors)"),
    (Action::Backspace, "Delete character (dialogs)"),
    (Action::Cancel, "Cancel / close"),
];

/// The notes under the key table.
const KEY_NOTES: &[&str] = &[
    "",
    "Without F-keys or Alt (e.g. a remote desktop): press Esc, then",
    "  1..9, 0 for F1..F10, or a letter for Alt+letter (Esc Esc = Esc).",
    "Alt+F1, Alt+F2 taken by the desktop (GNOME, KDE, Xfce): the drive menu",
    "  is also F10, Left or Right, Change drive.",
    "Ctrl+X (or the window's close button) quits. F10 and Esc always close",
    "  windows, the menu and the viewer; that cannot be remapped.",
    "Keys can be changed in the ~config file~@config@, section [keys].",
    "See also: ~Mouse~@mouse@, ~Menu (F10)~@menu@.",
];

struct Topic {
    id: &'static str,
    title: &'static str,
    text: &'static [&'static str],
}

/// The topics in the order of the index (`keys` is generated, its text is the notes).
const TOPICS: &[Topic] = &[
    Topic { id: "keys", title: "Keyboard reference", text: KEY_NOTES },
    Topic { id: "panels", title: "Panels", text: PANELS },
    Topic { id: "drives", title: "Drive menu", text: DRIVES },
    Topic { id: "menu", title: "Menu (F10)", text: MENU },
    Topic { id: "viewer", title: "Viewer", text: VIEWER },
    Topic { id: "basic", title: "BASIC listings", text: BASIC },
    Topic { id: "copy", title: "Copying", text: COPY },
    Topic { id: "move", title: "Moving and renaming", text: MOVE },
    Topic { id: "progress", title: "Long operations", text: PROGRESS },
    Topic { id: "newimage", title: "New image (F2)", text: NEW_IMAGE },
    Topic { id: "find", title: "Find", text: FIND },
    Topic { id: "formats", title: "Image formats", text: FORMATS },
    Topic { id: "trdos", title: "TR-DOS: TRD, SCL, FDI, FDD, UDI, TD0, Hobeta", text: TRDOS },
    Topic { id: "tape", title: "Tapes: TAP, TZX, PZX, CSW, WAV", text: TAPE },
    Topic { id: "mdr", title: "ZX Microdrive: MDR", text: MDR },
    Topic { id: "dsk", title: "+3DOS: DSK", text: DSK },
    Topic { id: "mdos", title: "Didaktik MDOS: D80, D40", text: MDOS },
    Topic { id: "bsdos", title: "MB-02 BS-DOS: MBD, MBH", text: BSDOS },
    Topic { id: "mgt", title: "+D/DISCiPLE: MGT", text: MGT },
    Topic { id: "sam", title: "SAM Coupe disks", text: SAM },
    Topic { id: "ql", title: "Sinclair QL: disks, Microdrives, QXL.WIN", text: QL },
    Topic { id: "qlwin", title: "QL hard disks: QXL.WIN", text: QLWIN },
    Topic { id: "isdos", title: "IS-DOS disks (FDI)", text: ISDOS },
    Topic { id: "opus", title: "Opus Discovery disks (OPD)", text: OPUS },
    Topic { id: "kdi", title: "Kempston Disk Interface (KDI)", text: KDI },
    Topic { id: "nex", title: "ZX Next NEX, TS-Config SPG", text: NEX },
    Topic { id: "cart", title: "Cartridges: IF2 ROM, Timex DCK", text: CART },
    Topic { id: "zip", title: "Archives: zip, tar, 7z, rar", text: ZIP },
    Topic { id: "zxart", title: "zxart.ee catalogue", text: ZXART },
    Topic { id: "vtrd", title: "vtrd.in catalogue", text: VTRD },
    Topic { id: "zxdb", title: "ZXDB catalogue", text: ZXDB },
    Topic { id: "tosec", title: "TOSEC catalogue", text: TOSEC },
    Topic { id: "zxaaa", title: "zxaaa.net catalogue", text: ZXAAA },
    Topic { id: "sinclairql", title: "sinclairql.net catalogue", text: QLDIST },
    Topic { id: "hdf", title: "IDE hard disks: HDF", text: HDF },
    Topic { id: "sd", title: "SD card images", text: SD },
    Topic { id: "config", title: "Config file", text: CONFIG },
    Topic { id: "mouse", title: "Mouse", text: MOUSE },
    Topic { id: "help", title: "How to use help", text: HOW_TO },
];

const HOW_TO: &[&str] = &[
    "The help has topics; a highlighted word is a link to another topic.",
    "",
    "  Up, Down          the link on the line above / below; with none",
    "                    on the screen there, the text scrolls a line",
    "  Right, Left       the next / previous link",
    "  Enter, a click    open the topic of the link",
    "  Backspace, Alt+F1 back to the topic before",
    "  Home, End         the top / bottom; the mouse wheel scrolls",
    "  F1                this topic",
    "  Esc, F10          close the help",
    "",
    "The bottom line of the window: click a key name to press it.",
    "Every topic ends with a link to the ~help file index~@index@.",
];

const PANELS: &[&str] = &[
    "Two panels show PC folders, disk and tape images, zip archives, SD",
    "card images and find results. Tab switches the active panel.",
    "",
    "Enter opens a folder, an image (see ~Image formats~@formats@), a .zip,",
    "  .tar, .7z, .rar or an SD image; Enter on .. or Ctrl+PgUp leaves it.",
    "  Ctrl+R re-reads.",
    "Ins, Space or Ctrl+T selects the file under the cursor; + and - select",
    "  and unselect by mask (* and ?); * (also the gray one) inverts the",
    "  selection of the files, Ctrl+A selects all files (folders stay as they",
    "  are, as in FAR); Shift+Up, Shift+Down select while moving.",
    "Ctrl+F3, F4, F5, F8, F6: sort by name, extension, size, date (newest",
    "  first), unsorted. The same key again reverses the order; the letter",
    "  in the top border shows the sort (n x s d u), a capital: reversed.",
    "  An image opens in catalog order and has no dates (Date = catalog",
    "  order there). Ctrl+1..Ctrl+4: Brief, Medium, Full, Wide",
    "  for the active panel (in the info panel or quick view: its files).",
    "  Full separates the columns with lines; TR-DOS images show Name, T,",
    "  Start, Size, Line (BASIC autostart), Sec, FT, FS (first track and",
    "  sector). Brief shows an image file's type as <B> after its name.",
    "A failed command opens a red Error window: Enter, Esc, Space or a",
    "  click close it; other keys wait. Notes: the status line.",
    "Alt+F1, Alt+F2: the ~drive menu~@drives@ of the left / right panel.",
    "Shift+Enter runs the file under the cursor (in an image: the image",
    "  file) in the emulator of the ~config file~@config@, section [emulator].",
    "Ctrl+U swaps the two panels (sources, folders, cursors, modes).",
    "Alt+F11 compares the panels: in each, the files (by name, any case,",
    "  and size; folders not) that the other lacks or has in another size",
    "  are selected; note \"N different\" or \"Panels are identical\".",
    "Alt+F12: the history, the latest first (20 folders, images, zips, SD",
    "  folders of this session); Enter goes there, an image is opened.",
    "",
    "Quick view and info panel",
    "Ctrl+Q, Ctrl+L: the other panel follows the cursor; the key again: off.",
    "  Tab goes into it: arrows, PgUp/PgDn, Home/End scroll; Tab, Esc back.",
    "  F8 changes the encoding there, F4 the mode, as in the ~viewer~@viewer@.",
    "  The wheel over it scrolls it, a click goes into it.",
    "  On an image the info panel is a set of frames: name, length, format,",
    "  files, sectors or space, and the file under the cursor.",
    "",
    "Key bar (bottom line): click a key to run its command; hold Shift,",
    "  Alt or Ctrl to see those keys.",
];

const DRIVES: &[&str] = &[
    "Alt+F1 (left panel) and Alt+F2 (right panel) open the drive menu, as",
    "in FAR. It lists the drives, then the favourite folders.",
    "",
    "Windows: every drive letter with its type (fixed, removable, network,",
    "  CD, RAM), its size and free space: C: fixed  910 G  178 G.",
    "  Type a drive letter to go there. A drive opens in the folder the",
    "  panel last left on it, else in the other panel's folder there, else",
    "  at its root.",
    "Linux: / (root), ~ (the home folder) and the mount points of disks and",
    "  network shares.",
    "",
    "Favourite folders come from the [favorites] section of the",
    "  ~config file~@config@, in its order; the first ten get the keys",
    "  1..9 and 0.",
    "",
    "Enter, a click or the hot key switches that panel there and makes it",
    "the active one; a panel inside an image, a zip or an SD image leaves",
    "it. Up/Down, Home/End move; Esc, F10 or a click outside closes.",
    "If the desktop takes Alt+F1/Alt+F2 (GNOME, KDE, Xfce): F10, Left or",
    "  Right, Change drive opens the same menu.",
    "The panel's own drive has a check mark.",
    "The last rows, from zxart.ee to sinclairql.net, show the",
    "  online catalogues in that panel: ~zxart.ee~@zxart@, ~vtrd.in~@vtrd@ (the",
    "  TR-DOS archive), ~zxaaa.net~@zxaaa@ (the ZX Spectrum demo archive),",
    "  ~ZXDB~@zxdb@ (the Spectrum Computing database), ~TOSEC~@tosec@ (the",
    "  TOSEC software set) and ~sinclairql.net~@sinclairql@ (Sinclair QL).",
];

const MENU: &[&str] = &[
    "F10 opens the menu bar: Left, Files, Commands, Options, Right.",
    "  Arrows, Enter or the highlighted letter run; Esc, F10 close.",
    "  Each item shows its current key; grey items do nothing here.",
    "  Left/Right act on that panel (Change drive: its ~drive menu~@drives@).",
    "Options > Colors: the colours (Help is a group of its own);",
    "Options > Copy settings: [x] Auto-move after delete, [x] Hobeta naming",
    "  of pieces (Space or a click toggles) and the Hobeta start address.",
    "  Options are saved with the setup (on exit, Shift+F9).",
    "  Commands, About: the program's version and copyrights.",
    "The mouse: click a title or an item; a click elsewhere closes it.",
];

const VIEWER: &[&str] = &[
    "F3 views the file under the cursor, Alt+F3 as text.",
    "  F4 switches modes (Text, Hex); Esc, F3, F10 close.",
    "  F7 searches: text (Ignore case box) or hex bytes ([x] Hex bytes,",
    "  e.g. F3 00 C9; checked at once in the Hex mode); from the current",
    "  position, round the end (\"Search wrapped\"); Shift+F7 the next match.",
    "  The mouse works in the window: the field, the boxes, Enter - OK and",
    "  Esc - Cancel are clicked.",
    "  ZX screens (.scr, .xpc, NEX screen rows) are text/hex like any data.",
    "  F8: encoding CP866, CP1251, KOI8-R, UTF-8, ZX (kept until exit);",
    "  UTF-8 text opens as UTF-8 by itself.",
    "  ZX BASIC programs open as a ~BASIC listing~@basic@ (F4: Basic, Text, Hex).",
    "  An image file shows its catalog and DSK layout (F4: Catalog, Text, Hex).",
    "  Click a hint in the bottom row to press its key.",
];

const BASIC: &[&str] = &[
    "ZX BASIC programs open as a Basic listing (F4: Basic, Text, Hex):",
    "  in any image, Hobeta $B, raw .$b! dumps and +3DOS files (.bas) on",
    "  the PC; lines as LIST shows them (up to 0x0D, numbers up to 16383).",
    "SAM Coupe BASIC (MGT/SAD/DSK, .sambasic on the PC) lists as SAM's.",
    "QL SuperBASIC (_bas, boot) is plain text.",
    "ZX81 .p/.z81 (and CODE at 16393) list as ZX81 BASIC under a header.",
];

const COPY: &[&str] = &[
    "F5 copies the selected files (or the one under the cursor) to the other",
    "panel; Alt+F5 without the Hobeta header (DSK: as on disk).",
    "F5 into an image takes image files (.scl .tap .tzx .pzx .trd .mbd ...)",
    "  apart: their files go in. Alt+F5 puts the image file in whole.",
    "Copying skips what does not fit the target: +3 and MDOS files over",
    "  65280 bytes into TR-DOS, SCL, TAP, TZX or the other of DSK/MDOS",
    "  (+3 -> MDOS, MDOS -> DSK), TZX-only blocks elsewhere. The rest is",
    "  copied; a message names what was skipped.",
    "What was copied loses its selection (as in FAR); what was not (Esc,",
    "  an error, skipped) stays selected: F5 again takes the rest. Dragging",
    "  keeps the selection.",
    "Each format's rules: see ~Image formats~@formats@. Over half a second:",
    "  a ~progress window~@progress@. Dragging files to the other panel = F5.",
];

const MOVE: &[&str] = &[
    "F6 moves to the other panel and keeps the names; F9 renames in place.",
    "  PC to PC and in one SD image the field holds the target folder (it",
    "  may be edited to another folder). Between other kinds it copies as",
    "  F5 does, then deletes in the source only what was copied whole: what",
    "  was skipped, and folders not copied whole, stay. Both panels on one",
    "  folder or image: nothing to move to (F9 renames).",
    "F8 (Del) deletes; F7 makes a folder (PC, SD, BS-DOS) or moves the files",
    "  of an image together.",
];

const PROGRESS: &[&str] = &[
    "Copy, move, delete, new IMG over 0.5 s: a progress window (file,",
    "  from, to, bars, files, bytes, time, speed). Esc asks to cancel; Yes",
    "  stops between files or drops the half-written one; images are not",
    "  touched (saved only at the end). Status: Cancelled: copied N of M.",
];

const NEW_IMAGE: &[&str] = &[
    "New image (F2): pick the format from a list (TRD SCL TAP TZX PZX MDR DSK",
    "  D80 D40 MBD MBH MGT OPD KDI, SAD and DSK - SAM disks, IMG - QL disk,",
    "  MDV, WIN - QL hard disk, IMG - SD card, HDF - IDE disk;",
    "  arrows, a letter, Enter, double click; the cursor always starts on",
    "  TRD), then the",
    "  name; its",
    "  extension is added if missing (game -> game.trd). DSK is a blank +3",
    "  disk (173K), D80/D40 a blank MDOS disk (label = name), MBD a blank",
    "  BS-DOS floppy (1.8M, label = name), MBH an MB-02 hard disk of 1, 2,",
    "  4, 8, 10 or 16 such disks in 2M slots (10 first; each labelled with",
    "  the name), MGT a blank +D disk (800K, no",
    "  label), SAD and DSK - SAM disk a blank SAM Coupe disk (800K: in a SAD",
    "  file / a plain .dsk), MDR a blank Microdrive cartridge (254 free",
    "  sectors as FORMAT leaves them, named as the file), SCL/TAP/TZX/PZX are",
    "  empty. Then TRD asks",
    "  Label (11 chars, TR-DOS shows 8) and Tracks 80/40; the QL disk",
    "  (720K) and the QL cartridge (MDV) a Label (10 chars, the name); the",
    "  SD card - size 512M..32G (2G first; Windows reserves it all at",
    "  once); WIN a volume name (20 chars) and the size 1M..64M (16M",
    "  first; in an SD image up to 32M), see ~QL hard disks~@qlwin@. Alt+L",
    "  edits the label (TRD 11, MDOS 10, MDR 10, BS-DOS 26, QL 10,",
    "  QXL.WIN 20).",
    "  HDF: size 32M..2G (64M first), a MBR and one FAT partition (FAT16,",
    "  from 512M FAT32), see ~IDE hard disks~@hdf@.",
    "  Inside an SD image the list has no SD card or HDF row.",
];

const FIND: &[&str] = &[
    "Alt+F7 finds files by mask (* and ?) in the folder of the panel and",
    "  all its subfolders (up to 1000); text without * or ? finds names",
    "  containing it (satisf = *satisf*). The results are a panel: Enter",
    "  goes to the folder of the found file, .. back to where the search",
    "  began. Nothing found: the panel stays, a message says what and where.",
    "  A long search shows the Find window (mask, folder, folders read,",
    "  found, time); Esc or [ Cancel ] stops it: the panel shows what was",
    "  found so far (cancelled), or stays with \"Find cancelled\". Stopped at",
    "  1000 the title says \"showing first 1000\".",
    "  [x] Inside images (Tab or arrows, Space, or a click; kept in sn.toml):",
    "  the files of disk and tape images found on the way are searched",
    "  too (TRD, SCL, TAP, TZX, DSK, MBD, ...; folders of BS-DOS, IS-DOS and",
    "  QLWA images too; SD card images and zip are not opened). Such a row",
    "  reads \"disk.trd > ELITE.B\": Enter opens the image on the file, F3",
    "  views it, Ctrl+L shows its info. F5 is not available on results.",
    "Alt+S finds in the panel as you type; Alt+S again: the next match.",
];

const FORMATS: &[&str] = &[
    "Images: TRD, SCL, FDI, FDD, UDI, TD0, TAP, TZX, PZX, CSW, WAV,",
    "  ZX Microdrive MDR, +3/CPC DSK, Didaktik D80/D40,",
    "  MB-02 BS-DOS MBD/MBH, +D/DISCiPLE MGT, SAM Coupe disks (.mgt .dsk",
    "  .sad), Sinclair QL disks (.img), Microdrive cartridges (.mdv) and",
    "  hard disks (QXL.WIN),",
    "  IS-DOS disks (.fdi), ZX Next .nex, TS-Config .spg, snapshots",
    "  .z80 .slt .sna .snx .sp .szx, ZX81 .p .z81 and ZX80 .o programs,",
    "  cartridges",
    "  IF2 .rom",
    "  (16K) and Timex .dck (read-only), IDE hard disks .hdf (FAT, +3e);",
    "  Hobeta files on the PC.",
    "",
    "   ~TR-DOS: TRD, SCL, FDI, FDD, UDI, TD0, Hobeta~@trdos@",
    "   ~Tapes: TAP, TZX, PZX, CSW, WAV~@tape@",
    "   ~ZX Microdrive: MDR~@mdr@",
    "   ~+3DOS: DSK~@dsk@",
    "   ~Didaktik MDOS: D80, D40~@mdos@",
    "   ~MB-02 BS-DOS: MBD, MBH~@bsdos@",
    "   ~+D/DISCiPLE: MGT~@mgt@",
    "   ~SAM Coupe disks~@sam@",
    "   ~Sinclair QL: disks, Microdrives, QXL.WIN~@ql@",
    "   ~QL hard disks: QXL.WIN~@qlwin@",
    "   ~IS-DOS disks (FDI)~@isdos@",
    "   ~Opus Discovery disks (OPD)~@opus@",
    "   ~Kempston Disk Interface (KDI)~@kdi@",
    "   ~ZX Next NEX, TS-Config SPG~@nex@",
    "   ~Cartridges: IF2 ROM, Timex DCK~@cart@",
    "   ~Archives: zip, tar, 7z, rar~@zip@",
    "   ~IDE hard disks: HDF~@hdf@",
    "   ~SD card images~@sd@",
];

const TRDOS: &[&str] = &[
    "TRD, SCL, FDI, FDD, UDI, TD0 (TR-DOS): name (8 chars), type, start,",
    "  length, sectors. F4: name, type and parameters; F9: name and type;",
    "  Alt+L the label (11 chars, TR-DOS shows 8). F7 moves the files together.",
    "  Alt+C zeroes unused sectors, Alt+P packs and truncates a TRD (also",
    "  in Files: TRD: clean unused sectors, TRD: pack and truncate).",
    "To the PC: F5 as Hobeta (name.$c), Alt+F5 as raw data. From the PC:",
    "  Hobeta by its header, others in pieces of up to 255 sectors.",
    "Alt+R on a PC file: Hobeta <-> raw file.",
    "An FDI whose sector 9 has the TR-DOS mark but invalid (mostly zeroed)",
    "  disk info (boot disks of own-format loaders) opens read-only.",
    "UDI (Unreal Speccy), TD0 (Teledisk, also packed): read-only; sectors",
    "  are found by their ID fields (any size, the first 256 bytes are read",
    "  as TR-DOS does). An IS-DOS disk opens as IS-DOS. A copy-protected,",
    "  CP/M or PC-format disk without a catalogue is refused.",
];

const TAPE: &[&str] = &[
    "TAP: the blocks with their headers: name, type, start, length.",
    "TZX: standard blocks work like TAP. Other blocks (Turbo, Pause, Text...)",
    "  copy only into another TZX; to the PC as a one-block .tzx. Flow",
    "  blocks (group, jump, loop, call, select) are never copied. A file in",
    "  Turbo blocks (a header, then Turbo data) works like a file of a TAP.",
    "PZX (Perfect ZX Tape): a ROM-speed file (pilot PULS, DATA, PAUS) is a",
    "  header or data row as in TAP: names, F3, F5 as a file, F6 rename, F8",
    "  (the row goes with its pilot and pause). Any other block (PULS, other",
    "  DATA, PAUS, BRWS, STOP, the PZXT header) is a row of its own: it",
    "  copies only into another PZX, to the PC as a one-block .pzx. The first",
    "  PZXT row cannot be deleted. F2 PZX makes an empty tape; saved files",
    "  get the ROM pulses (pilot 8063 / 3223, tail 945) and a 1 s pause.",
    "CSW (a recording as pulse lengths, versions 1 and 2): read-only. The",
    "  blocks saved by the ROM are found in it: names, F3, F5 as in TAP; those",
    "  of turbo loaders with the ROM's pilot are Turbo blocks. The rest (other",
    "  loaders, protections, damage) is a CSW row: it copies only into a TZX,",
    "  to the PC as a one-block .tzx.",
    "WAV (a sound recording of a tape, up to 128 MB): read-only, the blocks",
    "  are found as in CSW. A sound with no tape block in it stays a file.",
];

const DSK: &[&str] = &[
    "DSK (.dsk, +3DOS): NAME.EXT, type, start, length, user. F4 edits the",
    "  +3DOS header. To the PC: F5 as Hobeta (up to 65280 bytes), Alt+F5 as on",
    "  disk with its PLUS3DOS header (any size). From the PC: PLUS3DOS files",
    "  as they are, Hobeta by its header, others whole as Code (no pieces).",
    "  A disk with an irregular track layout opens read-only, so does a",
    "  directory with copy-protection decoys (only its sound files shown),",
    "  so does a disk with an invalid spec record (read as standard +3).",
    "  F4 on a program: Prog length (where the variables start), Length,",
    "  Line. Files with an AMSDOS header (CPC) show type A and the load",
    "  address; they are copied with the header.",
];

const MDOS: &[&str] = &[
    "D80/D40 (.d80 .d40, Didaktik MDOS): name (10 chars), type, start,",
    "  length, autostart line. F4: type and parameters; F9: name",
    "  and type.",
    "  From the PC: Hobeta by its header, others whole as B. To the PC: F5",
    "  as Hobeta, Alt+F5 as raw (files over 65280 bytes: raw only).",
    "  A disk formatted to fewer tracks than its image opens; one cut short",
    "  opens read-only.",
];

const MDR: &[&str] = &[
    "MDR (.mdr, ZX Interface 1 Microdrive: FUSE, Spectaculator, ZXSpin):",
    "  254 sectors of 543 bytes and a write-protect byte (shorter ones and",
    "  ones without that byte open too). Rows as on tape: name (10 chars),",
    "  type P N C B, # a PRINT file (OPEN #), ? a damaged file; start,",
    "  length, autostart line; the cartridge name is the label.",
    "F3 lists BASIC; F5/F6 copy to the PC (Hobeta, Alt+F5 raw) and to and",
    "  from TRD, SCL, TAP, TZX, DSK, D80, MBD, MGT: programs keep autostart",
    "  and variables, code its start, arrays go as TR-DOS D. F4: type and",
    "  parameters; F9: name; F8: delete (as ERASE); Alt+L: cartridge name.",
    "  Checksums are made anew; F2 makes a blank one as FORMAT does.",
    "A file with a bad checksum or a lost record is ? and is not read or",
    "  copied (the others are); such a cartridge is read-only, and so is",
    "  one with the write-protect byte set. Bad free sectors do no harm.",
    "  A cartridge never formatted (all 0xFF) opens empty and read-only.",
];

const BSDOS: &[&str] = &[
    "MBD/MBH (MB-02 BS-DOS): folders inside the image (Enter, << goes up),",
    "  on a hard disk (.mbh) its disks first. Columns as on tape; F4: type",
    "  and parameters; F9 renames (folder 26 chars); F7 makes a folder; F8",
    "  deletes a folder with all in it. F5/F6 copy folders both ways (PC,",
    "  SD, other MBD); into other images their files go, folders skipped.",
    "  Programs keep autostart and length without variables, code its",
    "  start; files over 64K go whole to PC (raw), MDOS, DSK, MBD.",
    "  A .mbh over 32M is read and written in place one 2M disk at a time.",
];

const MGT: &[&str] = &[
    "MGT (.mgt, +D/DISCiPLE): name (10 chars), type (P N C B S; Z snapshot,",
    "  * other), start, length, line. F4: type and parameters; F9: name.",
    "  Copying: programs, arrays, code as on tape; SCREEN$ -> Code. Snapshots",
    "  and other types go as they are to the PC (name.snp48k) and other MGT,",
    "  are skipped elsewhere. A SAM disk with a longer directory: read-only.",
];

const SAM: &[&str] = &[
    "SAM Coupe disks: .mgt, .dsk (800K or Extended DSK), .sad, also gzip",
    "  packed; found by content (a zip named .dsk opens as a zip). Saved",
    "  in their own format, gzip unpacked. SAM files (start column SAM BAS,",
    "  SAM CODE, SAM SCR$...): to the PC without the 9-byte header and the",
    "  sector tail (name.samcode), to MGT disks as they are, skipped",
    "  elsewhere. Extended DSK with odd or missing tracks: read-only.",
];

const QL: &[&str] = &[
    "QL (.img with QL5A, Sinclair QL QDOS): name (36 chars), type (DAT,",
    "  EXE, REL, DIR), length, data space. F4: type and data space; F9:",
    "  name; Alt+L: label. To the PC (F5 = Alt+F5): data as it is, EXE and",
    "  REL with a Q-emuLator header; from the PC that header or an XTcc",
    "  tail gives the type back. QL files go to other QL disks, the PC and",
    "  SD only; Spectrum files go into a QL disk as data (the Alt+F5 bytes,",
    "  game.$c -> game_c). F5 of a QL disk file into a QL disk takes its",
    "  files. A disk with a level-2 directory: read-only; copies skip such",
    "  directories and damaged files (?), and say so.",
    "QL Microdrive (.mdv, QLay: 255 sectors): as a QL disk (rows, F3, F4,",
    "  F6, F8, F9, Alt+L the cartridge name, copying); checksums are kept.",
    "QL hard disk (QXL.WIN): folders, written as SMSQ/E does, see",
    "  ~QL hard disks: QXL.WIN~@qlwin@.",
];

const QLWIN: &[&str] = &[
    "QL hard disk (QXL.WIN, QLWA: QPC2, QL-SD, Q68, SMSQmulator, sQLux;",
    "  any name, found by content). Folders are level-2 directories: Enter",
    "  opens one, << goes up; rows show names without the folder's prefix",
    "  (the disk keeps the whole name, docs_old_readme_txt, 36 chars).",
    "Reading: F3; F5 to the PC (EXE, REL with a Q-emuLator header), SD and",
    "  QL disks; folders go to the PC, SD and another QXL.WIN whole.",
    "Writing, as SMSQ/E does: F5 / F6 into it from the PC (a Q-emuLator",
    "  header or XTcc tail gives the type back; PC folders with all they",
    "  hold), from QL disks, Microdrives, other hard disks (with folders)",
    "  and Spectrum images (as data). F7 makes a folder: what in the folder",
    "  starts with its name and _ goes into it; a name starting with a",
    "  folder's name and _ goes into that folder. F9 renames; a folder's",
    "  whole content is renamed with it, and it takes in the files (not",
    "  folders) starting with its new name; the status says what moved.",
    "  F8 deletes, a folder with all it",
    "  holds. F4 type and data space; Alt+L the volume name (20 chars).",
    "  Free space comes from the free group chain; nothing is lost.",
    "Up to 32M the disk is held in memory and saved whole; a larger one is",
    "  read and written in place: only the changed groups, the map and the",
    "  header, refused if the file changed meanwhile. Do not write a disk",
    "  that QPC2, sQLux or another emulator has open at the same time.",
    "Read-only: a disk the opening check finds damaged (a group in two",
    "  chains, a broken free chain, a damaged entry, folders too deep: the",
    "  panel title says [read-only]), and a disk inside a .zip.",
    "F2 WIN makes a blank one: volume name, size 1M..64M (16M first).",
];

const ISDOS: &[&str] = &[
    "IS-DOS (Iskra Soft DOS, ZX Spectrum and ATM) in an FDI file (sectors",
    "  of 1024 bytes, five per track, boot sector 18 5E) or an IMG of its",
    "  blocks one after another (sv_image.com; a hard disk partition too).",
    "  Read-only. Deleted files show as deleted; the free space comes from",
    "  the allocation map. Ctrl+L on a file: date, attributes, checksum",
    "  (ok, wrong: changed after it was written, none).",
    "Enter opens the disk as a list of files; folders are folders (Enter",
    "  goes in, the .. row up). Columns: Name.Ext, T (C: a code file with a",
    "  load address), Start (that address), Length, Date (of creation).",
    "F3 shows a file as it is. F5 / Alt+F5 copy files and folders out to the",
    "  PC or an SD image as raw bytes (NAME.EXT, cp866 names kept).",
    "  Into other Spectrum images only a code file with a load address goes",
    "  (CODE at that address); the rest is skipped (not for this image).",
    "Nothing is written into the disk: copy in, delete, rename, F4, label",
    "  say Image is read-only. A file whose blocks lie past the end of the",
    "  image (a cut FDI, a disk in two files) cannot be read.",
];

const OPUS: &[&str] = &[
    "Opus Discovery (Opus Supplies, 1984) disk images .opd (also .opu): the",
    "  sectors of 256 bytes one after another, 18 a track, 40 or 80 tracks,",
    "  one or two sides. Enter opens it as a list of files, the free",
    "  space is what the directory and the files leave of the disk. F2: OPD,",
    "  40x1, 80x1 or 80x2 (the label is the file name).",
    "Columns: Name, T (P program, N number array, C character array, B code,",
    "  D a data file without a tape header), Start (code address), Length,",
    "  Line (autostart line of a program). Ctrl+L: the sectors of a file.",
    "F3 lists a program as BASIC, other files as text or hex. F5 / Alt+F5:",
    "  to the PC or into other Spectrum images as tape-style files (BASIC",
    "  with its line, CODE at its address, arrays); a data file goes out as",
    "  raw bytes (name.$d!) and is skipped by other Spectrum images.",
    "Writing: F5 in (a new file goes into the largest free gap; a TR-DOS or",
    "  tape file gets the tape header), F6 rename, F8 delete (the directory",
    "  closes up), F7 closes the gaps, F4 type and parameters, Alt+L label.",
    "  Disk or directory full are reported; names are unique.",
];

const KDI: &[&str] = &[
    "Kempston Disk Interface disk images .kdi (the interface is also sold as",
    "  Sandy DISCO / FDD, its DOS is KDOS; Watford SP-DOS disks share the",
    "  layout): an Extended DSK of 80 tracks, 2 sides, 10 sectors of 512",
    "  bytes, a block is 1K. Also found by content in a .dsk. Enter opens it",
    "  as a list of files. F2: KDI (80x2, the label is the file name).",
    "Columns: Name, T (P program, N number array, C character array, B",
    "  code), Start (code address), Length, Line (autostart line of a",
    "  program). Ctrl+L: the label, the free blocks, the blocks of a file.",
    "F3 lists a program as BASIC, other files as text or hex. F5 / Alt+F5:",
    "  to the PC or into other Spectrum images as tape-style files (BASIC",
    "  with its line, CODE at its address); F5 on a .kdi takes it apart.",
    "Writing: F5 in (a new file goes into the first free run of blocks that",
    "  holds it, up to 64K),",
    "  F6 rename, F8 delete, F7 closes the gaps, F4 type and parameters,",
    "  Alt+L label. Disk or directory full are reported; names are unique.",
    "  Written as K-DOS 2.1 does (with the hash table of the names), checked",
    "  on sample disks only: not tried on a real KDOS machine.",
];

const NEX: &[&str] = &[
    "ZX Next .nex: F3 shows its header; Enter: rows (header, screens, banks),",
    "  read-only; F5 copies rows out (to the PC as raw .bin, elsewhere CODE).",
    "TS-Config .spg: Enter: header, blocks (page, address, length, packing),",
    "  read-only; F3: the header, a block; MegaLZ and Hrust blocks unpacked;",
    "  F5: to the PC its data (block003_p05_5b00.bin), elsewhere CODE there.",
    "Snapshots .z80 .slt .sna .snx .sp .szx: Enter: rows registers, screen,",
    "  RAM pages (SLT: also level N rows, the SLT loading screen);",
    "  read-only; F3: registers as text, the screen and pages as hex/text;",
    "  F5: to the PC registers.txt, screen.scr, page5_4000.bin; elsewhere",
    "  CODE (screen at 16384, pages at their address, others at 49152).",
    "  SLT level rows (unpacked) go to the PC as level1.bin. SP: 48K, VGASpec.",
    "ZX81 .p .z81, ZX80 .o: Enter: rows system variables, program, display,",
    "  variables; read-only; F3: sysvars table, BASIC listing, display text;",
    "  F5: to the PC sysvars.bin, program.bin ...; elsewhere CODE at 16393.",
];

const CART: &[&str] = &[
    "IF2 cartridge .rom (16384 bytes): Enter: row rom, read-only; F3 info,",
    "  F4 hex; F5 copies it out (to the PC as cart.rom, elsewhere CODE at 0).",
    "Timex .dck: Enter: its 8K chunks with data (dock 0, exrom 1, home 0),",
    "  read-only; F3 on the file: the bank map; F5: to the PC 8192 bytes",
    "  (dock0.bin), elsewhere CODE at the chunk address.",
];

const ZIP: &[&str] = &[
    "Zip: Enter opens a .zip as a read-only folder; Enter on an image in it",
    "  opens the image for everything as usual, and changes are saved back",
    "  into the archive (other files kept as they are).",
    "Tar (ustar, GNU, PAX; not .tar.gz) opens the same way, but read-only",
    "  throughout: images in it open read-only too.",
    "7z and RAR (RAR 1.5 to 5) open read-only the same way; a file is",
    "  unpacked when it is read. Archives with a password are not read.",
];

const ZXART: &[&str] = &[
    "zxart.ee, the online catalogue of ZX Spectrum software, as a read-only",
    "  panel: the last row of the ~drive menu~@drives@ (Alt+F1, Alt+F2).",
    "  The title shows the path: zxart.ee/SAM Coupe/Games/A/.",
    "The root: a folder per platform (ZX Spectrum, Next, SAM, QL, ZX80, ZX81,",
    "  TS-Config, ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter).",
    "  A platform holds the top categories it has programs in (the count in",
    "  the size column), a category letter folders (# 0-9 A..Z), a letter",
    "  its programs as Title (year)(authors), a program the files of all",
    "  its releases, named as in a dump of the site: (EN)(128K).tap,",
    "  [a ...] another release, [h ...] a hack, [tr RU ...] a translation.",
    "  A release with loaders or data files is a folder of its own files.",
    "  Texts and pictures are left out. # holds symbols and other alphabets",
    "  (titles starting with : ; = ? only Alt+F7 finds). Sold releases and",
    "  those without a file are left out. Programs whose hardware the site",
    "  does not give are in no platform (Alt+F7 at the root finds them).",
    "  Ctrl+F3..Ctrl+F6 sort as in PC folders; unsorted is the site's order.",
    "Enter opens, .. goes up (at the top: back to the PC folder); Ctrl+R",
    "  or the drive menu's row chosen asks the site again; Alt+F7",
    "  searches programs by title (in a platform: its programs only).",
    "F5: a file, a folder, a release or a whole program (as a folder of",
    "  its name) into a PC folder or an SD image; into another image its",
    "  files, as PC files go. Each release is downloaded once and kept in a",
    "  cache (256 MB, the files used longest ago go first): the temporary",
    "  folder, ~/.cache/spectrum-navigator/zxart on Linux.",
    "F5 on a platform, category or letter (marked ones too) into a PC folder",
    "  or an SD image: asks Copy N programs, then copies them one by one as",
    "  Platform/Category/Letter/Title (year)(authors)/files. Esc stops between",
    "  files (what is copied stays); F5 again skips programs whose files are",
    "  all there and goes on. Sold releases and those without a file are",
    "  named at the end.",
    "F3 views a file; Enter on an image opens its copy in the cache,",
    "  read-only (<< comes back; F5 it to a PC folder to change it).",
    "  Ctrl+L: year, authors, category, status, description; release details.",
    "A list cut short says Showing N of M in the status line.",
    "Loading is a ~long operation~@progress@: Esc cancels. Proxies: HTTPS_PROXY,",
    "  HTTP_PROXY, ALL_PROXY, NO_PROXY; on Windows else the system proxy.",
    "  F2, F4, F6..F9, Alt+L are refused.",
];

const VTRD: &[&str] = &[
    "vtrd.in, Virtual TR-DOS (the archive of TR-DOS software), as a read-only",
    "  panel: the row after zxart.ee in the ~drive menu~@drives@ (Alt+F1, Alt+F2).",
    "  The title shows the path: vtrd.in/Games/A/.",
    "The root: System, Demoz, Games, Press, GS (the site's menu order).",
    "  Games: Russian games, Demo versions, Translations, Remixes, 0-9 and",
    "  A..Z (the site's lists); a row is a title, a zip of a disk image.",
    "  The size shown is the disk image (sectors x 256), not the zip.",
    "  Press: e-zines by the first letter of the name (# 0-9 A..Z), a folder",
    "  per magazine, a zip per issue.",
    "  System: a folder per category, a program (zip) per row. GS: General",
    "  Sound programs in one list. Ctrl+L shows author, year, description.",
    "  Demoz: Russian and Other (lists of demos), then a folder per year with",
    "  its parties; a party folder holds one zip of all its works.",
    "  Pictures (png galleries from zxart.ee) and the other pages of the",
    "  site (updates, books, utilities, emulators) are not shown.",
    "Each list is one page of the site, read when the folder opens and kept",
    "  until Ctrl+R or the drive menu's row reads it again. Titles in UTF-8",
    "  or CP1251.",
    "Enter downloads the zip into a cache (shared with zxart.ee, in its",
    "  vtrd folder) and opens it read-only; << comes back. An image inside",
    "  opens read-only too. F3 views the zip.",
    "F5: a zip into a PC folder or SD image; into another image as a PC",
    "  file. On a folder (marked ones too): asks Copy N files, then copies",
    "  them one by one as Games/A/NAME.ZIP; files there already are skipped.",
    "Alt+F7 searches titles: in the section the panel is in, under Press the",
    "  magazines, else in all games (31 pages the first time).",
    "Ctrl+L: publisher, release, size, file, cache; details of the release",
    "  page once a file was downloaded. Ctrl+F3..Ctrl+F6 sort as in PC folders.",
    "Loading is a ~long operation~@progress@: Esc cancels. Proxies as for",
    "  ~zxart.ee~@zxart@. F2, F4, F6..F9, Alt+L are refused.",
];

const ZXDB: &[&str] = &[
    "ZXDB, the open Spectrum Computing database, as a read-only panel: the",
    "  last row of the ~drive menu~@drives@ (Alt+F1, Alt+F2). The title shows the",
    "  path: ZXDB/ZX Spectrum 48K/H/.",
    "The lists come from a local index of ZXDB's MySQL dump (github.com/",
    "  zxdb/ZXDB). The first opening downloads it (27 MB, the progress",
    "  window shows it, Esc stops); the index (about 1.5 MB, built in a",
    "  few seconds) stays in the cache, later starts need no network.",
    "  Ctrl+R at the root downloads it again. Ctrl+L at the root",
    "  shows its date, the programs and the files.",
    "The root: machines (48K, 128K, Pentagon and Scorpion, Next and ZX-UNO,",
    "  Timex, ZX80 and ZX81, other), then the letters # 0-9 A..Z (# for",
    "  titles that start with a symbol), then programs Title (year)(publisher).",
    "  A program holds the files of its releases as ZXDB lists them: tape and",
    "  disk images, snapshots, archives. Programs whose distribution is denied",
    "  or that were never released have no files; the status line says why.",
    "Enter downloads a file into the cache (shared, in its zxdb folder) and",
    "  opens it read-only; << comes back. F3 views it. Files come from",
    "  zxinfo.dk/media, else spectrumcomputing.co.uk, else worldofspectrum.org.",
    "  A page asking for a browser check instead of the file is not saved:",
    "  Cannot download: the site asks for a browser check.",
    "F5: files, programs, letters, machines (the root too) into a PC folder",
    "  or SD image; into another image as PC files. A folder asks Copy N",
    "  programs, then copies Machine/Letter/Title (year)(publisher)/file",
    "  from the level picked; Esc stops, F5 again skips what is there.",
    "  A program with no files to give gets its folder all the same, empty.",
    "  Two files are downloaded at a time, at most 8 requests a second in all;",
    "  on HTTP 429/503 it waits (Retry-After, else 2 s doubling to 60 s),",
    "  asks again, and after repeated ones goes on with one file at a time.",
    "  The window shows the bytes downloaded and the speed.",
    "Alt+F7 searches titles in the index: in the machine the panel is in,",
    "  else in all machines (the first 5000).",
    "Ctrl+L: year, publisher, authors, genre, machine, status, ZXDB id; for a",
    "  file the type, machine and release.",
    "F2, F4, F6..F9, Alt+L are refused: ZXDB is read-only.",
];

const TOSEC: &[&str] = &[
    "TOSEC, the Tosec set of ZX Spectrum software (the September 2023 mirror",
    "  on archive.org), as a read-only panel: a row of the ~drive menu~@drives@",
    "  (Alt+F1, Alt+F2). Files are named by the TOSEC naming convention:",
    "  Title (year)(publisher)(machine)(country)(language)[flags].ext.",
    "The root: Sinclair, then the machines QL, ZX Spectrum, ZX81 (as in the",
    "  TOSEC tree; QL and ZX81 are the 2012 sets, one zip each, ZX80 has no",
    "  set open to download), then the categories (Games, Demos, Music...),",
    "  then the letters # 0-9 A..Z, then a folder per title, then its files.",
    "  The title row shows how many files it holds, a file its size.",
    "A category is read the first time it is opened (its list of files from",
    "  archive.org: Games takes about half a minute and 23 MB, the progress",
    "  window shows it, Esc stops); the list stays in the cache, later starts",
    "  need no network. Ctrl+R at the root reads the categories again and drops",
    "  the lists, inside a category it reads that category's list again.",
    "  Ctrl+L shows the date of a list, the titles and the files.",
    "Enter downloads an image (or zip) into the cache (shared, in its tosec",
    "  folder) and opens it read-only; << comes back. F3 views any file.",
    "F5: files, titles, letters, categories (the root too) into a PC folder or",
    "  SD image; into another image as PC files. A folder asks Copy N titles",
    "  (files, bytes), then copies Category/Letter/Title/file from the level",
    "  picked; Esc stops, F5 again skips what is there. A title with no files",
    "  gets its folder, empty. Five files are downloaded at a time (archive.org",
    "  takes each out of a large zip, seconds a file), at most 8",
    "  requests a second in all; on HTTP 429/503 it waits and asks again, as",
    "  in ~ZXDB~@zxdb@.",
    "Alt+F7 searches titles in the category the panel is in.",
    "F2, F4, F6..F9, Alt+L are refused: TOSEC is read-only.",
];

const QLDIST: &[&str] = &[
    "sinclairql.net, the Sinclair QL programs of THE DISTRIBUTION (the QL",
    "  Preservation Project), as a read-only panel: the last row of the",
    "  ~drive menu~@drives@ (Alt+F1, Alt+F2).",
    "The root: Games (a zip a game) and Programs (zips in the folders of the",
    "  set: CLUBQL, GRAPHICS, PSION, UTILS...). The other parts of the set",
    "  (documents, magazines, disk images) are on the site only.",
    "The site keeps it all in one zip of 3 GB. sn reads only its list of files",
    "  (2 MB, once; it stays in the cache) and then each file by itself.",
    "  Ctrl+R reads the list again: the site's zip changes with each version.",
    "Enter downloads a zip into the cache (in its sinclairql folder) and opens",
    "  it read-only; << comes back. F3 views any file.",
    "F5: files or folders (marked ones too) into a PC folder or SD image; into",
    "  another image files as PC files. A folder asks Copy N files; Esc stops,",
    "  F5 again skips what is there; a file that fails is named at the end.",
    "Alt+F7 searches names in the folder the panel is in and below it.",
    "F2, F4, F6..F9, Alt+L are refused: sinclairql.net is read-only.",
];

const ZXAAA: &[&str] = &[
    "zxaaa.net, the ZX Spectrum demo archive, as a read-only panel: a",
    "  row of the ~drive menu~@drives@ (Alt+F1, Alt+F2). The title shows the path:",
    "  zxaaa.net/Groups/AIG/.",
    "The root follows the site's menu: Demos, Gifts, Cracktros (its database",
    "  gallery: about 12000, 1300 and 2800 titles), then Groups and Intros (a",
    "  folder per group, as the site's lists name them) and Discs (a folder per",
    "  collection). A gallery shows letter folders (# 0-9 A..Z by the first",
    "  character of the title); making them reads all its pages (500 titles a",
    "  page: Demos 25 pages, about 4 minutes; the window counts Pages N of M).",
    "  A file is named by its title and the file's own extension (New Music",
    "  1.zip); the Info column shows the year. A group holds zip, rar, 7z, trd,",
    "  scl, tap, tzx files. The site lists no sizes. Ctrl+L: title, year,",
    "  author, party, city, file name, address, cache.",
    "Each folder is one page (a gallery: all its pages, Pages N of M).",
    "  A page is kept until Ctrl+R or the drive menu's row reads it again.",
    "  Files are taken four at once with no pause; failed requests are asked",
    "  again after 2, 4 and 8 s, as for ~zxart.ee~@zxart@. A gallery file comes",
    "  by a link of the page that expires: if the site refuses it (or sends a",
    "  page), the list page is read again for a fresh link, once.",
    "Enter downloads a file into the cache (in its zxaaa folder) and opens it",
    "  read-only; << comes back. F3 views it.",
    "F5: files into a PC folder or SD image; into another image as PC files.",
    "  On folders (marked ones too): asks Copy N files, then copies them one",
    "  by one as Demos/A/Title.zip or Groups/Group/Title.zip; files there",
    "  already are skipped, a file or page that fails is named at the end.",
    "  Copying a whole list reads all its pages first (79 groups take about 15",
    "  minutes); Esc stops, F5 again goes on.",
    "Alt+F7 searches titles in the pages read so far: in the group or gallery",
    "  the panel is in, else in all of them (no page is asked for).",
    "Loading is a ~long operation~@progress@: Esc cancels. F2, F4, F6..F9, Alt+L are",
    "  refused: zxaaa.net is read-only.",
];

const HDF: &[&str] = &[
    "HDF (.hdf, RS-IDE header: Fuse, ZEsarUX, EightyOne, hdfmonkey): the",
    "  sectors of an IDE disk behind a 128-byte header (revision 1.0 or 1.1,",
    "  geometry and model from the IDENTIFY block). F3 on the file shows the",
    "  header and what is in it.",
    "FAT volume (esxDOS, DivIDE, DivMMC): opens like an ~SD card image~@sd@:",
    "  read, write, F7, F8, create (F2, HDF: 32M..2G, one FAT partition",
    "  behind an MBR). Only HDFs with whole sectors; one with the 8-bit flag",
    "  (half-sectors) has no FAT volume zxsn reads and is refused.",
    "+3e IDEDOS (a PLUSIDEDOS table at the start, or after an MBR): Enter",
    "  shows the partitions; a +3DOS partition (type 3) is a folder with its",
    "  files (NAME.EXT, type, start, length, user: as ~+3DOS: DSK~@dsk@). F3,",
    "  F5 copy out (to the PC as Hobeta, Alt+F5 with the +3DOS header, to",
    "  other images through the tape form). READ-ONLY: nothing is written",
    "  into an IDEDOS disk. Other partition types are listed, not opened.",
    "  8-bit disks are read (flag set, or every byte followed by a zero).",
    "  A disk over 32M is read where it lies. Another HDF content (or a",
    "  damaged header) is refused with the geometry the header gives.",
];

const SD: &[&str] = &[
    "SD image (.img .mmc .sd, FAT12/16/32; also .hdf, see ~HDF~@hdf@): Enter",
    "  opens it as a folder you",
    "  can write to. F3 views, F5 copies both ways (PC, SD, other images;",
    "  folders whole), F6 move, F7 new folder, F8 delete, F9 rename. A",
    "  name that exists asks: Overwrite / All / Skip / Cancel. Writes go",
    "  straight into the image: close the file before writing (emulators",
    "  too).",
    "  \"Image is in use\" = another program holds it; \"Image changed on",
    "  disk\" = re-read. Only the first FAT partition; dates are UTC.",
    "  An SD image or zip inside an SD image (or in zxart.ee) opens",
    "  read-only from a copy; .. at its top goes back. F5 it to a PC",
    "  folder to change it.",
];

const CONFIG: &[&str] = &[
    "The settings are in sn.toml (TOML). Where it is:",
    "  next to the program when it (or config.cfg of earlier versions) is",
    "  there: a portable copy (the Windows zip, the Linux .tar.gz, bin\\);",
    "  Windows, the program's folder not writable:",
    "    %APPDATA%\\Spectrum Navigator\\sn.toml;",
    "  Linux: ~/.config/spectrum-navigator/sn.toml;",
    "  macOS: ~/Library/Application Support/Spectrum Navigator/sn.toml.",
    "Its sections:",
    "[ui]         autosave = true: the setup is saved on exit (Options >",
    "             Auto save setup); Shift+F9 saves it at once;",
    "             find_in_images = true: Alt+F7 also looks inside images",
    "[copy]       hobeta_start_addr, no_hob_naming, auto_move",
    "[panels], [viewer], [window]: the saved setup (folders, modes, sort,",
    "             quick view, encoding, window size, zoom)",
    "[colors]     scheme (sn, far, black) and colours (Options > Colors)",
    "[keys]       \"alt+q\" = \"Quit\": a key and its command, over the",
    "             default ~key map~@keys@ (DriveLeft, DriveRight for Alt+F1/F2)",
    "[emulator]   command = 'C:\\Emul\\unreal.exe', args = [\"%f\"]: Shift+",
    "             Enter runs the file in it (%f = full path; [emulator.ext]",
    "             trd = \"...\": a command of its own for an extension)",
    "[favorites]  \"Images\" = 'D:\\ZX\\images': folders of the",
    "             ~drive menu~@drives@ (in \"...\" a \\ is written \\\\; ~ is home)",
    "A save changes only its own keys: comments, [keys], [favorites] and",
    "  unknown keys stay. Unknown names are skipped with one message in the",
    "  status line; a file that cannot be read gives the defaults.",
];

const MOUSE: &[&str] = &[
    "Mouse: click a row, double click = Enter, right click marks, wheel",
    "  scrolls; drag files to the other panel = F5; drop files from the",
    "  file manager onto a panel. Ctrl+wheel, Ctrl +/-/0: zoom.",
    "  Hold Shift, Alt or Ctrl: the key bar shows those keys.",
    "  F10 menu: click a title or an item; a click elsewhere closes it.",
    "  Viewer (F3), help (F1): click a hint in the bottom row to press it.",
];

/// A link of a page: line, first cell, width and the topic it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub line: usize,
    pub col: usize,
    pub len: usize,
    pub target: &'static str,
}

/// A topic ready to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: &'static str,
    pub title: String,
    pub lines: Vec<String>,
    pub links: Vec<Link>,
    /// The first lines in the header colour (the contents page).
    pub header: usize,
}

impl Page {
    fn push(&mut self, line: &'static str, mac: bool) {
        let (text, links) = parse(line);
        let n = self.lines.len();
        self.links.extend(links.into_iter().map(|(col, len, target)| Link { line: n, col, len, target }));
        self.lines.push(keymap::mac_text(&text, mac));
    }
}

/// `line` without its link marks, and its links (cell, width, topic).
fn parse(line: &'static str) -> (String, Vec<(usize, usize, &'static str)>) {
    let mut out = String::new();
    let mut links = Vec::new();
    let mut rest = line;
    while let Some(a) = rest.find('~') {
        let after = &rest[a + 1..];
        // `text~@id@`: the text has no `~` of its own, the id is a word; else
        // this `~` is just a character (`~ is home`).
        let parsed = after.find('~').filter(|&b| after[b..].starts_with("~@")).and_then(|b| {
            let t = &after[b + 2..];
            let c = t.find('@')?;
            let id = &t[..c];
            (!id.is_empty() && id.chars().all(|ch| ch.is_ascii_alphanumeric())).then(|| (&after[..b], id, &t[c + 1..]))
        });
        out.push_str(&rest[..a]);
        match parsed {
            Some((text, target, tail)) => {
                links.push((width(&out), width(text), target));
                out.push_str(text);
                rest = tail;
            }
            None => {
                out.push('~');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    (out, links)
}

/// The ids of all topics, the contents first.
pub fn topic_ids() -> Vec<&'static str> {
    std::iter::once("index").chain(TOPICS.iter().map(|t| t.id)).collect()
}

/// Topic `id` (the contents for an unknown one).
pub fn page(cfg: &Config, id: &str) -> Page {
    page_on(cfg, id, keymap::MAC)
}

/// [`page`] with the Mac's key names when `mac`.
pub fn page_on(cfg: &Config, id: &str, mac: bool) -> Page {
    let Some(t) = TOPICS.iter().find(|t| t.id == id) else { return index(mac) };
    let mut p = Page { id: t.id, title: t.title.to_string(), lines: Vec::new(), links: Vec::new(), header: 0 };
    if t.id == "keys" {
        p.lines = key_table(cfg, mac);
        for s in t.text {
            p.push(s, mac);
        }
    } else {
        for s in t.text {
            p.push(s, mac);
        }
    }
    p.push("", mac);
    p.push("~Help file index~@index@", mac);
    p
}

/// The contents: the program, its copyrights and the index of topics.
fn index(mac: bool) -> Page {
    let mut p = Page { id: "index", title: "Contents".to_string(), lines: Vec::new(), links: Vec::new(), header: 0 };
    for l in about_lines() {
        let pad = TEXT_WIDTH.saturating_sub(width(&l)) / 2;
        p.lines.push(format!("{}{l}", " ".repeat(pad)));
    }
    p.header = p.lines.len();
    p.lines.push(String::new());
    p.lines.push("Help file index".to_string());
    p.lines.push(String::new());
    for t in TOPICS {
        let n = p.lines.len();
        p.links.push(Link { line: n, col: 3, len: width(t.title), target: t.id });
        p.lines.push(keymap::mac_text(&format!("   {}", t.title), mac));
    }
    p
}

/// The key table: each command and its keys in the current key map.
fn key_table(cfg: &Config, mac: bool) -> Vec<String> {
    let mut out = vec!["Key                     Command".to_string(), String::new()];
    for (action, text) in DESCRIPTIONS {
        let keys: Vec<String> = cfg
            .keys
            .iter()
            .filter(|(_, a)| *a == action)
            .filter_map(|(k, _)| KeySpec::parse(k))
            .map(|s| s.pretty_on(mac))
            .collect();
        if keys.is_empty() {
            continue;
        }
        out.push(format!("{:<KEY_COL$}{}", keys.join(", "), text));
    }
    out
}

/// All lines of the help, every topic in turn (the keyboard reference
/// first), for the current key map.
pub fn lines(cfg: &Config) -> Vec<String> {
    lines_on(cfg, keymap::MAC)
}

/// [`lines`] with the Mac's key names (`Opt+F5`) when `mac`.
pub fn lines_on(cfg: &Config, mac: bool) -> Vec<String> {
    let mut out = Vec::new();
    for t in TOPICS {
        out.extend(page_on(cfg, t.id, mac).lines);
    }
    out.extend(index(mac).lines);
    out
}

/// The open help: the topic, its first visible line, the current link and
/// the topics to go back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpState {
    pub topic: &'static str,
    pub scroll: usize,
    pub link: Option<usize>,
    pub back: Vec<(&'static str, usize, Option<usize>)>,
}

impl Default for HelpState {
    fn default() -> Self {
        HelpState::new()
    }
}

impl HelpState {
    /// F1: the contents, on its first link.
    pub fn new() -> HelpState {
        HelpState { topic: "index", scroll: 0, link: Some(0), back: Vec::new() }
    }

    /// The highest scroll of the current topic.
    pub fn max_scroll(&self, cfg: &Config) -> usize {
        page(cfg, self.topic).lines.len().saturating_sub(ROWS)
    }

    /// The mouse wheel: the text scrolls `by` lines (down when positive); the
    /// current link stays on the screen, else the first one there.
    pub fn scroll_by(&mut self, cfg: &Config, by: isize) {
        let p = page(cfg, self.topic);
        let max = p.lines.len().saturating_sub(ROWS);
        self.scroll = self.scroll.saturating_add_signed(by).min(max);
        let shown = |l: &Link| (self.scroll..self.scroll + ROWS).contains(&l.line);
        if !self.link.and_then(|i| p.links.get(i)).is_some_and(shown) {
            self.link = p.links.iter().position(shown);
        }
    }

    /// Opens topic `id`; Backspace comes back here.
    pub fn go(&mut self, cfg: &Config, id: &str) {
        let p = page(cfg, id);
        if p.id == self.topic {
            return;
        }
        self.back.push((self.topic, self.scroll, self.link));
        self.topic = p.id;
        self.scroll = 0;
        self.link = (!p.links.is_empty()).then_some(0).filter(|_| p.links[0].line < ROWS);
    }

    /// Back to the topic before; false when there is none.
    pub fn go_back(&mut self) -> bool {
        match self.back.pop() {
            Some((t, s, l)) => {
                (self.topic, self.scroll, self.link) = (t, s, l);
                true
            }
            None => false,
        }
    }

    /// A key; false when the help closes.
    pub fn key(&mut self, cfg: &Config, a: Action) -> bool {
        let p = page(cfg, self.topic);
        let max = p.lines.len().saturating_sub(ROWS);
        match a {
            Action::Up => return self.line_link(&p, false),
            Action::Down => return self.line_link(&p, true),
            Action::Home => self.scroll = 0,
            Action::End => self.scroll = max,
            Action::Right => return self.step_link(&p, 1),
            Action::Left => return self.step_link(&p, -1),
            Action::Enter => {
                if let Some(l) = self.link.and_then(|i| p.links.get(i)) {
                    self.go(cfg, l.target);
                }
                return true;
            }
            Action::Backspace | Action::Drives(_) => {
                self.go_back();
                return true;
            }
            Action::Help => {
                self.go(cfg, "help");
                return true;
            }
            Action::Cancel | Action::Quit => return false,
            _ => return true,
        }
        // The current link stays on the screen: else the first one there.
        let shown = |l: &Link| (self.scroll..self.scroll + ROWS).contains(&l.line);
        if !self.link.and_then(|i| p.links.get(i)).is_some_and(shown) {
            self.link = p.links.iter().position(shown);
        }
        true
    }

    /// Down / Up (as in FAR): to the first link of the next / previous line
    /// with links when it is on the screen; else the text scrolls a line (and
    /// that link is taken once it shows).
    fn line_link(&mut self, p: &Page, down: bool) -> bool {
        let max = p.lines.len().saturating_sub(ROWS);
        let cur = self.link.and_then(|i| p.links.get(i)).map(|l| l.line);
        let next = if down {
            let from = cur.map_or(self.scroll, |c| c + 1);
            p.links.iter().position(|l| l.line >= from)
        } else {
            let to = cur.unwrap_or(self.scroll + ROWS);
            p.links.iter().rposition(|l| l.line < to).map(|i| {
                // The first link of that line.
                let line = p.links[i].line;
                p.links.iter().position(|l| l.line == line).unwrap_or(i)
            })
        };
        let shown = |s: usize, line: usize| (s..s + ROWS).contains(&line);
        if let Some(i) = next.filter(|&i| shown(self.scroll, p.links[i].line)) {
            self.link = Some(i);
            return true;
        }
        self.scroll = if down { (self.scroll + 1).min(max) } else { self.scroll.saturating_sub(1) };
        match next.filter(|&i| shown(self.scroll, p.links[i].line)) {
            Some(i) => self.link = Some(i),
            // The current link scrolled away: none until one shows.
            None if self.link.is_some_and(|i| !shown(self.scroll, p.links[i].line)) => self.link = None,
            None => {}
        }
        true
    }

    /// The next (`by` 1) or previous link, round the page, scrolled into view.
    fn step_link(&mut self, p: &Page, by: isize) -> bool {
        let n = p.links.len();
        if n == 0 {
            return true;
        }
        let i = match self.link {
            Some(i) => (i as isize + by).rem_euclid(n as isize) as usize,
            None if by > 0 => p.links.iter().position(|l| l.line >= self.scroll).unwrap_or(0),
            None => p.links.iter().rposition(|l| l.line < self.scroll + ROWS).unwrap_or(n - 1),
        };
        self.link = Some(i);
        let line = p.links[i].line;
        if line < self.scroll {
            self.scroll = line;
        } else if line >= self.scroll + ROWS {
            self.scroll = line + 1 - ROWS;
        }
        true
    }

    /// A click at (`col`, `row`) of the help drawn in `area`: a link opens
    /// its topic; a hint returns the command to run.
    pub fn click(&mut self, cfg: &Config, area: Rect, col: u16, row: u16) -> Option<Action> {
        let r = frame(area);
        let (hx, hy, hw) = hint_cell(r);
        if row == hy && col >= hx {
            return layout::hint_hit(&hint_segs(), hw, col - hx);
        }
        let x0 = r.x + 2;
        if row <= r.y || row > r.y + ROWS as u16 || col < x0 {
            return None;
        }
        let line = self.scroll + (row - r.y - 1) as usize;
        let c = (col - x0) as usize;
        let p = page(cfg, self.topic);
        if let Some(i) = p.links.iter().position(|l| l.line == line && (l.col..l.col + l.len).contains(&c)) {
            self.link = Some(i);
            self.go(cfg, p.links[i].target);
        }
        None
    }
}

/// The window rectangle: centred in `area`.
fn frame(area: Rect) -> Rect {
    let h = ROWS as u16 + 3;
    let w = WIDTH.min(area.width);
    Rect::new(area.x + (area.width - w) / 2, area.y + area.height.saturating_sub(h) / 2, w, h.min(area.height))
}

/// Where the hint row starts and how wide it may be, in window `r`.
fn hint_cell(r: Rect) -> (u16, u16, u16) {
    (r.x + 2, r.y + r.height.saturating_sub(2), r.width.saturating_sub(4))
}

/// The hint row, drawn and clicked from this one list.
fn hint_segs() -> Vec<layout::HintSeg> {
    use layout::{hint_key as k, hint_text as t, hint_word as w};
    vec![
        k("Enter", Action::Enter),
        w(" go", Action::Enter),
        t(", "),
        k("BkSp", Action::Backspace),
        w(" back", Action::Backspace),
        t(", "),
        k("F1", Action::Help),
        w(" how to use", Action::Help),
        t(", "),
        k("Esc", Action::Cancel),
        w(" closes", Action::Cancel),
    ]
}

/// Draws the window centred in `area` (80x25 at least).
pub fn draw(buf: &mut Buffer, area: Rect, cfg: &Config, st: &HelpState) {
    let r = frame(area);
    if r.width < 4 || r.height < 3 {
        return;
    }
    let p = page(cfg, st.topic);
    let inner = (r.width - 2) as usize;
    buf.set_string(r.x, r.y, format!("╔{}╗", "═".repeat(inner)), theme::help_frame());
    for y in r.y + 1..r.bottom() - 1 {
        buf.set_string(r.x, y, format!("║{}║", " ".repeat(inner)), theme::help_frame());
    }
    buf.set_string(r.x, r.bottom() - 1, format!("╚{}╝", "═".repeat(inner)), theme::help_frame());
    let cap = format!(" {} ", p.title);
    let cap = if width(&cap) > inner.saturating_sub(2) { truncate(&cap, inner.saturating_sub(2)) } else { cap };
    buf.set_string(r.x + (r.width.saturating_sub(width(&cap) as u16)) / 2, r.y, &cap, theme::help_frame());
    let scroll = st.scroll.min(p.lines.len().saturating_sub(ROWS));
    let text_w = (r.width as usize).saturating_sub(4);
    let x0 = r.x + 2;
    for (k, line) in p.lines.iter().enumerate().skip(scroll).take(ROWS) {
        let y = r.y + 1 + (k - scroll) as u16;
        let style = if k < p.header || (p.id == "index" && line == "Help file index") { theme::help_header() } else { theme::help_text() };
        buf.set_string(x0, y, truncate(line, text_w), style);
        for (i, l) in p.links.iter().enumerate().filter(|(_, l)| l.line == k) {
            if l.col >= text_w {
                continue;
            }
            let s: String = line.chars().skip(l.col).take(l.len.min(text_w - l.col)).collect();
            buf.set_string(x0 + l.col as u16, y, s, if st.link == Some(i) { theme::help_link_selected() } else { theme::help_link() });
        }
    }
    let (hx, hy, hw) = hint_cell(r);
    layout::draw_hint(buf, hx, hy, hw, &hint_segs(), theme::help_text(), theme::help_header());
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn links_and_lone_tildes() {
        assert_eq!(parse("see ~Panels~@panels@ now"), ("see Panels now".to_string(), vec![(4, 6, "panels")]));
        // A lone `~` before a real link does not swallow it.
        let (text, links) = parse("~ is home, the ~drive menu~@drives@ (~)");
        assert_eq!(text, "~ is home, the drive menu (~)");
        assert_eq!(links, vec![(15, 10, "drives")]);
        // Not a link: kept as it is.
        assert_eq!(parse("a ~b~@ c@").0, "a ~b~@ c@");
        assert_eq!(parse("~~x~@k@").0, "~x");
    }
}
