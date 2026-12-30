# Spectrum Navigator — quick guide

Spectrum Navigator (`sn`) is a two-panel FAR-style file manager for images of
Sinclair and compatible computers: TRD, SCL, TAP, TZX, DSK, MGT, QL and others. It runs
on Windows and Linux, in its own window.

Copyright © 2026 Faster.
Based on ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Installation

- **Windows.** Before unpacking, remove the "downloaded from the internet" mark from the `.zip`:
  "Properties" → "Unblock" (or `Unblock-File` in PowerShell). Unpack to any
  folder and run `sn.exe`. No installation is needed.
- **Linux.** `.deb` package: `sudo apt install ./spectrum-navigator_*.deb`, then
  "Spectrum Navigator" in the menu or the `sn` command. Or the `.tar.gz` archive: unpack and
  run `./sn`.
- **macOS** (Apple Silicon, macOS 11 or later). Open the `.dmg` and drag "Spectrum Navigator"
  to Applications. The app is signed without an Apple certificate, so macOS lets the
  downloaded image through Gatekeeper only by hand: on first start click "Done", then
  System Settings → Privacy & Security → "Open Anyway". If there is no such button, in
  Terminal: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## First steps

1. Start the program: the left and right panels show folders of your computer.
2. Select an image (for example, `game.trd`) with the arrow keys and press `Enter` — the image opens
   like a folder. `Enter` on `..` (or `Ctrl+PgUp`) goes back out.
3. `Tab` switches panels. Mark files (`Ins` or space) and press `F5` — they
   are copied to the other panel (on the PC as Hobeta files, `Alt+F5` — as is).
4. `F3` views a file (text, hex, BASIC listing), `F1` is help, `F10` is the menu.

## Main keys

| Key | Action |
|---|---|
| `F1` | help (contents, links, `Backspace` — back) |
| `F2` | new image (TRD, SCL, TAP, TZX, DSK, MGT, SD card, etc.) |
| `F3` / `Alt+F3` | view / as text |
| `F4` | file parameters |
| `F5` / `Alt+F5` | copy / without the Hobeta header |
| `F6` | move to the other panel |
| `F7` | new folder (in an image — move files together with no gaps) |
| `F8` | delete |
| `F9` | rename |
| `F10` | menu (in it *Commands* → *About* — about the program) |
| `Ctrl+X` | exit |
| `Alt+F1` / `Alt+F2` | choose a drive for the left / right panel |
| `Alt+F7` | find files, including inside disk and tape images (the `Inside images` checkbox) |
| `Ctrl+Q` / `Ctrl+L` | quick view / information in the other panel |
| `Shift+Enter` | run a file (in an image — the image itself) in an emulator, see "Settings" |
| `Ins`, space / `*` / `Ctrl+A` | mark a file / invert marks / mark all files |
| `Shift+↑` / `Shift+↓` | mark while moving through the list |
| `+` / `-` | mark / unmark by mask |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | sort: name / extension / size / date / unsorted; pressing again reverses the order (a letter in the panel corner: `n` `x` `s` `d` `u`, uppercase — reversed) |
| `Ctrl+U` | swap panels |
| `Alt+F11` | compare panels: mark files that are missing in the other panel or have a different size |
| `Alt+F12` | history of folders and images |
| `Alt+C` / `Alt+P` | TRD: zero unused sectors / compact and trim the image |

In the viewer (`F3`): `F4` — mode (text, hex, BASIC), `F7` — search for text or bytes
(`F3 00 C9`), `Shift+F7` — next match, `F8` — encoding.

If F-keys or Alt do not get through (remote desktop): `Esc`, then a digit
(`1`…`0` = `F1`…`F10`) or a letter (= `Alt`+letter).

## Choosing a drive

`Alt+F1` / `Alt+F2` open the "Drive" menu, as in FAR:

- on Windows — drive letters with type, size and free space, on Linux — `/`, the home folder and mount
  points;
- below — the favorite folders from the settings file (in the order they are written), with keys
  `1`…`9`, `0`;
- at the end — the *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* and *sinclairql.net* catalogs.

Keys:

- `Enter`, a click, a drive letter or a digit — go there, `Esc` — close;
- choosing a site (zxart.ee, vtrd.in, zxaaa.net) and `Ctrl+R` on it read the lists of that site only; the
  others stay in memory.

If `Alt+F1`/`Alt+F2` is intercepted by the desktop (GNOME, KDE, Xfce), the same menu
opens via `F10` → *Left* or *Right* → *Change drive*.

## zxart.ee catalog

The first of the catalogs at the end of the drive menu (`Alt+F1`/`Alt+F2`) is *zxart.ee*: the site's
catalog of programs in the panel, read-only.

**Structure**

- The root holds platform folders: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL, ZX80, ZX81,
  TS-Config, ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Platform → top-level categories that have its programs (the Info column shows the number of programs).
- Category → folders by letter: `#`, `0-9`, `A`…`Z` (in a small category — only non-empty ones).
- Letter → programs `Title (year)(authors)`: `19xx` — year unknown, `-` — no authors.
- Program → files of all releases, extracted from archives, with the export's names:
  `version(language)(hardware)(Tape 1 of 2, Side A)[flag year publisher].extension`, where `[a …]` is a
  re-release or repeat, `[h …]` is a hack/adaptation, `[tr RU …]` is a translation.
- Texts and pictures, as in the export, are not shown.
- A release that, besides images, has loaders, data, Hobeta files or folders is a folder with that name
  and the original file names (files find each other by name); a zip inside an archive is a folder.
- Programs for which the site does not specify the hardware do not fall into any platform — `Alt+F7` in
  the root finds them.

**Keys**

- `Enter` — open, `..` — go up (from the top — back to the PC folder).
- `Enter` on an image, zip or SD image (`.img`, `.mmc`, `.sd`) — open its copy from the cache, read-only
  (`<<` or `..` goes back; to modify, copy it to the PC with `F5`). An SD image and a zip lying inside an
  SD image are opened the same way.
- `F3` — view.
- `F5` — copy a file, folder, release or a whole program (as a folder with its name) to the other panel.
- `Alt+F7` — search by title (in a platform — only among its programs).
- `Ctrl+L` — year, authors, category, description.
- `Ctrl+R` — ask the site again (so does choosing the catalog in the drive menu).
- Sorting is as in PC folders (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); unsorted — the site's order.

**Copying whole sections**

- `F5` on a platform, category or letter folder (and on several marked ones) copies all of its programs to
  a PC folder or to an SD image the same way as in the export:
  `Platform/Category/Letter/Title (year)(authors)/files` (starting from the selected
  level). Folders are not copied into Spectrum images.
- First the programs are counted and the question "Copy N programs from zxart.ee (one download per
  release)?" is asked; more than 1000 — with a warning that it will take a long time.
- The window shows "Programs i of N", the bytes received, the speed and the time left.
- `Esc` stops between files — what has been copied stays. Pressing `F5` again skips programs whose files
  are all already in place (on the PC — of the same size) and continues.
- Paid ("paid") ones and releases without a file are not downloaded and are listed at the end.
- A folder or program the site will not give (HTTP 500) is named at the end by its number in the list and
  its neighbours ("program 3 of 54 (between "A" and "B")"); the rest is copied.

**Download and cache**

- A release is downloaded once and kept in a cache: up to 256 MB, in the temporary folder; on Linux —
  `~/.cache/spectrum-navigator/zxart`.
- Loading runs as a long operation, `Esc` cancels. A long list is read in pages (`Pages 3 of 8` and a
  per-page bar), downloading — by bytes.
- A list truncated at the limit is marked in the status line: `Showing N of M`.
- The proxy is taken from the variables `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` —
  exceptions), on Windows without them — the system proxy.

## vtrd.in catalog

The next line of the drive menu is *vtrd.in* (Virtual TR-DOS), also read-only.

**Sections**

- *System* — system programs by category.
- *Demoz* — demos: Russian, Other and by year → parties.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — letter → magazine → issue.
- *GS* — programs for General Sound.

**Keys**

- `Enter` on a program — download its zip to the cache and open it read-only.
- `F3` — view.
- `F5` — copy a file or folder to a PC folder, an SD image or another image.
- `Alt+F7` — search by title.
- `Ctrl+L` — author, version, description.
- `Ctrl+R` — ask the site again (so does choosing the catalog in the drive menu).

## zxaaa.net catalog

The next line of the drive menu is *zxaaa.net*, read-only.

**Sections**

- *Demos*, *Gifts*, *Cracktros* — folders by letter `#`, `0-9`, `A`…`Z`; the Info column shows the year.
- *Groups* — the groups' pages.
- *Intros* — intros by group.
- *Discs* — disk collections.

**How it is read**

- A group whose page is split by years or parts is a folder of subfolders `1998`, `1999`…
- A list is read when its folder opens and kept until `Ctrl+R` or until the
  catalog is chosen in the drive menu again.
- The database's file links are signed and expire: the list page is then read again by itself.

**Keys**

- `Enter` on a file — download it into the cache and open it read-only.
- `F3` — view.
- `F5` — a file, group, letter or section to a PC folder, SD or image.
- `Alt+F7` — search the pages read so far.
- `Ctrl+L` — title, year, author, party, city, address.

## ZXDB catalog

The next line of the drive menu is *ZXDB* (the open Spectrum Computing database), read-only.

**Database**

- Lists come from a local index. The first opening asks "download the database (27 MB) from github.com"
  (a MySQL dump, about 1.5 s to read, a ~1.5 MB index in the cache); then no network is needed.
- `Ctrl+R` at the root updates the database; `F5` updates it before a copy by itself when GitHub has a
  newer one.
- `Ctrl+L` at the root — the database date and the number of programs.

**Structure**

- The root holds machines: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, other.
- Machine → letters (`#`, `0-9`, `A`…`Z`) → programs "Title (year)(publisher)" → the files of their
  releases (tapes, disks, snapshots, archives).
- Programs denied for distribution and those never released have no files (the status line says why).

**Keys**

- `Enter` on a file — download it into the cache (folder `zxdb`; hosts zxinfo.dk/media,
  spectrumcomputing.co.uk, worldofspectrum.org) and open it read-only.
- `F3` — view.
- `F5` — a file, program, letter, machine or the whole catalogue to a PC folder, SD or image.
- `Alt+F7` — search titles.

## TOSEC catalog

The next line of the drive menu is *TOSEC* (the TOSEC set of ZX Spectrum software, the September 2023
mirror on archive.org), read-only.

**Structure**

- The root holds the Sinclair folder → the machines QL, ZX Spectrum, ZX81 (as in the TOSEC tree; QL and
  ZX81 are the open 2012 sets, ZX80 has no open set).
- Machine → categories (Games, Demos, Music…) → letters → title folders → files (named by the TOSEC
  convention).
- A category's list is read the first time it is opened (Games takes about half a minute) and kept in the
  cache.

**Keys**

- `Enter` on an image — download it into the cache and open it read-only.
- `F3` — view.
- `F5` — a file, title, letter, category or the whole catalogue to a PC folder, SD or image.
- `Alt+F7` — search titles in the category.
- `Ctrl+R` at the root reads the categories again, inside a category — its list.

## sinclairql.net catalog

The last line of the drive menu is *sinclairql.net*, read-only: the Sinclair QL programs of THE DISTRIBUTION.
- Games holds the games, an archive each; Programs holds programs in the folders of the set (CLUBQL, GRAPHICS, PSION, UTILS…).
- The site keeps everything in one 3 GB archive. SN reads only its list of files (2 MB, once) and the files you open or copy.
- `Enter` opens an archive, `F3` views a file, `F5` copies files and folders: what is there already is skipped.
- `Alt+F7` searches names in the current folder and below, `Ctrl+R` reads the list again.
- The documents, magazines and disk images of the set are not shown.

## Copying from the catalogs

`F5` works the same from every catalog:

- Above the bar a line "Copied N, there N, failed N" counts what was copied, was there already and
  failed; for zxart.ee also "not offered N" — releases without a file.
- A file already in place is not downloaded when it is whole: of the size the site's list gives, or, with
  no size, a zip that opens.
- A download is written to a temporary `.sn-part` and renamed, so a stop leaves no half files and `F5`
  again goes on where it stopped.
- TOSEC and ZXDB first look for what is there (the "Checking" line): "Files" and the time left count only
  what is to be downloaded.
- The time left goes by the mean size of the files downloaded so far and the speed.
- Server answers 5xx and 429 and broken connections are asked again after 2, 4 and 8 s (or after
  Retry-After).
- A server that does not answer is left out for the rest of the copy when the file has another.
- What failed is listed at the end; the rest is copied.

## Formats (brief)

- TR-DOS: TRD, SCL, FDI, FDD, Hobeta files; UDI and TD0 (read-only); TAP, TZX and PZX tapes, CSW and WAV (read-only); ZX Microdrive MDR cartridges (F2 creates an empty one);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 creates a hard disk MBH too), +D/DISCiPLE MGT, Opus Discovery OPD (F2 creates), Kempston Disk Interface KDI (F2 creates), SAM Coupé disks;
- Sinclair QL: IMG floppies, MDV cartridges, QXL.WIN hard disks (with folders; F2 creates an empty one);
- IS-DOS disks (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, Z80/SLT/SNA/SNX/SP/SZX snapshots, IF2 ROM and Timex DCK cartridges (read-only);
- ZX81 (`.p`, `.z81`) and ZX80 (`.o`) programs: rows (system variables, BASIC, screen, variables) and a BASIC listing via `F3` (read-only);
- SD card images (FAT12/16/32), HDF hard disks (FAT — with writing and F2; +3e IDEDOS — read-only) and ZIP, TAR, 7Z and RAR archives — as folders.

Details on each format are in the help (`F1` → *Image formats*) and in
[formats.en.md](formats.en.md).

## Settings

Settings are stored in the `sn.toml` file (formerly `config.cfg`, which is still read):

- next to the program (`sn.exe`, `sn`), if the file is there — a portable copy (zip for Windows,
  `.tar.gz` for Linux);
- Windows, program folder not writable: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (`.deb` package): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

The program saves there by itself the panel folders and modes, the window and the colors — on exit and on
`Shift+F9`; it does not touch your own lines (`[keys]`, `[favorites]`, comments). Colors —
`F10` → *Options* → *Colors*. An example of your own lines:

```toml
[keys]                      # your own keys on top of the standard ones
"alt+q" = "Quit"

[favorites]                 # favorite folders of the drive menu (Alt+F1/Alt+F2);
                            # the paths below are samples, replace them with your own
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter runs a file in the emulator;
                            # the path is a sample, specify your own emulator
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — full path to the file

[emulator.ext]              # your own emulator for an extension
nex = 'C:\Emul\CSpect\CSpect.exe'
```

In a double-quoted string `\` is written as `\\`; in single quotes — as is. `~` is the home
folder. Errors in the file are shown in the bottom line, and the program takes default values.
