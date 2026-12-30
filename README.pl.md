# Spectrum Navigator

**Polski** · [Русский](README.ru.md) · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Slovenčina](README.sk.md) · [Čeština](README.cz.md)

Dwupanelowy menedżer plików w stylu FAR dla obrazów komputerów Sinclair i kompatybilnych.
Rozwinięcie [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Podręcznik — [read_me.pl.md](docs/read_me.pl.md) i `F1` w programie; pozostałe języki i opis formatów — w sekcji „Formaty”.

## Instalacja

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, podręcznik `read_me`, przegląd formatów `formats` i ich
  opis `formats-spec` w 7 językach (ru, en, es, it, sk, cz, pl). Przed rozpakowaniem: „Właściwości” archiwum → „Odblokuj”
  (w przeciwnym razie SmartScreen zatrzyma uruchomienie). Instalacja nie jest potrzebna.
- **Linux** — `.deb` (polecenie `sn`, pozycja w menu) lub `.tar.gz` (`sn`, `sn.toml` i te same dokumenty).
  Ubuntu 22.04 / Debian 12 i nowsze, pulpit graficzny.
- **macOS** (Apple Silicon) — `.dmg`: przeciągnij „Spectrum Navigator” do folderu Aplikacje (te same dokumenty są w obrazie). Program
  jest podpisany bez certyfikatu Apple: przy pierwszym uruchomieniu Ustawienia systemowe → Prywatność i ochrona → „Otwórz mimo to”. macOS 11 lub nowszy.
  Pobrany `.dmg` trzeba ręcznie przepuścić przez Gatekeeper.
  Jeśli przycisku „Otwórz mimo to” nie ma, w Terminalu: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formaty

| Format | System | Zapis | Tworzenie (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — także IS-DOS) | ✅ TR-DOS | — |
| Hobeta | plik TR-DOS na PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | taśmy | ✅ | ✅ |
| CSW | taśmy (impulsy) | — | — |
| WAV | nagrania taśm | — | — |
| MDR | kartridże ZX Microdrive | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (dyskietka, dysk twardy) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: dyskietki, kartridże Microdrive, dyski twarde QXL.WIN | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | dyski IS-DOS | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | zrzuty pamięci | — | — |
| P, Z81, O | programy ZX81, ZX80 | — | — |
| ROM, DCK | kartridże Interface 2, Timex | — | — |
| IMG, MMC, SD | obrazy kart SD (FAT12/16/32) | ✅ | ✅ |
| HDF | dyski twarde IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Wszystkie obrazy otwierają się jak foldery (`Enter`) i są kopiowane na zewnątrz (`F5`). Typ jest rozpoznawany po zawartości,
rozszerzenie jedynie podpowiada.

Dokumentacja:

| Język | Podręcznik | Formaty | Opis |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Możliwości

- **Obrazy jako foldery.** Obrazy, archiwa zip, tar, 7z i rar, karty SD i HDF otwierają się jak foldery; kopiowanie, przenoszenie, usuwanie,
  zmiana nazw między PC, obrazami i SD w obie strony; `F4` — parametry pliku (typ, start, długość),
  `Alt+L` — etykieta dysku. Pliki TR-DOS na PC to Hobeta (`Alt+F5` — bez nagłówka, `Alt+R` — zamiana tam i z powrotem).
- **Nowe obrazy** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 i SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, dyskietki, kartridże i dyski twarde QL, karty SD (FAT32) i HDF (FAT).
- **TR-DOS:** `F7` przesuwa pliki ciasno obok siebie, `Alt+C` zeruje nieużywane sektory, `Alt+P` kompresuje i przycina obraz.
- **Podgląd** (`F3`): tekst, hex, listing BASIC-a (ZX Spectrum, SAM Coupé, ZX81, ZX80), katalog i układ obrazu; wyszukiwanie tekstu i
  bajtów; kodowania CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Wyszukiwanie plików** (`Alt+F7`), także wewnątrz obrazów dysków i taśm; `Alt+S` — szybkie wyszukiwanie w panelu.
- **Katalogi programów w panelu** (menu dysków, tylko do odczytu):
  - [zxart.ee](https://zxart.ee) — platformy → kategorie → litery → programy → wydania;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — dema, prezenty, crack intra, grupy, intra, zbiory dysków;
  - [sinclairql.net](https://sinclairql.net/repository.html) — programy dla Sinclair QL z zestawu THE DISTRIBUTION: 223 gry i ponad 1200 archiwów z programami;
  - [ZXDB](https://github.com/zxdb/ZXDB) (otwarta baza [Spectrum Computing](https://spectrumcomputing.co.uk)) — lokalny indeks z zrzutu na GitHubie (27 MB, jednorazowo);
  - TOSEC z archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (wrzesień 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) i [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` otwiera plik z pamięci podręcznej, `F5` kopiuje plik, program, literę lub całą sekcję do folderu na PC, na kartę SD lub do
  obrazu; to, co już pobrano, jest pomijane, przerwane kopiowanie wznawia ponowne `F5`; `Ctrl+R` lub
  wybór katalogu w menu dysków ponownie wczytuje listy tego serwisu.
- **Emulator:** `Shift+Enter` uruchamia plik (dla pliku w obrazie — sam obraz) poleceniem z `sn.toml`.
- **Interfejs jak w FAR:** menu, pasek klawiszy, menu dysków z ulubionymi folderami, pomoc `F1`, szybki
  podgląd i panel informacji, tryby paneli, porównywanie paneli, historia folderów, schematy kolorów,
  własne klawisze; mysz; zaznaczanie według maski, sortowanie; długie operacje działają w tle i można je anulować. Jeśli klawisze F
  nie docierają do programu (zdalny pulpit): `Esc`, a następnie cyfra lub litera.

## Klawisze

| Klawisz | Działanie |
|---|---|
| `Enter` / `Ctrl+PgUp` | wejdź / wyjdź |
| `F1` | pomoc |
| `F2` | nowy obraz |
| `F3` / `Alt+F3` | podgląd / jako tekst |
| `F4` | parametry pliku |
| `F5` / `Alt+F5` | kopiuj / bez nagłówka Hobeta |
| `F6` / `F9` | przenieś / zmień nazwę |
| `F7` / `F8` | nowy folder (w obrazie — przesuń pliki ciasno obok siebie) / usuń |
| `F10` | menu |
| `Alt+F1` / `Alt+F2` | menu dysków lewego / prawego panelu |
| `Alt+F7` / `Alt+S` | wyszukiwanie plików / szybkie wyszukiwanie w panelu |
| `Alt+L` | etykieta dysku |
| `Alt+C` / `Alt+P` | TRD: wyzeruj nieużywane sektory / skompresuj i przytnij obraz |
| `Alt+R` | plik na PC: Hobeta ↔ plik bez nagłówka |
| `Shift+Enter` | uruchom plik (dla pliku w obrazie — sam obraz) w emulatorze z sekcji `[emulator]` pliku `sn.toml` |
| `Ins`, spacja, `Ctrl+T` / `*` / `Ctrl+A` | zaznacz plik / odwróć zaznaczenie / zaznacz wszystkie pliki |
| `+` / `-` | zaznacz / odznacz według maski |
| `Shift+↑` / `Shift+↓` | zaznaczaj, poruszając się po liście |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | sortowanie: nazwa / rozszerzenie / rozmiar / data / bez sortowania; ponowne naciśnięcie odwraca kolejność (w ramce panelu litera: n x s d u, wielka — odwrotna kolejność) |
| `Ctrl+1` … `Ctrl+4` | tryb panelu: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | szybki podgląd / informacje |
| `Ctrl+R` | wczytaj panel ponownie (w katalogu serwisu — zapytaj serwis jeszcze raz) |
| `Ctrl+U` | zamień panele miejscami |
| `Alt+F11` | porównaj panele: zaznacz pliki, których nie ma w drugim panelu lub które mają inny rozmiar |
| `Alt+F12` | historia folderów i obrazów |
| `Shift+F9` | zapisz ustawienia |
| `Ctrl+X` | wyjście |

W podglądzie (`F3`): `F4` — tryb (tekst, hex, BASIC, katalog obrazu), `F7` / `Shift+F7` — wyszukiwanie tekstu lub bajtów hex
(`F3 00 C9`) / następne trafienie, `F8` — kodowanie.

## Ustawienia

Plik `sn.toml`:

- obok programu, jeśli tam jest;
- w przeciwnym razie w Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- w Linuksie — `~/.config/spectrum-navigator/sn.toml`;
- w macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program zapisuje go przy wyjściu i po `Shift+F9`.

Co można skonfigurować:

- **kolory** — `F10` → Options → Colors;
- **emulator** dla `Shift+Enter` — sekcja `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — pełna ścieżka pliku); `[emulator.ext]` — osobne polecenie dla rozszerzenia (`trd = "..."`);
- **własne klawisze** — sekcja `[keys]`;
- **ulubione foldery** menu dysków — sekcja `[favorites]`.

Szczegóły — w podręczniku.

## Kompilacja

Potrzebne są Rust 1.88+ i kompilator C++ (dla biblioteki UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ z MinGW-w64: w `..\mingw64` lub w PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (wymaga Xcode Command Line Tools).

## Autorzy

FasterHLM, Claude (Anthropic). Na podstawie ZX Spectrum Navigator autorstwa RomanRom2.

## Licencja

MIT, zob. [LICENSE](LICENSE). Źródła UnRAR w `vendor/` mają własną licencję UnRAR.
