# Spectrum Navigator — stručná príručka

Spectrum Navigator (`sn`) — dvojpanelový správca súborov v štýle FAR pre obrazy
Sinclair a kompatibilných počítačov: TRD, SCL, TAP, TZX, DSK, MGT, QL a ďalších. Funguje
vo Windowse a Linuxe, vo vlastnom okne.

Copyright © 2026 Faster.
Založené na ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Inštalácia

- **Windows.** Pred rozbalením z archívu `.zip` odstráňte označenie „stiahnuté z internetu“:
  „Vlastnosti“ → „Odblokovať“ (alebo `Unblock-File` v PowerShelli). Rozbaľte do ľubovoľného
  priečinka a spustite `sn.exe`. Inštalácia nie je potrebná.
- **Linux.** Balík `.deb`: `sudo apt install ./spectrum-navigator_*.deb`, potom
  „Spectrum Navigator“ v ponuke alebo príkaz `sn`. Alebo archív `.tar.gz`: rozbaliť a
  spustiť `./sn`.
- **macOS** (Apple Silicon, macOS 11 a novší). Otvorte `.dmg` a presuňte „Spectrum Navigator“
  do priečinka Aplikácie. Program je podpísaný bez certifikátu Apple, preto stiahnutý obraz
  macOS pustí cez Gatekeeper len ručne: pri prvom spustení stlačte „Hotovo“, potom
  Systémové nastavenia → Súkromie a bezpečnosť → „Napriek tomu otvoriť“. Ak tlačidlo chýba,
  v Termináli: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Prvé kroky

1. Spustite program: vľavo a vpravo sú priečinky počítača.
2. Šípkami vyberte obraz (napríklad `game.trd`) a stlačte `Enter` — obraz sa otvorí
   ako priečinok. `Enter` na `..` (alebo `Ctrl+PgUp`) — vráti sa späť.
3. `Tab` prepína panely. Označte súbory (`Ins` alebo medzerník) a stlačte `F5` — skopírujú
   sa do druhého panela (na PC ako súbory Hobeta, `Alt+F5` — tak, ako sú).
4. `F3` — prezeranie súboru (text, hex, výpis BASICu), `F1` — pomocník, `F10` — ponuka.

## Hlavné klávesy

| Kláves | Akcia |
|---|---|
| `F1` | pomocník (obsah, odkazy, `Backspace` — späť) |
| `F2` | nový obraz (TRD, SCL, TAP, TZX, DSK, MGT, SD karta a ďalšie) |
| `F3` / `Alt+F3` | prezeranie / ako text |
| `F4` | parametre súboru |
| `F5` / `Alt+F5` | kopírovať / bez hlavičky Hobeta |
| `F6` | presunúť do druhého panela |
| `F7` | nový priečinok (v obraze — posunúť súbory k sebe) |
| `F8` | zmazať |
| `F9` | premenovať |
| `F10` | ponuka (v nej *Commands* → *About* — o programe) |
| `Ctrl+X` | koniec |
| `Alt+F1` / `Alt+F2` | výber disku pre ľavý / pravý panel |
| `Alt+F7` | hľadanie súborov, aj vnútri obrazov diskov a pások (voľba `Inside images`) |
| `Ctrl+Q` / `Ctrl+L` | rýchle prezeranie / informácie v druhom paneli |
| `Shift+Enter` | spustiť súbor (v obraze — samotný obraz) v emulátore, pozri „Nastavenia“ |
| `Ins`, medzerník / `*` / `Ctrl+A` | označiť súbor / invertovať označenie / označiť všetky súbory |
| `Shift+↑` / `Shift+↓` | označovať pri pohybe po zozname |
| `+` / `-` | označiť / zrušiť označenie podľa masky |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | zoradenie: názov / prípona / veľkosť / dátum / bez zoradenia; opakované stlačenie — opačné poradie (písmeno v rohu panela: `n` `x` `s` `d` `u`, veľké — opačné) |
| `Ctrl+U` | vymeniť panely |
| `Alt+F11` | porovnať panely: označiť súbory, ktoré v druhom paneli chýbajú alebo majú inú veľkosť |
| `Alt+F12` | história priečinkov a obrazov |
| `Alt+C` / `Alt+P` | TRD: vynulovať nepoužívané sektory / zhutniť a skrátiť obraz |

V prezeraní (`F3`): `F4` — režim (text, hex, BASIC), `F7` — hľadanie textu alebo bajtov
(`F3 00 C9`), `Shift+F7` — ďalšia zhoda, `F8` — kódovanie.

Ak sa klávesy F alebo Alt nedostanú k programu (vzdialená plocha): `Esc`, potom číslica
(`1`…`0` = `F1`…`F10`) alebo písmeno (= `Alt`+písmeno).

## Výber disku

`Alt+F1` / `Alt+F2` otvárajú ponuku „Drive“, ako vo FARe:

- vo Windowse — písmená diskov s typom, veľkosťou a voľným miestom, v Linuxe — `/`, domovský priečinok a body pripojenia;
- nižšie — obľúbené priečinky zo súboru nastavení (v poradí zápisu) s klávesmi `1`…`9`, `0`;
- na konci — katalógy *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* a *sinclairql.net*.

Klávesy:

- `Enter`, kliknutie, písmeno disku alebo číslica — prejsť, `Esc` — zavrieť;
- výber stránky (zxart.ee, vtrd.in, zxaaa.net) a `Ctrl+R` na nej znovu načítajú zoznamy len tejto stránky, ostatné zostanú v pamäti.

Ak `Alt+F1`/`Alt+F2` zachytáva pracovné prostredie (GNOME, KDE, Xfce), rovnaká ponuka
sa otvorí cez `F10` → *Left* alebo *Right* → *Change drive*.

## Katalóg zxart.ee

Prvý z katalógov na konci ponuky diskov (`Alt+F1`/`Alt+F2`) — *zxart.ee*: katalóg programov stránky
v paneli, len na čítanie.

**Štruktúra**

- Koreň — priečinky platforiem: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL, ZX80, ZX81, TS-Config,
  ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Platforma → horné kategórie, v ktorých sú jej programy (v stĺpci Info — počet programov).
- Kategória → priečinky podľa písmen: `#`, `0-9`, `A`…`Z` (v malej kategórii — len neprázdne).
- Písmeno → programy `Názov (rok)(autori)`: `19xx` — rok neznámy, `-` — bez autorov.
- Program → súbory všetkých vydaní, vybalené z archívov, s názvami z exportu:
  `verzia(jazyk)(hardvér)(Tape 1 of 2, Side A)[príznak rok vydavateľ].prípona`, kde `[a …]` — opätovné vydanie
  alebo duplikát, `[h …]` — crack/úprava, `[tr RU …]` — preklad.
- Texty a obrázky sa tak ako v exporte nezobrazujú.
- Vydanie, v ktorom sú okrem obrazov aj zavádzače, dáta, súbory Hobeta alebo priečinky, je priečinok s takýmto názvom a
  pôvodnými názvami súborov (súbory sa navzájom nachádzajú podľa názvov); zip vnútri archívu — priečinok.
- Programy, pri ktorých stránka neuvádza hardvér, nepatria do žiadnej platformy — nájde ich
  `Alt+F7` v koreni.

**Klávesy**

- `Enter` — otvoriť, `..` — vyššie (z vrchnej úrovne — späť do priečinka PC).
- `Enter` na obraze, zipe alebo obraze SD (`.img`, `.mmc`, `.sd`) — otvoriť jeho kópiu z vyrovnávacej pamäte len na
  čítanie (`<<` alebo `..` — späť; ak chcete meniť, skopírujte `F5` na PC). Rovnako sa otvárajú obraz SD a
  zip, ktoré ležia vnútri obrazu SD.
- `F3` — prezeranie.
- `F5` — kopírovať súbor, priečinok, vydanie alebo celý program (priečinkom s jeho názvom) do druhého panela.
- `Alt+F7` — hľadanie podľa názvu (v platforme — len medzi jej programami).
- `Ctrl+L` — rok, autori, kategória, popis.
- `Ctrl+R` — opýtať sa stránky znovu (rovnako aj výber katalógu v ponuke diskov).
- Zoradenie — ako v priečinkoch PC (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); bez zoradenia — poradie stránky.

**Kopírovanie sekcií**

- `F5` na priečinku platformy, kategórie alebo písmena (aj na viacerých označených) skopíruje všetky jej programy do
  priečinka PC alebo do obrazu SD, ako v exporte: `Platforma/Kategória/Písmeno/Názov (rok)(autori)/súbory`
  (od zvolenej úrovne). Do obrazov Spectra sa priečinky nekopírujú.
- Najprv sa programy spočítajú a položí sa otázka „Copy N programs from zxart.ee (one download per
  release)?“; ak ich je viac ako 1000 — s upozornením, že to potrvá dlho.
- Okno zobrazuje „Programs i of N“, prijaté bajty, rýchlosť a zostávajúci čas.
- `Esc` zastaví medzi súbormi — skopírované zostáva. Opakované `F5` preskočí programy, ktorých všetky
  súbory už sú na mieste (na PC — rovnakej veľkosti), a pokračuje.
- Platené („paid“) vydania a vydania bez súboru sa neťahajú a vymenujú sa na konci.
- Priečinok alebo program, ktorý stránka nevydá (HTTP 500), je na konci pomenovaný číslom v zozname a susedmi
  („program 3 of 54 (between "A" and "B")“); zvyšok sa skopíruje.

**Sťahovanie a vyrovnávacia pamäť**

- Vydanie sa stiahne raz a uchová sa vo vyrovnávacej pamäti: do 256 MB, v dočasnom priečinku; v Linuxe —
  `~/.cache/spectrum-navigator/zxart`.
- Sťahovanie prebieha ako dlhá operácia, `Esc` — zrušenie. Dlhý zoznam sa číta po stránkach
  (`Pages 3 of 8` a pruh podľa stránok), sťahovanie — po bajtoch.
- Zoznam skrátený podľa limitu sa označí v stavovom riadku: `Showing N of M`.
- Proxy — z premenných `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` — výnimky), vo Windowse
  bez nich — systémová proxy.

## Katalóg vtrd.in

Nasledujúci riadok ponuky diskov — *vtrd.in* (Virtual TR-DOS), tiež len na čítanie.

**Sekcie**

- *System* — systémové programy podľa kategórií.
- *Demoz* — dema: Russian, Other a podľa rokov → dávky.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — písmeno → časopis → číslo.
- *GS* — programy pre General Sound.

**Klávesy**

- `Enter` na programe — stiahnuť jeho zip do vyrovnávacej pamäte a otvoriť len na čítanie.
- `F3` — prezeranie.
- `F5` — kopírovať súbor alebo priečinok do priečinka PC, obrazu SD alebo iného obrazu.
- `Alt+F7` — hľadanie podľa názvov.
- `Ctrl+L` — autor, verzia, popis.
- `Ctrl+R` — opýtať sa stránky znovu (rovnako aj výber katalógu v ponuke diskov).

## Katalóg zxaaa.net

Nasledujúci riadok ponuky diskov — *zxaaa.net*, len na čítanie.

**Sekcie**

- *Demos*, *Gifts*, *Cracktros* — priečinky podľa písmen `#`, `0-9`, `A`…`Z`; v stĺpci Info — rok.
- *Groups* — stránky skupín.
- *Intros* — intrá podľa skupín.
- *Discs* — zbierky diskov.

**Ako sa číta**

- Skupina, ktorej stránka je rozdelená podľa rokov alebo častí, je priečinok s podpriečinkami `1998`, `1999`…
- Zoznam sa číta pri otvorení priečinka a uchováva sa do `Ctrl+R` alebo nového výberu katalógu v ponuke diskov.
- Odkazy na súbory v databáze sú podpísané a zastarávajú: vtedy sa stránka zoznamu načíta znovu sama.

**Klávesy**

- `Enter` na súbore — stiahnuť ho do vyrovnávacej pamäte a otvoriť na čítanie.
- `F3` — prezeranie.
- `F5` — súbor, skupinu, písmeno alebo sekciu do priečinka PC, SD alebo obrazu.
- `Alt+F7` — hľadanie v už načítaných stránkach.
- `Ctrl+L` — názov, rok, autor, párty, mesto, adresa.

## Katalóg ZXDB

Nasledujúci riadok ponuky diskov — *ZXDB* (otvorená databáza Spectrum Computing), len na čítanie.

**Databáza**

- Zoznamy sa berú z lokálneho indexu. Pri prvom otvorení sa program opýta „stiahnuť databázu (27 MB) z
  github.com“ (výpis MySQL, ~1,5 s na spracovanie, index ~1,5 MB vo vyrovnávacej pamäti); ďalej sieť nie je potrebná.
- `Ctrl+R` v koreni aktualizuje databázu; `F5` pred kopírovaním aktualizuje databázu sám, ak je na GitHube novšia.
- `Ctrl+L` v koreni — dátum databázy a počet programov.

**Štruktúra**

- Koreň — stroje: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, ostatné.
- Stroj → písmená (`#`, `0-9`, `A`…`Z`) → programy „Názov (rok)(vydavateľ)“ → súbory vydaní (pásky,
  disky, snímky, archívy).
- Programy zakázané na šírenie a nevydané programy súbory nemajú (dôvod je v stavovom riadku).

**Klávesy**

- `Enter` na súbore — stiahnuť ho do vyrovnávacej pamäte (priečinok `zxdb`; servery zxinfo.dk/media, spectrumcomputing.co.uk,
  worldofspectrum.org) a otvoriť na čítanie.
- `F3` — prezeranie.
- `F5` — súbor, program, písmeno, stroj alebo celý katalóg do priečinka PC, SD alebo obrazu.
- `Alt+F7` — hľadanie podľa názvov.

## Katalóg TOSEC

Nasledujúci riadok ponuky diskov — *TOSEC* (sada TOSEC pre ZX Spectrum, septembrové zrkadlo 2023 na
archive.org), len na čítanie.

**Štruktúra**

- Koreň — priečinok Sinclair → stroje QL, ZX Spectrum, ZX81 (ako v strome TOSEC; QL a ZX81 — otvorené
  sady z roku 2012, pre ZX80 otvorená sada neexistuje).
- Stroj → kategórie (Games, Demos, Music…) → písmená → priečinky názvov → súbory (názvy podľa konvencie TOSEC).
- Zoznam kategórie sa číta pri prvom otvorení (Games — asi pol minúty) a uchováva sa vo vyrovnávacej pamäti.

**Klávesy**

- `Enter` na obraze — stiahnuť ho do vyrovnávacej pamäte a otvoriť na čítanie.
- `F3` — prezeranie.
- `F5` — súbor, názov, písmeno, kategóriu alebo celý katalóg do priečinka PC, SD alebo obrazu.
- `Alt+F7` — hľadanie podľa názvov v kategórii.
- `Ctrl+R` v koreni znovu načíta kategórie, vnútri kategórie — jej zoznam.

## Katalóg sinclairql.net

Posledný riadok ponuky diskov — *sinclairql.net*, len na čítanie: programy pre Sinclair QL zo sady THE DISTRIBUTION.
- Games — hry, každá v jednom archíve; Programs — programy podľa častí sady (CLUBQL, GRAPHICS, PSION, UTILS…).
- Stránka má všetko v jednom archíve s veľkosťou 3 GB. SN z neho číta len zoznam súborov (2 MB, raz) a súbory, ktoré otvoríte alebo kopírujete.
- `Enter` otvorí archív, `F3` zobrazí súbor, `F5` kopíruje súbory a priečinky: čo už existuje, sa preskočí.
- `Alt+F7` hľadá názvy v aktuálnom priečinku a pod ním, `Ctrl+R` načíta zoznam znova.
- Dokumenty, časopisy a obrazy diskov zo sady sa nezobrazujú.

## Kopírovanie z katalógov

`F5` z ktoréhokoľvek katalógu funguje rovnako:

- Nad pruhom — riadok „Copied N, there N, failed N“: skopírované, už existovalo, chyby; pre zxart.ee ešte
  „not offered N“ — vydania bez súboru.
- Súbor, ktorý už leží na mieste, sa nesťahuje, ak je celý: má veľkosť zo zoznamu stránky, a
  ak veľkosť nie je známa — zip, ktorý sa dá otvoriť.
- Stiahnuté sa zapisuje do dočasného `.sn-part` a premenuje sa, preto po zastavení nezostanú
  polovičné súbory a opakované `F5` pokračuje od miesta zastavenia.
- TOSEC a ZXDB pred kopírovaním skontrolujú, čo už existuje (riadok „Checking“): „Files“ a zostávajúci čas
  počítajú len to, čo treba stiahnuť.
- Zostávajúci čas — podľa priemernej veľkosti už stiahnutých súborov a rýchlosti.
- Odpovede servera 5xx a 429 a prerušenia spojenia sa opakujú po 2, 4 a 8 s (alebo po Retry-After).
- Server, ktorý neodpovedá, sa preskočí do konca kopírovania, ak má súbor iný server.
- Čo sa nepodarilo, vymenuje sa na konci, zvyšok sa skopíruje.

## Formáty (stručne)

- TR-DOS: TRD, SCL, FDI, FDD, súbory Hobeta; UDI a TD0 (len na čítanie); pásky TAP, TZX a PZX, CSW a WAV (len na čítanie); kazety ZX Microdrive MDR (F2 vytvorí prázdnu);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 vytvorí aj pevný disk MBH), +D/DISCiPLE MGT, Opus Discovery OPD (F2 vytvorí), Kempston Disk Interface KDI (F2 vytvorí), disky SAM Coupé;
- Sinclair QL: diskety IMG, kazety MDV, pevné disky QXL.WIN (s priečinkami; F2 vytvorí prázdny);
- disky IS-DOS (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, snímky Z80/SLT/SNA/SNX/SP/SZX, cartridge IF2 ROM a Timex DCK (len na čítanie);
- programy ZX81 (`.p`, `.z81`) a ZX80 (`.o`): riadky (systémové premenné, BASIC, obrazovka, premenné) a výpis BASICu cez `F3` (len na čítanie);
- obrazy SD kariet (FAT12/16/32), pevné disky HDF (FAT — so zápisom a F2; +3e IDEDOS — len na čítanie) a archívy ZIP, TAR, 7Z a RAR — ako priečinky.

Podrobnosti o každom formáte sú v pomocníkovi (`F1` → *Image formats*) a v
[formats.sk.md](formats.sk.md).

## Nastavenia

Nastavenia sa ukladajú do súboru `sn.toml` (predtým — `config.cfg`, stále sa číta):

- vedľa programu (`sn.exe`, `sn`), ak tam súbor je, — prenosná kópia (zip pre Windows,
  `.tar.gz` pre Linux);
- Windows, priečinok programu nie je zapisovateľný: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (balík `.deb`): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program tam sám ukladá priečinky a režimy panelov, okno a farby — pri ukončení a cez
`Shift+F9`; vaše vlastné riadky (`[keys]`, `[favorites]`, komentáre) nechá bez zmeny. Farby —
`F10` → *Options* → *Colors*. Príklad vlastných riadkov:

```toml
[keys]                      # vlastné klávesy nad štandardnými
"alt+q" = "Quit"

[favorites]                 # obľúbené priečinky ponuky diskov (Alt+F1/Alt+F2);
                            # cesty nižšie sú vzor, nahraďte ich vlastnými
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter spustí súbor v emulátore;
                            # cesta je vzor, uveďte svoj emulátor
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — úplná cesta k súboru

[emulator.ext]              # vlastný emulátor pre príponu
nex = 'C:\Emul\CSpect\CSpect.exe'
```

V reťazci v dvojitých úvodzovkách sa `\` píše ako `\\`; v jednoduchých — tak, ako je. `~` — domovský
priečinok. Chyby v súbore sa zobrazia v spodnom riadku, program použije predvolené hodnoty.
