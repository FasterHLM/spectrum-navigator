# Spectrum Navigator — krótki przewodnik

Spectrum Navigator (`sn`) — dwupanelowy menedżer plików w stylu FAR dla obrazów komputerów
Sinclair i kompatybilnych: TRD, SCL, TAP, TZX, DSK, MGT, QL i innych. Działa w systemach
Windows i Linux, we własnym oknie.

Copyright © 2026 Faster.
Oparty na ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Instalacja

- **Windows.** Przed rozpakowaniem usuń z pliku `.zip` oznaczenie „pobrano z internetu”:
  „Właściwości” → „Odblokuj” (albo `Unblock-File` w PowerShellu). Rozpakuj do dowolnego
  folderu i uruchom `sn.exe`. Instalacja nie jest potrzebna.
- **Linux.** Pakiet `.deb`: `sudo apt install ./spectrum-navigator_*.deb`, następnie
  „Spectrum Navigator” w menu albo polecenie `sn`. Albo archiwum `.tar.gz`: rozpakuj i
  uruchom `./sn`.
- **macOS** (Apple Silicon, macOS 11 lub nowszy). Otwórz `.dmg` i przeciągnij „Spectrum Navigator”
  do folderu Aplikacje. Program jest podpisany bez certyfikatu Apple, więc pobrany obraz macOS
  przepuszcza przez Gatekeeper tylko ręcznie: przy pierwszym uruchomieniu kliknij „Gotowe”,
  potem Ustawienia systemowe → Prywatność i ochrona → „Otwórz mimo to”. Jeśli przycisku nie ma,
  w Terminalu: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Pierwsze kroki

1. Uruchom program: po lewej i po prawej — foldery komputera.
2. Strzałkami wybierz obraz (na przykład `game.trd`) i naciśnij `Enter` — obraz otworzy się
   jak folder. `Enter` na `..` (albo `Ctrl+PgUp`) — wyjście z powrotem.
3. `Tab` przełącza panele. Zaznacz pliki (`Ins` lub spacja) i naciśnij `F5` — zostaną
   skopiowane do drugiego panelu (na PC — jako pliki Hobeta, `Alt+F5` — bez zmian).
4. `F3` — podgląd pliku (tekst, hex, listing BASIC-a), `F1` — pomoc, `F10` — menu.

## Podstawowe klawisze

| Klawisz | Działanie |
|---|---|
| `F1` | pomoc (spis treści, odnośniki, `Backspace` — wstecz) |
| `F2` | nowy obraz (TRD, SCL, TAP, TZX, DSK, MGT, karta SD i inne) |
| `F3` / `Alt+F3` | podgląd / jako tekst |
| `F4` | parametry pliku |
| `F5` / `Alt+F5` | kopiuj / bez nagłówka Hobeta |
| `F6` | przenieś do drugiego panelu |
| `F7` | nowy folder (w obrazie — przesuń pliki ciasno do siebie) |
| `F8` | usuń |
| `F9` | zmień nazwę |
| `F10` | menu (w nim *Commands* → *About* — o programie) |
| `Ctrl+X` | wyjście |
| `Alt+F1` / `Alt+F2` | wybór dysku dla lewego / prawego panelu |
| `Alt+F7` | wyszukiwanie plików, także wewnątrz obrazów dysków i taśm (pole wyboru `Inside images`) |
| `Ctrl+Q` / `Ctrl+L` | szybki podgląd / informacje w drugim panelu |
| `Shift+Enter` | uruchom plik (w obrazie — sam obraz) w emulatorze, zob. „Ustawienia” |
| `Ins`, spacja / `*` / `Ctrl+A` | zaznacz plik / odwróć zaznaczenie / zaznacz wszystkie pliki |
| `Shift+↑` / `Shift+↓` | zaznaczaj, przesuwając się po liście |
| `+` / `-` | zaznacz / odznacz według maski |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | sortowanie: nazwa / rozszerzenie / rozmiar / data / bez sortowania; ponowne naciśnięcie — odwrotna kolejność (litera w rogu panelu: `n` `x` `s` `d` `u`, wielka — odwrotna) |
| `Ctrl+U` | zamień panele miejscami |
| `Alt+F11` | porównaj panele: zaznacz pliki, których nie ma w drugim panelu lub które mają inny rozmiar |
| `Alt+F12` | historia folderów i obrazów |
| `Alt+C` / `Alt+P` | TRD: wyzeruj nieużywane sektory / skompresuj i przytnij obraz |

W podglądzie (`F3`): `F4` — tryb (tekst, hex, BASIC), `F7` — wyszukiwanie tekstu lub bajtów
(`F3 00 C9`), `Shift+F7` — następne trafienie, `F8` — kodowanie.

Jeśli klawisze F lub Alt nie docierają do programu (zdalny pulpit): `Esc`, a następnie cyfra
(`1`…`0` = `F1`…`F10`) lub litera (= `Alt`+litera).

## Wybór dysku

`Alt+F1` / `Alt+F2` otwierają menu „Drive”, jak w FAR:

- w Windows — litery dysków z typem, rozmiarem i wolnym miejscem, w Linuksie — `/`, folder domowy i punkty montowania;
- niżej — ulubione foldery z pliku ustawień (w kolejności zapisu), z klawiszami `1`…`9`, `0`;
- na końcu — katalogi *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* i *sinclairql.net*.

Klawisze:

- `Enter`, kliknięcie, litera dysku lub cyfra — przejdź, `Esc` — zamknij;
- wybór witryny (zxart.ee, vtrd.in, zxaaa.net) i `Ctrl+R` na niej ponownie wczytują listy tylko tej witryny, pozostałe zostają w pamięci.

Jeśli `Alt+F1`/`Alt+F2` przechwytuje środowisko graficzne (GNOME, KDE, Xfce), to samo menu
otwiera się przez `F10` → *Left* lub *Right* → *Change drive*.

## Katalog zxart.ee

Pierwszy z katalogów na końcu menu dysków (`Alt+F1`/`Alt+F2`) — *zxart.ee*: katalog programów witryny w
panelu, tylko do odczytu.

**Struktura**

- Katalog główny — foldery platform: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL, ZX80, ZX81, TS-Config,
  ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Platforma → kategorie najwyższego poziomu, w których są jej programy (w kolumnie Info — liczba programów).
- Kategoria → foldery liter: `#`, `0-9`, `A`…`Z` (w małej kategorii — tylko niepuste).
- Litera → programy `Nazwa (rok)(autorzy)`: `19xx` — rok nieznany, `-` — brak autorów.
- Program → pliki wszystkich wydań, wyodrębnione z archiwów, z nazwami jak w eksporcie:
  `wersja(język)(sprzęt)(Tape 1 of 2, Side A)[flaga rok wydawca].rozszerzenie`, gdzie `[a …]` — wznowienie
  lub duplikat, `[h …]` — crack/adaptacja, `[tr RU …]` — tłumaczenie.
- Teksty i obrazki, tak jak w eksporcie, nie są pokazywane.
- Wydanie, w którym oprócz obrazów są programy ładujące, dane, pliki Hobeta lub foldery, — folder o takiej nazwie z
  oryginalnymi nazwami plików (pliki znajdują się nawzajem po nazwach); zip wewnątrz archiwum — folderem.
- Programy, dla których witryna nie podaje sprzętu, nie trafiają do żadnej platformy — znajdzie je
  `Alt+F7` w katalogu głównym.

**Klawisze**

- `Enter` — otwórz, `..` — wyżej (z samej góry — z powrotem do folderu PC).
- `Enter` na obrazie, zipie lub obrazie SD (`.img`, `.mmc`, `.sd`) — otwórz jego kopię z pamięci podręcznej tylko do
  odczytu (`<<` lub `..` — z powrotem; aby wprowadzać zmiany, skopiuj `F5` na PC). W ten sam sposób otwierają się obraz SD i
  zip leżące wewnątrz obrazu SD.
- `F3` — podgląd.
- `F5` — kopiuj plik, folder, wydanie lub cały program (folderem o jego nazwie) do drugiego panelu.
- `Alt+F7` — wyszukiwanie po tytule (w platformie — tylko wśród jej programów).
- `Ctrl+L` — rok, autorzy, kategoria, opis.
- `Ctrl+R` — zapytaj witrynę ponownie (tak samo jak wybór katalogu w menu dysków).
- Sortowanie — jak w folderach PC (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); bez sortowania — kolejność witryny.

**Kopiowanie działów**

- `F5` na folderze platformy, kategorii lub litery (i na kilku zaznaczonych) kopiuje wszystkie jej programy do
  folderu PC lub do obrazu SD, jak w eksporcie: `Platforma/Kategoria/Litera/Nazwa (rok)(autorzy)/pliki`
  (począwszy od wybranego poziomu). Do obrazów Spectrum foldery nie są kopiowane.
- Najpierw programy są liczone i zadawane jest pytanie „Copy N programs from zxart.ee (one download per
  release)?”; ponad 1000 — z ostrzeżeniem, że potrwa to długo.
- Okno pokazuje „Programs i of N”, odebrane bajty, szybkość i pozostały czas.
- `Esc` zatrzymuje między plikami — to, co skopiowano, zostaje. Ponowne `F5` pomija programy, których wszystkie
  pliki są już na miejscu (na PC — tego samego rozmiaru), i kontynuuje.
- Płatne („paid”) i wydania bez pliku nie są pobierane i są wymienione na końcu.
- Folder lub program, którego witryna nie udostępnia (HTTP 500), jest wskazany na końcu numerem na liście i sąsiadami
  („program 3 of 54 (between "A" and "B")”); reszta jest kopiowana.

**Pobieranie i pamięć podręczna**

- Wydanie jest pobierane raz i przechowywane w pamięci podręcznej: do 256 MB, w folderze tymczasowym; w Linuksie —
  `~/.cache/spectrum-navigator/zxart`.
- Pobieranie przebiega jako długa operacja, `Esc` — anulowanie. Długa lista jest wczytywana stronami
  (`Pages 3 of 8` i pasek postępu po stronach), pobieranie — bajtami.
- Lista obcięta z powodu limitu jest oznaczona w pasku stanu: `Showing N of M`.
- Serwer proxy — ze zmiennych `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` — wyjątki), w Windows
  bez nich — systemowy proxy.

## Katalog vtrd.in

Następny wiersz menu dysków — *vtrd.in* (Virtual TR-DOS), także tylko do odczytu.

**Działy**

- *System* — programy systemowe według kategorii.
- *Demoz* — dema: Russian, Other i według lat → partie.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — litera → czasopismo → numer.
- *GS* — programy dla General Sound.

**Klawisze**

- `Enter` na programie — pobierz jego zip do pamięci podręcznej i otwórz tylko do odczytu.
- `F3` — podgląd.
- `F5` — kopiuj plik lub folder do folderu PC, obrazu SD lub innego obrazu.
- `Alt+F7` — wyszukiwanie po tytułach.
- `Ctrl+L` — autor, wersja, opis.
- `Ctrl+R` — zapytaj witrynę ponownie (tak samo jak wybór katalogu w menu dysków).

## Katalog zxaaa.net

Następny wiersz menu dysków — *zxaaa.net*, tylko do odczytu.

**Działy**

- *Demos*, *Gifts*, *Cracktros* — foldery według liter `#`, `0-9`, `A`…`Z`; w kolumnie Info — rok.
- *Groups* — strony grup.
- *Intros* — intra według grup.
- *Discs* — zbiory dysków.

**Jak jest wczytywany**

- Grupa, której strona jest podzielona według lat lub części, — folder z podfolderami `1998`, `1999`…
- Lista jest wczytywana przy otwarciu folderu i przechowywana do `Ctrl+R` lub ponownego wyboru katalogu w menu dysków.
- Odnośniki do plików w bazie są podpisane i wygasają: wtedy strona listy jest wczytywana ponownie automatycznie.

**Klawisze**

- `Enter` na pliku — pobierz go do pamięci podręcznej i otwórz do odczytu.
- `F3` — podgląd.
- `F5` — plik, grupa, litera lub dział do folderu PC, SD lub obrazu.
- `Alt+F7` — wyszukiwanie po już wczytanych stronach.
- `Ctrl+L` — tytuł, rok, autor, party, miasto, adres.

## Katalog ZXDB

Następny wiersz menu dysków — *ZXDB* (otwarta baza Spectrum Computing), tylko do odczytu.

**Baza**

- Listy pochodzą z lokalnego indeksu. Przy pierwszym otwarciu program pyta „pobrać bazę (27 MB) z
  github.com” (zrzut MySQL, ~1,5 s na analizę, indeks ~1,5 MB w pamięci podręcznej); dalej sieć nie jest potrzebna.
- `Ctrl+R` w katalogu głównym aktualizuje bazę; `F5` przed kopiowaniem aktualizuje ją sam, jeśli na GitHubie jest nowsza.
- `Ctrl+L` w katalogu głównym — data bazy i liczba programów.

**Struktura**

- Katalog główny — maszyny: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, pozostałe.
- Maszyna → litery (`#`, `0-9`, `A`…`Z`) → programy „Nazwa (rok)(wydawca)” → pliki wydań (taśmy,
  dyski, zrzuty, archiwa).
- Programy zakazane do dystrybucji i niewydane nie mają plików (przyczyna w pasku stanu).

**Klawisze**

- `Enter` na pliku — pobierz go do pamięci podręcznej (folder `zxdb`; hosty zxinfo.dk/media, spectrumcomputing.co.uk,
  worldofspectrum.org) i otwórz do odczytu.
- `F3` — podgląd.
- `F5` — plik, program, litera, maszyna lub cały katalog do folderu PC, SD lub obrazu.
- `Alt+F7` — wyszukiwanie po tytułach.

## Katalog TOSEC

Następny wiersz menu dysków — *TOSEC* (zestaw TOSEC dla ZX Spectrum, wrześniowe lustro z 2023 roku na
archive.org), tylko do odczytu.

**Struktura**

- Katalog główny — folder Sinclair → maszyny QL, ZX Spectrum, ZX81 (jak w drzewie TOSEC; QL i ZX81 — otwarte
  zestawy z 2012 roku, dla ZX80 otwartego zestawu nie ma).
- Maszyna → kategorie (Games, Demos, Music…) → litery → foldery tytułów → pliki (nazwy według konwencji TOSEC).
- Lista kategorii jest wczytywana przy pierwszym otwarciu (Games — około pół minuty) i przechowywana w pamięci podręcznej.

**Klawisze**

- `Enter` na obrazie — pobierz go do pamięci podręcznej i otwórz do odczytu.
- `F3` — podgląd.
- `F5` — plik, tytuł, litera, kategoria lub cały katalog do folderu PC, SD lub obrazu.
- `Alt+F7` — wyszukiwanie po tytułach w kategorii.
- `Ctrl+R` w katalogu głównym ponownie wczytuje kategorie, wewnątrz kategorii — jej listę.

## Katalog sinclairql.net

Ostatni wiersz menu dysków — *sinclairql.net*, tylko do odczytu: programy dla Sinclair QL z zestawu THE DISTRIBUTION.
- Games — gry, każda w jednym archiwum; Programs — programy według działów zestawu (CLUBQL, GRAPHICS, PSION, UTILS…).
- Witryna trzyma wszystko w jednym archiwum 3 GB. SN czyta z niego tylko listę plików (2 MB, raz) i pliki, które otwierasz lub kopiujesz.
- `Enter` otwiera archiwum, `F3` pokazuje plik, `F5` kopiuje pliki i foldery: to, co już jest, zostaje pominięte.
- `Alt+F7` szuka nazw w bieżącym folderze i niżej, `Ctrl+R` czyta listę ponownie.
- Dokumenty, czasopisma i obrazy dysków z zestawu nie są pokazywane.

## Kopiowanie z katalogów

`F5` z dowolnego katalogu działa tak samo:

- Nad paskiem postępu — wiersz „Copied N, there N, failed N”: skopiowano, już było, błędy; dla zxart.ee jeszcze
  „not offered N” — wydania bez pliku.
- Plik, który już leży na miejscu, nie jest pobierany, jeśli jest cały: ma taki rozmiar jak na liście witryny, a
  gdy rozmiaru nie ma — to zip, który się otwiera.
- Pobierane dane są zapisywane do tymczasowego `.sn-part` i przemianowywane, dlatego po zatrzymaniu nie zostają
  niedokończone pliki, a ponowne `F5` kontynuuje od miejsca przerwania.
- TOSEC i ZXDB przed kopiowaniem sprawdzają, co już jest (wiersz „Checking”): „Files” i pozostały czas
  uwzględniają tylko to, co trzeba pobrać.
- Pozostały czas — według średniego rozmiaru już pobranych plików i szybkości.
- Odpowiedzi serwera 5xx i 429 oraz zerwania połączenia są ponawiane po 2, 4 i 8 s (albo po Retry-After).
- Serwer, który nie odpowiada, jest pomijany do końca kopiowania, jeśli plik ma inny.
- To, co się nie powiodło, jest wymienione na końcu, reszta jest kopiowana.

## Formaty (w skrócie)

- TR-DOS: TRD, SCL, FDI, FDD, pliki Hobeta; UDI i TD0 (tylko odczyt); taśmy TAP, TZX i PZX, CSW i WAV (tylko odczyt); kartridże ZX Microdrive MDR (F2 tworzy pusty);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 tworzy także dysk twardy MBH), +D/DISCiPLE MGT, Opus Discovery OPD (F2 tworzy), Kempston Disk Interface KDI (F2 tworzy), dyski SAM Coupé;
- Sinclair QL: dyskietki IMG, kartridże MDV, dyski twarde QXL.WIN (z folderami; F2 tworzy pusty);
- dyski IS-DOS (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, zrzuty Z80/SLT/SNA/SNX/SP/SZX, kartridże IF2 ROM i Timex DCK (tylko odczyt);
- programy ZX81 (`.p`, `.z81`) i ZX80 (`.o`): wiersze (zmienne systemowe, BASIC, ekran, zmienne) i listing BASIC-a po `F3` (tylko odczyt);
- obrazy kart SD (FAT12/16/32), dyski twarde HDF (FAT — z zapisem i F2; +3e IDEDOS — tylko odczyt) i archiwa ZIP, TAR, 7Z i RAR — jak foldery.

Szczegóły każdego formatu — w pomocy (`F1` → *Image formats*) i w
[formats.pl.md](formats.pl.md).

## Ustawienia

Ustawienia są przechowywane w pliku `sn.toml` (wcześniej — `config.cfg`, nadal jest odczytywany):

- obok programu (`sn.exe`, `sn`), jeśli plik tam jest, — wersja przenośna (zip dla Windows,
  `.tar.gz` dla Linuksa);
- Windows, folder programu niedostępny do zapisu: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (pakiet `.deb`): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program sam zapisuje tam foldery i tryby paneli, okno i kolory — przy wyjściu i po
`Shift+F9`; własnych wierszy (`[keys]`, `[favorites]`, komentarzy) nie rusza. Kolory —
`F10` → *Options* → *Colors*. Przykład własnych wierszy:

```toml
[keys]                      # własne klawisze nad standardowymi
"alt+q" = "Quit"

[favorites]                 # ulubione foldery menu dysków (Alt+F1/Alt+F2);
                            # poniższe ścieżki to wzór, zastąp je własnymi
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter uruchamia plik w emulatorze;
                            # ścieżka to wzór, podaj własny emulator
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — pełna ścieżka do pliku

[emulator.ext]              # własny emulator dla rozszerzenia
nex = 'C:\Emul\CSpect\CSpect.exe'
```

W ciągu w podwójnych cudzysłowach `\` zapisuje się jako `\\`; w pojedynczych — bez zmian. `~` — folder
domowy. Błędy w pliku są pokazywane w dolnym wierszu, program przyjmuje wartości domyślne.
