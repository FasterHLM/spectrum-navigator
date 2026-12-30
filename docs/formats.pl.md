# Formaty obsługiwane przez Spectrum Navigator

Dla każdego formatu: czym jest, jak zbudowany jest obraz i co potrafi z nim SN.

- **Odczyt**: obraz otwiera się jak folder (Enter), pliki można przeglądać (F3) i kopiować na zewnątrz (F5).
- **Zapis**: do obrazu można kopiować pliki, usuwać je, zmieniać ich nazwy i parametry (F4) oraz etykietę (Alt+L).
- **Tworzenie**: pusty obraz tworzy się przez F2.

Typ obrazu jest rozpoznawany po zawartości, rozszerzenie jedynie podpowiada.

Budowa każdego formatu bajt po bajcie (nagłówki, katalogi, sumy kontrolne) — w [formats-spec.pl.md](formats-spec.pl.md).

## Tabela zbiorcza

| Format | System | Odczyt | Zapis | Tworzenie |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, pojedynczy plik | ✅ | — | — |
| [FDI](#fdi) | TR-DOS, IS-DOS | ✅ | ✅ TR-DOS | — |
| [FDD](#fdd) | TR-DOS (Scorpion) | ✅ | ✅ | — |
| [UDI](#udi) | TR-DOS, IS-DOS | ✅ | — | — |
| [TD0](#td0) | TR-DOS, IS-DOS | ✅ | — | — |
| [TAP](#tap) | taśma | ✅ | ✅ | ✅ |
| [TZX](#tzx) | taśma | ✅ | ✅ | ✅ |
| [PZX](#pzx) | taśma (Perfect ZX Tape) | ✅ | ✅ | ✅ |
| [CSW](#csw) | taśma (Compressed Square Wave) | ✅ | — | — |
| [WAV](#wav) | taśma (nagranie dźwięku) | ✅ | — | — |
| [MDR](#mdr) | ZX Microdrive | ✅ | ✅ | ✅ |
| [DSK](#dsk) | +3DOS, CPC | ✅ | ✅ | ✅ |
| [D80, D40](#d80-d40) | Didaktik MDOS | ✅ | ✅ | ✅ |
| [MBD, MBH](#mbd-mbh) | MB-02 BS-DOS | ✅ | ✅ | ✅ |
| [MGT](#mgt) | +D / DISCiPLE | ✅ | ✅ | ✅ |
| [SAD, DSK, MGT (SAM)](#sam-coupé) | SAM Coupé | ✅ | ✅ | ✅ |
| [IMG (QL)](#dyskietki-ql) | Sinclair QL | ✅ | ✅ | ✅ |
| [MDV](#mdv) | QL Microdrive | ✅ | ✅ | ✅ |
| [WIN](#qxlwin) | QL, dysk twardy | ✅ | ✅ | ✅ |
| [IS-DOS](#is-dos) | IS-DOS | ✅ | — | — |
| [OPD](#opd) | Opus Discovery | ✅ | ✅ | ✅ |
| [KDI](#kdi) | Kempston Disk Interface | ✅ | ✅ | ✅ |
| [NEX](#nex) | ZX Spectrum Next | ✅ | — | — |
| [SPG](#spg) | TS-Config | ✅ | — | — |
| [Z80, SLT, SNA, SNX, SP, SZX](#zrzuty-pamięci) | zrzuty pamięci | ✅ | — | — |
| [P, Z81, O](#zx81-i-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#kartridże) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#obrazy-kart-sd) | karta SD, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | dysk twardy IDE: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archiwum | ✅ | ✅ obrazy wewnątrz | — |
| [TAR](#tar) | archiwum | ✅ | — | — |
| [7Z](#7z) | archiwum | ✅ | — | — |
| [RAR](#rar) | archiwum | ✅ | — | — |

---

## TR-DOS

Cechy wspólne wszystkich obrazów TR-DOS:
- Kolumny: nazwa (8 znaków), typ, początek, długość, sektory.
- F4 zmienia nazwę, typ i parametry, F9 — nazwę i typ, Alt+L — etykietę (11 znaków, TR-DOS pokazuje 8).
- Na PC pliki są kopiowane jako Hobeta (`name.$c`), po Alt+F5 — jako surowe dane.
- Z PC: Hobeta według własnego nagłówka, pozostałe pliki kawałkami do 255 sektorów.

### TRD

Zrzut dysku Beta Disk bajt po bajcie, bez znaczników pomocniczych.
- Sektory po 256 bajtów, 16 na ścieżce, strony występują naprzemiennie: ścieżka 0 strona 0, ścieżka 0 strona 1 itd. Pełny dysk 80×2 zajmuje 655 360 bajtów, plik może być krótszy.
- Katalog zajmuje ścieżkę 0, sektory 1–8: 128 wpisów po 16 bajtów (nazwa, typ, początek, długość, sektory, pierwszy sektor i ścieżka).
- Sektor systemowy 9: pierwszy wolny sektor, typ dysku, liczba plików, wolne sektory, etykieta.

SN potrafi: odczyt, zapis, tworzenie (80 lub 40 ścieżek). Alt+C zeruje nieużywane sektory, Alt+P kompresuje dysk i przycina plik (obie komendy są także w menu Files). F7 przesuwa pliki ciasno do siebie.

### SCL

Archiwum plików TR-DOS bez pustego miejsca.
- Sygnatura `SINCLAIR`, liczba plików, nagłówki po 14 bajtów (jak wpis katalogu TRD bez sektora i ścieżki).
- Następnie dane plików w całych sektorach i 4 bajty sumy wszystkich poprzednich bajtów.

SN potrafi: odczyt, zapis, tworzenie pustego archiwum. Uszkodzony SCL otwiera się tylko do odczytu.

### Hobeta

Pojedynczy plik TR-DOS z 17-bajtowym nagłówkiem: nazwa, typ, początek, długość, długość w sektorach i suma kontrolna. Typ pliku trafia do rozszerzenia (`.$c`, `.$b`).

SN kopiuje Hobeta do obrazów i z nich, Alt+R na pliku PC zamienia Hobeta na plik surowy i z powrotem.

### FDI

Obraz z emulatora UKV Spectrum Debugger.
- Nagłówek `FDI`, liczba cylindrów i stron, przesunięcia tekstu i danych.
- Dla każdej ścieżki — lista sektorów: C, H, R, N, flagi CRC i przesunięcie danych. Dlatego FDI przechowuje niestandardowe numery i rozmiary sektorów.

SN potrafi: odczyt i zapis dysku TR-DOS. Jeśli w sektorze 9 jest etykieta TR-DOS, ale dane dysku są uszkodzone (dyski startowe z własnym formatem), obraz otwiera się tylko do odczytu. Dysk IS-DOS w FDI otwiera się jako [IS-DOS](#is-dos).

### FDD

Obraz Scorpion/MOA z sygnaturą `SPM DISK`. W nagłówku liczba ścieżek, następnie tabela ścieżek i nagłówki sektorów z adresami ich danych.

SN potrafi: odczyt i zapis.

### UDI

Ultra Disk Image z emulatora Unreal Speccy.
- Sygnatura `UDI!`, rozmiar pliku, liczba cylindrów i stron.
- Ścieżki są przechowywane jako surowy strumień bajtów MFM, tak jak widzi je kontroler WD1793, z mapą bajtów synchronizacji. Na końcu CRC32.

SN znajduje sektory po ich znacznikach adresowych i odczytuje dysk jako TR-DOS lub IS-DOS. Tylko odczyt. Z sektora dowolnego rozmiaru brane jest pierwsze 256 bajtów, tak jak robi to TR-DOS. Dyski zabezpieczone, dyski CP/M i PC bez katalogu nie są otwierane. Wariant skompresowany `udi!` nie jest obsługiwany (wśród próbek go nie ma).
Suma kontrolna jest sprawdzana: standardowy CRC32 lub wariant Unreal Speccy (wartość początkowa 0). Niezgodność nie przeszkadza w otwarciu obrazu, ale w podsumowaniu i w Ctrl+L pojawia się „CRC error”. Wiele próbek z sieci przechowuje CRC niezgodny z żadnym wariantem, dlatego ta uwaga nie zawsze oznacza uszkodzenie danych. Dysk IS-DOS w UDI nazywa się „IS-DOS disk (UDI)”.

### TD0

Obraz programu Teledisk (Sydex).
- `TD` — bez kompresji, `td` — z kompresją LZHUF po 12-bajtowym nagłówku.
- Może zawierać komentarz. Dane sektorów są przechowywane tak jak są, jako powtórzenie 2-bajtowego wzorca albo skompresowane RLE.

SN odczytuje oba rodzaje i pokazuje dysk jako TR-DOS lub IS-DOS (dla IS-DOS w podsumowaniu jest „TD0”). Tylko odczyt. Jeśli obraz jest obcięty, odczytywane są ocalałe ścieżki. Sprawdzane są CRC nagłówka, komentarza, ścieżek i sektorów; niezgodność nie przeszkadza w otwarciu obrazu, ale daje „CRC error” w podsumowaniu i w Ctrl+L. Dysk „More Mandy” (sektor startowy `18 05`, sektory po 512 bajtów) to nie IS-DOS, lecz własny format, nie jest otwierany.

---

## Taśmy

### TAP

Łańcuch bloków: 2 bajty długości, flaga (`#00` nagłówek, `#FF` dane), dane i suma kontrolna XOR. Nagłówek ROM ma 17 bajtów: typ, nazwa (10), długość, parametry 1 i 2.

SN pokazuje bloki wraz z ich nagłówkami: nazwa, typ, początek, długość. Odczyt, zapis, tworzenie pustej taśmy.

### TZX

Dokładna kopia kasety: sygnatura `ZXTape!` + `#1A`, wersja, następnie bloki z jednobajtowym identyfikatorem.
- Bloki standardowe (`#10`) działają jak w TAP.
- Plik w blokach turbo (`#11`: nagłówek ROM i dane o podanej w nim długości) jest pokazywany jak zwykły plik, jego dane jako wiersz `Turbo data`: F3, F5 i zmiana nazwy działają jak w TAP.
- Pozostałe (turbo, pauza, tekst itd.) są kopiowane tylko do innego TZX, na PC — jako TZX z jednego bloku.
- Bloki sterujące (grupa, skok, pętla, wywołanie, wybór) nie są kopiowane.

Odczyt, zapis, tworzenie pustej taśmy.

### PZX

Taśma Perfect ZX Tape (Patrik Rak, wersja 1.0): bloki składające się z czteroliterowego tagu, 32-bitowej długości i danych. `PZXT` — nagłówek z tytułem i informacjami, `PULS` — impulsy, `DATA` — bity w postaci sekwencji impulsów, `PAUS` — pauza, `BRWS` — punkt przewijania, `STOP` — zatrzymanie taśmy.
- Plik z prędkością ROM (pilot `PULS`, `DATA` z impulsami ROM 855 i 1710, `PAUS`) jest pokazywany jednym wierszem, jak blok TAP: nagłówek z nazwą, typem, początkiem i długością, następnie dane. F3, F5, F6 (zmiana nazwy w nagłówku), F8 działają jak w TAP.
- Każdy inny blok (`PULS`, `DATA` z innymi impulsami, `PAUS`, `BRWS`, `STOP`, nieznany) — osobny wiersz. Jest kopiowany tylko do innej taśmy PZX, na PC — jako PZX z jednego bloku. Pierwszego wiersza (`PZXT`) nie wolno usuwać.
- Plik PZX z PC jest kopiowany do PZX blok po bloku; pliki TAP i innych obrazów — jako pliki: nagłówek i dane z pilotem 8063 i 3223 impulsów, ogonem 945 taktów i pauzą jednosekundową.

Odczyt, zapis, tworzenie pustej taśmy (F2).

### CSW

Taśma zapisana jako długości impulsów (Compressed Square Wave, Ramsoft, wersje 1 i 2; kompresja RLE i Z-RLE).
- SN znajduje w impulsach bloki zapisane przez ROM i pokazuje je jako wiersze, tak jak w TZX: nagłówek z nazwą, typem, początkiem i długością, potem dane. Prędkość magnetofonu może różnić się od zwykłej. F3 i F5 działają jak w TAP.
- Blok loadera turbo z pilotem ROM i poprawną sumą kontrolną staje się blokiem turbo TZX (`#11`). Reszta sygnału (inne loadery, zabezpieczenia, miejsca uszkodzone) to wiersz `CSW`. Kopiuje się tylko do TZX, jako blok `#18` z tymi samymi impulsami, na PC jako TZX z jednym blokiem.
- Cisza między blokami nie jest pokazywana jako wiersz: staje się pauzą poprzedniego bloku.
- Plik CSW z PC kopiuje się do TZX blok po bloku, do innych obrazów jako pliki.

Tylko odczyt.

### WAV

Nagranie dźwięku taśmy: PCM 8, 16, 24 i 32 bity lub float 32 bity, od 8000 Hz, do 128 MB.
- SN zamienia dźwięk na impulsy i szuka w nich bloków jak w CSW: wiersze, F3, F5 i kopiowanie są takie same. Przydźwięk, przesunięte zero, ciche nagranie i niedokładna prędkość nie przeszkadzają; silne zniekształcenia i zaniki dają blok z błędną sumą kontrolną.
- Z nagrania stereo brany jest kanał, który lepiej się czyta.
- WAV bez ani jednego bloku taśmy pozostaje zwykłym plikiem. Taśmy ZX81 i innych komputerów nie są rozpoznawane.

Tylko odczyt.

---

## MDR

Kartridż ZX Microdrive (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 sektory po 543 bajty i bajt ochrony przed zapisem, łącznie 137 923 bajty. Krótsze pliki i pliki bez tego bajtu także są otwierane.
- Sektor: nagłówek z numerem i nazwą kartridża, deskryptor rekordu, 512 bajtów danych, sumy kontrolne.

SN pokazuje pliki jak na taśmie: nazwa (10), typ P N C B, `#` — plik PRINT (OPEN #), `?` — uszkodzony plik. Nazwa kartridża to etykieta.
- Zapis: kopiowanie, F4, F9, usuwanie (jak ERASE), Alt+L. Sumy kontrolne są przeliczane.
- F2 tworzy pusty kartridż tak, jak robi to FORMAT.
- Tylko odczyt, jeśli jest uszkodzony plik, włączona jest ochrona przed zapisem lub kartridż nigdy nie był formatowany.

---

## DSK

Obraz dysku ZX Spectrum +3 (i Amstrad CPC): CPCEMU (`MV - CPCEMU`) lub Extended (`EXTENDED CPC DSK`).
- Blok informacyjny dysku, następnie przed każdą ścieżką `Track-Info` z listą sektorów: C, H, R, N, ST1, ST2, w Extended — rzeczywista długość.
- Standardowy dysk +3: 40 ścieżek × 9 sektorów × 512 bajtów, system plików +3DOS (jak CP/M). Pliki mają 128-bajtowy nagłówek `PLUS3DOS`.

SN pokazuje `NAZWA.ROZ`, typ, początek, długość, użytkownika. F4 poprawia nagłówek +3DOS. Na PC — Hobeta (do 65 280 bajtów) lub, po Alt+F5, plik z nagłówkiem PLUS3DOS. Pliki CPC z nagłówkiem AMSDOS są pokazywane z typem A.
- Tylko odczyt: dysk z niestandardowym układem ścieżek, katalog z pułapkami zabezpieczenia przed kopiowaniem, uszkodzony zapis parametrów dysku.
- F2 tworzy pusty dysk +3 (173 KB).

---

## D80, D40

Dyski Didaktik 80/40 z systemem MDOS.
- Surowy zrzut: sektory po 512 bajtów, 9 na ścieżce, 2 strony, strony występują naprzemiennie. D40 — 360 KB, D80 — 720 KB.
- Sektor startowy: format, etykieta, `SDOS`. Następnie 12-bitowa FAT (jeden wpis na sektor logiczny), katalog na 128 wpisów, dane od sektora 14.

SN pokazuje nazwę (10), typ, początek, długość, wiersz autostartu. F4 zmienia typ i parametry, F9 — nazwę i typ. Odczyt, zapis, tworzenie (etykieta — nazwa obrazu). Dysk obcięty krócej niż jego układ otwiera się tylko do odczytu.

---

## MBD, MBH

System BS-DOS kontrolera MB-02 (i MB-03).
- Sektory po 1024 bajty, numerowane od 0 w kolejności obrazu.
- `.mbd` — dyskietka. `.mbh` — dysk twardy: rząd slotów po 2 MB, każdy to dysk `.mbd`, dopełniony bajtem `#FF`.

SN pokazuje foldery wewnątrz obrazu (Enter, `<<` w górę), na dysku twardym najpierw jego dyski.
- Zapis: F4 typ i parametry, F9 (nazwa folderu do 26 znaków), F7 nowy folder, F8 usuwa folder wraz z całą zawartością.
- Foldery są kopiowane w obie strony (PC, SD, inny MBD).
- `.mbh` większy niż 32 MB jest odczytywany i zapisywany na miejscu, po jednym dysku 2 MB.
- F2 tworzy pustą dyskietkę MBD (1,8 MB) lub dysk twardy MBH złożony z 1, 2, 4, 8, 10 lub 16 takich dysków (domyślnie 10, czyli 20 MB, jak `formatted_hdd.mbh` z Unreal Speccy). Wszystkie dyski mają etykietę równą nazwie pliku, każdy ma własny identyfikator.

---

## MGT

Dyski +D i DISCiPLE (G+DOS).
- 819 200 bajtów: 80 ścieżek × 2 strony × 10 sektorów × 512 bajtów, strony występują naprzemiennie.
- Katalog na ścieżkach 0–3 strony 0: 80 wpisów po 256 bajtów.
- Każdy sektor pliku przechowuje 510 bajtów danych i odnośnik do następnego sektora. Tablicy alokacji nie ma: zajętość jest brana z 195-bajtowych map sektorów we wpisach katalogu.

SN pokazuje nazwę (10), typ (P N C B S, Z — zrzut, `*` — pozostałe), początek, długość, wiersz. F4, F9, kopiowanie jak na taśmie. SCREEN$ staje się Code. Zrzuty i pozostałe typy są kopiowane bez zmian tylko na PC i do innych MGT. Tworzenie: pusty dysk 800 KB bez etykiety.

---

## SAM Coupé

Dyski SAM Coupé (SAMDOS, MasterDOS): układ jak w MGT.
- `.mgt` i `.dsk` po 800 KB — surowy zrzut.
- `.sad` — obraz SimCoupé: sygnatura `Aley's disk backup`, geometria, następnie sektory.
- Extended DSK. Wszystkie warianty mogą być skompresowane gzip.

Pliki SAM (SAM BAS, SAM CODE, SAM SCR$ itd.) są kopiowane na PC bez 9-bajtowego nagłówka (`name.samcode`), do dysków MGT — bez zmian, do pozostałych obrazów nie są kopiowane. Obraz jest zapisywany w swoim formacie, gzip jest przy tym zdejmowany. Extended DSK z dziwnymi lub brakującymi ścieżkami otwiera się tylko do odczytu. Tworzenie: SAD i prosty DSK po 800 KB.

---

## Sinclair QL

### Dyskietki QL

Plik `.img` z sygnaturą `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) lub `QL5B` (HD, 1440 KB).
- Sektor 0: etykieta, liczba wolnych i wszystkich sektorów, geometria i tablica rozmieszczenia sektorów logicznych na ścieżkach (jak w qltools).

SN pokazuje nazwę (36), typ (DAT, EXE, REL, DIR), długość, obszar danych.
- F4 typ i obszar danych, F9, Alt+L.
- Na PC pliki EXE i REL są zapisywane z nagłówkiem Q-emuLator. Z PC typ jest odtwarzany z tego nagłówka lub z ogona XTcc.
- Pliki Spectrum są kładzione na dysk QL jako dane (`game.$c` → `game_c`).
- Dysk z katalogiem drugiego poziomu otwiera się tylko do odczytu.
- Tworzenie: dyskietka 720 KB.

### MDV

Kartridż QL Microdrive w formacie QLay (także MAME, sQLux, Q-emuLator): 255 rekordów po 686 bajtów, po jednym na sektor. W rekordzie nagłówek sektora z nazwą kartridża, nagłówek bloku, 512 bajtów danych i sumy kontrolne.

Działa jak dyskietka QL. Sumy kontrolne są zachowywane. Tworzenie: pusty kartridż.

### QXL.WIN

Dysk twardy QL z systemem plików QLWA (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Grupy sektorów po 512 bajtów.
- Sektor 0: `QLWA`, nazwa woluminu (20), geometria, liczba grup, wolne grupy, katalog główny. Dalej tablica powiązań grup.

SN pokazuje foldery (katalogi drugiego poziomu) i zapisuje tak samo jak SMSQ/E: kopiowanie z folderami, F7, F9 (zmienia nazwę folderu wraz z zawartością), F8, F4, Alt+L.
- Dysk do 32 MB jest trzymany w pamięci, większy jest odczytywany i zapisywany na miejscu.
- Uszkodzony dysk (grupa w dwóch łańcuchach, uszkodzony łańcuch wolnych, zbyt głęboko zagnieżdżone foldery) otwiera się tylko do odczytu.
- Tworzenie: rozmiar 1–64 MB (w obrazie SD do 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum i ATM).
- W FDI: sektory po 1024 bajty, 5 na ścieżce, sektor startowy zaczyna się od `18 5E`.
- W IMG: bloki jeden po drugim (sv_image.com, partycja dysku twardego).
- Także w UDI i TD0.
- System plików: mapa wolnych bloków, katalogi z folderami, wpisy mają datę, atrybuty i sumę kontrolną.

SN pokazuje foldery, usunięte pliki (jako usunięte), wolne miejsce według mapy. Kolumny: `Nazwa.Roz`, T (C — kod z adresem ładowania), początek, długość, data. Ctrl+L na pliku: data, atrybuty, sprawdzenie sumy kontrolnej. Tylko odczyt.
- Na PC i do SD pliki i foldery są kopiowane jako surowe bajty z nazwami cp866.
- Do innych obrazów Spectrum trafia tylko kod z adresem ładowania (jako CODE).

---

## OPD

Dyski Opus Discovery (Opus Supplies, 1984), także `.opu`.
- Surowe sektory po 256 bajtów, 18 na ścieżce, bez nagłówka. Warianty: 40 × 1 (184 320 bajtów), 80 × 1 (368 640), 80 × 2 (737 280).
- Sektor 0 — startowy: `18 05`, liczba ścieżek, sektorów, flagi (bit 4 — dwie strony).
- Sektory logiczne idą po startowym przez wszystkie ścieżki strony 0, następnie strony 1. W pliku obrazu strony każdej ścieżki leżą obok siebie.
- Katalog od sektora logicznego 0: wpisy po 16 bajtów (bajtów w ostatnim sektorze − 1, pierwszy i ostatni sektor, nazwa 10). Wpis 0 — sam dysk i jego etykieta.
- Plik zajmuje ciągły obszar, mapy bitowej nie ma. Pliki z BASIC-a zaczynają się od 7-bajtowego nagłówka (typ, długość, parametry 1 i 2).

- Katalog jest przechowywany gęsto i w kolejności sektorów: dysk, pliki, znacznik końca (ostatni sektor `#FFFF`, w polu pierwszego sektora — liczba sektorów dysku). Wolne miejsce to przerwy między plikami.

SN pokazuje nazwę, typ (P N C B, D — dane bez nagłówka), początek, długość, wiersz autostartu. Ctrl+L — sektory pliku. Kopiowanie na zewnątrz — jak pliki taśmowe, dane bez nagłówka — jako surowe bajty (`name.$d!`).
- Zapis, jak w ROM Opusa: nowy plik trafia na początek największej wolnej przerwy; jeśli się nie mieści — „disk full”. Usuwanie (F8) usuwa wpis i zagęszcza katalog. F6 zmienia nazwę, F4 zmienia typ i parametry, Alt+L — etykietę, F7 przesuwa pliki ciasno do siebie. Nazwy na dysku nie powtarzają się.
- Dysk, który po plikach w katalogu ma śmieci, otwiera się tylko do odczytu.
- Jeśli pierwszy sektor katalogu (wpis dysku i do 15 plików) został zamazany kopią sektora startowego (Scene+ 056), dysk otwiera się tylko do odczytu: katalog jest czytany od drugiego sektora, etykieta jest brana ze znacznika końca, o utracie informuje podsumowanie.
- Pliki bez nagłówka (tekst Tasworda, PRINT#, ustawienia, listingi BASIC-a) mają typ D — to nie błąd: innego wariantu nagłówka w próbkach nie ma.
- Tworzenie: 40 × 1, 80 × 1 lub 80 × 2 ścieżek, etykieta — nazwa pliku. Sektor startowy pochodzi z prawdziwych dysków.

---

## KDI

Dyski Kempston Disk Interface (czyli Sandy DISCO / FDD; DOS nazywa się KDOS; dyski Watford SP-DOS są zbudowane tak samo). Opisu formatu nie udało się znaleźć: reguły odtworzono na podstawie czterech próbek (dyski z grami KDOS, instrukcja Sandy DISCO, dysk SP-DOS) i na wszystkich się zgadzają.
- Kontener — Extended DSK (twórcy SAMdisk, HxCFloppyEmu): 80 ścieżek, 2 strony, 10 sektorów po 512 bajtów, numery sektorów R = 0…9 (od zera), C — ścieżka, H — strona. Po 80 ścieżkach mogą leżeć dodatkowe (w jednej próbce 83).
- Blok — 1024 bajty, dwa sektory. Bloki są numerowane po stronach ścieżki: ścieżka t, strona s niosą bloki (2t + s) × 5 … +4, blok 5i + k — sektory 2k i 2k + 1 tej strony ścieżki. Łącznie 800 bloków.
- Katalog — ścieżka 20, strona 0 (bloki 200…204). Sektor 0 — wpis dysku: etykieta od bajtu 3, geometria od 0x1B (`A5 32 50 09 01 …`) i mapa bitowa bloków od 0x60 (100 bajtów, bit 0 pierwszego bajtu — blok 0, jedynka — zajęty; bity za 800. blokiem są ustawione). Mapa na wszystkich próbkach zgadza się z blokami plików plus blokami katalogu (na dysku SP-DOS jeszcze bloki 0…9 — obszar systemowy).
- Sektory 1…9 — wpisy po 32 bajty (16 w sektorze, 144 łącznie). Format wypełnia katalog bajtem `A5`; niezajęty wpis to w całości `A5`. Wpis pliku: `00 00`, typ (0 program, 1 tablica liczbowa, 2 tablica znakowa, 3 kod), nazwa 10 bajtów, długość (słowo), parametr 1 (wiersz autostartu programu lub adres kodu), parametr 2 (długość programu bez zmiennych), 3 zera, liczba bloków (bajt), pierwszy blok (słowo).
- Plik — kolejne bloki jeden po drugim (wszystkie 131 plików próbek; wpisu na listę bloków nie ma), bez nagłówka; dane — pierwsze `długość` bajtów, reszta ostatniego bloku jest zerowa. Nowy plik KDOS zajmuje **pierwszy pasujący** wolny odcinek mapy: na K48 i SA_IN pliki idą w kolejności katalogu i bloków, na K128 jednoblokowe programy ładujące leżą w przerwie przed katalogiem (bloki 189, 197…199), do której nie zmieścił się duży plik (poszedł za katalog) — to właśnie „pierwszy pasujący”. Pliki SP-DOS leżą nie w kolejności katalogu.
- Wolne bloki i niewykorzystany katalog są wypełnione `A5`; w nagłówku ścieżki EDSK bajt wypełniający `E5`, GAP `0x52` (SAMdisk; u HxCFloppyEmu `0x4E`). Wpis dysku: `00 00 00`, etykieta, `00 00 00 80` od 0x10, zera, `A5 32 50 09 01 00 00 20 03` od 0x1B, `A5` do 0x60, mapa, `FF` do 0x100, od 0x100 — 144 bajty, po jednym na pozycję katalogu: skrót nazwy, 0 — pozycja wolna. Skrót z ROM K-DOS 2.1 (`$14D6`): `C = RLCA(bajt XOR C)` po 10 bajtach nazwy, 0 jest zamieniane na 1; dla `AUTO` to `93`. Opis — w loaderze ZX-M8XXX (`disk-kdos.js`), na wszystkich pozycjach pięciu próbek jest zgodny.
- Nie ustalono: co znaczą pozostałe stałe bajty wpisu dysku i wpisu pliku oraz jak są przechowywane tablice (w próbkach ich nie ma).

SN pokazuje nazwę, typ (P N C B), początek, długość, wiersz autostartu. Ctrl+L — etykieta, wolne bloki, bloki pliku. Kopiowanie na zewnątrz i do innych obrazów — jak pliki taśmowe (program z wierszem autostartu, kod z adresem). F5 na `.kdi` rozkłada jego pliki do innego obrazu. Obraz jest rozpoznawany po zawartości także w `.dsk`; Extended DSK z inną zawartością otwiera się jak dotąd.
- Zapis i tworzenie wykonano według tych reguł, **ale nie sprawdzono ich na prawdziwym KDOS ani w emulatorach** — nie ma tu czym tego sprawdzić. Nowy plik trafia do pierwszego wolnego odcinka mapy, który go pomieści (nie mieści się — „disk full”; plik nie dłuższy niż 65535 bajtów, czyli 64 bloków), wpis — na pierwszą pozycję katalogu z zerowym bajtem w tablicy, tam też zapisywany jest skrót nazwy (wszystkie 144 zajęte — „directory full”); nazwy nie powtarzają się. Usuwanie (F8), jak w K-DOS, zwalnia bloki, wypełnia wpis `A5` i zeruje jego bajt w tablicy; pozostałe wpisy nie są przesuwane. F6 zmienia nazwę (skrót jest przeliczany), F4 zmienia typ i parametry, Alt+L — etykietę, F7 przesuwa pliki ciasno do siebie (w kolejności bloków, katalog się nie zmienia).
- Tworzenie (F2): dysk 80 × 2, Extended DSK z twórcą `SN`; nagłówki ścieżek i wpis dysku są zgodne z pustymi próbkami (etykieta — nazwa pliku, w mapie zajęte bloki 200…204, cała reszta `A5`).

---

## Programy i zrzuty

### NEX

Program ZX Spectrum Next (wersje 1.0–1.3).
- Nagłówek 512 bajtów: `Next`, wersja, RAM, liczba banków, ekrany, SP, PC, tablica banków.
- Następnie paleta, ekrany startowe (Layer 2, ULA, LoRes, HiRes, HiCol), kod Copper i banki po 16 KB.

SN pokazuje nagłówek (F3) i wiersze: nagłówek, ekrany, banki. F5 kopiuje wiersze na PC (`.bin`) lub do obrazów jako CODE. Tylko odczyt.

### SPG

Program TS-Config (`SpectrumProg`).
- Wersja 1.x: nagłówek 1024 bajty (nazwa, wersja, data, PC, SP, strona, częstotliwość procesora, do 256 opisów bloków), następnie bloki skompresowane MegaLZ lub Hrust albo bez kompresji.
- Wersja 0.x (wtyczki Wild Commander): nagłówek 512 bajtów.

SN pokazuje nagłówek i bloki (strona, adres, długość, kompresja) i rozpakowuje je przy przeglądaniu i kopiowaniu. Tylko odczyt.

### Zrzuty pamięci

Zrzuty pamięci i rejestrów:
- **SNA**: 27 bajtów nagłówka i 49 152 bajty, PC leży na stosie. W wariancie 128K dodane są PC, port `7FFD`, flaga TR-DOS i pozostałe banki. **SNX** otwiera się jak SNA.
- **Z80**: wersje 1 (nagłówek 30 bajtów, kompresja RLE `ED ED n b`), 2 i 3 (dodatkowy nagłówek 23, 54 lub 55 bajtów, strony blokami).
- **SZX** (ZX-State, Spectaculator): bloki z tagami, skompresowane zlib.
- **SP** (VGASpec, hiszpański emulator): nagłówek 38 bajtów (`SP`, długość i adres zrzutu, rejestry, ramka, flagi) i 48 KB RAM od `#4000`.
- **SLT** (Super Level Loader): Z80 w wersji 2 lub 3, po ostatniej stronie znacznik `00 00 00 SLT`, tablica wpisów (typ, poziom, długość) i ich dane. Poziomy i ekran startowy są pokazywane wierszami `level N`, `slt screen` (kompresja RLE Z80 jest zdejmowana).

SN pokazuje wiersze: rejestry (tekst, SP z nagłówka), ekran (bank 5 lub 7 według portu `7FFD`), strony RAM. F5: na PC `registers.txt`, `screen.scr`, `page5_4000.bin`, do obrazów — CODE pod adresem strony. Tylko odczyt.

### ZX81 i ZX80

Programy ZX81 `.p` (i `.z81`) oraz ZX80 `.o`: zmienne systemowe, BASIC, w ZX81 jeszcze ekran, następnie zmienne.

SN pokazuje tabelę zmiennych systemowych, listing BASIC-a i tekst ekranu. F5 kopiuje je na PC (`sysvars.bin`, `program.bin` itd.), do obrazów Spectrum — jako CODE od adresu 16393 (ZX81) lub 16384 (ZX80). Tylko odczyt.

W listingu ZX80 kody `#40`–`#7F` i `#C0`–`#D2` (ROM nie ma dla nich znaków ani słów: to kod maszynowy po REM i klawisze sterujące) są pokazane kropką `·`, a nie `?`, ponieważ `?` to prawdziwy znak o kodzie `#0F`.

### Kartridże

- **ROM**: kartridż Interface 2, 16 384 bajty, podłączany zamiast ROM pod adresem 0.
- **DCK**: kartridż Timex TC/TS 2068 (Warajevo). Bloki: 9-bajtowy nagłówek (bank DOCK, EXROM lub HOME i typ każdego 8-KB kawałka), następnie dane kawałków.

SN pokazuje ROM jako jeden wiersz, DCK — po kawałkach z danymi. F3 — informacje i mapa banków, F5 — na PC lub do obrazów jako CODE. Tylko odczyt.

---

## Nośniki i archiwa

### Obrazy kart SD

Zrzut karty sektor po sektorze (`.img`, `.mmc`, `.sd`) z partycją FAT12, FAT16 lub FAT32. Używany z DivMMC (esxDOS) i ZX Spectrum Next.

SN otwiera pierwszą partycję FAT jak folder i zapisuje bezpośrednio do obrazu: F5, F6, F7, F8, F9, pytanie o zastąpienie plików o tych samych nazwach. Przed zapisem obraz trzeba zamknąć w emulatorze. Obraz SD lub zip wewnątrz obrazu SD otwiera się tylko do odczytu z kopii. Tworzenie: karta od 512 MB do 32 GB.

### HDF

Obraz dysku twardego IDE (RS-IDE; zapisują go Fuse, ZEsarUX, EightyOne, hdfmonkey). Nagłówek 128 bajtów: `RS-IDE` i `#1A`, wersja (1.0 lub 1.1), flagi, przesunięcie danych (zwykle `#80`), początek odpowiedzi ATA IDENTIFY (geometria, model). Dalej sektory dysku jeden po drugim.
- **FAT** (esxDOS, DivIDE, DivMMC): MBR z partycją FAT lub FAT bez MBR. Obraz otwiera się jak [obraz karty SD](#obrazy-kart-sd): odczyt, zapis, F7, F8, F9. Tworzenie (F2): od 32 MB do 2 GB, MBR i jedna partycja FAT16 (od 512 MB FAT32).
- **+3e IDEDOS** (tablica partycji `PLUSIDEDOS` na początku dysku lub po MBR): partycje są pokazywane jako foldery, partycja +3DOS (typ 3) otwiera się i pokazuje pliki tak samo jak [DSK](#dsk): nazwa, typ, początek, długość, użytkownik. F3 i F5 (na PC i do innych obrazów) działają. Tylko odczyt: do dysku IDEDOS SN nie zapisuje. Partycje innych typów (swap, FAT16, TR-DOS itd.) są na liście, ale nie są otwierane.
- Dyski 8-bitowe (flaga w nagłówku — „połówkowe” sektory, albo co drugi bajt zerowy) są odczytywane jako IDEDOS; FAT w nich SN nie szuka i niczego do nich nie zapisuje.
- Dysk większy niż 32 MB jest odczytywany na miejscu, bez wczytywania do pamięci. Jakiejkolwiek innej zawartości SN nie otwiera i w komunikacie podaje geometrię z nagłówka.

### ZIP

Archiwum otwiera się jak folder tylko do odczytu. Obraz wewnątrz archiwum otwiera się do wszystkiego, jak zwykle, a zmiany są zapisywane z powrotem do archiwum, pozostałe pliki nie są ruszane. W panelach katalogów (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC) archiwa i obrazy otwierają się tylko do odczytu. Nazwy w archiwum bez flagi UTF-8 są odczytywane jako CP866. Plik, który archiwum przechowuje z błędem (zły rozmiar lub CRC), przy kopiowaniu z katalogu jest zachowywany, tak jak robi to 7-Zip, i wymieniany w raporcie.

### TAR

Archiwum tar (ustar, GNU, PAX) otwiera się jak folder, jak [ZIP](#zip), ale w całości tylko do odczytu: obrazy w nim też otwierają się tylko do odczytu, SN nie zapisuje do tar. Skompresowany tar (`.tar.gz`, `.tgz`) się nie otwiera. Na zxart.ee wydanie w tar wyświetla się jako folder z jego plikami.

### 7Z

Archiwum 7z (LZMA, LZMA2, PPMd, BZip2, Deflate) otwiera się jak folder, jak [TAR](#tar), w całości tylko do odczytu; plik rozpakowuje się, gdy jest czytany. Archiwum z hasłem nie jest czytane. Na zxart.ee wydanie w 7z wyświetla się jako folder z jego plikami.

### RAR

Archiwum RAR (wersje od 1.5 do 5) otwiera się tak samo jak [7Z](#7z), w całości tylko do odczytu; rozpakowuje je wbudowana biblioteka UnRAR. Archiwum z hasłem nie jest czytane.
