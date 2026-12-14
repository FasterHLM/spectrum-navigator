//! The drive menu (Alt+F1 / Alt+F2), favourite folders, the help topics and
//! the About window.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use zxsn::app::{Action, App, Mode, Side};
use zxsn::config::Config;
use zxsn::dialog::Dialog;
use zxsn::drives::{self, Drive, DriveMenu, DriveOutcome, Row};
use zxsn::help::{self, HelpState};
use zxsn::keymap::{Ctx, KeyResolver};
use zxsn::menu::{self, Cmd};
use zxsn::mouse::{MouseEvent, MouseKind};
use zxsn::panel::PanelSource;
use zxsn_core::disk::SectorDisk;
use zxsn_core::trdos::{new_trd, TrDos};
use zxsn_core::ZxFile;

fn drive(name: &str, path: &str, kind: &str, total: Option<u64>, free: Option<u64>) -> Drive {
    Drive { name: name.into(), path: PathBuf::from(path), kind: kind.into(), total, free }
}

fn win_drives() -> Vec<Drive> {
    vec![
        drive("C:", r"C:\", "fixed", Some(977_417_531_392), Some(191_303_835_648)),
        drive("D:", r"D:\", "fixed", Some(1_048_574_947_328), Some(67_646_087_168)),
        drive("E:", r"E:\", "CD", None, None),
    ]
}

fn favs(n: usize) -> Vec<(String, PathBuf)> {
    (0..n).map(|i| (format!("Fav{i:02}"), PathBuf::from(format!(r"C:\f{i}")))).collect()
}

#[test]
fn short_sizes_as_far() {
    assert_eq!(drives::short_size(977_417_531_392), "910 G");
    assert_eq!(drives::short_size(191_303_835_648), "178 G");
    assert_eq!(drives::short_size(1_649_267_441_664), "1.5 T");
    assert_eq!(drives::short_size(512 << 20), "512 M");
    assert_eq!(drives::short_size(999), "999 B");
    assert_eq!(drives::short_size(0), "0 B");
}

#[test]
fn drive_info_lines_parse() {
    let text = "C:\\|Fixed|977417531392|191303835648\r\nE:\\|CDRom||\r\nZ:\\|Network|100|50\r\nbad\r\n";
    let list = drives::parse_drive_info(text);
    assert_eq!(list.len(), 3);
    assert_eq!(list[0], drive("C:", r"C:\", "fixed", Some(977_417_531_392), Some(191_303_835_648)));
    assert_eq!(list[1], drive("E:", r"E:\", "CD", None, None));
    assert_eq!(list[2].kind, "network");
    assert_eq!(list[2].letter(), Some('Z'));
}

#[test]
fn linux_mounts_and_df_sizes() {
    let mounts = "\
sysfs /sys sysfs rw 0 0
proc /proc proc rw 0 0
/dev/sda2 / ext4 rw 0 0
/dev/sda1 /boot/efi vfat rw 0 0
/dev/loop3 /snap/core/1 squashfs ro 0 0
tmpfs /run tmpfs rw 0 0
/dev/sdb1 /media/me/MY\\040USB vfat rw 0 0
/dev/sdc1 /data ext4 rw 0 0
srv:/x /mnt/nfs nfs4 rw 0 0
";
    let mut list = drives::parse_mounts(mounts, Some(Path::new("/home/me")));
    let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["/", "~", "/media/me/MY USB", "/data", "/mnt/nfs"]);
    let kinds: Vec<&str> = list.iter().map(|d| d.kind.as_str()).collect();
    assert_eq!(kinds, ["root", "home", "removable", "disk", "network"]);
    let df = "\
Filesystem     1024-blocks      Used Available Capacity Mounted on
/dev/sda2        100000000  40000000  60000000      40% /
/dev/sdb1            16000      1000     15000       7% /media/me/MY USB
";
    drives::add_df_sizes(&mut list, df);
    assert_eq!((list[0].total, list[0].free), (Some(100_000_000 * 1024), Some(60_000_000 * 1024)));
    // Home is on `/`.
    assert_eq!(list[1].total, list[0].total);
    assert_eq!(list[2].free, Some(15_000 * 1024));
    // `/data` is under `/` too when df does not list it.
    assert_eq!(list[3].total, list[0].total);
    let mac = drives::mac_drives(Some(Path::new("/Users/me")), &[PathBuf::from("/Volumes/ZX")]);
    assert_eq!(mac.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["/", "~", "/Volumes/ZX"]);
}

#[test]
fn menu_rows_current_drive_and_hot_keys() {
    let m = DriveMenu::build(Side::Left, &win_drives(), &favs(11), Path::new(r"d:\games"));
    assert_eq!(m.rows.len(), 3 + 1 + 11);
    assert_eq!(m.rows[3], Row::Sep);
    assert_eq!((m.current, m.cursor), (Some(1), 1));
    // Favourites: 1..9, 0, then none.
    let keys: Vec<Option<char>> = m.rows[4..].iter().map(|r| if let Row::Fav { key, .. } = r { *key } else { None }).collect();
    assert_eq!(&keys[..3], &[Some('1'), Some('2'), Some('3')]);
    assert_eq!(keys[9], Some('0'));
    assert_eq!(keys[10], None);
    assert_eq!(m.by_key('c'), Some(0));
    assert_eq!(m.by_key('0'), Some(13));
    assert_eq!(m.by_key('x'), None);
    // `C: fixed  910 G  178 G`; a drive that is not ready has no sizes.
    let (c, hot) = m.row_text(0, 60);
    assert!(c.contains("C:  fixed") && c.contains("910 G") && c.contains("178 G"), "{c}");
    assert_eq!(c.chars().nth(hot.unwrap()), Some('C'));
    let (e, _) = m.row_text(2, 60);
    assert!(e.contains("E:  CD") && !e.contains(" G"), "{e}");
    let (f, hot) = m.row_text(4, 40);
    assert!(f.starts_with(" 1  Fav00  ") && f.contains(r"C:\f0"), "{f}");
    assert_eq!(f.chars().nth(hot.unwrap()), Some('1'));
    assert_eq!(f.chars().count(), 40);
    // No favourites: no separator; Unix paths: the longest mount holding it.
    let unix = vec![drive("/", "/", "root", None, None), drive("~", "/home/me", "home", None, None)];
    let m = DriveMenu::build(Side::Right, &unix, &[], Path::new("/home/me/zx"));
    assert_eq!((m.rows.len(), m.current), (2, Some(1)));
    let m = DriveMenu::build(Side::Right, &unix, &[], Path::new("/etc"));
    assert_eq!(m.current, Some(0));
}

#[test]
fn menu_keys() {
    let mut m = DriveMenu::build(Side::Left, &win_drives(), &favs(2), Path::new(r"C:\"));
    assert_eq!(m.cursor, 0);
    assert_eq!(m.key(Action::Up), DriveOutcome::Stay);
    assert_eq!(m.cursor, 5, "wraps to the last");
    m.key(Action::Up);
    m.key(Action::Up);
    assert_eq!(m.cursor, 2, "skips the separator");
    m.key(Action::Down);
    assert_eq!(m.cursor, 4);
    m.key(Action::Home);
    assert_eq!(m.cursor, 0);
    m.key(Action::End);
    assert_eq!(m.key(Action::Enter), DriveOutcome::Pick(5));
    assert_eq!(m.key(Action::Char('d')), DriveOutcome::Pick(1));
    assert_eq!(m.key(Action::Char('2')), DriveOutcome::Pick(5));
    assert_eq!(m.key(Action::Char('q')), DriveOutcome::Stay);
    assert_eq!(m.key(Action::Drives(Side::Right)), DriveOutcome::Reopen(Side::Right));
    assert_eq!(m.key(Action::Drives(Side::Left)), DriveOutcome::Close);
    assert_eq!(m.key(Action::Cancel), DriveOutcome::Close);
}

#[test]
fn favorites_from_the_config() {
    let (cfg, msg) = Config::parse("[favorites]\n\"Images\" = 'C:\\zxdev\\images'\n\"Games\" = \"D:\\\\games\"\n");
    assert!(msg.is_none(), "{msg:?}");
    assert_eq!(
        cfg.favorites,
        [("Images".to_string(), PathBuf::from(r"C:\zxdev\images")), ("Games".to_string(), PathBuf::from(r"D:\games"))],
        "in the order of the file"
    );
    let (cfg, msg) = Config::parse("[favorites]\n\"Bad\" = 5\n\"Ok\" = \"/zx\"\n");
    assert!(msg.unwrap().contains("Bad"));
    assert_eq!(cfg.favorites, [("Ok".to_string(), PathBuf::from("/zx"))]);
    assert!(Config::default().favorites.is_empty());
}

#[test]
fn alt_f1_and_alt_f2_are_bound_and_free_before() {
    let cfg = Config::default();
    let mut r = KeyResolver::new();
    let t = Instant::now();
    let alt = |n| KeyEvent::new(KeyCode::F(n), KeyModifiers::ALT);
    assert_eq!(r.feed(alt(1), &cfg, Ctx::Panel, t), Some(Action::Drives(Side::Left)));
    assert_eq!(r.feed(alt(2), &cfg, Ctx::Panel, t), Some(Action::Drives(Side::Right)));
    assert_eq!(cfg.keys.iter().filter(|(_, a)| matches!(a, Action::Drives(_))).count(), 2);
    assert_eq!(zxsn::keymap::action_from_name("DriveRight"), Some(Action::Drives(Side::Right)));
    // The F10 menu: Left and Right each have Change drive with its own key.
    for (top, key) in [(0, "Alt+F1"), (4, "Alt+F2")] {
        let e = menu::entries(top).iter().find(|e| menu::label(e) == "Change drive").unwrap();
        assert_eq!(menu::key_of(&cfg, e.cmd.unwrap()), Some(zxsn::keymap::key_text(key)));
    }
}

/// Three folders: the panels', a drive, a favourite; the system's drives are fake.
struct Setup {
    _dirs: Vec<tempfile::TempDir>,
    app: App,
    disk: PathBuf,
    fav: PathBuf,
}

fn setup() -> Setup {
    let dirs: Vec<tempfile::TempDir> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (home, disk, fav) = (dirs[0].path().to_path_buf(), dirs[1].path().to_path_buf(), dirs[2].path().to_path_buf());
    fs::write(disk.join("on_disk.txt"), b"x").unwrap();
    fs::write(fav.join("in_fav.txt"), b"x").unwrap();
    let mut t = TrDos::open(new_trd(80, b"MYDISK").unwrap()).unwrap();
    let f = ZxFile { name: b"prog    ".to_vec(), typ: b'B', start: 10, length: 10, sectors: 1, line: None, body: vec![0; 256] };
    t.save(&f).unwrap();
    fs::write(home.join("game.trd"), t.disk.to_bytes()).unwrap();
    let mut app = App::new(home.clone(), home.clone()).unwrap();
    app.set_drives(vec![
        Drive { name: "home".into(), path: home, kind: "disk".into(), total: Some(1 << 30), free: Some(1 << 29) },
        Drive { name: "disk".into(), path: disk.clone(), kind: "disk".into(), total: None, free: None },
    ]);
    app.cfg.favorites = vec![("Fav".into(), fav.clone()), ("Gone".into(), PathBuf::from("/no/such/folder/zx"))];
    Setup { _dirs: dirs, app, disk, fav }
}

fn names(app: &App, side: Side) -> Vec<String> {
    app.panel(side).items.iter().map(|i| i.name.clone()).collect()
}

#[test]
fn alt_f2_switches_the_right_panel() {
    let Setup { _dirs, mut app, disk, fav } = setup();
    app.handle(Action::Drives(Side::Right)).unwrap();
    let Mode::Drives(m) = &app.mode else { panic!("{:?}", app.mode) };
    assert_eq!((m.side, m.current, m.cursor), (Side::Right, Some(0), 0));
    // Down, Enter: the second drive, the right panel active.
    app.handle(Action::Down).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.right.pc_dir(), disk);
    assert_eq!(app.focus, Side::Right);
    assert!(names(&app, Side::Right).contains(&"on_disk.txt".to_string()));
    // The digit of a favourite, from the left one.
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::Char('1')).unwrap();
    assert_eq!(app.left.pc_dir(), fav);
    assert_eq!(app.focus, Side::Left);
    // A missing folder: a message, the panel stays.
    app.handle(Action::Drives(Side::Left)).unwrap();
    let e = app.handle(Action::Char('2')).unwrap_err();
    assert!(e.contains("not found"), "{e}");
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(app.left.pc_dir(), fav);
    // Esc closes; Alt+F1 in the right menu opens the left one.
    app.handle(Action::Drives(Side::Right)).unwrap();
    app.handle(Action::Drives(Side::Left)).unwrap();
    assert!(matches!(&app.mode, Mode::Drives(m) if m.side == Side::Left));
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn a_panel_inside_an_image_switches_too() {
    let Setup { _dirs, mut app, disk, .. } = setup();
    let i = app.left.items.iter().position(|it| it.name == "game.trd").unwrap();
    app.left.move_to(i);
    app.handle(Action::Enter).unwrap();
    assert!(matches!(app.left.source, PanelSource::Image { .. }));
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::Down).unwrap();
    app.handle(Action::Enter).unwrap();
    assert!(matches!(&app.left.source, PanelSource::Pc { dir } if *dir == disk));
}

#[test]
fn drive_menu_draws_and_clicks() {
    let Setup { _dirs, mut app, disk, .. } = setup();
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    app.handle(Action::Drives(Side::Right)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let rows: Vec<String> =
        (0..25).map(|y| (0..80).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect()).collect();
    let top = rows.iter().position(|r| r.contains(" Drive ")).expect("the title");
    // Over the right panel.
    assert!(rows[top].find(" Drive ").unwrap() >= 40, "{}", rows[top]);
    assert!(rows[top + 1].contains("home") && rows[top + 1].contains("1.0 G") && rows[top + 1].contains("512 M"));
    assert!(rows[top + 3].contains('─'), "the separator: {}", rows[top + 3]);
    assert!(rows[top + 4].contains("1  Fav"));
    // A click on the second row picks it; a click outside closes.
    let x = rows[top + 2].find("disk").unwrap() as u16;
    let x = rows[top + 2][..x as usize].chars().count() as u16;
    app.mouse(MouseEvent { kind: MouseKind::Click, col: x, row: top as u16 + 2 }).unwrap();
    assert_eq!(app.right.pc_dir(), disk);
    app.handle(Action::Drives(Side::Right)).unwrap();
    app.mouse(MouseEvent { kind: MouseKind::Click, col: 2, row: 2 }).unwrap();
    assert_eq!(app.mode, Mode::Normal);
}

#[test]
fn menu_has_about() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let at = menu::visible_entries(&app, 2).iter().position(|e| e.cmd == Some(Cmd::About)).expect("Commands > About");
    app.mode = Mode::Menu(menu::MenuState { top: 2, item: at });
    app.handle(Action::Enter).unwrap();
    let Mode::Dialog(Dialog::Choice { title, lines, .. }) = &app.mode else { panic!("{:?}", app.mode) };
    assert_eq!(title, "About");
    assert_eq!(lines[0], format!("Spectrum Navigator {}", help::version()));
    assert!(lines.contains(&"Copyright \u{a9} 2026 Faster".to_string()));
    assert!(lines.iter().any(|l| l == "Based on ZX Spectrum Navigator (zxsn.ru) \u{a9} RomanRom2 1997-2003"));
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let text: String = t.backend().buffer().content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Copyright © 2026 Faster") && text.contains("[ OK ]"));
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!(help::version(), "2.0");
}

// ---------------------------------------------------------------- help topics

#[test]
fn help_contents_header_and_index() {
    let cfg = Config::default();
    let p = help::page(&cfg, "index");
    assert_eq!(p.title, "Contents");
    assert_eq!(p.lines[0].trim(), format!("Spectrum Navigator {}", help::version()));
    assert_eq!(p.lines[1].trim(), "File manager for Sinclair and compatible computer images");
    assert_eq!(p.lines[3].trim(), "Copyright © 2026 Faster");
    assert_eq!(p.lines[4].trim(), "Based on ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003");
    assert!(p.lines.iter().any(|l| l == "Help file index"));
    // A link to every other topic.
    let ids = help::topic_ids();
    for id in &ids[1..] {
        assert!(p.links.iter().any(|l| l.target == *id), "{id} not in the index");
    }
    for want in ["keys", "panels", "viewer", "copy", "newimage", "find", "config", "mouse", "drives", "dsk", "tape"] {
        assert!(ids.contains(&want), "{want}");
    }
}

#[test]
fn every_topic_fits_and_links_resolve() {
    for mac in [false, true] {
        let cfg = Config::default();
        for id in help::topic_ids() {
            let p = help::page_on(&cfg, id, mac);
            assert_eq!(p.id, id);
            for l in &p.lines {
                assert!(l.chars().count() <= help::TEXT_WIDTH, "{id}: too wide: {l}");
                assert!(!l.contains("~@"), "{id}: markup left: {l}");
            }
            for k in &p.links {
                assert!(help::topic_ids().contains(&k.target), "{id}: bad link {}", k.target);
                let text: String = p.lines[k.line].chars().skip(k.col).take(k.len).collect();
                assert_eq!(text.chars().count(), k.len, "{id}: link {}", k.target);
                assert!(!text.trim().is_empty());
            }
            if id != "index" {
                assert!(p.links.iter().any(|l| l.target == "index"), "{id} has no way to the index");
            }
        }
    }
}

#[test]
fn help_navigation_links_and_back() {
    let cfg = Config::default();
    let mut h = HelpState::new();
    assert_eq!((h.topic, h.link), ("index", Some(0)));
    // Tab and PgDn do nothing in the help; Right walks the links; Enter opens the current one.
    for a in [Action::Tab, Action::PgDn, Action::PgUp] {
        assert!(h.key(&cfg, a));
        assert_eq!((h.link, h.scroll), (Some(0), 0), "{a:?}");
    }
    assert!(h.key(&cfg, Action::Right));
    assert_eq!(h.link, Some(1));
    let target = help::page(&cfg, "index").links[1].target;
    h.key(&cfg, Action::Enter);
    assert_eq!(h.topic, target);
    // Backspace (or Alt+F1) goes back to the link it came from.
    h.key(&cfg, Action::Backspace);
    assert_eq!((h.topic, h.link), ("index", Some(1)));
    h.key(&cfg, Action::Left);
    h.key(&cfg, Action::Left);
    let n = help::page(&cfg, "index").links.len();
    assert_eq!(h.link, Some(n - 1), "round the page");
    assert!(h.scroll > 0, "scrolled to the link");
    h.key(&cfg, Action::Enter);
    h.key(&cfg, Action::Drives(Side::Left));
    assert_eq!(h.topic, "index");
    // F1 in the help: how to use it; Esc closes.
    h.key(&cfg, Action::Help);
    assert_eq!(h.topic, "help");
    assert!(help::page(&cfg, "help").lines.iter().any(|l| l.contains("Backspace")));
    assert!(!h.key(&cfg, Action::Cancel));
    // Back with nothing before: stays.
    let mut h = HelpState::new();
    h.key(&cfg, Action::Backspace);
    assert_eq!(h.topic, "index");
    // Scrolling keeps the current link on the screen.
    h.key(&cfg, Action::End);
    let p = help::page(&cfg, "index");
    let l = &p.links[h.link.unwrap()];
    assert!(l.line >= h.scroll && l.line < h.scroll + help::ROWS);
}

#[test]
fn help_link_click_and_app_keys() {
    let d = tempfile::tempdir().unwrap();
    let mut app = App::new(d.path().to_path_buf(), d.path().to_path_buf()).unwrap();
    let mut t = Terminal::new(TestBackend::new(80, 25)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    app.handle(Action::Help).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let rows: Vec<String> =
        (0..25).map(|y| (0..80).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect()).collect();
    assert!(rows.iter().any(|r| r.contains(" Contents ")));
    assert!(rows.iter().any(|r| r.contains("Copyright © 2026 Faster")));
    let y = rows.iter().position(|r| r.contains("Drive menu")).unwrap();
    let x = rows[y].find("Drive menu").unwrap();
    let x = rows[y][..x].chars().count() as u16;
    app.mouse(MouseEvent { kind: MouseKind::Click, col: x + 2, row: y as u16 }).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.topic == "drives"), "{:?}", app.mode);
    // Keys through the app: Backspace back, F1 how to, Esc closes.
    app.handle(Action::Backspace).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.topic == "index"));
    app.handle(Action::Help).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.topic == "help"));
    app.handle(Action::Drives(Side::Left)).unwrap();
    assert!(matches!(&app.mode, Mode::Help(h) if h.topic == "index"));
    app.handle(Action::Cancel).unwrap();
    assert_eq!(app.mode, Mode::Normal);
}

// ---------------------------------------------------------------- review fixes

#[test]
fn favorites_keep_the_file_order_and_home_joins() {
    let text = "[keys]\n\"z\" = \"Quit\"\n[favorites]   # mine\n# a comment\nzeta = '/z'\n'b c' = \"/bc\"\n\"a\\\"q\" = '/aq'\nAlpha = \"~/zx/games\"\n[copy]\n";
    let (cfg, msg) = Config::parse(text);
    assert!(msg.is_none(), "{msg:?}");
    let names: Vec<&str> = cfg.favorites.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["zeta", "b c", "a\"q", "Alpha"]);
    // `~` is the home folder, joined with the platform's separator.
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap();
    assert_eq!(cfg.favorites[3].1, home.join("zx").join("games"));
    assert_eq!(drives::expand_home(r"~\a/b"), home.join("a").join("b"));
    assert_eq!(drives::expand_home("~"), home);
    assert_eq!(drives::expand_home("/x/~"), PathBuf::from("/x/~"));
}

#[test]
fn mounts_skip_system_and_hidden_and_escapes_do_not_overflow() {
    let mounts = "\
/dev/sda1 /boot ext4 rw 0 0
/dev/sda5 /bootleg ext4 rw 0 0
/dev/sdb1 /usr/lib/wsl/drivers 9p ro 0 0
none /usr/lib/wsl/lib overlay ro 0 0
/dev/sdc1 /.snapshots btrfs rw 0 0
/dev/sdc1 /home/.snap btrfs rw 0 0
/dev/sdd1 /var/lib/docker ext4 rw 0 0
/dev/sde1 /mnt/x\\777y ext4 rw 0 0
/dev/sdf1 /snapper ext4 rw 0 0
";
    let list = drives::parse_mounts(mounts, None);
    let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
    // `/bootleg` and `/snapper` are not `/boot` and `/snap`; `\777` (over 255) stays.
    assert_eq!(names, ["/", "/bootleg", r"/mnt/x\777y", "/snapper"]);
}

#[test]
fn df_mount_paths_keep_their_spaces() {
    let mut list = vec![drive("/media/a  b", "/media/a  b", "removable", None, None), drive("/", "/", "root", None, None)];
    let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n\
              /dev/sdb1 16000 1000 15000 7% /media/a  b\n\
              /dev/sda1 100 50 50 50% /\n";
    drives::add_df_sizes(&mut list, df);
    assert_eq!(list[0].free, Some(15_000 * 1024));
    assert_eq!(list[1].free, Some(50 * 1024));
}

fn hung_probe() -> Vec<Drive> {
    std::thread::sleep(std::time::Duration::from_secs(30));
    Vec::new()
}

#[test]
fn a_hung_probe_blocks_only_the_first_menu_once() {
    let mut c = drives::DriveCache::with_probe(hung_probe);
    let t = Instant::now();
    let first = c.get();
    let waited = t.elapsed();
    assert!(waited >= std::time::Duration::from_millis(1400) && waited < std::time::Duration::from_secs(10), "{waited:?}");
    assert_eq!(first, drives::quick_list());
    assert!(!first.is_empty(), "the quick list in its place");
    let t = Instant::now();
    for _ in 0..3 {
        assert_eq!(c.get(), first);
    }
    assert!(t.elapsed() < std::time::Duration::from_millis(300), "{:?}", t.elapsed());
}

fn quick_probe() -> Vec<Drive> {
    vec![drive("Q:", r"Q:\", "fixed", Some(1), Some(1))]
}

#[test]
fn a_prefetched_list_needs_no_wait() {
    let mut c = drives::DriveCache::with_probe(quick_probe);
    c.start();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(c.get(), quick_probe());
}

#[test]
fn picking_the_current_folder_keeps_cursor_and_marks() {
    let Setup { _dirs, mut app, .. } = setup();
    app.handle(Action::End).unwrap();
    app.handle(Action::Mark).unwrap();
    app.handle(Action::Up).unwrap();
    let (cursor, marked) = (app.left.cursor, app.left.marked.clone());
    assert!(!marked.is_empty());
    app.handle(Action::Drives(Side::Left)).unwrap();
    app.handle(Action::Enter).unwrap();
    assert_eq!(app.mode, Mode::Normal);
    assert_eq!((app.left.cursor, &app.left.marked), (cursor, &marked));
}

#[test]
fn long_favourite_names_are_cut_to_the_column() {
    let favs = vec![("A very long favourite folder name".to_string(), PathBuf::from("/zx"))];
    let m = DriveMenu::build(Side::Left, &[], &favs, Path::new("/"));
    let (t, _) = m.row_text(0, 40);
    assert!(t.contains('}') && t.contains("/zx"), "{t}");
}

#[test]
fn rendered_help_has_no_markup() {
    let cfg = Config::default();
    let ids = help::topic_ids();
    for id in &ids {
        for l in help::page_on(&cfg, id, false).lines {
            for t in &ids {
                assert!(!l.contains(&format!("@{t}@")), "{id}: {l}");
            }
            assert!(!l.contains("~@"), "{id}: {l}");
        }
    }
    let drives_page = help::page(&cfg, "drives").lines.join("\n");
    assert!(drives_page.contains("F10") && drives_page.contains("Change drive"));
    let keys = help::page(&cfg, "keys").lines.join("\n");
    assert!(keys.contains("Change drive"));
}

#[test]
fn save_setup_keeps_favorites_and_their_order() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("sn.toml");
    let text = "[favorites]   # my folders\nzeta = '/z'\n\"Images\" = '/img'\nalpha = \"/a\"\n";
    fs::write(&path, text).unwrap();
    let (l, r) = (t.path().join("l"), t.path().join("r"));
    fs::create_dir_all(&l).unwrap();
    fs::create_dir_all(&r).unwrap();
    let mut app = App::new(l, r).unwrap();
    app.config = Some(zxsn::cfgloc::ConfigLoc::at(path.clone()));
    let (cfg, msg) = Config::load(app.config.as_ref().unwrap());
    assert!(msg.is_none(), "{msg:?}");
    app.cfg = cfg;
    app.handle(Action::SaveSetup).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains(text), "{saved}");
    let (back, msg) = Config::parse(&saved);
    assert!(msg.is_none(), "{msg:?}");
    let names: Vec<&str> = back.favorites.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["zeta", "Images", "alpha"]);
}

/// Up / Down in the help (as in FAR): the link on the next / previous line
/// with links while it is on the screen; else the text scrolls a line.
#[test]
fn help_arrows_walk_the_links_and_scroll_between_them() {
    let cfg = Config::default();
    let mut h = HelpState::new();
    let p = help::page(&cfg, "index");
    assert_eq!(h.link, Some(0));
    // Down: the index is a column of links, one per line.
    h.key(&cfg, Action::Down);
    assert_eq!(h.link, Some(1));
    assert_eq!(p.links[1].line, p.links[0].line + 1);
    h.key(&cfg, Action::Up);
    assert_eq!(h.link, Some(0));
    // Down to the last link, the text scrolling to it; Up back to the first.
    for _ in 0..p.links.len() + help::ROWS {
        h.key(&cfg, Action::Down);
    }
    assert_eq!(h.link, Some(p.links.len() - 1));
    let l = p.links.last().unwrap().line;
    assert!(l >= h.scroll && l < h.scroll + help::ROWS);
    for _ in 0..p.links.len() + help::ROWS {
        h.key(&cfg, Action::Up);
    }
    assert_eq!((h.link, h.scroll), (Some(0), 0));
    // In a topic of text each Down takes a link on the screen or scrolls one line, never more.
    h.key(&cfg, Action::Enter);
    let t = help::page(&cfg, h.topic);
    let max = t.lines.len().saturating_sub(help::ROWS);
    for _ in 0..t.lines.len() + 5 {
        let (s, l) = (h.scroll, h.link);
        h.key(&cfg, Action::Down);
        let shown = h.link.map(|i| t.links[i].line).is_none_or(|line| line >= h.scroll && line < h.scroll + help::ROWS);
        assert!(shown, "the link stays on the screen");
        let moved = h.link != l && h.scroll == s;
        assert!(moved || h.scroll == s + 1 || (s == max && h.scroll == max), "{s} -> {}", h.scroll);
    }
    assert_eq!(h.scroll, max);
}
