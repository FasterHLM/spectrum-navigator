# Spectrum Navigator

**Slovenčina** · [Русский](README.ru.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Čeština](README.cz.md) · [Polski](README.pl.md)

Dvojpanelový správca súborov v štýle FAR pre obrazy Sinclair a kompatibilných počítačov.
Pokračovanie projektu [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Príručka — [read_me.sk.md](docs/read_me.sk.md) a `F1` v programe; ďalšie jazyky a opis formátov — v časti „Formáty“.

## Inštalácia

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, príručka `read_me`, prehľad formátov `formats` a ich
  opis `formats-spec` v 7 jazykoch (ru, en, es, it, sk, cz, pl). Pred rozbalením: „Vlastnosti“ archívu → „Odblokovať“
  (inak spustenie zastaví SmartScreen). Inštalácia nie je potrebná.
- **Linux** — `.deb` (príkaz `sn`, položka v ponuke) alebo `.tar.gz` (`sn`, `sn.toml` a rovnaké dokumenty).
  Ubuntu 22.04 / Debian 12 a novšie, grafická pracovná plocha.
- **macOS** (Apple Silicon) — `.dmg`: presuňte „Spectrum Navigator“ do priečinka Aplikácie (rovnaké dokumenty sú v obraze). Program
  je podpísaný bez certifikátu Apple: pri prvom spustení Systémové nastavenia → Súkromie a bezpečnosť → „Napriek tomu otvoriť“. macOS 11 a novší.
  Stiahnutý `.dmg` treba cez Gatekeeper pustiť ručne.
  Ak tlačidlo „Napriek tomu otvoriť“ chýba, v Termináli: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formáty

| Formát | Systém | Zápis | Vytvorenie (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — aj IS-DOS) | ✅ TR-DOS | — |
| Hobeta | súbor TR-DOS na PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | pásky | ✅ | ✅ |
| CSW | pásky (impulzy) | — | — |
| WAV | nahrávky pások | — | — |
| MDR | kazety ZX Microdrive | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (disketa, pevný disk) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: diskety, kazety Microdrive, pevné disky QXL.WIN | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | disky IS-DOS | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | snímky pamäte | — | — |
| P, Z81, O | programy ZX81, ZX80 | — | — |
| ROM, DCK | cartridge Interface 2, Timex | — | — |
| IMG, MMC, SD | obrazy SD kariet (FAT12/16/32) | ✅ | ✅ |
| HDF | pevné disky IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Všetky obrazy sa otvárajú ako priečinky (`Enter`) a kopírujú sa von (`F5`). Typ sa určuje podľa obsahu,
prípona je len nápoveda.

Dokumentácia:

| Jazyk | Príručka | Formáty | Opis |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Možnosti

- **Obrazy ako priečinky.** Obrazy, archívy zip, tar, 7z a rar, SD karty a HDF sa otvárajú ako priečinky; kopírovanie, presun, mazanie,
  premenovanie medzi PC, obrazmi a SD v oboch smeroch; `F4` — parametre súboru (typ, štart, dĺžka),
  `Alt+L` — menovka disku. Súbory TR-DOS na PC sú Hobeta (`Alt+F5` — bez hlavičky, `Alt+R` — prevod tam a späť).
- **Nové obrazy** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 a SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, diskety, kazety a pevné disky QL, SD karty (FAT32) a HDF (FAT).
- **TR-DOS:** `F7` posunie súbory tesne k sebe, `Alt+C` vynuluje nepoužité sektory, `Alt+P` zbalí a skráti obraz.
- **Prezeranie** (`F3`): text, hex, výpis BASICu (ZX Spectrum, SAM Coupé, ZX81, ZX80), adresár a rozloženie obrazu; hľadanie textu a
  bajtov; kódovania CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Hľadanie súborov** (`Alt+F7`), aj vnútri obrazov diskov a pások; `Alt+S` — rýchle hľadanie v paneli.
- **Katalógy programov v paneli** (ponuka diskov, len na čítanie):
  - [zxart.ee](https://zxart.ee) — platformy → kategórie → písmená → programy → vydania;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — dema, darčeky, crack intrá, skupiny, intrá, zbierky diskov;
  - [sinclairql.net](https://sinclairql.net/repository.html) — programy pre Sinclair QL zo sady THE DISTRIBUTION: 223 hier a vyše 1200 archívov s programami;
  - [ZXDB](https://github.com/zxdb/ZXDB) (otvorená databáza [Spectrum Computing](https://spectrumcomputing.co.uk)) — lokálny index z výpisu na GitHube (27 MB, raz);
  - TOSEC z archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (september 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) a [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` otvorí súbor z vyrovnávacej pamäte, `F5` skopíruje súbor, program, písmeno alebo celú sekciu do priečinka na PC, na SD alebo do
  obrazu; už stiahnuté sa preskočí, prerušené kopírovanie pokračuje opätovným `F5`; `Ctrl+R` alebo
  výber katalógu v ponuke diskov znova načíta zoznamy tohto servera.
- **Emulátor:** `Shift+Enter` spustí súbor (v obraze — samotný obraz) príkazom zo `sn.toml`.
- **Rozhranie ako vo FAR:** ponuky, lišta klávesov, ponuka diskov s obľúbenými priečinkami, pomoc `F1`, rýchle
  prezeranie a informačný panel, režimy panelov, porovnanie panelov, história priečinkov, farebné schémy,
  vlastné klávesy; myš; označovanie podľa masky, zoradenie; dlhé operácie bežia na pozadí a dajú sa zrušiť. Ak sa klávesy F
  nedostanú k programu (vzdialená plocha): `Esc`, potom číslica alebo písmeno.

## Klávesy

| Kláves | Akcia |
|---|---|
| `Enter` / `Ctrl+PgUp` | vstúpiť / vystúpiť |
| `F1` | pomoc |
| `F2` | nový obraz |
| `F3` / `Alt+F3` | prezerať / ako text |
| `F4` | parametre súboru |
| `F5` / `Alt+F5` | kopírovať / bez hlavičky Hobeta |
| `F6` / `F9` | presunúť / premenovať |
| `F7` / `F8` | nový priečinok (v obraze — posunúť súbory tesne k sebe) / zmazať |
| `F10` | ponuka |
| `Alt+F1` / `Alt+F2` | ponuka diskov ľavého / pravého panela |
| `Alt+F7` / `Alt+S` | hľadanie súborov / rýchle hľadanie v paneli |
| `Alt+L` | menovka disku |
| `Alt+C` / `Alt+P` | TRD: vynulovať nepoužité sektory / zbaliť a skrátiť obraz |
| `Alt+R` | súbor na PC: Hobeta ↔ súbor bez hlavičky |
| `Shift+Enter` | spustiť súbor (v obraze — samotný obraz) v emulátore zo sekcie `[emulator]` súboru `sn.toml` |
| `Ins`, medzerník, `Ctrl+T` / `*` / `Ctrl+A` | označiť súbor / invertovať označenie / označiť všetky súbory |
| `+` / `-` | označiť / zrušiť označenie podľa masky |
| `Shift+↑` / `Shift+↓` | označovať pri pohybe po zozname |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | zoradenie: názov / prípona / veľkosť / dátum / bez zoradenia; opakované stlačenie obráti poradie (v rámčeku panela písmeno: n x s d u, veľké — opačné poradie) |
| `Ctrl+1` … `Ctrl+4` | režim panela: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | rýchle prezeranie / informácie |
| `Ctrl+R` | znova načítať panel (v katalógu servera — opýtať sa servera znova) |
| `Ctrl+U` | vymeniť panely |
| `Alt+F11` | porovnať panely: označiť súbory, ktoré v druhom paneli chýbajú alebo majú inú veľkosť |
| `Alt+F12` | história priečinkov a obrazov |
| `Shift+F9` | uložiť nastavenia |
| `Ctrl+X` | koniec |

V prezeraní (`F3`): `F4` — režim (text, hex, BASIC, adresár obrazu), `F7` / `Shift+F7` — hľadanie textu alebo hex bajtov
(`F3 00 C9`) / ďalšia zhoda, `F8` — kódovanie.

## Nastavenia

Súbor `sn.toml`:

- vedľa programu, ak tam je;
- inak vo Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- v Linuxe — `~/.config/spectrum-navigator/sn.toml`;
- v macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program ho ukladá pri ukončení a cez `Shift+F9`.

Čo sa dá nastaviť:

- **farby** — `F10` → Options → Colors;
- **emulátor** pre `Shift+Enter` — sekcia `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — úplná cesta k súboru); `[emulator.ext]` — vlastný príkaz pre príponu (`trd = "..."`);
- **vlastné klávesy** — sekcia `[keys]`;
- **obľúbené priečinky** ponuky diskov — sekcia `[favorites]`.

Podrobnosti — v príručke.

## Zostavenie

Treba Rust 1.88+ a kompilátor C++ (pre knižnicu UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ z MinGW-w64: v `..\mingw64` alebo v PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (potrebné sú Xcode Command Line Tools).

## Autori

FasterHLM, Claude (Anthropic). Na základe ZX Spectrum Navigator od RomanRom2.

## Licencia

MIT, pozri [LICENSE](LICENSE). Zdrojové kódy UnRAR vo `vendor/` majú vlastnú licenciu UnRAR.
