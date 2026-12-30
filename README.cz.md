# Spectrum Navigator

**Čeština** · [Русский](README.ru.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Slovenčina](README.sk.md) · [Polski](README.pl.md)

Dvoupanelový správce souborů ve stylu FAR pro obrazy Sinclair a kompatibilních počítačů.
Pokračování projektu [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Příručka — [read_me.cz.md](docs/read_me.cz.md) a `F1` v programu; další jazyky a popis formátů — v části „Formáty“.

## Instalace

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, příručka `read_me`, přehled formátů `formats` a jejich
  popis `formats-spec` v 7 jazycích (ru, en, es, it, sk, cz, pl). Před rozbalením: „Vlastnosti“ archivu → „Odblokovat“
  (jinak spuštění zastaví SmartScreen). Instalace není potřeba.
- **Linux** — `.deb` (příkaz `sn`, položka v nabídce) nebo `.tar.gz` (`sn`, `sn.toml` a stejné dokumenty).
  Ubuntu 22.04 / Debian 12 a novější, grafická pracovní plocha.
- **macOS** (Apple Silicon) — `.dmg`: přetáhněte „Spectrum Navigator“ do složky Aplikace (stejné dokumenty jsou v obrazu). Program
  je podepsán bez certifikátu Apple: při prvním spuštění Nastavení systému → Soukromí a zabezpečení → „Přesto otevřít“. macOS 11 a novější.
  Stažený `.dmg` je třeba pustit přes Gatekeeper ručně.
  Pokud tlačítko „Přesto otevřít“ chybí, v Terminálu: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formáty

| Formát | Systém | Zápis | Vytvoření (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — i IS-DOS) | ✅ TR-DOS | — |
| Hobeta | soubor TR-DOS na PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | pásky | ✅ | ✅ |
| CSW | pásky (impulzy) | — | — |
| WAV | nahrávky pásek | — | — |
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
| Z80, SLT, SNA, SNX, SP, SZX | snímky paměti | — | — |
| P, Z81, O | programy ZX81, ZX80 | — | — |
| ROM, DCK | cartridge Interface 2, Timex | — | — |
| IMG, MMC, SD | obrazy SD karet (FAT12/16/32) | ✅ | ✅ |
| HDF | pevné disky IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Všechny obrazy se otevírají jako složky (`Enter`) a kopírují se ven (`F5`). Typ se určuje podle obsahu,
přípona je jen nápověda.

Dokumentace:

| Jazyk | Příručka | Formáty | Popis |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Možnosti

- **Obrazy jako složky.** Obrazy, archivy zip, tar, 7z a rar, SD karty a HDF se otevírají jako složky; kopírování, přesun, mazání,
  přejmenování mezi PC, obrazy a SD v obou směrech; `F4` — parametry souboru (typ, start, délka),
  `Alt+L` — jmenovka disku. Soubory TR-DOS na PC jsou Hobeta (`Alt+F5` — bez hlavičky, `Alt+R` — převod tam a zpět).
- **Nové obrazy** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 a SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, diskety, kazety a pevné disky QL, SD karty (FAT32) a HDF (FAT).
- **TR-DOS:** `F7` posune soubory těsně k sobě, `Alt+C` vynuluje nepoužité sektory, `Alt+P` zabalí a zkrátí obraz.
- **Prohlížení** (`F3`): text, hex, výpis BASICu (ZX Spectrum, SAM Coupé, ZX81, ZX80), adresář a rozložení obrazu; hledání textu a
  bajtů; kódování CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Hledání souborů** (`Alt+F7`), i uvnitř obrazů disků a pásek; `Alt+S` — rychlé hledání v panelu.
- **Katalogy programů v panelu** (nabídka disků, pouze pro čtení):
  - [zxart.ee](https://zxart.ee) — platformy → kategorie → písmena → programy → vydání;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — dema, dárky, crack intra, skupiny, intra, sbírky disků;
  - [sinclairql.net](https://sinclairql.net/repository.html) — programy pro Sinclair QL ze sady THE DISTRIBUTION: 223 her a přes 1200 archivů s programy;
  - [ZXDB](https://github.com/zxdb/ZXDB) (otevřená databáze [Spectrum Computing](https://spectrumcomputing.co.uk)) — lokální index z výpisu na GitHubu (27 MB, jednou);
  - TOSEC z archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (září 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) a [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` otevře soubor z mezipaměti, `F5` zkopíruje soubor, program, písmeno nebo celou sekci do složky na PC, na SD nebo do
  obrazu; už stažené se přeskočí, přerušené kopírování pokračuje opětovným `F5`; `Ctrl+R` nebo
  výběr katalogu v nabídce disků znovu načte seznamy tohoto serveru.
- **Emulátor:** `Shift+Enter` spustí soubor (v obrazu — samotný obraz) příkazem ze `sn.toml`.
- **Rozhraní jako ve FAR:** nabídky, lišta kláves, nabídka disků s oblíbenými složkami, nápověda `F1`, rychlé
  prohlížení a informační panel, režimy panelů, porovnání panelů, historie složek, barevná schémata,
  vlastní klávesy; myš; označování podle masky, řazení; dlouhé operace běží na pozadí a lze je zrušit. Pokud se klávesy F
  k programu nedostanou (vzdálená plocha): `Esc`, poté číslice nebo písmeno.

## Klávesy

| Klávesa | Akce |
|---|---|
| `Enter` / `Ctrl+PgUp` | vstoupit / vystoupit |
| `F1` | nápověda |
| `F2` | nový obraz |
| `F3` / `Alt+F3` | prohlížet / jako text |
| `F4` | parametry souboru |
| `F5` / `Alt+F5` | kopírovat / bez hlavičky Hobeta |
| `F6` / `F9` | přesunout / přejmenovat |
| `F7` / `F8` | nová složka (v obrazu — posunout soubory těsně k sobě) / smazat |
| `F10` | nabídka |
| `Alt+F1` / `Alt+F2` | nabídka disků levého / pravého panelu |
| `Alt+F7` / `Alt+S` | hledání souborů / rychlé hledání v panelu |
| `Alt+L` | jmenovka disku |
| `Alt+C` / `Alt+P` | TRD: vynulovat nepoužité sektory / zabalit a zkrátit obraz |
| `Alt+R` | soubor na PC: Hobeta ↔ soubor bez hlavičky |
| `Shift+Enter` | spustit soubor (v obrazu — samotný obraz) v emulátoru ze sekce `[emulator]` souboru `sn.toml` |
| `Ins`, mezerník, `Ctrl+T` / `*` / `Ctrl+A` | označit soubor / invertovat označení / označit všechny soubory |
| `+` / `-` | označit / zrušit označení podle masky |
| `Shift+↑` / `Shift+↓` | označovat při pohybu po seznamu |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | řazení: název / přípona / velikost / datum / bez řazení; opakované stisknutí obrátí pořadí (v rámečku panelu písmeno: n x s d u, velké — opačné pořadí) |
| `Ctrl+1` … `Ctrl+4` | režim panelu: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | rychlé prohlížení / informace |
| `Ctrl+R` | znovu načíst panel (v katalogu serveru — zeptat se serveru znovu) |
| `Ctrl+U` | vyměnit panely |
| `Alt+F11` | porovnat panely: označit soubory, které v druhém panelu chybí nebo mají jinou velikost |
| `Alt+F12` | historie složek a obrazů |
| `Shift+F9` | uložit nastavení |
| `Ctrl+X` | konec |

V prohlížení (`F3`): `F4` — režim (text, hex, BASIC, adresář obrazu), `F7` / `Shift+F7` — hledání textu nebo hex bajtů
(`F3 00 C9`) / další shoda, `F8` — kódování.

## Nastavení

Soubor `sn.toml`:

- vedle programu, pokud tam je;
- jinak ve Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- v Linuxu — `~/.config/spectrum-navigator/sn.toml`;
- v macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program jej ukládá při ukončení a přes `Shift+F9`.

Co lze nastavit:

- **barvy** — `F10` → Options → Colors;
- **emulátor** pro `Shift+Enter` — sekce `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — úplná cesta k souboru); `[emulator.ext]` — vlastní příkaz pro příponu (`trd = "..."`);
- **vlastní klávesy** — sekce `[keys]`;
- **oblíbené složky** nabídky disků — sekce `[favorites]`.

Podrobnosti — v příručce.

## Sestavení

Je potřeba Rust 1.88+ a kompilátor C++ (pro knihovnu UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ z MinGW-w64: v `..\mingw64` nebo v PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (jsou potřeba Xcode Command Line Tools).

## Autoři

FasterHLM, Claude (Anthropic). Na základě ZX Spectrum Navigator od RomanRom2.

## Licence

MIT, viz [LICENSE](LICENSE). Zdrojové kódy UnRAR ve `vendor/` mají vlastní licenci UnRAR.
