# Spectrum Navigator

**English** · [Русский](README.ru.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Slovenčina](README.sk.md) · [Čeština](README.cz.md) · [Polski](README.pl.md)

A two-panel FAR-style file manager for images of Sinclair and compatible computers.
A successor to [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Guide — [read_me.en.md](docs/read_me.en.md) and `F1` in the program; other languages and format descriptions — in the "Formats" section.

## Installation

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, the `read_me` guide, the `formats` overview of formats and their
  `formats-spec` description in 7 languages (ru, en, es, it, sk, cz, pl). Before unpacking: archive "Properties" → "Unblock"
  (otherwise SmartScreen will stop it from starting). No installation needed.
- **Linux** — `.deb` (the `sn` command, a menu entry) or `.tar.gz` (`sn`, `sn.toml` and the same documents).
  Ubuntu 22.04 / Debian 12 and newer, graphical desktop.
- **macOS** (Apple Silicon) — `.dmg`: drag "Spectrum Navigator" to Applications (the same documents are in the image). The app is
  signed without an Apple certificate: on first start, System Settings → Privacy & Security → "Open Anyway". macOS 11 or later.
  The downloaded `.dmg` has to be allowed through Gatekeeper by hand.
  If there is no "Open Anyway" button, in Terminal: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formats

| Format | System | Write | Create (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — and IS-DOS) | ✅ TR-DOS | — |
| Hobeta | TR-DOS file on the PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | tapes | ✅ | ✅ |
| CSW | tapes (pulses) | — | — |
| WAV | tape recordings | — | — |
| MDR | ZX Microdrive cartridges | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (floppy, hard disk) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: floppies, Microdrive cartridges, QXL.WIN hard disks | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | IS-DOS disks | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | memory snapshots | — | — |
| P, Z81, O | ZX81, ZX80 programs | — | — |
| ROM, DCK | Interface 2, Timex cartridges | — | — |
| IMG, MMC, SD | SD card images (FAT12/16/32) | ✅ | ✅ |
| HDF | IDE hard disks: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

All images open as folders (`Enter`) and can be copied out (`F5`). The type is determined by the content;
the extension is only a hint.

Documentation:

| Language | Guide | Formats | Description |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Features

- **Images as folders.** Images, zip, tar, 7z and rar archives, SD cards and HDF open as folders; copy, move, delete,
  rename between the PC, images and SD in both directions; `F4` — file parameters (type, start, length),
  `Alt+L` — disk label. TR-DOS files on the PC are Hobeta (`Alt+F5` — without a header, `Alt+R` — convert back and forth).
- **New images** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 and SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, QL floppies, cartridges and hard disks, SD cards (FAT32) and HDF (FAT).
- **TR-DOS:** `F7` packs files together, `Alt+C` zeroes unused sectors, `Alt+P` compacts and trims the image.
- **Viewer** (`F3`): text, hex, BASIC listing (ZX Spectrum, SAM Coupé, ZX81, ZX80), image catalog and layout; search for text and
  bytes; encodings CP866, CP1251, KOI8-R, UTF-8, ZX.
- **File search** (`Alt+F7`), including inside disk and tape images; `Alt+S` — quick search in the panel.
- **Program catalogs in the panel** (drive menu, read-only):
  - [zxart.ee](https://zxart.ee) — platforms → categories → letters → programs → releases;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — demos, gifts, crack intros, groups, intros, disk compilations;
  - [sinclairql.net](https://sinclairql.net/repository.html) — Sinclair QL programs of THE DISTRIBUTION: 223 games and over 1200 archives of programs;
  - [ZXDB](https://github.com/zxdb/ZXDB) (the open database of [Spectrum Computing](https://spectrumcomputing.co.uk)) — a local index built from the GitHub dump (27 MB, once);
  - TOSEC from archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (September 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) and [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` opens a file from the cache, `F5` copies a file, program, letter or a whole section to a PC folder, SD or
  image; what is already downloaded is skipped, an interrupted copy resumes by pressing `F5` again; `Ctrl+R` or
  choosing the catalog in the drive menu re-reads the lists of that site.
- **Emulator:** `Shift+Enter` runs a file (for a file inside an image — the image itself) with the command from `sn.toml`.
- **FAR-style interface:** menus, key bar, drive menu with favorite folders, `F1` help, quick
  view and information panel, panel modes, panel comparison, folder history, color schemes,
  custom keys; mouse; marking by mask, sorting; long operations run in the background and can be cancelled. If F-keys
  do not get through (remote desktop): `Esc`, then a digit or letter.

## Keys

| Key | Action |
|---|---|
| `Enter` / `Ctrl+PgUp` | enter / leave |
| `F1` | help |
| `F2` | new image |
| `F3` / `Alt+F3` | view / as text |
| `F4` | file parameters |
| `F5` / `Alt+F5` | copy / without a Hobeta header |
| `F6` / `F9` | move / rename |
| `F7` / `F8` | new folder (in an image — pack files together) / delete |
| `F10` | menu |
| `Alt+F1` / `Alt+F2` | drive menu of the left / right panel |
| `Alt+F7` / `Alt+S` | file search / quick search in the panel |
| `Alt+L` | disk label |
| `Alt+C` / `Alt+P` | TRD: zero unused sectors / compact and trim the image |
| `Alt+R` | file on the PC: Hobeta ↔ file without a header |
| `Shift+Enter` | run a file (for a file inside an image — the image itself) in the emulator from the `[emulator]` section of `sn.toml` |
| `Ins`, space, `Ctrl+T` / `*` / `Ctrl+A` | mark a file / invert the marks / mark all files |
| `+` / `-` | mark / unmark by mask |
| `Shift+↑` / `Shift+↓` | mark while moving through the list |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | sort: name / extension / size / date / unsorted; pressing again reverses the order (a letter in the panel border: n x s d u, uppercase — reversed) |
| `Ctrl+1` … `Ctrl+4` | panel mode: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | quick view / information |
| `Ctrl+R` | re-read the panel (in a site catalog — ask the site again) |
| `Ctrl+U` | swap the panels |
| `Alt+F11` | compare panels: mark files that are missing in the other panel or have a different size |
| `Alt+F12` | history of folders and images |
| `Shift+F9` | save settings |
| `Ctrl+X` | exit |

In the viewer (`F3`): `F4` — mode (text, hex, BASIC, image catalog), `F7` / `Shift+F7` — search for text or hex bytes
(`F3 00 C9`) / next match, `F8` — encoding.

## Settings

The `sn.toml` file:

- next to the program, if it is there;
- otherwise on Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- on Linux — `~/.config/spectrum-navigator/sn.toml`;
- on macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

The program saves it on exit and on `Shift+F9`.

What can be configured:

- **colors** — `F10` → Options → Colors;
- **emulator** for `Shift+Enter` — the `[emulator]` section: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — the full path of the file); `[emulator.ext]` — a separate command for an extension (`trd = "..."`);
- **custom keys** — the `[keys]` section;
- **favorite folders** of the drive menu — the `[favorites]` section.

Details — in the guide.

## Build

Rust 1.88+ and a C++ compiler (for the UnRAR library) are required.

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ of MinGW-w64: in `..\mingw64` or on PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (needs the Xcode Command Line Tools).

## Authors

FasterHLM, Claude (Anthropic). Based on ZX Spectrum Navigator by RomanRom2.

## License

MIT, see [LICENSE](LICENSE). The UnRAR sources in `vendor/` are under their own UnRAR license.
