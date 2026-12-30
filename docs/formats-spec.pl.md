# Formaty plików ZX Spectrum i Sinclair

## Spis treści

- [Oznaczenia](#oznaczenia)
- [TR-DOS](#tr-dos)
  - [TRD](#trd)
  - [SCL](#scl)
  - [Hobeta](#hobeta)
  - [FDI](#fdi)
  - [FDD](#fdd)
  - [UDI](#udi)
  - [TD0](#td0)
- [Taśmy](#taśmy)
  - [TAP](#tap)
  - [TZX](#tzx)
  - [PZX](#pzx)
  - [CSW](#csw)
  - [WAV](#wav)
- [Dyski innych systemów](#dyski-innych-systemów)
  - [DSK](#dsk)
  - [D80, D40](#d80-d40)
  - [MBD, MBH](#mbd-mbh)
  - [MGT](#mgt)
  - [SAM Coupé](#sam-coupé)
  - [OPD](#opd)
  - [KDI](#kdi)
  - [IS-DOS](#is-dos)
- [Microdrive i Sinclair QL](#microdrive-i-sinclair-ql)
  - [MDR](#mdr)
  - [QL IMG](#ql-img)
  - [MDV](#mdv)
  - [QXL.WIN](#qxlwin)
- [Programy](#programy)
  - [NEX](#nex)
  - [SPG](#spg)
  - [ZX81 .p/.z81](#zx81-pz81)
  - [ZX80 .o](#zx80-o)
- [Kartridże](#kartridże)
  - [IF2 ROM](#if2-rom)
  - [Timex DCK](#timex-dck)
- [Zrzuty pamięci](#zrzuty-pamięci)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Nośniki](#nośniki)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Indeks sum kontrolnych i kodowań](#indeks-sum-kontrolnych-i-kodowań)

---

# Oznaczenia

| Oznaczenie | Znaczenie |
|---|---|
| Kolejność bajtów | little-endian (najpierw młodszy bajt), jeśli w rozdziale nie podano inaczej |
| big-endian | tylko tam, gdzie wskazano w rozdziale (pola QL i kilku innych formatów) |
| `+0x0E` | przesunięcie od początku struktury, szesnastkowe |
| Rozmiar | dziesiętny, w bajtach |
| `#FF`, `0xFF` | liczby szesnastkowe |

# TR-DOS

Dysk Beta Disk / TR-DOS i jego kontenery. Wspólne struktury (adresowanie, katalog, typy plików, sektor systemowy) opisano raz, w rozdziale [TRD](#trd); pozostałe formaty tej rodziny odwołują się do niego.

## TRD

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Maszyny i DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM i inne klony ZX Spectrum z kontrolerem Beta Disk |
| Emulatory | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 i inne |

Surowy obraz dysku Beta Disk: sektory jeden po drugim. TR-DOS (Technology Research DOS) to podstawowy system plików klonów Spectrum z Beta Disk. Ten sam katalog i sektor systemowy są używane w kontenerach [FDI](#fdi), [FDD](#fdd), [UDI](#udi), [TD0](#td0); kontenery różnią się wyłącznie sposobem wyszukiwania sektora według numeru. Katalog jest także w [SCL](#scl).

**Rozpoznanie TRD**

| Kryterium | Wartość |
|---|---|
| Długość | co najmniej `0x900` bajtów |
| Sektor systemowy | w sektorze 8 ścieżki 0 (`+0x800`) znajduje się poprawny sektor systemowy |
| Rozszerzenie | nie jest używane |

**Układ**

| Parametr | Wartość |
|---|---|
| Przesunięcie sektora | `ścieżka_liniowa × 4096 + sektor × 256` |
| Przeplot stron | ścieżka 0 strona 0, ścieżka 0 strona 1, ścieżka 1 strona 0 i tak dalej |
| Pełny dysk | 80 cylindrów × 2 strony = 160 ścieżek liniowych = 655 360 bajtów |
| Obcięty obraz | końca obrazu może brakować; brakujące sektory uznaje się za zerowe |
| Liczba ścieżek | większa z wartości: „długość pliku podzielona z zaokrągleniem w górę przez 4096” i wartości wynikającej z typu dysku (`0x16` → 160, `0x17` i `0x18` → 80, `0x19` → 40) |

**Geometria**

| Co | Wartość |
|---|---|
| Sektor | 256 bajtów, 16 na ścieżce |
| Ścieżek | 160 liniowych (80 cylindrów, 2 strony) lub 80 (40 cylindrów) |
| Rozmiar pełnego obrazu | 655 360 (80×2) lub 327 680 (40×2) bajtów |
| Przeplot sektorów | brak, sektory idą według numerów 0…15 |

**Pusty sformatowany dysk**

| Co | Wartość |
|---|---|
| Zawartość | zera, następnie sektor systemowy |
| Cylindrów | 40 lub 80 |
| Pierwszy wolny sektor | 0 |
| Pierwsza wolna ścieżka | 1 |
| Typ dysku | `0x16` dla 80 cylindrów, `0x17` dla 40 |
| Liczba plików | 0 |
| Wolnych sektorów | `(cylindry × 2 − 1) × 16` (2544 lub 1264) |
| Znacznik TR-DOS | `0x10` |
| Etykieta (11 bajtów) | uzupełniana spacjami |

### Adresowanie TR-DOS

| Parametr | Wartość |
|---|---|
| Ścieżka liniowa | `cylinder × 2 + strona` |
| Sektor | 256 bajtów, 16 na ścieżce |
| Numer sektora w kontrolerze | R = 1…16 |
| Numer sektora w tabelach | 0…15 (R − 1); numer w nawiasach to R |

### Katalog TR-DOS

Katalog zajmuje 8 sektorów (ścieżka 0, sektory 0–7), po 16 wpisów po 16 bajtów. Maksymalnie 128 wpisów.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | nazwa | Nazwa pliku, uzupełniona spacjami. Pierwszy bajt 0 — koniec katalogu, 1 — plik usunięty. |
| +0x08 | 1 | typ | Litera typu (patrz tabela poniżej). |
| +0x09 | 2 | start | Adres startowy; w BASIC-u — pełna długość danych (program i zmienne). |
| +0x0B | 2 | length | Długość w bajtach; w BASIC-u — długość samego programu bez zmiennych. |
| +0x0D | 1 | sectors | Długość pliku w sektorach. |
| +0x0E | 1 | sektor | Numer pierwszego sektora (0–15). |
| +0x0F | 1 | ścieżka | Numer pierwszej ścieżki liniowej. |

Plik zajmuje `sectors` kolejnych sektorów, licząc według pozycji liniowych `ścieżka × 16 + sektor`, czyli przechodząc przez granice ścieżek.

### Typy plików TR-DOS

| Typ | Znaczenie | Pola |
|---|---|---|
| `B` | BASIC | `start` — pełna długość (program + zmienne), `length` — program. Po danych następuje ogon autostartu `80 AA lo hi` (numer wiersza). |
| `C` | kod | `start` — adres, `length` — długość. |
| `D` | dane (tablica) | `start` — parametr tablicy, `length` — długość. Cecha tablicy leży w bajcie `+0x09`, czyli w młodszym bajcie `start`: bit 6 = 1 — tablica liczbowa, 0 — znakowa; bajt `+0x0A` nie jest używany. |
| `#` | strumień (plik PRINT) | jak dane. |
| każdy inny | — | pole typu przechowuje dowolny bajt; pozostałe litery traktowane są jako kod. |

We wczesnych implementacjach pola BASIC-a były zapisane odwrotnie (`start` — program, `length` — całość, ogon po `length`). Taki plik rozpoznaje się po cechach: `length > start`, ogon `80 AA` stoi pod `length`, a pod `start` go nie ma.

### Sektor systemowy TR-DOS

Ścieżka 0, sektor 8 („sektor 9”); `+0x800` w TRD.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 225 | — | Nieużywane (`+0x00…+0xE0`). |
| +0xE1 | 1 | pierwszy wolny sektor | Numer sektora (0–15) na ścieżce z następnego pola. |
| +0xE2 | 1 | pierwsza wolna ścieżka | Ścieżka liniowa. |
| +0xE3 | 1 | typ dysku | Patrz tabela „Typy dysku” poniżej. |
| +0xE4 | 1 | liczba plików | Wpisów w katalogu (łącznie z usuniętymi). |
| +0xE5 | 2 | wolnych sektorów | |
| +0xE7 | 1 | znacznik TR-DOS | Zawsze `0x10`. |
| +0xE8 | 12 | — | Nieużywane (`+0xE8…+0xF3`). |
| +0xF4 | 1 | usuniętych plików | |
| +0xF5 | 11 | etykieta | TR-DOS pokazuje pierwsze 8 bajtów; trzy ostatnie to drukowalny ASCII (`0x20–0x7E`). |

**Typy dysku (`+0xE3`)**

| Wartość | Znaczenie |
|---|---|
| `0x16` | 80 ścieżek, dwie strony |
| `0x17` | 40 ścieżek, dwie strony |
| `0x18` | 80 ścieżek, jedna strona |
| `0x19` | 40 ścieżek, jedna strona |

**Rozpoznanie dysku TR-DOS**

| Pole | Warunek |
|---|---|
| `+0xE3` | w zakresie `0x16–0x19` |
| `+0xE4` | nie więcej niż 142 |
| `+0xE7` | `0x10` |

Poprawny dysk zawiera nie więcej niż 128 plików. W niestandardowych dyskach startowych sektor 9 może być wyzerowany przy `+0xE7 = 0x10`; katalog kończy się wtedy pierwszym wpisem, w którym pierwszy bajt wynosi 0 albo w nazwie występuje kod sterujący (poza pierwszym bajtem równym 1).

### Zapis w TR-DOS

- Nowy plik trafia do pierwszego wolnego sektora (`+0xE1/+0xE2`), wpis jest dodawany na końcu katalogu, licznik wolnych sektorów maleje.
- Usunięcie wpisuje `1` w pierwszy bajt nazwy i zwiększa licznik usuniętych.
- Kompresja przesuwa pliki ciasno do siebie i usuwa wpisy usunięte.
- Etykieta, nazwa, typ i parametry są przechowywane we wpisach katalogu i w sektorze systemowym.
- Skompresowany obraz można obciąć przed pierwszym wolnym sektorem (ale nie krócej niż `0x900`).

### Nazwy i kodowanie CP866

- Nazwy w TR-DOS, na PC i w FAT (krótkie nazwy), w [IS-DOS](#is-dos) są przechowywane w CP866.
- Nazwy Spectrum to ASCII i zestaw ZX (`£` pod `0x60`, `©` pod `0x7F`).

| Kody | Znaczenie |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Pseudografika |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` i twarda spacja |
| `0x00–0x1F`, `0x7F` | Kody sterujące |

## SCL

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Maszyny i DOS | Pliki TR-DOS (Beta Disk) w jednym archiwum bez pustego miejsca |
| Emulatory | UnrealSpeccy, Xpeccy, Fuse i inne |

Archiwum plików TR-DOS bez pustego miejsca: nagłówek, wpisy katalogu, dane plików w całych sektorach, suma kontrolna. Typy plików i pola wpisu — patrz [TRD](#trd).

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | sygnatura | `SINCLAIR`. |
| +0x08 | 1 | liczba plików | 0–255. |
| +0x09 | 14 × N | wpisy | Wpisy plików, patrz niżej. |
| po wpisach | suma `sectors × 256` | dane | Dane plików jedne po drugich, każdy zajmuje całkowitą liczbę sektorów. |
| na końcu | 4 | suma kontrolna | Patrz niżej. |

**Wpis pliku (14 bajtów)** — wpis katalogu TRD bez dwóch ostatnich bajtów (sektor i ścieżka)

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | nazwa | Nazwa TR-DOS, uzupełniona spacjami. |
| +0x08 | 1 | typ | Litera typu. |
| +0x09 | 2 | start | Jak w katalogu TR-DOS. |
| +0x0B | 2 | length | Jak w katalogu TR-DOS. |
| +0x0D | 1 | sectors | Długość pliku w sektorach. |

Minimalna długość pliku to `9 + 4` bajty.

**Suma kontrolna.** Suma wszystkich poprzednich bajtów pliku (od początku do końca danych), 32-bitowa liczba little-endian. W części obrazów suma jest zapisana jako o 65 536 mniejsza (błąd starych programów w Pascalu, które porównywały znakowe liczby 32-bitowe).

**Ograniczenia**

- Do 255 plików (w TRD, FDI i innych obrazach TR-DOS — do 128).
- Nowy plik jest dodawany na końcu; przy usuwaniu plik jest usuwany fizycznie.

## Hobeta

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Maszyny i DOS | Pojedyncze pliki TR-DOS na PC |
| Rozszerzenia | `.$b`, `.$c`, `.$d`, `.$#` (litera typu TR-DOS) |

Jeden plik TR-DOS z 17-bajtowym nagłówkiem. Rozszerzenie: `.$` i litera typu; w pliku bez nagłówka do nazwy dodaje się `!`. Typy i pola — patrz [TRD](#trd).

Cecha formatu: długość nie mniejsza niż 17 bajtów i zgodna suma kontrolna nagłówka.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | nazwa | Nazwa TR-DOS. |
| +0x08 | 1 | typ | Litera typu. |
| +0x09 | 2 | start | Jak w katalogu TR-DOS. |
| +0x0B | 2 | length | Jak w katalogu TR-DOS. |
| +0x0D | 1 | — | Zawsze 0: młodszy bajt słowa „zajęte bajty” (`sectors × 256`) w `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Długość w sektorach (starszy bajt tego samego słowa). |
| +0x0F | 2 | suma kontrolna | Patrz niżej. |
| +0x11 | … | dane | Treść pliku, dopełniona zerami do `sectors × 256`. |

**Suma kontrolna**: dla pierwszych 15 bajtów nagłówka (`h[0]…h[14]`) sumuje się `257 × h[i] + i`, wynik modulo 65 536. Równoważny zapis: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Warianty odczytu**

| Program | Cechy |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | Przy odczycie nie sprawdza sumy; sektory bierze z `+0x0D`, jeśli tam nie ma 0, w przeciwnym razie z `+0x0E`; brakujący koniec treści wypełnia zerami |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Czyta `+0x0D…+0x0E` jako słowo i wymaga, by było równe `length` zaokrąglonej w górę do 256 |

---

## FDI

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Maszyny i DOS | Dyski TR-DOS (Beta Disk), a także IS-DOS |
| Programy | UKV Spectrum Debugger, Spectaculator |
| Cecha szczególna | Przechowuje niestandardowe numery i rozmiary sektorów |

Obraz UKV Spectrum Debugger / Spectaculator: nagłówek, listy sektorów według ścieżek, dane. Katalog, sektor systemowy i typy plików TR-DOS — patrz [TRD](#trd).

**Nagłówek**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 3 | sygnatura | `FDI`. |
| +0x03 | 1 | ochrona przed zapisem | Różne od 0 — obraz jest chroniony przed zapisem. |
| +0x04 | 2 | cylindry | `cylindry × strony ≤ 256`. |
| +0x06 | 2 | strony | 2. |
| +0x08 | 2 | przesunięcie tekstu | |
| +0x0A | 2 | przesunięcie danych | Baza wszystkich przesunięć danych sektorów. |
| +0x0C | 2 | długość dod. nagłówka | Dalej zaczynają się nagłówki ścieżek. |
| +0x0E | `+0x0C` | dod. nagłówek | |

Bezpośrednio za nim idą nagłówki ścieżek (w kolejności `cylinder × 2 + strona`).

**Nagłówek ścieżki (7 bajtów) i lista sektorów**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 4 | przesunięcie ścieżki | Względem „przesunięcia danych”. |
| +4 | 2 | zarezerwowane | |
| +6 | 1 | liczba sektorów `n` | |
| +7 | 7 × n | sektory | Patrz niżej. |

Wpis sektora (7 bajtów):

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | C | Numer cylindra. |
| +1 | 1 | H | Numer strony. |
| +2 | 1 | R | Numer sektora. |
| +3 | 1 | N | Kod rozmiaru: rozmiar `128 << N`. |
| +4 | 1 | flagi | Flagi CRC i danych usuniętych. |
| +5 | 2 | przesunięcie danych | Względem początku danych ścieżki. |

Przesunięcie danych sektora w pliku = `przesunięcie danych + przesunięcie ścieżki + przesunięcie sektora`.

**Cechy szczególne**

- Sektory TR-DOS mają N = 1 (256 bajtów); sektor wyszukuje się według `R == numer + 1`.
- Dysk IS-DOS w FDI: 5 sektorów po 1024 bajty na ścieżce (numeracja 1–4 i 9, dodatkowy sektor w rodzaju 105 idzie ostatni). Pierwszy sektor ścieżki 0 o rozmiarze 1024 bajty zaczyna się od `18 5E`.

## FDD

| Zastosowanie | |
|---|---|
| Komputery | Scorpion ZS-256 i inne klony z Beta Disk |
| Emulatory | Emulator Scorpion (MOA) |
| Maszyny i DOS | Dyski TR-DOS |

Obraz emulatora Scorpion (MOA). Katalog, sektor systemowy i typy plików TR-DOS — patrz [TRD](#trd).

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | sygnatura | `SPM DISK`. |
| +0x08 | 22 | — | Ciąg dalszy napisu: `SPM DISK (c) 1996 MOA v0.1` i spacje do 30 bajtów. |
| +0x1E | 1 | cylindry | Liczba ścieżek = `cylindry × 2`. |
| +0x1F | 1 | strony | 2. |
| +0x20 | 4 | — | Zera. |
| +0x24 | 4 × liczba ścieżek | tabela ścieżek | Przesunięcia nagłówków ścieżek w pliku, po 4 bajty (najpierw młodszy), w kolejności „cylinder, następnie strona”. Zwykle zapisanych jest 170 wpisów (85 cylindrów × 2), nadmiarowe to zera, więc pierwsza ścieżka zaczyna się od `0x2CC`. |

**Nagłówek ścieżki**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | liczba sektorów | 16. |
| +2 | 30 × 8 | wpisy sektorów | 30 wpisów, wypełnionych jest pierwszych 16, pozostałe to zera. |
| +242 | 16 × 256 | dane | Cała ścieżka — 4338 bajtów. Dane sektora znajdują się pod przesunięciem z jego wpisu. |

**Wpis sektora (8 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C` — cylinder, `H` — 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | przesunięcie danych | Przesunięcie danych tego sektora w pliku. |

Sektor jest określony położeniem w tabeli: wpis `s` — sektor `s` (R = `s + 1`). Rozmiar sektora 256 bajtów. Sektor 9 ścieżki 0 to sektor systemowy TR-DOS.

## UDI

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emulatory | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Cecha szczególna | Surowe ścieżki MFM: nadaje się też do dysków zabezpieczonych |

Ultra Disk Image emulatora Unreal Speccy: surowe ścieżki MFM. Katalog, sektor systemowy i typy plików TR-DOS — patrz [TRD](#trd).

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 4 | sygnatura | `UDI!`; `udi!` — wariant skompresowany. |
| +0x04 | 4 | rozmiar | Rozmiar pliku bez końcowego CRC32. |
| +0x08 | 1 | wersja | |
| +0x09 | 1 | max cylinder | Cylindrów = wartość + 1. |
| +0x0A | 1 | max strona | Stron = wartość + 1 (nie więcej niż 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | dod. nagłówek | Długość; ścieżki zaczynają się od `+0x10 + dod. nagłówek`. |

Minimalna długość pliku — 16 bajtów. Ścieżki idą w kolejności „cylinder, następnie strony”. Dla każdej:

| Rozmiar | Pole | Opis |
|---|---|---|
| 1 | typ | 0 — MFM. |
| 2 | długość `len` | Bajtów strumienia ścieżki. |
| `len` | strumień | Surowe bajty MFM. |
| `⌈len/8⌉` | mapa | Mapa bajtów synchronizacji. |

Sektory znajdują się w strumieniu według znaczników.

| Element | Wartość |
|---|---|
| Nagłówek sektora | `A1 FE C H R N crc crc` |
| Znacznik danych | `A1 FB` (lub `F8`–`FA`) w obrębie 80 bajtów po nagłówku |
| Dane | `128 << N` bajtów |

**CRC32** na końcu pliku. Występują trzy warianty:

| Wariant | Opis |
|---|---|
| Błędny CRC Unreal Speccy | Rejestr jest odwracany wokół każdego bajtu i przesuwany arytmetycznie |
| Standardowy CRC-32 | Wielomian `0xEDB88320`, wartość początkowa `0xFFFFFFFF` |
| Standardowy, start 0 | To samo, wartość początkowa 0 |

## TD0

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 128 i klony z Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programy | Teledisk (Sydex), PC |
| Cecha szczególna | Obrazy dysków różnych systemów, w tym skompresowane (LZHUF) |
| Źródła | MAME (`td0_dsk.cpp`), fluxfox, a2kit według notatek Dunfielda |

Obraz programu Teledisk (Sydex), łącznie z wariantem skompresowanym.

**Nagłówek (12 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 2 | sygnatura | `TD` — bez kompresji, `td` — reszta skompresowana LZHUF. |
| +0x02 | 1 | numer woluminu | |
| +0x03 | 1 | pole kontrolne | |
| +0x04 | 1 | wersja | 10…21. |
| +0x05 | 1 | prędkość | Bity 0–6 (nie więcej niż 2); bit 7 — oddzielna cecha. |
| +0x06 | 1 | typ napędu | |
| +0x07 | 1 | krok | Bit 7 — jest komentarz. |
| +0x08 | 1 | flaga DOS | |
| +0x09 | 1 | strony | Nie więcej niż 2. |
| +0x0A | 2 | CRC nagłówka | CRC-16 z bajtów `+0x00…+0x09`. |

**Kompresja (`td`)**

| Parametr | Wartość |
|---|---|
| Co jest skompresowane | Wszystko po 12 bajtach nagłówka |
| Algorytm | LZHUF (Okumura i Yoshizaki): adaptacyjne kodowanie Huffmana nad LZSS |
| Okno | 4096 bajtów, wstępnie wypełnione spacjami |
| Kolejność bitów | Czytane od najstarszego |

**Zawartość po nagłówku**

| Nr | Element | Zawartość |
|---|---|---|
| 1 | Komentarz (jeśli w `+0x07` jest bit 7) | Blok komentarza |
| 2 | Ścieżki do nagłówka z liczbą sektorów `0xFF` | Nagłówek ścieżki, następnie dla każdego sektora nagłówek sektora i blok danych |

**Blok komentarza**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | CRC-16 | Liczone z długości, daty i tekstu. |
| +2 | 2 | `len` | Długość tekstu. |
| +4 | 1 | rok |  |
| +5 | 1 | miesiąc |  |
| +6 | 1 | dzień |  |
| +7 | 1 | godzina |  |
| +8 | 1 | minuta |  |
| +9 | 1 | sekunda |  |
| +10 | `len` | tekst |  |

**Nagłówek ścieżki (4 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | liczba sektorów | `0xFF` — koniec ścieżek. |
| +1 | 1 | cylinder |  |
| +2 | 1 | strona | Bit 0. |
| +3 | 1 | CRC | Młodszy bajt CRC-16 z pierwszych trzech bajtów. |

**Nagłówek sektora (6 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | flagi | Patrz niżej. |
| +5 | 1 | CRC | Młodszy bajt CRC-16 danych sektora. |

**Blok danych sektora**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | długość | Długość bloku wraz z bajtem metody. |
| +2 | 1 | metoda | Patrz niżej. |
| +3 | długość − 1 | dane |  |

**Metody przechowywania danych sektora (pierwszy bajt bloku)**

| Metoda | Co jest przechowywane |
|---|---|
| 0 | Dane bez zmian. |
| 1 | Powtórzenie: licznik (2 bajty) i wzorzec z dwóch bajtów. |
| 2 | Ciąg par: `k, n`; przy `k = 0` — `n` bajtów bez zmian, w przeciwnym razie wzorzec z `2 × k` bajtów powtarza się `n` razy. Powtórzenie wychodzące poza rozmiar sektora jest obcinane. |

Rozmiar sektora `128 << N` (N nie więcej niż 6).

**Flagi sektora**

| Flaga | Znaczenie |
|---|---|
| `0x02` | Błąd CRC |
| `0x04` | Dane usunięte |
| `0x10` | Sektor nie jest przydzielony przez DOS |
| `0x20` | Brak pola danych |

Sektor z `flags & 0x30 ≠ 0` nie zawiera danych.

**CRC-16 Teledisk**: wielomian `0xA097`, wartość początkowa 0, najstarszy bit pierwszy.

Dysk „More Mandy” (sektor startowy `18 05`, sektory po 512 bajtów) to własny format, nie IS-DOS. Dla IS-DOS potrzebny jest sektor startowy `18 5E` wśród sektorów po 1024 bajty ścieżki 0.

---

# Taśmy

## TAP

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K/48K/128K/+2/+3, modele Timex i klony |
| Emulatory | Prawie wszystkie emulatory ZX Spectrum |

Najprostszy format taśmy: łańcuch bloków w takiej postaci, w jakiej zapisuje je ROM Spectrum. Sygnatury nie ma, rozszerzenie `.tap`; plik w całości rozkłada się na bloki.

**Blok**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | długość `w` | Liczba bajtów dalej (flaga + dane + bajt kontrolny), `w ≥ 2`. |
| +2 | 1 | flaga | `0x00` — nagłówek, `0xFF` — dane; możliwe są inne wartości. |
| +3 | `w − 2` | dane | |
| +2+w−1 | 1 | bajt kontrolny | XOR flagi i wszystkich bajtów danych. |

Blok jest nagłówkiem, jeśli flaga wynosi 0, a danych jest dokładnie 17 bajtów.

**Nagłówek ROM (17 bajtów danych)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | typ | 0 — Program, 1 — Number array, 2 — Character array, 3 — Bytes. |
| +1 | 10 | nazwa | Uzupełniona spacjami. |
| +11 | 2 | długość danych | Następnego bloku. |
| +13 | 2 | parametr 1 | Program: numer wiersza autostartu (powyżej 9999 — brak autostartu); Bytes: adres startowy; tablica: nazwa zmiennej w starszym bajcie. |
| +15 | 2 | parametr 2 | Program: długość programu bez zmiennych; Bytes: w programach taśmowych zwykle 32768. |

## TZX

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K/48K/128K/+2/+3, modele Timex i klony |
| Emulatory | Spectaculator, Fuse i inne |
| Cecha szczególna | Dokładny zapis kasety, w tym niestandardowych loaderów |
| Źródła | Specyfikacja TZX 1.20 (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

Dokładny zapis kasety: bloki z różnymi sposobami kodowania impulsów.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 8 | sygnatura | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Wersja (1). |
| +0x09 | 1 | minor | Wersja (20 dla TZX 1.20). |
| +0x0A | … | bloki | Bajt ID i treść; długość treści jest określona przez ID. |

Minimalna długość pliku — 10 bajtów. Blok z nieznanym ID ma długość `4 + u32` (jak bloki rozszerzeń).

**Bloki (ID, etykieta, długość treści po ID)**

| ID | Etykieta | Długość treści |
|---|---|---|
| `#10` | Standard | `4 + u16 pod przesunięciem 2` (pauza 2, długość 2, dane) |
| `#11` | Turbo | `0x12 + u24 pod 0x0F` |
| `#12` | Pure tone | 4 |
| `#13` | Pulses | `1 + 2·n` (n — bajt 0) |
| `#14` | Pure data | `0x0A + u24 pod 7` |
| `#15` | Direct rec | `8 + u24 pod 5` |
| `#16` | C64 ROM | `4 + u32` |
| `#17` | C64 turbo | `4 + u32` |
| `#18` | CSW | `4 + u32` |
| `#19` | Generalized | `4 + u32` |
| `#20` | Pause | 2 |
| `#21` | Group start | `1 + n` (n — bajt 0) |
| `#22` | Group end | 0 |
| `#23` | Jump | 2 (i16 względem bloku) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n — u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (pole długości = 0; w części taśm jest w nim 4) |
| `#2B` | Signal | 5 (pole długości = 1, poziom) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + bajt 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 pod 0x10` |
| `#40` | Snapshot | `4 + u24 pod 1` |
| `#5A` | Glue | 9 |
| inny | Unknown | `4 + u32` |

Bloki `#21`–`#28` sterują kolejnością odtwarzania. Względne odwołania `i16` w blokach Jump, Call seq i Select liczy się w blokach.

Xpeccy+ (`tzxBodySize`) używa tych samych długości i reguły rozszerzenia dla nieznanego ID. Fuse (libspectrum) nie zna bloków `#16`–`#19`, `#26`, `#27`, `#34` i `#40`.

**Blok standardowy `#10`**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 2 | pauza po bloku, ms |
| +2 | 2 | długość danych `L` |
| +4 | `L` | blok jak w TAP: flaga, dane, XOR |

Nagłówek i dane wewnątrz `#10` są zbudowane tak samo jak w [TAP](#tap). Zwykły zapis pliku to dwa bloki `#10` (nagłówek i dane) z pauzą 1000 ms.

## PZX

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K/48K/128K/+2/+3, modele Timex i klony |
| Emulatory | Fuse i inne |
| Autor formatu | Patrik Rak, wersja 1.0 |
| Cecha szczególna | Bloki w istocie opisują impulsy |

Taśma Perfect ZX Tape: bloki w istocie opisują impulsy. Plik zaczyna się od bloku `PZXT`, major wersji 1.

**Blok**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 4 | tag | Cztery litery. |
| +4 | 4 | rozmiar `S` | Liczba bajtów dalej. |
| +8 | `S` | treść | |

**Tagi**

| Tag | Etykieta | Treść |
|---|---|---|
| `PZXT` | Header | major (1), minor (1), następnie ciągi w ASCII, każdy zakończony zerem: tytuł, potem pary „klucz, wartość”. |
| `PULS` | Pulses | Ciąg impulsów: słowo; jeśli bit 15 jest ustawiony — to licznik powtórzeń (bity 0–14), dalej czas trwania. |
| `DATA` | Data | `u32`: bit 31 — poziom początkowy, bity 0–30 — liczba bitów; `u16` ogon (tail, w taktach); `u8` p0 i `u8` p1 — liczba impulsów w ciągach zera i jedynki; p0 × `u16` czasy trwania dla zera; p1 × `u16` dla jedynki; dane `⌈bitów / 8⌉` bajtów. |
| `PAUS` | Pause | `u32`: bit 31 — poziom, bity 0–30 — czas trwania w taktach (3,5 MHz). |
| `BRWS` | Browse | Tekst punktu przewijania. |
| `STOP` | Stop | Zatrzymanie taśmy. |

**Standardowy zapis bloku TAP**

| Blok | Zawartość |
|---|---|
| `PULS` | pilot: licznik `0x8000 \| n`, 2168, 667, 735; `n` = 8063 dla nagłówka (flaga < 128) i 3223 dla danych |
| `DATA` | liczba bitów = `długość × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, zera `855, 855`, jedynki `1710, 1710`, dane bloku TAP |
| `PAUS` | 3 500 000 taktów (1 sekunda) |

## CSW

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum i inne komputery z taśmą |
| Autor formatu | Ramsoft, wersje 1.01 i 2.0 |
| Cecha szczególna | Tylko długości impulsów, bez podziału na bloki |

Prostokątny sygnał taśmy: długości impulsów w próbkach. Sygnatura `Compressed Square Wave` + `0x1A`; wersja jest w bajtach `+0x17` (major) i `+0x18` (minor).

**Wersja 1**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x19 | 2 | częstotliwość | Próbek na sekundę. |
| +0x1B | 1 | kompresja | 1 — RLE. |
| +0x1C | 1 | flagi | Bit 0 — poziom początkowy. |
| +0x1D | 3 | rezerwa | Zera. |
| +0x20 | … | dane | RLE |

**Wersja 2**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x19 | 4 | częstotliwość | Próbek na sekundę. |
| +0x1D | 4 | impulsy | Liczba impulsów. |
| +0x21 | 1 | kompresja | 1 — RLE, 2 — Z-RLE (RLE spakowane zlib). |
| +0x22 | 1 | flagi | Bit 0 — poziom początkowy. |
| +0x23 | 1 | rozszerzenie `H` | Długość rozszerzenia nagłówka. |
| +0x24 | 16 | program | Nazwa programu, ASCII. |
| +0x34 | `H` | rozszerzenie | Pomijane. |
| +0x34 + `H` | … | dane | RLE / Z-RLE |

**RLE.** Bajt to długość impulsu w próbkach. Bajt 0: długość nie zmieściła się w bajcie, jest w następnych czterech bajtach (`u32`).

**Szukanie bloków ROM.** Długość w taktach = próbki × 3 500 000 / częstotliwość. Impulsy bierze się parami i porównuje z pilotem tego samego bloku: pilot 2168 (co najmniej 256 impulsów, prędkość 80–125 %), synchronizacja 667 + 735, bit 0: 855 + 855, bit 1: 1710 + 1710.

**Bloki turbo.** Jeśli bity po pilocie i synchronizacji ROM mają inną długość, pary impulsów dzieli się na dwie grupy. Blok jest przyjmowany tylko wtedy, gdy XOR wszystkich bajtów wynosi 0, i zapisywany jako `#11` ze zmierzonymi długościami.

## WAV

Nagranie dźwięku: `RIFF`, długość, `WAVE`, potem fragmenty „4 litery, długość `u32`, dane” (nieparzysta długość jest uzupełniana bajtem).

`fmt `: `+0` rodzaj (1 PCM, 3 float, `$FFFE`: rodzaj jest w dwóch pierwszych bajtach GUID pod `+24`), `+2` kanały, `+4` częstotliwość (`u32`), `+14` bitów na próbkę. `data`: próbki; 8 bitów bez znaku (środek 128), pozostałe ze znakiem. Długość 0 lub większa niż plik oznacza dane do końca pliku.

**Impulsy.** Środek i rozpiętość sygnału bierze się z otoczenia ±1,5 ms. Zmiana poziomu liczy się, gdy sygnał przejdzie za środek o część rozpiętości; jej chwila to przejście przez środek z dokładnością do części próbki. Potem bloki szuka się jak w [CSW](#csw).

---

# Dyski innych systemów

## DSK

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum +3 i +2A; Amstrad CPC; Amstrad PCW (format 3) |
| Emulatory i narzędzia | CPCEMU, emulatory CPC i +3; SAMdisk i HxCFloppyEmu tworzą Extended DSK |

Obraz dysku Amstrad CPC / ZX Spectrum +3 w formacie CPCEMU (`MV - CPCEMU`) lub Extended (`EXTENDED CPC DSK`). To kontener: wewnątrz system plików +3DOS (wariant CP/M 2.2) lub inny układ (SAM Coupé, KDI).

Sygnatura: początek `MV - CPC` (pierwsze 8 bajtów) lub `EXTENDED CPC DSK` (pierwsze 16).

### Kontener

**Blok Disk-Info (256 bajtów, `+0x00`)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 34 | sygnatura | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` lub `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | twórca | Nazwa programu. |
| +0x30 | 1 | cylindry | |
| +0x31 | 1 | strony | |
| +0x32 | 2 | rozmiar ścieżki | Tylko CPCEMU: łączny rozmiar ścieżki z blokiem Track-Info (jednakowy dla wszystkich). |
| +0x34 | cylindry × strony | rozmiary ścieżek | Tylko Extended: starszy bajt rozmiaru (rozmiar = wartość × 256, 0 — ścieżka niesformatowana). Nie więcej niż 204 wpisy. |

Ścieżki idą w kolejności „cylinder, strona”.

**Blok Track-Info (256 bajtów przed danymi ścieżki)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 12 | sygnatura | `Track-Info\r\n`. |
| +0x10 | 1 | ścieżka | Numer cylindra. |
| +0x11 | 1 | strona | |
| +0x12 | 2 | — | W Extended — prędkość i tryb zapisu. |
| +0x14 | 1 | kod rozmiaru | N do formatowania. |
| +0x15 | 1 | liczba sektorów | Nie więcej niż 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | bajt wypełniający | |
| +0x18 | 8 × n | lista sektorów | Patrz niżej. |

**Wpis sektora (8 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | długość danych | Rzeczywista długość danych (tylko w Extended) |

| Parametr | Wartość |
|---|---|
| Rozmiar sektora | CPCEMU — `128 << N` (N ≤ 8); Extended — pole długości |
| Kolejność danych | Dane sektorów leżą jedne po drugich za Track-Info w kolejności listy |

**Pusty dysk +3 (40 × 1)**

| Parametr | Wartość |
|---|---|
| Ścieżek × stron | 40 × 1 |
| Sektory | 9, R = 1…9 po 512 bajtów (N = 2) |
| GAP#3 | `0x2A` |
| Wypełnienie | `0xE5` |
| Rozmiar ścieżki | `0x1300` (256 + 9 × 512) |
| Rozmiar pliku | 194 816 bajtów |
| Zapis formatu w sektorze startowym | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, jedna strona, 40 ścieżek, 9 sektorów, N = 2, 1 zarezerwowana ścieżka, blok 1 KB, 2 bloki katalogu, GAP `2A`/`52`) |
| Wolne | 173 KB |

Bajt 15 zapisu formatu to „checksum fiddle byte”: jeśli suma wszystkich 512 bajtów sektora wynosi 3 modulo 256, dysk +3 jest uznawany za startowy (DOS BOOT czyta sektor pod `FE00h` i wchodzi pod `FE10h`; podręcznik +3, rozdz. 8, cz. 27; seasip.info „Amstrad CP/M disc formats”).

### System plików +3DOS

**Zapis formatu dysku** (specyfikacja, 10 bajtów) leży w pierwszym według numeru (min R) sektorze ścieżki 0 strony 0. Jeśli jego pierwszy bajt to `0xE5`, obowiązuje standardowy zapis +3.

| Przesunięcie | Pole | Dopuszczalne wartości |
|---|---|---|
| +0 | typ formatu | 0 (+3, Amstrad) lub 3 (PCW, dwie strony). |
| +1 | strony (bity 0–1) | 0 — jedna strona; 1 — dwie, naprzemiennie; 2 — dwie, kolejno (PCW: strona 0 na zewnątrz, strona 1 z powrotem). Bit 7 — podwójna gęstość ścieżek (double track). |
| +2 | ścieżek na stronę | 1…83 |
| +3 | sektorów na ścieżce | 1…18 |
| +4 | kod rozmiaru sektora | 2 (512 bajtów) |
| +5 | zarezerwowanych ścieżek | |
| +6 | przesunięcie bloku (BSH) | 1…4: blok `128 << wartość` bajtów |
| +7 | bloków na katalog | nie 0 i mniej niż wszystkich bloków |
| +8, +9 | GAP odczytu/zapisu i formatowania | |

Format dysku jest określany według najmniejszego R na ścieżce 0 strony 0.

| Minimalny R | Format |
|---|---|
| `0xC1` | CPC Data (brak zarezerwowanych ścieżek) |
| `0x41` | CPC System (2 zarezerwowane ścieżki) |
| w przeciwnym razie | Według zapisu formatu |

Format CPC: do 40 ścieżek, 9 sektorów po 512 bajtów, blok 1024 bajty, katalog 2 bloki. Pierwszy bajt zapisu `EB`/`E9` (skok PC/MSX) lub `SDOS` pod przesunięciem 204 (MDOS) oznacza, że dysk nie jest +3.

Wielkości pochodne:

| Wielkość | Obliczenie |
|---|---|
| Bloków | `(ścieżek × liczba stron − zarezerwowane) × sektorów × 512 / rozmiar bloku`. |
| Wskaźniki bloków | Jeśli bloków jest więcej niż 255 — 8 wskaźników po 2 bajty we wpisie, w przeciwnym razie 16 po 1 bajcie. |
| Wpisów katalogu | `bloków katalogu × rozmiar bloku / 32`. |
| EXM | `(wskaźników × rozmiar bloku / 16384) − 1`; zasięg wpisu nie mniejszy niż 16 KB. |

**Wpis katalogu (32 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | użytkownik | 0…15 — plik; `0xE5` — usunięty; pozostałe — nie plik. |
| +1 | 8 | nazwa | 7 bitów; bit 7 — atrybuty. |
| +9 | 3 | rozszerzenie | 7 bitów; bit 7 — atrybuty (R/O, SYS, archiwalny). |
| +12 | 1 | EX | Młodsze 5 bitów — numer logicznego extentu. |
| +13 | 1 | S1 | Nie jest używane. |
| +14 | 1 | S2 | Młodsze 6 bitów — starsza część numeru extentu: extent = `S2 × 32 + EX`. |
| +15 | 1 | RC | Liczba rekordów po 128 bajtów w ostatnim extencie (nie więcej niż 0x80). |
| +16 | 16 | bloki | Numery bloków (bajty lub słowa); zerowe są pomijane. |

Plik to wpisy jednego użytkownika, nazwy i rozszerzenia, uporządkowane według extentu. Wpis fizyczny obejmuje `EXM + 1` logicznych extentów. Rozmiar pliku: `(extent ostatniego wpisu × 128 + RC) × 128`, ale nie więcej niż jest bloków.

**Nagłówek PLUS3DOS (128 bajtów) na początku pliku**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 8 | sygnatura | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | wydanie | 1. |
| +10 | 1 | wersja | 0. |
| +11 | 4 | rozmiar pliku | Łącznie z nagłówkiem. Nie mniej niż 128. |
| +15 | 1 | typ | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | długość | Danych. |
| +18 | 2 | parametr 1 | Wiersz autostartu (Program) / adres startowy (Code) / nazwa tablicy. |
| +20 | 2 | parametr 2 | Program: długość bez zmiennych; Code: w programach taśmowych 32768. |
| +22 | 105 | — | Nieużywane, zera. |
| +127 | 1 | suma kontrolna | Suma bajtów `+0…+126` modulo 256. |

**Nagłówek AMSDOS (Amstrad CPC), 128 bajtów.** Plik bez nagłówka PLUS3DOS może mieć nagłówek AMSDOS.

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | użytkownik (0…15) |
| +1 | 8 | nazwa |
| +9 | 3 | rozszerzenie (bajty 1–11 — drukowalny ASCII, bit 7 ignorowany) |
| +18 | 1 | typ: bity 1–3 — 0 BASIC, 1 binarny, 2 ekran, 3 ASCII; bit 0 — ochrona |
| +21 | 2 | adres ładowania |
| +24 | 2 | długość logiczna |
| +26 | 2 | punkt wejścia |
| +64 | 3 | długość pliku (24 bity) |
| +67 | 2 | suma kontrolna: suma bajtów `+0…+66` (16 bitów); nagłówek zerowy nie jest liczony |

**Zapis pliku.** Dane: nagłówek PLUS3DOS (jeśli jest) + dane, dopełniane do rekordu 128 bajtów bajtem `0x1A`; reszta bloku jest wypełniana `0xE5`. EX i S2 przechowują najstarszy logiczny extent, do którego sięga wpis; RC — liczbę rekordów w nim. Usunięcie wpisuje `0xE5` w bajt użytkownika wszystkich wpisów pliku.

**Ochrona przed kopiowaniem.** Nieregularny podział ścieżek, wskaźniki poza dyskiem, jeden blok u dwóch plików, jeden extent dwukrotnie — to oznaki zabezpieczenia; takie dyski nie mają zwykłego katalogu.

## D80, D40

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z Didaktik 40/80, Didaktik Gama i Didaktik M |
| Maszyny i DOS | Didaktik 80 i Didaktik 40 z systemem MDOS (Czechy, Słowacja) |
| Źródło | Książka „Rutiny ROM D40” (George K., Proxima, 1993) |

Dyski Didaktik 80 i Didaktik 40 z systemem MDOS.

| Parametr | Wartość |
|---|---|
| Sygnatura | `SDOS` pod przesunięciem 204 sektora startowego |
| Liczba sektorów | od 15 do 1705 |
| Rozmiar obrazu | `sektorów × 512` (368 640 dla 40 × 2 × 9, 737 280 dla 80 × 2 × 9) |
| Rozszerzenia | `d80`, `d40`; obraz może być obcięty do całkowitej liczby sektorów od 14 do 1705 |

**Układ.** Sektor 512 bajtów. Sektor logiczny `n` leży w pliku pod przesunięciem `n × 512`; strony występują naprzemiennie według cylindrów.

| Sektory logiczne | Przeznaczenie |
|---|---|
| 0 | Sektor startowy. |
| 1–5 | FAT (5 sektorów). |
| 6–13 | Katalog: 128 wpisów po 32 bajty. |
| 14… | Dane plików. |

**Sektor startowy**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x80 | 8 | zapis napędu A | Patrz „Zapis napędu” niżej. |
| +0x8C | 8 | zapis napędu B | to samo dla drugiego napędu. |
| +0xB0 | 8 | zapis formatu | Jak napęd A: znacznik. |
| +0xB1 (177) | 1 | flagi formatu | Bit 4 — dwie strony; bit 3 — sformatowany na Didaktik 40; bit 2 w dyskach 80-ścieżkowych. |
| +0xB2 (178) | 1 | ścieżek na stronę | |
| +0xB3 (179) | 1 | sektorów na ścieżce | |
| +0xB4 (180) | 1 | | 0. Kopia formatu w `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | etykieta | Nazwa dysku. |
| +0xCA (202) | 2 | losowy identyfikator | Odróżnia dyski o jednakowej nazwie. |
| +0xCC (204) | 4 | `SDOS` | Sygnatura. |

**Zapis napędu (8 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | znacznik | `0x81` — napęd, który sformatował dysk. |
| +1 | 1 | flagi |  |
| +2 | 1 | ścieżek |  |
| +3 | 1 | sektorów | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | flagi |  |
| +6 | 1 | ścieżek |  |
| +7 | 1 | sektorów |  |

Łącznie sektorów: `ścieżek × stron × sektorów`; nie więcej niż 1705 (5 × 341 wpisów FAT) i więcej niż 14.

**FAT (12 bitów, jeden wpis na sektor logiczny).** W każdym sektorze FAT jest 341 wpisów. Para sąsiednich wpisów A, B zajmuje 3 bajty: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. Ostatni (341.) wpis sektora zajmuje dwa ostatnie bajty, młodszy półbajt bajtu 511 nie jest używany (na prawdziwych dyskach `0xD`). Wpis `n` leży w sektorze `1 + n / 341`.

| Wartość | Znaczenie |
|---|---|
| `0x000` | Sektor wolny. |
| `0x002`…`0xBFF` | Następny sektor łańcucha. |
| `0xC00` | Jedyny sektor pustego (zerowej długości) pliku. |
| `0xDDD` | Zarezerwowany: start, FAT, katalog i sektory za końcem dysku. |
| `0xDFF` | Sektor oznaczony jako uszkodzony przy formatowaniu. |
| `0xE00`–`0xFFF` | Ostatni sektor pliku: `0xE00 + (długość % 512)`. |

**Wpis katalogu (32 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 1 | typ | `P` program, `B` bajty, `N` tablica liczbowa, `C` tablica znakowa, `S` snapshot, `Q` sekwencja; `0xE5` — usunięty. Dopuszczalny jest dowolny drukowalny ASCII (`0x21–0x7E`). |
| +0x01 | 10 | nazwa | Uzupełniona zerami. |
| +0x0B | 2 | długość (młodsze 16 bitów) | |
| +0x0D | 2 | parametr 1 | Start; dla `P` — wiersz autostartu. |
| +0x0F | 2 | parametr 2 | Dla `P` — długość bez zmiennych. |
| +0x11 | 2 | pierwszy sektor | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | atrybuty | Bity HSPARWED (bit 7 — H … bit 0 — D). W nowych plikach `0x0F` (R, W, E, D). |
| +0x15 | 1 | długość (starszy bajt) | 24 bity łącznie. |
| +0x16 | 10 | — | Nieużywane (`0xE5`). |

Wpis w całości z `0xE5` lub w całości z zer — nieużywany.

**Zapis pliku.** Nowy plik zajmuje najmłodsze wolne sektory (`FRBLOCK` w MDOS). Ostatni sektor otrzymuje wartość `0xE00 + (długość % 512)`, pusty plik — jeden sektor z wartością `0xC00`. Dane ostatniego sektora są dopełniane zerami. Usunięcie wpisuje `0xE5` w typ.

**Pusty dysk**

| Parametr | Wartość |
|---|---|
| Typy | D40 (40 ścieżek, 360 KB) lub D80 (80 ścieżek, 720 KB) |
| Strony, sektorów na ścieżce | Dwie strony, 9 sektorów |
| Sektor startowy | Zapis napędu A ze znacznikiem `0x81`, napędu B z innym typem; etykieta; dwa losowe bajty; `SDOS` |
| Sektory 0–5 | Zerowe |
| FAT | Młodszy półbajt ostatniego bajtu każdego sektora `0xD`; wpisy `0xDDD` dla sektorów 0–13 i dla wszystkich za końcem dysku |
| Ostatni bajt sektora FAT | `0x0D`, jeśli ostatni wpis sektora jest wolny, i `0xDD`, jeśli to `0xDDD`: tak wychodzi w ostatnim sektorze FAT w D80 i w trzech ostatnich w D40 |
| Katalog i dane | Wypełnione `0xE5` |

W MDOS FAT nie ma sumy kontrolnej.

## MBD, MBH

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z MB-02 i MB-02+ |
| Maszyny i DOS | Kontroler MB-02 (i MB-03), system BS-DOS |

System BS-DOS kontrolera MB-02 (i MB-03).

| Rozszerzenie | Co |
|---|---|
| `.mbd` | Obraz dyskietki: sektory po 1024 bajty, numerowane od 0 w takiej kolejności, w jakiej leżą w pliku. Rozmiar pliku równa się `ścieżek × stron × sektorów × 1024` |
| `.mbh` | Obraz dysku twardego: rząd slotów po 2 MiB (2 097 152 bajty), każdy to dysk `.mbd`, dopełniony bajtem `0xFF`. Rozmiar jest wielokrotnością 2 MiB |

**Sektor startowy (slot 0; wartości to słowa little-endian, poza zaznaczonymi)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 2 | skok (JR) | Do kodu startowego; na nowych dyskach `18 7E`. |
| +0x02 | 2 | sygnatura | `80 02`. |
| +0x04 | 2 | ścieżek | Nie 0. |
| +0x06 | 2 | sektorów na ścieżce | Nie 0. |
| +0x08 | 2 | stron | 1 lub 2. |
| +0x0A | 2 | sektorów w klastrze | 1. |
| +0x0C | 2 | pierwszy sektor listy katalogów | |
| +0x0E | 2 | sektorów FAT (jedna kopia) | 1…4. |
| +0x10 | 2 | długość FAT w bajtach | `⌈długość / 1024⌉` jest równe poprzedniemu polu; nie mniej niż `2 × liczba sektorów`. |
| +0x12 | 2 | pierwszy sektor FAT, kopia 1 | |
| +0x14 | 2 | pierwszy sektor FAT, kopia 2 | |
| +0x16 | 4 | stałe | Przeznaczenie nieznane; zwykle `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | sektory 2–4 FAT, kopia 1 | Numery sektorów (w bajtach); na nowym dysku `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | sektory 2–4 FAT, kopia 2 | Na nowym dysku `07`, `08`, `09`. |
| +0x20 | 6 | stałe | Przeznaczenie nieznane; zwykle `00 01 01 00 00 00`. |
| +0x26 | 26 | etykieta dysku | |
| +0x40 | 32 | losowe bajty | Identyfikator dysku. |

Sektory FAT i listy katalogów leżą w dysku (od sektora 2); łączna liczba sektorów nie większa niż slot (2 MiB).

**FAT.** Jedno słowo na sektor logiczny (liczba słów równa się liczbie sektorów). Dla sektorów 0 i 1 wpisów nie ma: słowo 0 niesie bajt kontrolny, słowo 1 — `0xFF00`.

- Bajt kontrolny — starszy bajt słowa 0 (bajt 1 tabeli) — suma bajtów tabeli od przesunięcia 2 do długości FAT modulo 256. Kopie FAT są dwie.
- Wartość słowa FAT:

| Słowo | Znaczenie |
|---|---|
| `0x0000` | Wolny |
| `0xFFFF` | Za końcem dysku |
| Bit 15 | Zajęty |
| Bity 15 i 14 ustawione | Bity 0–13 dają następny sektor łańcucha |
| Bit 14 wyzerowany | Ostatni sektor: bity 0–13 dają liczbę zajętych w nim bajtów (1…1024) |

**Lista katalogów.** Łańcuch sektorów od `+0x0C`; na każdy numer katalogu 4 bajty.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | flagi | Bit 7 — katalog istnieje |
| +1 | 1 | — | Przeznaczenie nieznane (w korzeniu na nowym dysku `0x06`) |
| +2 | 2 | pierwszy sektor | Bity 0–13 — pierwszy sektor katalogu |

Numery 0…255; 0 — korzeń.

**Katalog.** Łańcuch sektorów po 32 wpisy po 32 bajty. Slot 0 — nagłówek samego katalogu.

| Przesunięcie | Rozmiar | Pole (slot 0) |
|---|---|---|
| +0 | 1 | flagi `0x80` |
| +1 | 2 | czas (słowo MS-DOS) |
| +3 | 2 | data (słowo MS-DOS) |
| +5 | 1 | numer katalogu nadrzędnego (katalog równy samemu sobie — najwyższy) |
| +6 | 26 | nazwa katalogu |

Wpisy plików (sloty 1…):

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | flagi | Bit 7 — wpis zajęty; bit 5 — nagłówek taśmowy poprawny; bit 4 — jest treść. Bit 7 wyzerowany — usunięty. |
| +1 | 2 | czas | Słowo MS-DOS. |
| +3 | 2 | data | Słowo MS-DOS. |
| +5 | 17 | nagłówek taśmowy | Patrz niżej. |
| +22 | 2 | adres | Skąd zapisano treść (dla programów `PROG`, `0x5CCB`). |
| +24 | 4 | długość treści | 32 bity. |
| +28 | 1 | flaga bloku treści | `0xFF`. |
| +29 | 1 | atrybuty | Na znanych dyskach 0. |
| +30 | 2 | pierwszy sektor | |

**Nagłówek taśmowy we wpisie (17 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +5 | 1 | typ | 0–3. |
| +6 | 10 | nazwa |  |
| +16 | 2 | długość |  |
| +18 | 2 | parametr 1 |  |
| +20 | 2 | parametr 2 |  |

Wpis z samych zer to pusty slot. Plik czyta się według łańcucha FAT; suma „(sektorów − 1) × 1024 + bajtów w ostatnim” równa się długości w katalogu. Nazwa pliku — do 10 bajtów, nazwa katalogu — do 26.

**Pusta dyskietka**

| Parametr | Wartość |
|---|---|
| Rozmiar | 82 ścieżki × 2 strony × 11 sektorów = 1804 sektory (1 847 296 bajtów) |
| Sektor startowy | `18 7E 80 02`, geometria, stałe, etykieta, 32 losowe bajty |
| FAT | Sektory 2–5 (kopia 1) i 6–9 (kopia 2), po 4 sektory, długość `0x1000` |
| Lista katalogów | Sektor 10 |
| Katalog główny | Sektor 11, nazwa `..noname..` |
| Sektory za końcem dysku we FAT | `0xFFFF` |
| Reszta obrazu | Zera |

## MGT

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z +D lub DISCiPLE; SAM Coupé |
| Maszyny i DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); ten sam układ w SAM Coupé (SAMDOS, MasterDOS) — patrz [SAM Coupé](#sam-coupé) |
| Emulatory | Fuse (+D, DISCiPLE), SimCoupé |

Dyski +D (MGT) i DISCiPLE (G+DOS). Rozmiar obrazu — 819 200 bajtów (80 ścieżek × 2 strony × 10 sektorów × 512), rozszerzenie `mgt`.

**Układ**

| Co | Wartość |
|---|---|
| Plik | Ścieżka 0 strona 0, ścieżka 0 strona 1, ścieżka 1 strona 0 i tak dalej. |
| Adres sektora | Bajt ścieżki: młodsze 7 bitów — cylinder 0–79, bit 7 — strona 1; sektor 1–10. |
| Przesunięcie w obrazie | `((cylinder × 2 + strona) × 10 + sektor − 1) × 512`. |
| Katalog | Strona 0, ścieżki 0–3: 40 sektorów, 80 wpisów po 256 bajtów, dwa w sektorze. |
| Dane | Strona 0 ścieżki 4–79 (760 sektorów), następnie cała strona 1 (800): 1560 sektorów. |
| Sektor danych | 510 bajtów pliku i dwa bajty łącza: następna ścieżka, następny sektor (0, 0 — koniec łańcucha). |

Tablicy alokacji nie ma: zajętość to suma 195-bajtowych map sektorów wszystkich wpisów katalogu. Liczba sektorów pliku — od 1 do 1560.

**Wpis katalogu (256 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | typ | Bity 0–4 — typ; bit 6 — ochrona; bit 7 — ukryty; 0 — wpis wolny. |
| +1 | 10 | nazwa | Uzupełniona spacjami. |
| +11 | 2 | liczba sektorów | big-endian. |
| +13 | 1 | pierwsza ścieżka | |
| +14 | 1 | pierwszy sektor | |
| +15 | 195 | mapa sektorów | Bit 0 bajtu 15 — ścieżka 4 sektor 1 strony 0; kolejność bitów — najpierw najmłodszy, następnie sektory w kolejności obszaru danych. |
| +210 | 46 | według typu | Patrz niżej. |

Dla typów z nagłówkiem (1 BASIC, 2 i 3 tablice, 4 CODE, 7 SCREEN$) bajty `+211…+219` powielają 9-bajtowy nagłówek, który leży na początku pierwszego sektora pliku:

| Przesunięcie wpisu | Rozmiar | Pole | BASIC | tablica | CODE |
|---|---|---|---|---|---|
| +211 | 1 | typ nagłówka taśmowego | | | |
| +212 | 2 | długość | tak | tak | tak |
| +214 | 2 | start | 23755 | | tak (`param1`) |
| +216 | 2 | | długość bez zmiennych (`param2`) | nazwa tablicy (`param1`) | nieużywane (`0xFFFF`, jak w G+DOS) |
| +218 | 2 | | autostart (`param1`) | nieużywane | adres autostartu |

Rejestry snapshotów są przechowywane w `+220…+241`. Długość snapshotu: 49 152 (48K) lub 131 073 (128K) bajtów.

**Typy plików**

| Kod | Nazwa |
|---|---|
| 1 | BAS |
| 2 | D.ARRAY |
| 3 | $.ARRAY |
| 4 | CDE |
| 5 | SNP 48k |
| 6 | MD.FILE |
| 7 | SCREEN$ |
| 8 | SPECIAL |
| 9 | SNP 128k |
| 10 | OPENTYPE |
| 11 | EXECUTE |
| 12 | SUBDIR (UNI-DOS) |
| 13 | CREATE (UNI-DOS) |
| 16 | SAM BASIC |
| 17 | SAM D.ARRAY |
| 18 | SAM $.ARRAY |
| 19 | SAM CODE |
| 20 | SAM SCREEN$ |
| 21 | SAM DIR |
| 22–31 | SAM |

Typy 14 i 15 nie są zdefiniowane. SCREEN$ — 6912 bajtów pod adresem 16384.

**Nagłówek SAM (9 bajtów na początku pierwszego sektora pliku)**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | typ |
| +1 | 2 | długość modulo 16384 |
| +3 | 2 | przesunięcie startu |
| +5 | 2 | `FF FF` |
| +7 | 1 | długość w stronach |
| +8 | 1 | strona startowa |

| Co | Wartość |
|---|---|
| Długość pliku SAM według wpisu katalogu | `bajt +239 × 16384 + (słowo +240 & 0x3FFF)` |
| Wiersz autostartu SAM BASIC | Słowo pod przesunięciem wpisu `+243`, jeśli bajt `+242` nie jest `0xFF` i samo słowo nie jest `0xFFFF` |

Dla typów 1, 2, 3, 4, 7 i typów SAM pierwsze 9 bajtów danych pliku to nagłówek. Dla pozostałych typów plik to cały łańcuch sektorów.

**Cechy szczególne**

- W +D wpis 0 to zwykły plik; w MasterDOS jego bajty 210–219 przechowują nazwę dysku.
- Jeśli bajt 255 wpisu 0 nie jest 0, katalog jest dłuższy niż 4 ścieżki (MasterDOS, Betados): dodatkowe ścieżki leżą tam samo, gdzie mapy sektorów.

## SAM Coupé

| Zastosowanie | |
|---|---|
| Komputery | SAM Coupé |
| Maszyny i DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emulatory | SimCoupé (kontener SAD) |
| Narzędzia | SAMdisk i HxCFloppyEmu tworzą Extended DSK |

Dyski SAM Coupé (SAMDOS, MasterDOS) są zbudowane jak [MGT](#mgt): 80 ścieżek × 2 strony × 10 sektorów × 512, katalog SAMDOS. Kontenery mogą być spakowane gzip.

| Kontener | Cecha | Układ |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 bajtów, katalog SAM/+D | Ścieżki ze stronami, jak w MGT. |
| `.sad` (SimCoupé) | Początek `Aley's disk backup` | Nagłówek 22 bajty, 819 200 bajtów sektorów: strona 0 (ścieżki 0–79), następnie strona 1. |
| Extended DSK (CPCEMU) | Sygnatura DSK, układ SAM | Sektory są brane z DSK. |

**SAD**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | stron (2) |
| +0x13 | 1 | ścieżek (80) |
| +0x14 | 1 | sektorów na ścieżce (10) |
| +0x15 | 1 | rozmiar sektora / 64 (8 = 512 bajtów) |
| +0x16 | 819 200 | sektory: przesunięcie ścieżki `(strona × 80 + cylinder) × 5120`, sektory po kolei |

Rozmiar pliku — `22 + 819 200`.

**Układ SAM w DSK**

| Warunek | Wartość |
|---|---|
| Strony | Jedna lub dwie |
| Ścieżki 0–3 strony 0 | Przynajmniej na jednej z nich są sektory z R = 1…10 po 512 bajtów |
| Dodatkowo (jedno z dwóch) | Liczba cylindrów nie mniejsza niż 70; albo pierwszy sektor katalogu wygląda jak katalog SAM: każdy z dwóch pierwszych wpisów jest wolny lub ze znanym typem 1–31 i drukowalną 10-znakową nazwą, przynajmniej jeden zajęty |
| Pozostałe ścieżki | Mogą być dowolne (ochrona przed kopiowaniem, niesformatowane ścieżki) |

Warunek dotyczący liczby cylindrów odróżnia dysk SAM od zabezpieczonego dysku +3 o tym samym układzie (na przykład Final Fight — 45 ścieżek). Jeśli w Extended DSK brakuje ścieżek lub sektorów, brakujące sektory uznaje się za zerowe.

Plik SAM (SAM BAS, SAM CODE, SAM SCR$ itd.) jest przechowywany z 9-bajtowym nagłówkiem (patrz [MGT](#mgt)).

## OPD

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z Opus Discovery |
| Maszyny i DOS | Opus Discovery (Opus Supplies, 1984) |
| Emulatory | Fuse |
| Rozszerzenia | `.opd`, `.opu` |
| Źródła | `opus.rs` z dskmanager-rust (wzór przesunięcia sektora, wpisy katalogu, znacznik końca) |

Dyski Opus Discovery (Opus Supplies, 1984).

| Parametr | Wartość |
|---|---|
| Rozmiar | Całkowita liczba ścieżek po 18 sektorów po 256 bajtów (nie więcej niż 4096 ścieżek) |
| Wpis dysku | Na początku katalogu pod przesunięciem `+0x100` leży wpis `FF 00 00 00 nn 00 …`, gdzie `nn` — ostatni sektor katalogu, 1…15 |

**Rozmiary**

| Ścieżek × stron | Rozmiar, bajtów |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Sektor startowy (sektor 0 obrazu, 256 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | `18 05` | JR na kod startowy. |
| +2 | 1 | ścieżek na stronę | |
| +3 | 1 | sektorów na ścieżce | 18. |
| +4 | 1 | flagi | `0x40` — sektory po 256 bajtów; `0x10` — dwie strony. |
| +5 | 2 | identyfikator dysku | Dwa bajty. |
| +7 | 24 | loader geometrii | Stały. |
| dalej | | `FF` | Do końca sektora. |

Geometria jest brana z `+2` i bitu `0x10` flag; jest poprawna, jeśli `ścieżek × stron × 4608` równa się rozmiarowi pliku.

**Sektory logiczne.** Katalog i pliki są adresowane sektorami logicznymi `n`; fizyczny `s = n + 1` (po sektorze startowym). Idą po wszystkich ścieżkach strony 0, potem po stronie 1, a w pliku obrazu strony każdej ścieżki leżą obok siebie. Przesunięcie w pliku:

`((ścieżka × stron + strona) × 18 + sektor_na_ścieżce) × 256`, gdzie `strona = s / (ścieżek × 18)`, `ścieżka = (s / 18) mod ścieżek`, `sektor_na_ścieżce = s mod 18`.

Przy jednej stronie jest to po prostu `s × 256`.

**Katalog.** Od sektora logicznego 0: wpisy po 16 bajtów.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | bajtów w ostatnim sektorze − 1 | Tylko młodszy bajt, starszy 0. |
| +2 | 2 | pierwszy sektor | |
| +4 | 2 | ostatni sektor | |
| +6 | 10 | nazwa | |

- Wpis 0 — sam dysk: nazwa — etykieta, słowa `00FF`, `0000` (pierwszy sektor) i ostatni sektor katalogu (6 na pełnym dysku: 7 sektorów, 111 plików; 3 lub 1 na małych).
- Nazwa zaczynająca się od `E5` (lub wpis z jednego powtarzającego się bajtu) — wpis wolny.
- Wpis z ostatnim sektorem `FFFF` — znacznik końca: po plikach katalog zawiera `FF 00 nn nn FF FF` i etykietę (liczba sektorów dysku w polu pierwszego sektora; znaczników może być kilka).
- Wpisy plików idą gęsto, w kolejności pierwszych sektorów; wolne miejsce to przerwy między plikami. Plik jest ciągły, rozmiar wraz z nagłówkiem `(ostatni − pierwszy) × 256 + słowo0 + 1`.
- Wpis należy do dysku, jeśli `słowo0 < 256`, pierwszy sektor nie jest mniejszy niż liczba sektorów katalogu, pierwszy nie jest większy niż ostatni, a ostatni leży wewnątrz dysku.
- Tablicy alokacji nie ma.
- Na niektórych dyskach (Scene+ 056) pierwszy sektor katalogu jest zamazany kopią sektora startowego: pierwsze 2 bajty `18 05`, sektor 0 równa się sektorowi 1; katalog jest wtedy czytany od drugiego sektora, etykieta jest brana ze znacznika końca.

**Nagłówek pliku (7 bajtów).** Pliki z BASIC-a zaczynają się od nagłówka taśmowego:

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | typ: 0 program, 1 tablica liczbowa, 2 tablica znakowa, 3 kod |
| +1 | 2 | długość danych |
| +3 | 2 | parametr 1: wiersz autostartu (program) lub adres (kod) |
| +5 | 2 | parametr 2: długość programu bez zmiennych |

Nagłówek jest poprawny, jeśli typ to 0–3, a długość równa się liczbie danych (lub jest o 1 mniejsza). W przeciwnym razie plik bez nagłówka (tekst Tasword, PRINT#, ustawienia, listingi BASIC-a). Program bez autostartu niesie wiersz `0x8000` i wyżej.

## KDI

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z Kempston Disk Interface |
| Maszyny i DOS | Kempston Disk Interface (czyli Sandy DISCO / FDD), system KDOS; dyski Watford SP-DOS są zbudowane tak samo |
| Źródło | `disk-kdos.js` emulatora ZX-M8XXX |

Dyski Kempston Disk Interface (KDOS).

**Kontener**

| Parametr | Wartość |
|---|---|
| Format | Extended DSK (twórcy SAMdisk, HxCFloppyEmu), patrz [DSK](#dsk) |
| Ścieżek × stron | 80 × 2 |
| Sektory | 10 po 512 bajtów, numery sektorów R = 0…9 (od zera), C — ścieżka, H — strona |
| Dodatkowe ścieżki | Po 80 ścieżkach mogą leżeć dodatkowe (w jednej próbce 83) |
| Liczba bloków | `min(cylindrów, 80) × 10` |

**Cechy KDI**

| Cecha | Wartość |
|---|---|
| Ścieżka 20 strony 0 | Zawiera sektory R = 0…9 po 512 bajtów |
| Sektor 0 ścieżki | Zapis dysku (warunki niżej) |

| Zapis dysku (sektor 0) | Warunek |
|---|---|
| Pierwsze trzy bajty | Zera |
| Mapa bitowa bloków | Zajęte są bloki 200–204, a bajt tuż za mapą (`+0xC4`, „bloki” 800…807) równa się `FF` |
| Pierwszy sektor katalogu (R = 1) | Składa się z wpisów: w całości `A5`, albo w całości zera, albo `00 00` i typ nie większy niż 3 w bajcie 2; pierwszy wpis w całości `A5` lub typ nie większy niż 3 |

**Bloki**

| Parametr | Wartość |
|---|---|
| Rozmiar bloku | 1024 bajty, dwa sektory |
| Numeracja | Według stron ścieżki: ścieżka `t`, strona `s` niosą bloki `(2t + s) × 5 … +4`, blok `5i + k` — sektory `2k` i `2k + 1` tej strony ścieżki |
| Łącznie | 800 bloków |

**Katalog.** Ścieżka 20, strona 0 (bloki 200…204).

Sektor 0 — zapis dysku:

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | etykieta | |
| +0x0D | 4 | `00 00 00 80` | Wartość `0x80` pod przesunięciem `+0x10`, reszta zera. |
| +0x11 | 10 | zera | |
| +0x1B | 9 | geometria | `A5 32 50 09 01 00 00 20 03`: 0x50 — ścieżek (80), 9 — ostatni sektor. |
| +0x24 | | `A5` | Do `+0x60`. |
| +0x60 | 100 | mapa bitowa bloków | Bloki 0…799. Bit 0 pierwszego bajtu — blok 0; bit 1 — blok zajęty. |
| +0xC4 | | `FF` | Do `+0x100`. |
| +0x100 | 144 | tablica skrótów | Po bajcie na pozycję katalogu: skrót nazwy, 0 — pozycja wolna. |

Mapa zgadza się z blokami plików plus blokami katalogu (na dysku SP-DOS jeszcze bloki 0…9 — obszar systemowy).

**Skrót nazwy** (ROM K-DOS 2.1, `$14D6`): dla każdego z 10 bajtów nazwy `C = RLCA(bajt XOR C)`, zaczynając od `C = 0`; wynik 0 zastępuje się 1. Dla nazwy `AUTO` to `93`.

Sektory 1…9 — wpisy po 32 bajty (16 w sektorze, 144 w katalogu). Format wypełnia katalog bajtem `A5`; niezajęty wpis jest w całości `A5` (lub zerami).

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | typ | 0 program, 1 tablica liczbowa, 2 tablica znakowa, 3 kod. |
| +3 | 10 | nazwa | |
| +13 | 2 | długość | |
| +15 | 2 | parametr 1 | Autostart (program) lub adres (kod); dla tablicy — bajt nazwy. |
| +17 | 2 | parametr 2 | Długość programu bez zmiennych. |
| +19 | 3 | zera | |
| +22 | 1 | bloków | |
| +23 | 2 | pierwszy blok | |
| +25 | 7 | zera | |

Wpis należy do dysku, jeśli `pierwszy + bloków ≤ bloki dysku` i `bloków × 1024 ≥ długość`. Program bez autostartu — parametr 1 `0x8000`.

**Plik.** Kolejne bloki jeden po drugim (listy bloków nie ma), bez nagłówka; dane — pierwsze `długość` bajtów, reszta ostatniego bloku jest zerowa. Nowy plik KDOS zajmuje pierwszy pasujący wolny odcinek mapy. Pliki SP-DOS leżą nie w kolejności katalogu. Rozmiar pliku — nie więcej niż 64 bloki (65 535 bajtów).

**Wypełnienie**

| Co | Wartość |
|---|---|
| Wolne bloki i niewykorzystany katalog | Zalane `A5` |
| Nagłówek ścieżki EDSK | Bajt wypełniający `E5`, GAP `0x52` (SAMdisk; w HxCFloppyEmu `0x4E`) |

Przeznaczenie pozostałych stałych bajtów zapisu dysku i zapisu pliku, a także sposób przechowywania tablic są nieznane.

## IS-DOS

| Zastosowanie | |
|---|---|
| Komputery | Klony Spectrum z IS-DOS: Pentagon, ATM, Scorpion |
| Maszyny i DOS | Iskra Soft DOS na ZX Spectrum i ATM |
| Źródła | Wtyczka xISD dla Far (`iSDOS.hpp`); artykuł w Info Guide #07 |

Iskra Soft DOS (ZX Spectrum i ATM).

**Kontenery**

| Kontener | Układ |
|---|---|
| [FDI](#fdi) | 5 sektorów po 1024 bajty na ścieżce, numeracja 1–4 i 9, sektor startowy zaczyna się od `18 5E` |
| [UDI](#udi) | Z tym samym układem |
| [TD0](#td0) | Z tym samym układem |
| Surowy IMG | Bloki jeden po drugim (`sv_image.com`, partycja dysku twardego) |

**Bloki.** Dysk jest adresowany blokami po 256 bajtów.

| Kontener | Blok `c` |
|---|---|
| FDI, UDI, TD0 | Ćwierć `c mod 4` sektora numer `(c mod 20) / 4` ścieżki liniowej `c / 20` (sektory według kolejności numerów R; xISD bierze kolejność z tabeli sektorów pod `+0x40` bloku startowego i obsługuje sektory po 256 i 512 bajtów) |
| IMG | Bajty `c × 256 …` |

**Cechy rozpoznawcze**

| Kontener | Cecha |
|---|---|
| FDI, UDI, TD0 | Sektor startowy `18 5E` w pierwszym sektorze po 1024 bajty ścieżki 0 |
| Surowy IMG | Długość nie mniejsza niż 768 i podzielna przez 256; znacznik `DSK` pod przesunięciem 10 lub 13; pierwsze dwa bajty `00 00` lub `18 5E`; katalog główny (słowo pod `+0x14`) wewnątrz obrazu |

**Blok startowy (blok 0)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (w surowym obrazie dopuszczalne `00 00`). |
| +2 | 8 lub 11 | nazwa woluminu | 8 znaków przed znacznikiem `DSK` pod `+10`, albo 11 znaków przed znacznikiem `DSK` pod `+13` (od 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | bloków na dysku | 0 — jak rozmiar obrazu. Więcej, niż jest w obrazie — obraz obcięty. |
| +0x14 | 2 | blok katalogu głównego | 3 lub 4. Nie 0. |

**Mapa wolnych bloków.** Począwszy od bloku 1, po bicie na blok, najstarszy bit pierwszy, w bloku 256 bajtów = 2048 bitów; liczba bloków mapy `⌈bloków dysku / 2048⌉`. Bit ustawiony — blok zajęty.

**Katalog.** Katalog to plik z wpisów po 32 bajty. Pierwszy wpis to nagłówek samego katalogu (wpis, który trzyma rodzic, ale z prawdziwym rozmiarem). Wpis z pierwszym bajtem nazwy równym 0 jest wolny (xISD zamiast tego patrzy na bit `0x01` atrybutów). Jeśli w nagłówku rozmiar jest mniejszy niż u rodzica, obowiązuje mniejszy (katalog się skurczył).

**Wpis (32 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 8 | nazwa | cp866, uzupełniona spacjami. |
| +8 | 3 | rozszerzenie | cp866. |
| +11 | 1 | atrybuty | Patrz niżej. |
| +12 | 2 | adres ładowania | Dla pliku-kodu; 0 — dane. |
| +14 | 3 | długość | 24 bity; w folderze tylko 16 bitów (`+14…+15`). |
| +17 | 2 | pierwszy blok | W pliku pofragmentowanym — blok tabeli extentów. |
| +19 | 1 | | W xISD — `systemFlag`. |
| +20 | 6 | | W xISD — rezerwa. |
| +26 | 2 | suma kontrolna pliku | |
| +30 | 2 | data utworzenia | Słowo MS-DOS: `rrrrrrrm mmmddddd`, rok od 1980. |

**Atrybuty (`+11`)**

| Bit / wartość | Znaczenie |
|---|---|
| `0x01` | Wpis istnieje; wyzerowany — plik usunięty. |
| `0x20` | Folder. |
| `0x40` | Plik jest ciągły od pierwszego bloku; w przeciwnym razie — tabela extentów. |
| `0xFF` | Pliki systemowe `device.sys` i `boot.sys`; nieusunięty i nie folder. |

Bloki usuniętych plików mogą być zajęte przez inne pliki.

**Tabela extentów** (jeden blok): bajt — liczba extentów (nie więcej niż 85), dalej po 3 bajty: pierwszy blok (16 bitów) i liczba bloków (8 bitów). Bloki pliku to kolejne extenty, dokładnie tyle, ile potrzeba dla długości.

**Suma kontrolna pliku.** Suma wszystkich bajtów pliku (16 bitów, modulo 65 536) plus zapisana we wpisie wartość powinny dać 0 (`ch+2.com` w IS-DOS). Wartość 0 we wpisie — „brak sumy”.

---

# Microdrive i Sinclair QL

## MDR

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z Interface 1 |
| Maszyny i DOS | ZX Interface 1 i ZX Microdrive (ZX Spectrum) |
| Emulatory | Fuse, Spectaculator, ZXSpin |

Kartridż ZX Microdrive (Interface 1) w postaci pliku FUSE, Spectaculator, ZXSpin. Rozmiar pliku: od 10 do 254 całych sektorów po 543 bajty, plus opcjonalnie jeden bajt ochrony przed zapisem (`n × 543` lub `n × 543 + 1`; ostatni bajt ≠ 0 — ochrona włączona).

**Sektor (543 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | HDFLAG | Bit 0 ustawiony w sformatowanym sektorze. |
| +1 | 1 | HDNUMB | Numer sektora (po FORMAT idzie od 254 do 1). |
| +2 | 2 | — | Nie jest używane. |
| +4 | 10 | HDNAME | Nazwa kartridża (etykieta). |
| +14 | 1 | HDCHK | Suma kontrolna bajtów `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 wyzerowany; bit 1 — ostatni rekord pliku (EOF); bit 2 wyzerowany w pliku PRINT. |
| +16 | 1 | RECNUM | Numer rekordu w pliku. |
| +17 | 2 | RECLEN | Zajęte bajty danych (do 512). |
| +19 | 10 | RECNAM | Nazwa pliku. |
| +29 | 1 | DESCHK | Suma kontrolna bajtów `+15…+28`. |
| +30 | 512 | dane | |
| +542 | 1 | DCHK | Suma kontrolna 512 bajtów danych (jeśli RECLEN ≠ 0). |

**Suma kontrolna**: suma bajtów modulo 255 (jak pętla ROM z `ADD A,(HL)` i `ADC A,1`).

**Rodzaje sektorów**

| Rodzaj | Cecha |
|---|---|
| Gap | HDFLAG bit 0 wyzerowany, albo pierwsze 15 bajtów `FF` (niesformatowany). |
| Damaged | nie zgadza się suma kontrolna nagłówka lub deskryptora. |
| Bad | RECFLG bit 1 (EOF) i RECLEN 0: sektor oznaczony przez FORMAT jako zły, albo pusty ostatni rekord, który zapisuje CLOSE. |
| Free | bit 1 RECFLG i bit 1 starszego bajtu RECLEN są oba wyzerowane. |
| Used | wszystkie pozostałe; dane są sprawdzane według DCHK (RECLEN 0 — bez sprawdzania). |

**Plik.** Plik to rekordy o numerach 0…EOF z jedną nazwą RECNAM. Wszystkie rekordy poza ostatnim zawierają po 512 bajtów. W pliku zapisanym `SAVE *` (nie PRINT) na początku pierwszego rekordu jest 9-bajtowy nagłówek.

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | typ (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | długość |
| +3 | 2 | początek |
| +5 | 2 | długość programu bez zmiennych |
| +7 | 2 | wiersz autostartu (`0xFFFF` — brak) |

Usunięcie (jak ERASE) zeruje RECFLG i RECLEN wszystkich rekordów o tej nazwie; pozostałe pola są zachowywane.

**Kartridż po FORMAT**

| Parametr | Wartość |
|---|---|
| Sektorów | 254, numeracja 254…1 |
| HDFLAG | 1 w każdym |
| Nazwa kartridża | Do 10 znaków, spacje |
| Rekordy | Wszystkie wolne (RECFLG i RECLEN = 0) |
| Dane | Wypełnione `0xFC` |
| Ostatni bajt (ochrona) | 0 |
| Rozmiar | 137 923 bajty |

## QL IMG

| Zastosowanie | |
|---|---|
| Komputery | Sinclair QL; QPC2 i inne emulatory QL |
| Maszyny i DOS | Sinclair QL (QDOS, SMSQ/E), dyskietki |
| Emulatory | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Rozszerzenie | `.img` |

Dyskietki Sinclair QL w pliku `.img`: surowe sektory, ścieżka 0 strona 0, ścieżka 0 strona 1, ścieżka 1 strona 0 i tak dalej. Rozmiar: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) lub 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) bajtów.

**Sektor 0 (wszystkie słowa big-endian)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 4 | sygnatura | `QL5A` lub `QL5B`. |
| +0x04 | 10 | etykieta | Uzupełniona spacjami. |
| +0x0E | 2 | słowo losowe | |
| +0x10 | 4 | licznik aktualizacji | |
| +0x14 | 2 | wolnych sektorów | (w nowym dysku 1434) |
| +0x16 | 2 | sprawnych sektorów | |
| +0x18 | 2 | wszystkich sektorów | Równa się `ścieżek × sektorów na cylinder`. |
| +0x1A | 2 | sektorów na ścieżce (`spt`) | 1…18. |
| +0x1C | 2 | sektorów na cylinder (`spc`) | `2 × spt`. |
| +0x1E | 2 | ścieżek (cylindrów) | `ścieżek × spc × 512` = rozmiar pliku. |
| +0x20 | 2 | sektorów na klaster (`allc`) | 1…64, dzieli liczbę sektorów. |
| +0x22 | 2 | koniec katalogu: sektor | |
| +0x24 | 2 | koniec katalogu: bajt | |
| +0x26 | 2 | przesunięcie (`soff`) | Skos sektorów od ścieżki do ścieżki. |
| +0x28 | `spc` | tabela „logiczny → fizyczny” | Bajt: bit 7 — strona, młodsze 7 bitów — sektor na ścieżce. |
| +0x3A | | tabela „fizyczny → logiczny” | |
| +0x4C | | zapas | |
| +0x60 | 3 × klastry | mapa | Patrz niżej. |

**Sektory logiczne.** Sektor logiczny `ls` leży na ścieżce `ls / spc`; bajt `tabela[ls mod spc]` daje stronę (bit 7) i sektor, a sektor jest przesuwany o `ścieżka × soff` modulo `spt`. Przesunięcie w pliku: `((ścieżka × 2 + strona) × spt + sektor) × 512`. Tabela jest permutacją, wpis zerowy równa się 0.

**Mapa.** Trzy bajty na klaster: 12 bitów — numer pliku-właściciela i 12 bitów — blok (numer klastra wewnątrz pliku).

| Pole | Obliczenie |
|---|---|
| właściciel | `(b0 << 4) \| (b1 >> 4)` |
| blok | `((b1 & 0x0F) << 8) \| b2` |

| Właściciel | Znaczenie |
|---|---|
| `0x000` | Katalog. |
| `0xF80` | Sama mapa. |
| `0xFDx` | Klaster wolny (x — młodszy półbajt skasowanego pliku). |
| `0xFEF` | Uszkodzony. |
| `0xFFF` | Nie należy do nikogo. |

Łańcuchów nie ma: plik to klastry, których jest właścicielem, według numeru bloku. Pierwsze `ceil((0x60 + 3 × klastry) / 512)` sektorów (z zaokrągleniem do klastra) zajmuje mapa.

**Katalog** — plik numer 0. Wpis po 64 bajty, wpis `n` — plik `n` (wpis 0 — slot nagłówka samego katalogu). Plik zaczyna się od kopii swojego wpisu (64 bajty), potem idą dane.

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 4 | długość | Z uwzględnieniem 64-bajtowego nagłówka pliku. |
| +0x04 | 1 | dostęp | |
| +0x05 | 1 | typ | 0 dane, 1 wykonywalny, 2 relokowalny, 255 katalog drugiego poziomu. |
| +0x06 | 4 | obszar danych | Dla wykonywalnych. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | długość nazwy | Nie więcej niż 36. |
| +0x10 | 36 | nazwa | |
| +0x34 | 4 | data aktualizacji | W sekundach QL (od 1 stycznia 1961). |
| +0x38 | 2 | wersja | |
| +0x3A | 2 | numer pliku | |
| +0x3C | 4 | data kopii zapasowej | |

Wpis o długości 0 i długości nazwy 0 jest wolny. Podkatalogi (typ 255) niosą nazwę w całości: nazwa katalogu, `_`, nazwa pliku (`dd_file`).

**Pliki QL na PC**

| Format | Cecha |
|---|---|
| Q-emuLator (także QPC2 v5, SMSQmulator) | Nagłówek z 30 bajtów (patrz niżej), dalej dane |
| XTcc (kompilator XTC68, qltools `-x`) | Dane, następnie `XTcc` i obszar danych (big-endian, 4 bajty); typ 1 |
| W przeciwnym razie | Dane typu 0 |

**Nagłówek Q-emuLator (30 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 18 | sygnatura | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | długość nagłówka | W słowach 16-bitowych: 15 → 30 bajtów. |
| +20 | 1 | dostęp | Bajt `+4` nagłówka QDOS. |
| +21 | 1 | typ | Bajt `+5` nagłówka QDOS. |
| +22 | 4 | obszar danych | Big-endian; bajty `+6…+9` nagłówka QDOS. |
| +26 | 4 | extra | Bajty `+10…+13` nagłówka QDOS. |

**Pusty dysk DD (720 KB)**

| Parametr | Wartość |
|---|---|
| Wolnych sektorów | 1434 z 1440 |
| Sektorów na ścieżce | 9 |
| Sektorów na cylinder | 18 |
| Ścieżek | 80 |
| Sektorów w klastrze | 3 |
| Klastrów | 480 |
| Przesunięcie | 5 |
| Tabela „logiczny → fizyczny” | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Tabela odwrotna | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Zapas | `FF` |
| Mapa | Klaster 0 — mapa (`0xF80`), klaster 1 — katalog, pozostałe 2…479 — wolne (`0xFDF`, blok `0xFFF`) |
| Koniec katalogu (`+0x22`, `+0x24`) | (0, 64): katalog to jeden slot nagłówka |

## MDV

| Zastosowanie | |
|---|---|
| Komputery | Sinclair QL; emulatory QL |
| Maszyny i DOS | Sinclair QL, kartridże Microdrive |
| Emulatory | QLay, MAME, sQLux, Q-emuLator |

Kartridż QL Microdrive w formacie QLay (także MAME, sQLux, Q-emuLator). Rozmiar pliku — 174 930 bajtów (255 rekordów po 686 bajtów).

**Rekord (686 bajtów), jeden na sektor**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 10 | preambuła sektora | Zera. |
| +10 | 2 | `FF FF` | Brak `FF FF` — rekord niesformatowany. |
| +12 | 1 | flaga nagłówka | `FF`. |
| +13 | 1 | numer sektora | 0…254; powtórzenie — błąd. |
| +14 | 10 | nazwa kartridża | Uzupełniona spacjami. |
| +24 | 2 | słowo losowe | |
| +26 | 2 | suma kontrolna nagłówka | `0x0F0F` plus suma bajtów `+12…+25`, little-endian. |
| +28 | 10 | preambuła bloku | Zera. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | numer pliku | |
| +41 | 1 | numer bloku | |
| +42 | 2 | suma kontrolna nagłówka bloku | Z bajtów `+40…+41`. |
| +44 | 6 | preambuła danych | Zera. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | dane | |
| +564 | 2 | suma kontrolna danych | Z 512 bajtów danych. |
| +566 | 120 | wypełnienie | `0x5A`. |

**Suma kontrolna**: `0x0F0F` plus suma bajtów modulo 65 536, little-endian. W niektórych próbkach suma nagłówka jest wyliczona dla innego numeru sektora.

**Sektor 0 — mapa** (w nagłówku bloku numer pliku `0x80`, blok 0, w samej mapie — `0xF8`): dwa bajty na sektor — plik i blok.

| Wartość | Znaczenie |
|---|---|
| `0xF8` | Sama mapa |
| `0xFD` | Sektor wolny |
| `0xFE` / `0xFF` | Uszkodzony lub nieistniejący |

Ostatnia para (255) przechowuje w młodszym bajcie ostatni przydzielony sektor. Dla sektora 0 w mapie stoi `(0xF8, 0)`. Blok wolny: `FD 00`, dane zera.

**Katalog** — plik 0 (bloki po kolei): 64-bajtowy nagłówek, pierwsze długie słowo — długość katalogu; dalej wpisy po 64 bajty, jak na dyskietce QL (patrz [QL IMG](#ql-img)). Długość jest wielokrotnością 64 i mieści się w blokach, wpisów nie więcej niż `0xF80`. Plik to jego bloki w kolejności numerów; jego pierwsze 64 bajty — nagłówek. Sektor 1 pustego kartridża — katalog z jednego nagłówka (długość 64).

QDOS usuwa plik, zerując długość i długość nazwy we wpisie i zwalniając mapę; nagłówki bloków zwolnionych sektorów przechowują stare numery plików, dlatego przynależność bloku określa mapa.

## QXL.WIN

| Zastosowanie | |
|---|---|
| Komputery | Sinclair QL; karta QXL dla PC, QPC2 |
| Maszyny i DOS | Sinclair QL: plik `QXL.WIN` z systemem plików QLWA („QL WinAccess”) |
| Programy | Karta QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Źródła | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

Dysk twardy QL z systemem plików QLWA („QL WinAccess”): plik `QXL.WIN` programów QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. Plik zaczyna się od `QLWA`, co najmniej 64 bajty.

**Układ**

| Parametr | Wartość |
|---|---|
| Grupy | Po `spg` sektorów po 512 bajtów; grupa `g` leży pod przesunięciem `g × spg × 512` |

**Nagłówek (sektor 0, big-endian)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 4 | sygnatura | `QLWA`. |
| +0x04 | 2 | długość nazwy | |
| +0x06 | 20 | nazwa woluminu | Uzupełniona spacjami. |
| +0x1A | 2 | zapas | |
| +0x1C | 2 | słowo losowe formatu | |
| +0x1E | 2 | licznik aktualizacji | |
| +0x20 | 2 | przeplot | |
| +0x22 | 2 | sektorów w grupie (`spg`) | Nie 0. |
| +0x24 | 2 | sektorów na ścieżce | |
| +0x26 | 2 | ścieżek na cylinder | |
| +0x28 | 2 | cylindrów | |
| +0x2A | 2 | grup | Nie mniej niż 2; `0x40 + 2 × grup` mieści się w pliku. |
| +0x2C | 2 | wolnych grup | |
| +0x2E | 2 | sektorów na mapę | 0 — nie podano; w przeciwnym razie `0x40 + 2 × grup ≤ sektorów × 512`. |
| +0x30 | 2 | liczba map | |
| +0x32 | 2 | pierwsza wolna grupa | |
| +0x34 | 2 | katalog główny (grupa) | Nie 0 i mniej niż liczba grup. |
| +0x36 | 4 | długość katalogu głównego | Z 64-bajtowym slotem nagłówka; od 64 do 16 MiB. |
| +0x3A | 4 | pierwszy sektor partycji | |
| +0x3E | 2 | cylinder parkowania | |
| +0x40 | 2 × grup | mapa | Po słowie na grupę: następna grupa w łańcuchu; 0 — koniec. |

Grupa 0 — nagłówek i mapa (łańcuch z tylu grup, ile potrzeba mapie). Wolne grupy są powiązane w łańcuch, początek — `+0x32`. Plik (i katalog) to łańcuch grup od pierwszej, która jest zapisana w słowie „numer pliku” (`+0x3A`) wpisu katalogu. Pierwsze 64 bajty pliku to slot nagłówka, potem dane.

**Katalog.** 64-bajtowe wpisy QDOS jak na dyskietce (długość z nagłówkiem, dostęp, typ, obszar danych, extra, nazwa 2 + 36, daty, wersja, pierwsza grupa); długość 0 — wpis usunięty. Wpis typu 255 — podkatalog. Wpisy podkatalogu niosą nazwę w całości (nazwa katalogu i `_` z przodu, `dd_file`).

**Pusty dysk**

| Parametr | Wartość |
|---|---|
| Sektorów w grupie | 4 |
| Grup | `sektorów / 4` |
| Mapa | Zajmuje `⌈(0x40 + 2 × grup) / 512⌉` sektorów |
| Korzeń | Grupa następna po mapie |
| Wolne grupy | Łańcuchem po korzeniu |
| Przeplot, geometria, cylinder parkowania | 0 |
| Liczba map | 1 |
| Katalog główny | Same 64 bajty |

---

# Programy

## NEX

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum Next |
| Maszyny i DOS | ZX Spectrum Next (NextZXOS) |
| Narzędzia | sjasmplus (`SAVENEX`), loadery NEX |
| Źródła | wiki.specnext.dev „NEX file format” (V1.2, nagłówek opisany do `+140`) i „Alternative NEX file formats” (V1.3 — rozszerzenie Peda, pola od `+142`); `sjasm/io_nex.cpp` z sjasmplus (zapisuje V1.3 przez `SAVENEX CFG3`) |

Program ZX Spectrum Next, wersje V1.0–V1.3. Plik zaczyna się od `Next`, następnie wersja `V1.x`; nagłówek zajmuje 512 bajtów.

**Nagłówek (512 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | wersja | `V1.0`…`V1.3`. |
| +8 | 1 | wymagany RAM | 0 — 768 KB, 1 — 1792 KB. |
| +9 | 1 | liczba banków | Równa się liczbie niezerowych bajtów tabeli banków. |
| +10 | 1 | ekrany | Flagi ekranów startowych (niżej). |
| +11 | 1 | kolor ramki | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0 — tylko ładowanie. |
| +16 | 2 | — | |
| +18 | 112 | tabela banków | Bajt na bank 0–111: nie 0 — bank jest w pliku. |
| +130 | 1 | pasek ładowania | |
| +131 | 1 | kolor paska | |
| +132 | 1 | opóźnienie po banku | |
| +133 | 1 | opóźnienie przed startem | |
| +134 | 1 | zachowywać rejestry | |
| +135 | 3 | wersja jądra | Jądro dowolne, jeśli 0.0.0. |
| +138 | 1 | kolor HiRes (port 255); przesunięcie palety Layer 2 dla 320/640 | |
| +139 | 1 | bank wejścia | Strona pod `#C000`. |
| +140 | 2 | deskryptor pliku | |
| +142 | 1 | V1.3: wyłączenie magistrali rozszerzeń | |
| +143 | 1 | V1.3: jest CRC | |
| +144 | 4 | V1.3: przesunięcie banków | |
| +148 | 2 | V1.3: adres bufora wiersza poleceń | |
| +150 | 2 | V1.3: rozmiar bufora | |
| +152 | 1 | V1.3: typ drugiego ekranu | Przy fladze `0x40`: 1 — Layer 2 320×256, 2 — 640×256, 3 — mapa kafelków (w banku 5, osobnego bloku nie ma). |
| +153 | 1 | V1.3: jest Copper | |
| +154 | 4 | V1.3: rejestry kafelków | |
| +158 | 1 | V1.3: Y paska ładowania | |
| +159 | 349 | — | Nieużywane (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Flagi ekranów (`+10`)**

| Bit | Ekran |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 bajty) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: typ drugiego ekranu w `+152` |
| `0x80` | brak palety |

**Kolejność bloków po nagłówku**

| Nr | Blok | Rozmiar i warunek |
|---|---|---|
| 1 | Paleta | 512 bajtów, jeśli nie ma flagi `0x80` i ekran Layer 2, LoRes, albo V1.3 drugi ekran 1–3 |
| 2 | Ekrany startowe | W kolejności: Layer 2, ULA, LoRes, HiRes, HiCol, następnie V1.3 Layer 2 320×256 lub 640×256 (po 81 920 bajtów) |
| 3 | Kod Copper | 2048 bajtów (V1.3, bajt `+153` nie 0) |
| 4 | Banki | Po 16 384 bajty w kolejności `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, tylko te, które są zaznaczone w tabeli. W V1.3 pole `przesunięcie banków` wskazuje początek pierwszego banku |
| 5 | Reszta | Wszystko po ostatnim banku |

**CRC (V1.3)**

| Parametr | Wartość |
|---|---|
| Warunek | Wersja V1.3 i bajt `+143` nie 0 |
| Algorytm | CRC-32C (wielomian Castagnoliego `0x82F63B78`, odbity, początkowy i końcowy XOR `0xFFFFFFFF`) |
| Dane | Wszystkie bajty po nagłówku, następnie pierwsze 508 bajtów nagłówka |
| Porównywane z | Polem `+508` |

## SPG

| Zastosowanie | |
|---|---|
| Komputery | TS-Config (ZX-Evolution) |
| Maszyny i DOS | TS-Config (TS-Labs): program `SpectrumProg` |
| Loadery | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Źródła | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

Program TS-Config (`SpectrumProg`). Sygnatura — ciąg `SpectrumProg` (12 bajtów) pod przesunięciem `+0x20`. Wersja w `+0x2C`: `0x10`, `0x11` — 1.x; 0, 1, 2 — 0.x (wtyczki Wild Commander).

### Wersja 1.x (nagłówek 1024 bajty)

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 32 | nazwa | Tekst do zera. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | wersja | Starszy półbajt — major, młodszy — minor. |
| +0x2D | 1 | dzień | |
| +0x2E | 1 | miesiąc | |
| +0x2F | 1 | rok − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | strona pod `#C000` | |
| +0x35 | 1 | flagi | Bity 0–1 — częstotliwość: 0 — 3,5 MHz, 1 — 7, 2 — 14, 3 — „14+”; bit 2 — przerwania włączone. |
| +0x36 | 2 | adres menedżera stron | 0 — brak (pod tym adresem 32 bajty). |
| +0x38 | 2 | adres rezydenta | 16 bajtów. |
| +0x3A | 2 | liczba bloków | Nie więcej niż 256. |
| +0x3C | 1 | sekundy | |
| +0x3D | 1 | minuty | |
| +0x3E | 1 | godziny | |
| +0x3F | 9 | V1.1: pola obrazka | Bajt 0: bit 0 — obrazek jest; bity 1–2 — pakowanie; bit 3 — czeka na klawisz; bity 4–5 — tryb graficzny. Bajt 1 — strona wideo, bajt 2 — rozmiar `(wartość + 1) × 512`. |
| +0x50 | 32 | twórca | Tekst. |
| +0x100 | 3 × 256 | deskryptory bloków | Patrz niżej. |

**Deskryptor bloku (3 bajty)**

| Bajt | Bity | Znaczenie |
|---|---|---|
| 0 | 0–4 | Adres wewnątrz strony, podzielony przez 512. |
| 0 | 7 | Ostatni blok. |
| 1 | 0–4 | Rozmiar minus 1, podzielony przez 512 (rozmiar = `(wartość + 1) × 512`). |
| 1 | 6–7 | Pakowanie: 0 — brak, 1 — MegaLZ, 2 — Hrust 1, 3 — nieznane. |
| 2 | | Strona RAM. |

Bloki idą bezpośrednio za nagłówkiem, każdy zajmuje w pliku tyle, ile mówi deskryptor (spakowany jest dopełniany). Blok jest ładowany do strony; adres w pamięci: strona 5 — `#4000 + przesunięcie`, 2 — `#8000 + …`, pozostałe — `#C000 + …`. Rozpakowywanie jest ograniczone resztą strony.

### Wersja 0.x (nagłówek 512 bajtów)

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0x00 | 32 | nazwa |
| +0x2C | 1 | wersja (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | odwrócone CRC |
| +0x31 | 2 | adres portu XI |
| +0x33 | 1 | wartość portu |
| +0x40 | 2 | PC |
| +0x42 | 1 | strona pod `#C000` (z maską 7, w 0.2 — 15) |
| +0x43 | 1 | flaga |
| +0x44 | 2 | adres menedżera stron |
| +0x46 | 1 | dzień |
| +0x47 | 1 | miesiąc |
| +0x48 | 1 | rok − 2000 |
| +0x49 | 1 | numer kompilacji |
| +0x4A | 2 | SP |
| +0x4C | 2 | adres zmiennych |
| +0x4E | 2 | długość zmiennych (nie więcej niż 320) |
| +0x80 | 4 × do 15 | deskryptory bloków (patrz niżej) |
| +0xC0 | do 320 | zmienne: ładowane do strony 5 pod adres `+0x4C` (0 — `#5B00`) |
| +0x200 | | bloki jeden po drugim |

**Deskryptor bloku (4 bajty)**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 2 | adres |
| +2 | 1 | rozmiar w 2 KB |
| +3 | 1 | strona |

Deskryptory są brane parami z krokiem: w 0.0 i 0.1 co drugi (przez 8 bajtów), w 0.2 — każdy (przez 4 bajty); lista kończy się adresem poniżej `#9A00`. Rozmiar bloku `rozmiar × 2048`, w pierwszym bloku plus 1536. Bloki 0.x nie są spakowane. Strona — `bajt & maska`.

### Dekompresory MegaLZ i Hrust

Źródła: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), dekompresory `mhmt` dla Z80.

**MegaLZ** (`mhmt -mlz`). Pierwszy bajt — literał. Dalej strumień bitów (bajt jest czytany, gdy potrzebne są jego bity; najstarszy bit pierwszy), przemieszany z bajtami:

| Kod | Działanie |
|---|---|
| `1` + bajt | literał |
| `0 00` + 3 bity abc | 1 bajt z odległości `8 − abc` |
| `0 01` + bajt b | 2 bajty z odległości `256 − b` |
| `0 10` + `<disp>` | 3 bajty |
| `0 11` + licznik unarny | licznik `n` zaczyna się od 1 i rośnie przy każdym zerowym bicie do pierwszej jedynki; `n = 9` — koniec, `n = 8` — błąd; długość = `2 + 2^n + n bitów`; następnie `<disp>` |

`<disp>`: bit 0 i bajt b — odległość `256 − b`; bit 1, cztery bity abcd i bajt b — odległość `0x1100 − abcd × 256 − b`.

**Hrust 1 bez nagłówka `HR`** (`mhmt -hst`). Strumień 16-bitowych słów little-endian, bity od najstarszego; następne słowo jest czytane, gdy tylko zostanie użyty ostatni bit poprzedniego. Najpierw słowo bitów, potem bajt literału, dalej kody aż do znacznika końca (`011 00 00 0001111`). Przed każdym kodem, poza literałem, stoi bit 0; w tabeli jest pominięty, a w znaczniku końca jest pierwszy.

| Kod | Działanie |
|---|---|
| `1` + bajt | literał (kolejno, dopóki czytane jest 1) |
| `00` + 3 bity abc | 1 bajt z odległości `8 − abc` |
| `01 00` + bajt b | 2 bajty, odległość `768 − b` |
| `01 01` + bajt b | 2 bajty, odległość `512 − b` |
| `01 10` + bajt b | `b < 0xE0` — 2 bajty, odległość `256 − b`; `b = 0xFE` — rozszerzyć okno długich przesunięć (licznik 2…8, potem 1); w przeciwnym razie „wstawka”: bajt z odległości `256 − ((rol(b) xor 2) − 15)`, potem literał, potem bajt z tej samej odległości |
| `01 11` + 5 bitów | 2 bajty, odległość `32 − wartość` |
| `10` | długość 3 |
| `11 00 1` + 4 bity | „wstawka” z odległości `16 − wartość` |
| `11 00 01` + 4 bity | `(wartość + 6) × 2` bajtów literału |
| `11 00 00` + 7 bitów | wartość 15 — koniec; mniej niż 15 — długość `(wartość << 8) \| bajt`; więcej — długość = wartość |
| `11 01` | długość 4 |
| `11 10` | długość 5 |
| `11 11` | długość 6 plus grupy po 2 bity, dopóki grupa równa się 3 i suma jest mniejsza niż 15 |

Po długości (poza wstawkami i znacznikiem) idzie odległość: `00` + bajt b — `512 − b`; `01` + bajt b — przy `b < 0xE0` odległość `256 − b`, w przeciwnym razie wstawka (dopuszczalna tylko długość 3); `10` + 5 bitów — `32 − wartość`; `11` — „szerokie okno”: `hi = 2^wide − bity(wide)`, odległość `(hi << 8) − bajt`.

## ZX81 .p/.z81

| Zastosowanie | |
|---|---|
| Komputery | Sinclair ZX81, Timex Sinclair 1000 |
| Emulatory | EightyOne (`.z81` — snapshot EightyOne) i inne emulatory ZX81 |

Programy ZX81 (`.p`, `.81`, `.z81`). Sum kontrolnych nie ma.

**Format `.p`.** Plik to pamięć ZX81 od VERSN (`#4009`) do E_LINE − 1: zmienne systemowe (116 bajtów, do `#407D`), program od `#407D` do D_FILE, ekran (display file) od D_FILE do VARS i zmienne od VARS do E_LINE (kończą się `0x80`).

Zmienne systemowe ZX81 (adres = `#4009 + przesunięcie`):

| Przesunięcie | Rozmiar | Nazwa | Przeznaczenie |
|---|---|---|---|
| +0 | 1 | VERSN | Gry go zmieniają |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | Koniec programu, początek ekranu |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Początek zmiennych |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | Koniec zapisanego |
| +13 | 2 | CH_ADD | |
| +15 | 2 | X_PTR | |
| +17 | 2 | STKBOT | |
| +19 | 2 | STKEND | |
| +21 | 1 | BERG | |
| +22 | 2 | MEM | |
| +25 | 1 | DF_SZ | |
| +26 | 2 | S_TOP | |
| +28 | 2 | LAST_K | |
| +30 | 1 | DB_ST | |
| +31 | 1 | MARGIN | |
| +32 | 2 | NXTLIN | Następny wiersz po LOAD (autostart) |
| +34 | 2 | OLDPPC | |
| +36 | 1 | FLAGX | |
| +37 | 2 | STRLEN | |
| +39 | 2 | T_ADDR | |
| +41 | 2 | SEED | |
| +43 | 2 | FRAMES | |
| +45 | 2 | COORDS | |
| +47 | 1 | PR_CC | |
| +48 | 2 | S_POSN | |
| +50 | 1 | CDFLAG | |
| +51 | 33 | PRBUFF | |
| +84 | 30 | MEMBOT | |

Warunki poprawnego `.p`:

| Warunek | Wartość |
|---|---|
| Długość pliku | Dłuższy niż 116 bajtów (`#407D − #4009`) |
| Granice | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ długość pliku` (po E_LINE plik może zawierać nadmiar) |
| VERSN i bajt pod D_FILE | Gry je zmieniają, wartości nie są stałe |

**Autostart.** NXTLIN wskazuje początek wiersza programu — program jest uruchamiany po załadowaniu od tego wiersza.

**Niestandardowy `.p`.** Gry na 1 KB przechowują kod w zmiennych, a zmienne systemowe są nietypowe. Cechy takiego pliku:

| Warunek | Wartość |
|---|---|
| E_LINE (przesunięcie 11) | Wskazuje dokładnie na koniec pliku (`długość = E_LINE − #4009`) |
| Długość | Większa niż 116 |
| E_LINE | Nie mniejszy niż `#407D` |

**Snapshot `.z81` (EightyOne).** Plik tekstowy zaczynający się od `[`.

| Element | Wartość |
|---|---|
| Sekcja | `[MEMORY]` |
| Wiersz `MEMRANGE start koniec` | Hex; za nim bajty w hex oddzielone spacjami |
| `*NNNN VV` | NNNN (hex) kopii bajtu VV |
| Skład | Pamięć obejmuje `#4009` aż do E_LINE; z niej wyodrębniany jest obraz `.p` |

## ZX80 .o

| Zastosowanie | |
|---|---|
| Komputery | Sinclair ZX80 |
| Emulatory | EightyOne i inne emulatory ZX80 |

Programy ZX80 (`.o`, `.80`). Sum kontrolnych nie ma.

Plik to pamięć ZX80 od `#4000` (ERR_NR) do E_LINE − 1: 40 bajtów zmiennych systemowych, program od `#4028` do VARS, zmienne (kończą się `0x80`) od VARS do E_LINE. Ekran po E_LINE nie jest zapisywany.

| Warunek | Wartość |
|---|---|
| Długość | Nie mniej niż 40 |
| Granice | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ długość pliku` |
| VARS | Słowo pod przesunięciem 8 |
| E_LINE | Słowo pod przesunięciem 10 |

Zmienne systemowe ZX80 (adres = `#4000 + przesunięcie`):

| Przesunięcie | Rozmiar | Nazwa |
|---|---|---|
| +0 | 1 | ERR_NR |
| +1 | 1 | FLAGS |
| +2 | 2 | PPC |
| +4 | 2 | P_PTR |
| +6 | 2 | E_PPC |
| +8 | 2 | VARS |
| +10 | 2 | E_LINE |
| +12 | 2 | D_FILE |
| +14 | 2 | DF_EA |
| +16 | 2 | DF_END |
| +18 | 1 | DF_SZ |
| +19 | 2 | S_TOP |
| +21 | 2 | X_PTR |
| +23 | 2 | OLDPPC |
| +25 | 1 | FLAGX |
| +26 | 2 | T_ADDR |
| +28 | 2 | SEED |
| +30 | 2 | FRAMES |
| +32 | 2 | DEST |
| +34 | 2 | RESULT |
| +36 | 2 | S_POSN |
| +38 | 2 | CH_ADD |

---

# Kartridże

## IF2 ROM

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z Interface 2 |
| Emulatory | Emulatory ZX Spectrum z obsługą Interface 2 |

Obraz ROM kartridża: rozszerzenie `rom`, rozmiar dokładnie 16 384 bajty. Kartridż jest podłączany zamiast ROM pod adresem 0.

## Timex DCK

| Zastosowanie | |
|---|---|
| Komputery | Timex TC2068 / TS2068 |
| Źródła | Warajevo; libspectrum `dck.c` |

Rozszerzenie `dck`. Cały plik to całe bloki, co najmniej jeden; ostatni blok kończy się na ostatnim bajcie pliku.

**Blok**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | bank | 0 — DOCK, 254 — EXROM, 255 — HOME. |
| +1 | 8 | typy 8-kilobajtowych kawałków | Po kawałku na `#0000`, `#2000`, … `#E000`: 0 — brak; 1 — RAM bez danych; 2 — ROM z danymi; 3 — RAM z danymi. |
| +9 | 8192 × liczba kawałków typu 2 i 3 | dane | W kolejności kawałków. |

---

# Zrzuty pamięci

Zrzuty pamięci i rejestrów. SNA, Z80, SLT i SP nie mają sygnatury, format jest określany po rozszerzeniu (`sna`, `snx`, `z80`, `slt`, `sp`); SZX zaczyna się od `ZXST`. Sum kontrolnych we wszystkich formatach nie ma, poza Adler-32 w stronach zlib formatu SZX.

## SNA, SNX

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 48K i 128K |
| Emulatory | Wiele emulatorów ZX Spectrum |
| Rozszerzenia | `.sna`, `.snx` (SNX — ten sam format) |

**Nagłówek (27 bajtów)**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | I |
| +1 | 2 | HL' |
| +3 | 2 | DE' |
| +5 | 2 | BC' |
| +7 | 2 | AF' |
| +9 | 2 | HL |
| +11 | 2 | DE |
| +13 | 2 | BC |
| +15 | 2 | IY |
| +17 | 2 | IX |
| +19 | 1 | przerwania: bit 2 (IFF1 i IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bity 0–1) |
| +26 | 1 | ramka (bity 0–2) |

**Rozmiary i układ**

| Rozmiar pliku | Zawartość |
|---|---|
| 49 179 | 48K: nagłówek i 49 152 bajty RAM od `#4000`. PC leży na stosie pod adresem `SP`. |
| 131 103 | 128K: układ niżej, pięć pozostałych stron. |
| 147 487 | 128K, gdy pod `#C000` jest strona 5 lub 2: po niej idzie wszystkie sześć pozostałych stron. |

**Układ 128K**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x0000 | 27 | nagłówek | Jak w 48K. |
| +0x001B | 49 152 | RAM | Strony 5, 2 i strona pod `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | port `7FFD` |  |
| +0xC01E | 1 | flaga TR-DOS | Nie 0 — ROM TR-DOS jest podłączony. |
| +0xC01F | 5 × 16 384 lub 6 × 16 384 | pozostałe strony | Sześć — gdy pod `#C000` jest strona 5 lub 2. |

Pozostałe strony idą według numerów 0, 1, 3, 4, 6, 7 (bez tej, która jest pod `#C000`; strony 5 i 2 na liście się nie powtarzają).

Ekran — 6912 bajtów banku 5, albo banku 7, jeśli port `7FFD` wskazuje ekran cieniowy (bit 3) w 128K.

## Z80

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex i inne (według tabeli trybów sprzętowych) |
| Emulatory | Prawie wszystkie emulatory ZX Spectrum |
| Wersje | 1, 2, 3 (World of Spectrum) |

Wersja jest określana według zawartości nagłówka: PC ≠ 0 — wersja 1; w przeciwnym razie według długości dodatkowego nagłówka (23 — wersja 2; 54 lub 55 — wersja 3).

**Nagłówek (30 bajtów)**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0 — wersja 2 lub 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (młodsze 7 bitów) |
| +12 | 1 | flagi: bit 0 — najstarszy bit R; bity 1–3 — ramka; bit 5 — pamięć skompresowana (tylko v1). Wartość 255 jest czytana jako 1. |
| +13 | 2 | DE |
| +15 | 2 | BC' |
| +17 | 2 | DE' |
| +19 | 2 | HL' |
| +21 | 1 | A' |
| +22 | 1 | F' |
| +23 | 2 | IY |
| +25 | 2 | IX |
| +27 | 1 | IFF1 |
| +28 | 1 | IFF2 |
| +29 | 1 | IM (bity 0–1); pozostałe bity — joystick i inne |

**Wersja 1**

| Parametr | Wartość |
|---|---|
| Warunek | PC ≠ 0 |
| Maszyna | 48K: 49 152 bajty tuż za nagłówkiem |
| Kompresja | Bit 5 `+12`; strumień kończy się znacznikiem `00 ED ED 00` |
| Strony | 5, 2, 0 |

**Kompresja RLE**

| Ciąg | Znaczenie |
|---|---|
| `ED ED n b` | `n` kopii bajtu `b` |
| Reszta | Bajty bez zmian |

**Wersje 2 i 3**

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +30 | 2 | długość dodatkowego nagłówka: 23 — wersja 2; 54 lub 55 — wersja 3 |
| +32 | 2 | PC |
| +34 | 1 | tryb sprzętowy (tabela niżej) |
| +35 | 1 | port `7FFD` |
| +36 | 1 | `0xFF` — ROM Interface 1 włączony |
| +37 | 1 | bit 7 — sprzęt „zmieniony” (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, T-stany i inne |
| +86 | 1 | port `1FFD` (przy długości 55, dla +3 i +2A) |

Strony zaczynają się po nagłówku (`32 + długość`).

| Pole strony | Rozmiar | Opis |
|---|---|---|
| długość danych | 2 | `0xFFFF` — strona bez kompresji, 16 384 bajty |
| numer strony | 1 | |
| dane | | RLE bez znacznika końca |

Po rozpakowaniu strona zajmuje 16 384 bajty.

| Maszyna | Odpowiedniość stron i banków |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K i wyżej | `3…10 → 0…7` |
| Pozostałe strony (ROM) | Nie należą do RAM |

**Tryby sprzętowe**

| Kod | Wersja 2 | Wersja 3 |
|---|---|---|
| 0 | 48K | 48K |
| 1 | 48K + Interface 1 | 48K + Interface 1 |
| 2 | SamRam | SamRam |
| 3 | 128K | 48K + MGT |
| 4 | 128K + Interface 1 | 128K |
| 5 | | 128K + Interface 1 |
| 6 | | 128K + MGT |
| 7, 8 | | +3 |
| 9 | | Pentagon 128K |
| 10 | | Scorpion 256K |
| 11 | | Didaktik Kompakt |
| 12 | | +2 |
| 13 | | +2A |
| 14 | | TC2048 |
| 15 | | TC2068 |
| 128 | | TS2068 |

Maszyny 128K i wyżej używają stron 0–7.

## SLT

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 48K i 128K |
| Maszyny i programy | Super Level Loader (gry wielopoziomowe); x128 / Z80 (Lunter) |
| Podstawa | Z80 wersji 2 lub 3 z dodaną tabelą poziomów |

Rozszerzenie `slt`. To Z80 wersji 2 lub 3, w którym po ostatniej stronie idzie znacznik `00 00 00 53 4C 54` (`\0\0\0SLT`). Struktura Z80 i RLE — patrz [Z80](#z80).

**Tabela wpisów (po 8 bajtów)**

| Element | Rozmiar | Opis |
|---|---|---|
| typ | 2 | Koniec tabeli — wpis z typem 0 |
| poziom | 2 | |
| długość | 4 | |

Nie więcej niż 1024 wpisy. Następnie dane wpisów jedne po drugich.

| Typ | Nazwa | Dane |
|---|---|---|
| 1 | level | poziom, skompresowany RLE Z80 |
| 2 | slt instructions | bez kompresji |
| 3 | slt screen | 6912 bajtów bez kompresji albo RLE; po rozpakowaniu 6912 |
| 4 | slt picture | bez kompresji |
| 5 | slt pokes | bez kompresji |

## SP

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K i 48K |
| Emulatory | VGASpec (hiszpański emulator) |
| Źródło | libspectrum `sp.c` |

Rozszerzenie `sp`; plik zaczyna się od `SP`.

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | długość zrzutu |
| +4 | 2 | adres początkowy zrzutu |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F, następnie A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F, następnie A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | nieużywane |
| +34 | 1 | ramka (bity 0–2) |
| +35 | 1 | nieużywane |
| +36 | 2 | flagi: bit 0 — IFF1, bit 2 — IFF2, tryb przerwań: bit 3 → IM 0, w przeciwnym razie bit 1 → IM 2, w przeciwnym razie IM 1 |
| +38 | długość | RAM od adresu początkowego |

| Warunek | Wartość |
|---|---|
| Granice | `początek + długość ≤ #10000` |
| Bajty poniżej `#4000` | Należą do ROM |
| Zrzut kończy się na `#8000` lub wcześniej | Maszyna 16K |
| W przeciwnym razie | 48K |

## SZX

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE i inne (według kodów maszyn) |
| Emulatory | Spectaculator (ZX-State), Fuse |
| Źródła | Specyfikacja spectaculator.com „ZX-State”, libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). Plik zaczyna się od `ZXST`.

| Przesunięcie | Rozmiar | Pole |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | kod maszyny |
| +7 | 1 | flagi |
| +8 | | bloki: identyfikator (4), rozmiar (4), dane |

Główne bloki:

| Blok | Minimum | Zawartość |
|---|---|---|
| `Z80R` | 29 | Rejestry Z80, patrz niżej. Pełny blok — 37 bajtów; Fuse nie przyjmuje innej długości. |
| `SPCR` | 3 | Porty Spectrum, patrz niżej. Pełny blok — 8 bajtów. |
| `RAMP` | 3 | Strona pamięci, patrz niżej. |
| `CRTR` | — | Twórca, patrz niżej. |

**Blok `Z80R`**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | AF | Młodszy bajt — F. |
| +2 | 2 | BC |  |
| +4 | 2 | DE |  |
| +6 | 2 | HL |  |
| +8 | 2 | AF' |  |
| +10 | 2 | BC' |  |
| +12 | 2 | DE' |  |
| +14 | 2 | HL' |  |
| +16 | 2 | IX |  |
| +18 | 2 | IY |  |
| +20 | 2 | SP |  |
| +22 | 2 | PC |  |
| +24 | 1 | I |  |
| +25 | 1 | R |  |
| +26 | 1 | IFF1 |  |
| +27 | 1 | IFF2 |  |
| +28 | 1 | IM |  |
| +29 | 4 | takty | Od początku ramki. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | flagi |  |
| +35 | 2 | MEMPTR |  |

**Blok `SPCR`**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | ramka | Bity 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` w +2A, +3, +3e i Scorpion, `EFF7` w Pentagon 1024 (tak czytają Fuse i Xpeccy+). |
| +3 | 1 | `FE` | Ostatni zapis do portu `FE` (od wersji 1.1). |
| +4 | 4 | rezerwa |  |

**Blok `RAMP`**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | flagi | Bit 0 — skompresowane zlib. |
| +2 | 1 | numer strony | Fuse przyjmuje do 63. |
| +3 | … | dane | 16 384 bajty lub strumień zlib. |

**Blok `CRTR`**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 32 | nazwa |  |
| +32 | 2 | wersja major |  |
| +34 | 2 | wersja minor |  |
| +36 | … | dane | Dane twórcy. |

**Stare pliki libspectrum.** libspectrum do wersji 0.5.0 włącznie zapisywał w `Z80R` A przed F (w AF i AF'). Takie pliki rozpoznaje się po podpisie `libspectrum: x.y.z` w danych `CRTR` (wersja `0.y.z` z `y < 5` lub `0.5.0`; czwarta liczba, jak w Fuse, nie jest uwzględniana); A i F są w nich zamienione miejscami.

Strona zlib: nagłówek (metoda 8, suma kontrolna nagłówka dzieli się przez 31), deflate, suma kontrolna Adler-32.

**Kody maszyn**

| Kod | Maszyna | Kod | Maszyna |
|---|---|---|---|
| 0 | 16K | 9 | TC2068 |
| 1 | 48K | 10 | Scorpion 256K |
| 2 | 128K | 11 | SE |
| 3 | +2 | 12 | TS2068 |
| 4 | +2A | 13 | Pentagon 512K |
| 5 | +3 | 14 | Pentagon 1024K |
| 6 | +3e | 15 | 48K NTSC |
| 7 | Pentagon 128K | 16 | 128Ke |
| 8 | TC2048 | | |

Układ 128K (strony 0–7) mają wszystkie maszyny poza 0, 1, 8, 9, 12, 15. Bajt 2 bloku `SPCR` — `1FFD` dla kodów 4, 5, 6 i 10 (Scorpion) oraz `EFF7` dla kodu 14 (Pentagon 1024). Kody maszyn są zgodne z libspectrum.

---

# Nośniki

## SD image

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum Next, ZX Spectrum z divMMC, ZX-Uno |
| Maszyny i DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emulatory | Emulatory z obsługą DivMMC i Next |

Zrzut karty sektor po sektorze (`.img`, `.mmc`, `.sd`; także `.hdf` z woluminem FAT) z partycją FAT12, FAT16 lub FAT32. Sektory po 512 bajtów.

**Gdzie leży wolumin**

| Przypadek | Reguła |
|---|---|
| Plik to [HDF](#hdf) (`RS-IDE`) | Baza przesunięć — „przesunięcie danych” nagłówka. HDF z flagą „połówkowe sektory” (8 bitów) nie ma woluminu FAT |
| Sektor 0 (od bazy), `+0x1FE…+0x1FF` = `55 AA` | Tablica partycji MBR: 4 wpisy po 16 bajtów, począwszy od `+0x1BE`. Używana jest pierwsza partycja z typem spośród `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, warianty LBA), w której `LBA ≠ 0`, liczba sektorów ≠ 0, początek leży wewnątrz pliku i poprawny jest sektor startowy FAT |
| W przeciwnym razie | Wolumin zaczyna się od sektora 0 („superfloppy”) |

**Wpis partycji MBR (16 bajtów)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 1 | flaga startowa | |
| +1 | 3 | CHS początku | Zwykle `01 01 00`. |
| +4 | 1 | typ | Patrz wyżej. |
| +5 | 3 | CHS końca | Zwykle `FE FF FF`. |
| +8 | 4 | LBA początku | Sektorów po 512 bajtów. |
| +12 | 4 | liczba sektorów | |

**Sektor startowy FAT**

| Przesunięcie | Rozmiar | Pole | Dopuszczalne wartości |
|---|---|---|---|
| +0x0B | 2 | bajtów na sektor | potęga dwójki, 512…4096 |
| +0x0D | 1 | sektorów na klaster | potęga dwójki, 1…128 |
| +0x0E | 2 | zarezerwowanych sektorów | nie 0 |
| +0x10 | 1 | liczba FAT | 1…4 |
| +0x11 | 2 | wpisów korzenia | FAT12/16 — nie 0; FAT32 — 0 |
| +0x13 | 2 | sektorów łącznie (16 bitów) | dokładnie jedno z dwóch pól (16 bitów lub 32 bity) nie jest 0 |
| +0x16 | 2 | sektorów na FAT (FAT12/16) | 0 — to FAT32 |
| +0x20 | 4 | sektorów łącznie (32 bity) | |
| +0x24 | 4 | sektorów na FAT (FAT32) | nie 0; `sektorów × bajtów × 8` nie więcej niż `2^32` |
| +0x2A | 2 | wersja (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, kopia zapasowa sektora startowego (FAT32) | mniej niż liczba zarezerwowanych |
| +0x1FE | 2 | `55 AA` | obowiązkowe |

Początek danych: `zarezerwowane + FAT × sektorów na FAT + korzeń (32 × wpisów / bajtów na sektor)`. Typ FAT jest określany według liczby klastrów. Krótkie nazwy 8.3 są przechowywane w CP866 (patrz [TRD](#nazwy-i-kodowanie-cp866)).

**Typowy podział karty dla Next**

| Co | Wartość |
|---|---|
| MBR | Jeden wpis partycji: początek LBA 63, do końca karty. Typ `0x0C` (FAT32 LBA) od 512 MB, `0x0E` (FAT16 LBA) mniej. CHS początku `01 01 00`, końca `FE FF FF`. Podpis `55 AA`. |
| Partycja | FAT32 od 512 MB, w przeciwnym razie FAT16, etykieta `ZXNEXT`. |
| Pola „geometria” sektora startowego | `+0x18` = 63 sektory na ścieżkę, `+0x1A` = 255 głowic, `+0x1C` (4 bajty) = 63 sektory ukryte (przesunięcie partycji); w FAT32 to samo w zapasowym sektorze startowym (sektor 6 partycji). |

## HDF

| Zastosowanie | |
|---|---|
| Komputery | ZX Spectrum z divIDE, ZXATASP; +3e z IDE |
| Maszyny i DOS | Dyski IDE: divIDE, ZXATASP, +3e (IDEDOS); wolumin FAT (esxDOS, DivIDE, DivMMC) |
| Emulatory i narzędzia | RAMsoft HDF dla IDE w emulatorach (Fuse, ZEsarUX, EightyOne), hdfmonkey |

Obraz dysku twardego IDE rodziny RS-IDE (Ramsoft RealSpectrum; zapisują go Fuse, ZEsarUX, EightyOne, hdfmonkey): nagłówek i sektory dysku IDE jeden po drugim.

**Nagłówek (`0x80` bajtów; liczby little-endian)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 7 | sygnatura | `RS-IDE` i `0x1A`. |
| +0x07 | 1 | rewizja | BCD: `0x10` (1.0) lub `0x11` (1.1). |
| +0x08 | 1 | flagi | Bit 0: zachowany jest tylko młodszy bajt każdego 16-bitowego słowa („połówkowe” sektory, interfejsy 8-bitowe). |
| +0x09 | 2 | przesunięcie danych | Zwykle `0x80`; od `0x80` do rozmiaru pliku. |
| +0x0B | 11 | zarezerwowane | |
| +0x16 | 106 (`0x6A`) | początek odpowiedzi ATA `IDENTIFY DEVICE` | Słowa 0…52. |

**Słowa IDENTIFY**

| Słowa | Co |
|---|---|
| 1 | Cylindry |
| 3 | Głowice |
| 6 | Sektorów na ścieżce |
| 10–19 | Numer seryjny |
| 27–46 | Model (ciągi ATA: w słowie znaki są zamienione miejscami, uzupełnione spacjami) |

**Zawartość.** Dane dysku od `przesunięcia danych`: wolumin FAT (esxDOS, DivIDE, DivMMC; MBR z partycją FAT albo FAT bez MBR, patrz [SD image](#sd-image)) lub dysk +3e IDEDOS.

**Typowy nagłówek nowego obrazu**

| Pole | Wartość |
|---|---|
| rewizja | `0x11` |
| flagi | 0 |
| przesunięcie danych | `0x80` |
| IDENTIFY słowo 0 | `0x0040` |
| słowo 1 (cylindry) | `sektorów / (16 × 63)`, od 1 do 16 383 |
| słowo 3 (głowice) | 16 |
| słowo 6 (sektorów na ścieżce) | 63 |
| słowo 47 | 1 |
| słowo 49 | `0x0200` |

### +3e IDEDOS

Tablica partycji +3e (ResiDOS, `idedos.h`, idedosfs).

**Gdzie jest tablica**

| Parametr | Wartość |
|---|---|
| Wyszukiwanie | Wśród pierwszych 64 sektorów dysku wpis, którego nazwa to `PLUSIDEDOS` (16 znaków, uzupełnione spacjami), a typ 1 |
| Początek systemu | Cylinder 0, głowica 0, sektor 1 albo głowica 1 (w zerowym sektorze MBR, „extended IDEDOS”) |
| Rozmiar sektora | 512 bajtów |
| Rozmiar sektora 256 | W dyskach „połówkowych” (flaga nagłówka) i w dyskach, w których po każdym bajcie stoi zerowy („interleaved”, interfejs 8-bitowy bez flagi) |

**Wpis tablicy (64 bajty)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x00 | 16 | nazwa | |
| +0x10 | 1 | typ | 0 — wpis wolny. |
| +0x11 | 2 | cylinder początkowy | |
| +0x13 | 1 | głowica początkowa | |
| +0x14 | 2 | cylinder końcowy | |
| +0x16 | 1 | głowica końcowa | |
| +0x17 | 4 | największy sektor logiczny | W partycji systemowej — rozmiar tablicy w sektorach minus 1. |
| +0x20 | 32 | dane według typu | Patrz niżej. |

**Dane partycji systemowej (od `+0x20` wpisu)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0x20 | 2 | cylindrów | |
| +0x22 | 1 | głowic | Nie 0 |
| +0x23 | 1 | sektorów na ścieżce | Nie 0 |
| +0x24 | 2 | sektorów na cylinder | |
| +0x26 | 2 | największy numer partycji | |

Liczba wpisów: `min(największy numer + 1, rozmiar tabeli / 64, 4096)`. Partycja zaczyna się od sektora `(cylinder × głowic + głowica) × sektorów na ścieżce`; długość — do końcowej (cylinder, głowica) włącznie.

**Typy partycji**

| Typ | Nazwa | Typ | Nazwa |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | inny | Other |

Typy `0xFE` i wyższe są zarezerwowane.

**Blok parametrów +3DOS (XDPB, od `+0x20` wpisu)**

| Przesunięcie | Rozmiar | Pole | Opis |
|---|---|---|---|
| +0 | 2 | SPT | Rekordów po 128 bajtów na ścieżkę. |
| +2 | 1 | BSH | Przesunięcie bloku: rozmiar bloku `128 << BSH`; dopuszczalne 3…7. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Maska extentu. |
| +5 | 2 | DSM | Największy numer bloku; bloków `DSM + 1`. |
| +7 | 2 | DRM | Największy numer wpisu katalogu. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Bloków katalogu = liczba wiodących jedynek słowa `AL0·256 + AL1`; nie 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Zarezerwowanych ścieżek. |
| dalej | | PSH, PHM | |

**Warunki bloku parametrów**

| Warunek | Wartość |
|---|---|
| `SPT` | Nie 0 |
| `DRM + 1` | Nie więcej niż `bloków katalogu × rozmiar bloku / 32` |
| `DSM` | Nie mniej niż bloków katalogu |
| Zarezerwowane ścieżki i bloki | `OFF × SPT × 128 + bloków × rozmiar bloku` mieszczą się w partycji i w dysku |

**Katalog.** Wpisy po 32 bajty — jak w CP/M (patrz [DSK](#dsk)): użytkownik (więcej niż 15 — nie plik), nazwa, rozszerzenie, extent, S1, S2, RC, bloki (bajty, a przy 256 blokach i więcej — słowa, po 8). Pliki mają nagłówki PLUS3DOS i AMSDOS, jak na [DSK](#dsk).

---

# Indeks sum kontrolnych i kodowań

| Temat | Gdzie opisano |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, blok ROM | [TAP](#tap) |
| UDI: CRC-32, trzy warianty | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| BS-DOS FAT | [MBD, MBH](#mbd-mbh) |
| Nagłówki +3DOS i AMSDOS | [DSK](#dsk) |
| Plik IS-DOS | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| MDOS FAT (brak sumy kontrolnej) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 i ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| Kodowanie CP866 | [TRD](#nazwy-i-kodowanie-cp866) |
