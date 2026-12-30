# Formáty súborov ZX Spectrum a Sinclair

## Obsah

- [Označenia](#označenia)
- [TR-DOS](#tr-dos)
  - [TRD](#trd)
  - [SCL](#scl)
  - [Hobeta](#hobeta)
  - [FDI](#fdi)
  - [FDD](#fdd)
  - [UDI](#udi)
  - [TD0](#td0)
- [Pásky](#pásky)
  - [TAP](#tap)
  - [TZX](#tzx)
  - [PZX](#pzx)
  - [CSW](#csw)
  - [WAV](#wav)
- [Disky iných systémov](#disky-iných-systémov)
  - [DSK](#dsk)
  - [D80, D40](#d80-d40)
  - [MBD, MBH](#mbd-mbh)
  - [MGT](#mgt)
  - [SAM Coupé](#sam-coupé)
  - [OPD](#opd)
  - [KDI](#kdi)
  - [IS-DOS](#is-dos)
- [Microdrive a Sinclair QL](#microdrive-a-sinclair-ql)
  - [MDR](#mdr)
  - [QL IMG](#ql-img)
  - [MDV](#mdv)
  - [QXL.WIN](#qxlwin)
- [Programy](#programy)
  - [NEX](#nex)
  - [SPG](#spg)
  - [ZX81 .p/.z81](#zx81-pz81)
  - [ZX80 .o](#zx80-o)
- [Cartridge](#cartridge)
  - [IF2 ROM](#if2-rom)
  - [Timex DCK](#timex-dck)
- [Snímky pamäte](#snímky-pamäte)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Nosiče](#nosiče)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Register kontrolných súčtov a kódovaní](#register-kontrolných-súčtov-a-kódovaní)

---

# Označenia

| Označenie | Význam |
|---|---|
| Poradie bajtov | little-endian (nižší bajt ako prvý), ak v oddiele nie je uvedené inak |
| big-endian | len tam, kde je to uvedené v oddiele (polia QL a viacerých ďalších formátov) |
| `+0x0E` | posun od začiatku štruktúry, šestnástkový |
| Veľkosť | desiatková, v bajtoch |
| `#FF`, `0xFF` | šestnástkové čísla |

# TR-DOS

Disk Beta Disk / TR-DOS a jeho kontajnery. Spoločné štruktúry (adresovanie, adresár, typy súborov, systémový sektor) sú opísané raz, v oddiele [TRD](#trd); ostatné formáty tejto rodiny sa naň odvolávajú.

## TRD

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM a iné klony ZX Spectrum s radičom Beta Disk |
| Emulátory | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 a ďalšie |

Surový obraz disku Beta Disk: sektory za sebou. TR-DOS (Technology Research DOS) je hlavný súborový systém klonov Spectrum s Beta Disk. Rovnaký adresár a systémový sektor sa používajú v kontajneroch [FDI](#fdi), [FDD](#fdd), [UDI](#udi), [TD0](#td0); kontajnery sa líšia len spôsobom vyhľadania sektora podľa čísla. Adresár je aj v [SCL](#scl).

**Príznak TRD**

| Príznak | Význam |
|---|---|
| Dĺžka | najmenej `0x900` bajtov |
| Systémový sektor | v sektore 8 stopy 0 (`+0x800`) je platný systémový sektor |
| Prípona | nepoužíva sa |

**Rozloženie**

| Parameter | Význam |
|---|---|
| Posun sektora | `lineárna_stopa × 4096 + sektor × 256` |
| Striedanie strán | stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak ďalej |
| Plný disk | 80 valcov × 2 strany = 160 lineárnych stôp = 655 360 bajtov |
| Orezaný obraz | koniec obrazu môže chýbať; chýbajúce sektory sa považujú za nulové |
| Počet stôp | väčšia z hodnôt „dĺžka súboru zaokrúhlená nahor na 4096“ a hodnoty podľa typu disku (`0x16` → 160, `0x17` a `0x18` → 80, `0x19` → 40) |

**Geometria**

| Čo | Význam |
|---|---|
| Sektor | 256 bajtov, 16 na stope |
| Stôp | 160 lineárnych (80 valcov, 2 strany) alebo 80 (40 valcov) |
| Veľkosť plného obrazu | 655 360 (80×2) alebo 327 680 (40×2) bajtov |
| Prekladanie | žiadne, sektory idú podľa čísel 0…15 |

**Prázdny naformátovaný disk**

| Čo | Význam |
|---|---|
| Obsah | nuly, potom systémový sektor |
| Valcov | 40 alebo 80 |
| Prvý voľný sektor | 0 |
| Prvá voľná stopa | 1 |
| Typ disku | `0x16` pre 80 valcov, `0x17` pre 40 |
| Počet súborov | 0 |
| Voľných sektorov | `(valce × 2 − 1) × 16` (2544 alebo 1264) |
| Príznak TR-DOS | `0x10` |
| Menovka (11 bajtov) | dopĺňa sa medzerami |

### Adresovanie TR-DOS

| Parameter | Význam |
|---|---|
| Lineárna stopa | `valec × 2 + strana` |
| Sektor | 256 bajtov, 16 na stope |
| Číslo sektora v radiči | R = 1…16 |
| Číslo sektora v tabuľkách | 0…15 (R − 1); číslo v zátvorke je R |

### Adresár TR-DOS

Adresár zaberá 8 sektorov (stopa 0, sektory 0–7), po 16 záznamov po 16 bajtov. Najviac 128 záznamov.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | názov | Názov súboru, doplnený medzerami. Prvý bajt 0 — koniec adresára, 1 — súbor zmazaný. |
| +0x08 | 1 | typ | Písmeno typu (pozri tabuľku nižšie). |
| +0x09 | 2 | start | Štartovacia adresa; pri BASICu — celková dĺžka dát (program a premenné). |
| +0x0B | 2 | length | Dĺžka v bajtoch; pri BASICu — dĺžka samotného programu bez premenných. |
| +0x0D | 1 | sectors | Dĺžka súboru v sektoroch. |
| +0x0E | 1 | sektor | Číslo prvého sektora (0–15). |
| +0x0F | 1 | stopa | Číslo prvej lineárnej stopy. |

Súbor zaberá `sectors` sektorov za sebou, počítaných podľa lineárnych pozícií `stopa × 16 + sektor`, teda s prechodom cez hranice stôp.

### Typy súborov TR-DOS

| Typ | Význam | Polia |
|---|---|---|
| `B` | BASIC | `start` — celková dĺžka (program + premenné), `length` — program. Za dátami nasleduje koncovka automatického spustenia `80 AA lo hi` (číslo riadku). |
| `C` | kód | `start` — adresa, `length` — dĺžka. |
| `D` | dáta (pole) | `start` — parameter poľa, `length` — dĺžka. Príznak poľa leží v bajte `+0x09`, teda v nižšom bajte `start`: bit 6 = 1 — číselné pole, 0 — znakové; bajt `+0x0A` sa nepoužíva. |
| `#` | prúd (súbor PRINT) | ako dáta. |
| ľubovoľný iný | — | pole typu uchováva ľubovoľný bajt; ostatné písmená sa vykladajú ako kód. |

V raných implementáciách boli polia BASICu zapísané opačne (`start` — program, `length` — všetko spolu, koncovka za `length`). Takýto súbor sa pozná podľa príznakov: `length > start`, koncovka `80 AA` stojí na `length` a na `start` nie je.

### Systémový sektor TR-DOS

Stopa 0, sektor 8 („sektor 9“); `+0x800` v TRD.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 225 | — | Nepoužíva sa (`+0x00…+0xE0`). |
| +0xE1 | 1 | prvý voľný sektor | Číslo sektora (0–15) na stope z nasledujúceho poľa. |
| +0xE2 | 1 | prvá voľná stopa | Lineárna stopa. |
| +0xE3 | 1 | typ disku | Pozri tabuľku „Typy disku“ nižšie. |
| +0xE4 | 1 | počet súborov | Záznamov v adresári (vrátane zmazaných). |
| +0xE5 | 2 | voľných sektorov | |
| +0xE7 | 1 | príznak TR-DOS | Vždy `0x10`. |
| +0xE8 | 12 | — | Nepoužíva sa (`+0xE8…+0xF3`). |
| +0xF4 | 1 | zmazaných súborov | |
| +0xF5 | 11 | menovka | TR-DOS zobrazuje prvých 8 bajtov; posledné tri sú tlačiteľné ASCII (`0x20–0x7E`). |

**Typy disku (`+0xE3`)**

| Hodnota | Význam |
|---|---|
| `0x16` | 80 stôp, dve strany |
| `0x17` | 40 stôp, dve strany |
| `0x18` | 80 stôp, jedna strana |
| `0x19` | 40 stôp, jedna strana |

**Príznak disku TR-DOS**

| Pole | Podmienka |
|---|---|
| `+0xE3` | v rozsahu `0x16–0x19` |
| `+0xE4` | nie viac ako 142 |
| `+0xE7` | `0x10` |

Správny disk obsahuje najviac 128 súborov. Pri nestandardných zavádzacích diskoch môže byť sektor 9 vynulovaný pri `+0xE7 = 0x10`; adresár potom končí prvým záznamom s prvým bajtom 0 alebo s riadiacim kódom v názve (okrem prvého bajtu 1).

### Zápis v TR-DOS

- Nový súbor sa uloží do prvého voľného sektora (`+0xE1/+0xE2`), záznam sa pridá na koniec adresára, počítadlo voľných sektorov sa zníži.
- Zmazanie nastaví `1` do prvého bajtu názvu a zvýši počítadlo zmazaných.
- Zhutnenie posunie súbory k sebe a odstráni zmazané záznamy.
- Menovka, názov, typ a parametre sa uchovávajú v záznamoch adresára a v systémovom sektore.
- Zhutnený obraz možno orezať pred prvým voľným sektorom (ale nie kratšie ako `0x900`).

### Názvy a kódovanie CP866

- Názvy v TR-DOS, na PC a vo FAT (krátke názvy), v [IS-DOS](#is-dos) sa uchovávajú v CP866.
- Názvy Spectrum — ASCII a sada ZX (`£` na `0x60`, `©` na `0x7F`).

| Kódy | Význam |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Pseudografika |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` a nezlomiteľná medzera |
| `0x00–0x1F`, `0x7F` | Riadiace kódy |

## SCL

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Súbory TR-DOS (Beta Disk) v jednom archíve bez prázdneho miesta |
| Emulátory | UnrealSpeccy, Xpeccy, Fuse a ďalšie |

Archív súborov TR-DOS bez prázdneho miesta: hlavička, záznamy adresára, dáta súborov po celých sektoroch, kontrolný súčet. Typy súborov a polia záznamu — pozri [TRD](#trd).

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatúra | `SINCLAIR`. |
| +0x08 | 1 | počet súborov | 0–255. |
| +0x09 | 14 × N | záznamy | Záznamy súborov, pozri nižšie. |
| za záznamami | súčet `sectors × 256` | dáta | Dáta súborov za sebou, každý zaberá celý počet sektorov. |
| na konci | 4 | kontrolný súčet | Pozri nižšie. |

**Záznam súboru (14 bajtov)** — záznam adresára TRD bez posledných dvoch bajtov (sektor a stopa)

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | názov | Názov TR-DOS, doplnený medzerami. |
| +0x08 | 1 | typ | Písmeno typu. |
| +0x09 | 2 | start | Ako v adresári TR-DOS. |
| +0x0B | 2 | length | Ako v adresári TR-DOS. |
| +0x0D | 1 | sectors | Dĺžka súboru v sektoroch. |

Minimálna dĺžka súboru — `9 + 4` bajtov.

**Kontrolný súčet.** Súčet všetkých predchádzajúcich bajtov súboru (od začiatku do konca dát), 32-bitové číslo little-endian. V časti obrazov je súčet zapísaný o 65 536 menší (chyba starých programov v Pascale, ktoré porovnávali znamienkové 32-bitové čísla).

**Obmedzenia**

- Do 255 súborov (v TRD, FDI a iných obrazoch TR-DOS — do 128).
- Nový súbor sa pridáva na koniec; pri zmazaní sa súbor fyzicky odstráni.

## Hobeta

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Samostatné súbory TR-DOS na PC |
| Prípony | `.$b`, `.$c`, `.$d`, `.$#` (písmeno typu TR-DOS) |

Jeden súbor TR-DOS s 17-bajtovou hlavičkou. Prípona: `.$` a písmeno typu; pri súbore bez hlavičky sa k názvu pridáva `!`. Typy a polia — pozri [TRD](#trd).

Príznak formátu: dĺžka nie menšia ako 17 bajtov a kontrolný súčet hlavičky sedí.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | názov | Názov TR-DOS. |
| +0x08 | 1 | typ | Písmeno typu. |
| +0x09 | 2 | start | Ako v adresári TR-DOS. |
| +0x0B | 2 | length | Ako v adresári TR-DOS. |
| +0x0D | 1 | — | Vždy 0: nižší bajt slova „obsadené bajty“ (`sectors × 256`) v `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Dĺžka v sektoroch (vyšší bajt toho istého slova). |
| +0x0F | 2 | kontrolný súčet | Pozri nižšie. |
| +0x11 | … | dáta | Telo súboru, doplnené nulami do `sectors × 256`. |

**Kontrolný súčet**: z prvých 15 bajtov hlavičky (`h[0]…h[14]`) sa sčíta `257 × h[i] + i`, výsledok modulo 65 536. Ekvivalentný zápis: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Varianty spracovania**

| Program | Osobitosti |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | Pri čítaní súčet nekontroluje; sektory berie z `+0x0D`, ak tam nie je 0, inak z `+0x0E`; chýbajúci koniec tela dopĺňa nulami |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Číta `+0x0D…+0x0E` ako slovo a vyžaduje, aby sa rovnalo `length` zaokrúhlenej nahor na 256 |

---

## FDI

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Disky TR-DOS (Beta Disk), ako aj IS-DOS |
| Programy | UKV Spectrum Debugger, Spectaculator |
| Osobitosť | Uchováva nestandardné čísla a veľkosti sektorov |

Obraz UKV Spectrum Debugger / Spectaculator: hlavička, zoznamy sektorov podľa stôp, dáta. Adresár, systémový sektor a typy súborov TR-DOS — pozri [TRD](#trd).

**Hlavička**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 3 | signatúra | `FDI`. |
| +0x03 | 1 | ochrana proti zápisu | Nie 0 — obraz je chránený proti zápisu. |
| +0x04 | 2 | valce | `valce × strany ≤ 256`. |
| +0x06 | 2 | strany | 2. |
| +0x08 | 2 | posun textu | |
| +0x0A | 2 | posun dát | Základ všetkých posunov dát sektorov. |
| +0x0C | 2 | dĺžka dod. hlavičky | Ďalej začínajú hlavičky stôp. |
| +0x0E | `+0x0C` | dod. hlavička | |

Hneď za ňou idú hlavičky stôp (v poradí `valec × 2 + strana`).

**Hlavička stopy (7 bajtov) a zoznam sektorov**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 4 | posun stopy | Vzhľadom na „posun dát“. |
| +4 | 2 | rezervované | |
| +6 | 1 | počet sektorov `n` | |
| +7 | 7 × n | sektory | Pozri nižšie. |

Záznam sektora (7 bajtov):

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C | Číslo valca. |
| +1 | 1 | H | Číslo strany. |
| +2 | 1 | R | Číslo sektora. |
| +3 | 1 | N | Kód veľkosti: veľkosť `128 << N`. |
| +4 | 1 | príznaky | Príznaky CRC a zmazaných dát. |
| +5 | 2 | posun dát | Vzhľadom na začiatok dát stopy. |

Posun dát sektora v súbore = `posun dát + posun stopy + posun sektora`.

**Osobitosti**

- Sektory TR-DOS majú N = 1 (256 bajtov); sektor sa hľadá podľa `R == číslo + 1`.
- Disk IS-DOS vo FDI: 5 sektorov po 1024 bajtov na stope (číslovanie 1–4 a 9, nadbytočný sektor ako 105 ide posledný). Prvý sektor stopy 0 s veľkosťou 1024 bajtov začína `18 5E`.

## FDD

| Kde sa používa | |
|---|---|
| Počítače | Scorpion ZS-256 a iné klony s Beta Disk |
| Emulátory | Emulátor Scorpion (MOA) |
| Stroje a DOS | Disky TR-DOS |

Obraz emulátora Scorpion (MOA). Adresár, systémový sektor a typy súborov TR-DOS — pozri [TRD](#trd).

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatúra | `SPM DISK`. |
| +0x08 | 22 | — | Pokračovanie reťazca: `SPM DISK (c) 1996 MOA v0.1` a medzery do 30 bajtov. |
| +0x1E | 1 | valce | Počet stôp = `valce × 2`. |
| +0x1F | 1 | strany | 2. |
| +0x20 | 4 | — | Nuly. |
| +0x24 | 4 × počet stôp | tabuľka stôp | Posuny hlavičiek stôp v súbore, po 4 bajty (nižší prvý), v poradí „valec, potom strana“. Zvyčajne je zapísaných 170 záznamov (85 valcov × 2), nadbytočné sú nuly, takže prvá stopa začína na `0x2CC`. |

**Hlavička stopy**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | počet sektorov | 16. |
| +2 | 30 × 8 | záznamy sektorov | 30 záznamov, vyplnených je prvých 16, ostatné sú nuly. |
| +242 | 16 × 256 | dáta | Celá stopa — 4338 bajtov. Dáta sektora sa nachádzajú na posune z jeho záznamu. |

**Záznam sektora (8 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C` — valec, `H` — 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | posun dát | Posun dát tohto sektora v súbore. |

Sektor sa určuje polohou v tabuľke: záznam `s` — sektor `s` (R = `s + 1`). Veľkosť sektora 256 bajtov. Sektor 9 stopy 0 — systémový sektor TR-DOS.

## UDI

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emulátory | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Osobitosť | Surové stopy MFM: hodí sa aj pre chránené disky |

Ultra Disk Image emulátora Unreal Speccy: surové stopy MFM. Adresár, systémový sektor a typy súborov TR-DOS — pozri [TRD](#trd).

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatúra | `UDI!`; `udi!` — komprimovaný variant. |
| +0x04 | 4 | veľkosť | Veľkosť súboru bez záverečného CRC32. |
| +0x08 | 1 | verzia | |
| +0x09 | 1 | max valec | Valcov = hodnota + 1. |
| +0x0A | 1 | max strana | Strán = hodnota + 1 (nie viac ako 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | dod. hlavička | Dĺžka; stopy začínajú na `+0x10 + dod. hlavička`. |

Minimálna dĺžka súboru je 16 bajtov. Stopy idú v poradí „valec, potom strany“. Pre každú:

| Veľkosť | Pole | Popis |
|---|---|---|
| 1 | typ | 0 — MFM. |
| 2 | dĺžka `len` | Bajtov prúdu stopy. |
| `len` | prúd | Surové bajty MFM. |
| `⌈len/8⌉` | mapa | Mapa synchrobajtov. |

Sektory sa v prúde nachádzajú podľa značiek.

| Prvok | Význam |
|---|---|
| Hlavička sektora | `A1 FE C H R N crc crc` |
| Značka dát | `A1 FB` (alebo `F8`–`FA`) do 80 bajtov za hlavičkou |
| Dáta | `128 << N` bajtov |

**CRC32** na konci súboru. Vyskytujú sa tri varianty:

| Variant | Popis |
|---|---|
| Chybný CRC Unreal Speccy | Register sa okolo každého bajtu invertuje a posúva aritmeticky |
| Štandardný CRC-32 | Polynóm `0xEDB88320`, počiatočná hodnota `0xFFFFFFFF` |
| Štandardný, začiatok 0 | To isté, počiatočná hodnota 0 |

## TD0

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programy | Teledisk (Sydex), PC |
| Osobitosť | Obrazy diskov rôznych systémov, aj komprimované (LZHUF) |
| Zdroje | MAME (`td0_dsk.cpp`), fluxfox, a2kit podľa poznámok Dunfielda |

Obraz programu Teledisk (Sydex), vrátane komprimovaného variantu.

**Hlavička (12 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 2 | signatúra | `TD` — bez kompresie, `td` — zvyšok je komprimovaný LZHUF. |
| +0x02 | 1 | číslo zväzku | |
| +0x03 | 1 | kontrolné pole | |
| +0x04 | 1 | verzia | 10…21. |
| +0x05 | 1 | rýchlosť | Bity 0–6 (nie viac ako 2); bit 7 — samostatný príznak. |
| +0x06 | 1 | typ mechaniky | |
| +0x07 | 1 | krok | Bit 7 — je komentár. |
| +0x08 | 1 | príznak DOS | |
| +0x09 | 1 | strany | Nie viac ako 2. |
| +0x0A | 2 | CRC hlavičky | CRC-16 z bajtov `+0x00…+0x09`. |

**Kompresia (`td`)**

| Parameter | Význam |
|---|---|
| Čo je komprimované | Všetko za 12 bajtmi hlavičky |
| Algoritmus | LZHUF (Okumura a Yoshizaki): adaptívne Huffmanovo kódovanie nad LZSS |
| Okno | 4096 bajtov, predvyplnené medzerami |
| Poradie bitov | Čítajú sa od najvyššieho |

**Obsah za hlavičkou**

| Č. | Prvok | Obsah |
|---|---|---|
| 1 | Komentár (ak je v `+0x07` bit 7) | Blok komentára |
| 2 | Stopy po hlavičku s počtom sektorov `0xFF` | Hlavička stopy, potom pre každý sektor hlavička sektora a blok dát |

**Blok komentára**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | CRC-16 | Počíta sa z dĺžky, dátumu a textu. |
| +2 | 2 | `len` | Dĺžka textu. |
| +4 | 1 | rok |  |
| +5 | 1 | mesiac |  |
| +6 | 1 | deň |  |
| +7 | 1 | hodina |  |
| +8 | 1 | minúta |  |
| +9 | 1 | sekunda |  |
| +10 | `len` | text |  |

**Hlavička stopy (4 bajty)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | počet sektorov | `0xFF` — koniec stôp. |
| +1 | 1 | valec |  |
| +2 | 1 | strana | Bit 0. |
| +3 | 1 | CRC | Nižší bajt CRC-16 z prvých troch bajtov. |

**Hlavička sektora (6 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | príznaky | Pozri nižšie. |
| +5 | 1 | CRC | Nižší bajt CRC-16 dát sektora. |

**Blok dát sektora**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | dĺžka | Dĺžka bloku spolu s bajtom spôsobu. |
| +2 | 1 | spôsob | Pozri nižšie. |
| +3 | dĺžka − 1 | dáta |  |

**Spôsoby uloženia dát sektora (prvý bajt bloku)**

| Spôsob | Čo sa uchováva |
|---|---|
| 0 | Dáta tak, ako sú. |
| 1 | Opakovanie: počítadlo (2 bajty) a vzorka z dvoch bajtov. |
| 2 | Postupnosť dvojíc: `k, n`; pri `k = 0` — `n` bajtov tak, ako sú, inak sa vzorka z `2 × k` bajtov opakuje `n` krát. Opakovanie presahujúce veľkosť sektora sa odreže. |

Veľkosť sektora `128 << N` (N nie viac ako 6).

**Príznaky sektora**

| Príznak | Význam |
|---|---|
| `0x02` | Chyba CRC |
| `0x04` | Zmazané dáta |
| `0x10` | Sektor nie je pridelený DOS |
| `0x20` | Žiadne pole dát |

Sektor s `flags & 0x30 ≠ 0` neobsahuje dáta.

**CRC-16 Teledisk**: polynóm `0xA097`, počiatočná hodnota 0, najvyšší bit prvý.

Disk „More Mandy“ (zavádzací sektor `18 05`, sektory po 512 bajtov) — vlastný formát, nie IS-DOS. Pre IS-DOS je potrebný zavádzací sektor `18 5E` medzi sektormi po 1024 bajtov stopy 0.

---

# Pásky

## TAP

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Takmer všetky emulátory ZX Spectrum |

Najjednoduchší formát pásky: reťazec blokov v tvare, v akom ich zapisuje ROM Spectrum. Signatúra neexistuje, prípona `.tap`; súbor sa celý rozkladá na bloky.

**Blok**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | dĺžka `w` | Počet bajtov ďalej (príznak + dáta + kontrolný bajt), `w ≥ 2`. |
| +2 | 1 | príznak | `0x00` — hlavička, `0xFF` — dáta; možné sú aj iné hodnoty. |
| +3 | `w − 2` | dáta | |
| +2+w−1 | 1 | kontrolný bajt | XOR príznaku a všetkých bajtov dát. |

Blok je hlavička, ak je príznak rovný 0 a dát je presne 17 bajtov.

**Hlavička ROM (17 bajtov dát)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | typ | 0 — Program, 1 — Number array, 2 — Character array, 3 — Bytes. |
| +1 | 10 | názov | Doplnený medzerami. |
| +11 | 2 | dĺžka dát | Nasledujúceho bloku. |
| +13 | 2 | parameter 1 | Program: číslo riadku automatického spustenia (viac ako 9999 — bez automatického spustenia); Bytes: štartovacia adresa; pole: názov premennej vo vyššom bajte. |
| +15 | 2 | parameter 2 | Program: dĺžka programu bez premenných; Bytes: pri páskových programoch zvyčajne 32768. |

## TZX

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Spectaculator, Fuse a ďalšie |
| Osobitosť | Presný záznam kazety, vrátane nestandardných zavádzačov |
| Zdroje | Špecifikácia TZX 1.20 (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

Presný záznam kazety: bloky s rôznymi spôsobmi kódovania impulzov.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatúra | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Verzia (1). |
| +0x09 | 1 | minor | Verzia (20 pre TZX 1.20). |
| +0x0A | … | bloky | Bajt ID a telo; dĺžka tela sa určuje podľa ID. |

Minimálna dĺžka súboru je 10 bajtov. Blok s neznámym ID má dĺžku `4 + u32` (ako bloky rozšírenia).

**Bloky (ID, značka, dĺžka tela za ID)**

| ID | Značka | Dĺžka tela |
|---|---|---|
| `#10` | Standard | `4 + u16 na posune 2` (pauza 2, dĺžka 2, dáta) |
| `#11` | Turbo | `0x12 + u24 na 0x0F` |
| `#12` | Pure tone | 4 |
| `#13` | Pulses | `1 + 2·n` (n — bajt 0) |
| `#14` | Pure data | `0x0A + u24 na 7` |
| `#15` | Direct rec | `8 + u24 na 5` |
| `#16` | C64 ROM | `4 + u32` |
| `#17` | C64 turbo | `4 + u32` |
| `#18` | CSW | `4 + u32` |
| `#19` | Generalized | `4 + u32` |
| `#20` | Pause | 2 |
| `#21` | Group start | `1 + n` (n — bajt 0) |
| `#22` | Group end | 0 |
| `#23` | Jump | 2 (i16 vzhľadom na blok) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n — u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (pole dĺžky = 0; pri časti pások je v ňom 4) |
| `#2B` | Signal | 5 (pole dĺžky = 1, úroveň) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + bajt 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 na 0x10` |
| `#40` | Snapshot | `4 + u24 na 1` |
| `#5A` | Glue | 9 |
| iný | Unknown | `4 + u32` |

Bloky `#21`–`#28` riadia poradie prehrávania. Relatívne odkazy `i16` v blokoch Jump, Call seq a Select sa počítajú v blokoch.

Xpeccy+ (`tzxBodySize`) používa rovnaké dĺžky a pravidlo rozšírenia pre neznáme ID. Fuse (libspectrum) nepozná bloky `#16`–`#19`, `#26`, `#27`, `#34` a `#40`.

**Štandardný blok `#10`**

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 2 | pauza po bloku, ms |
| +2 | 2 | dĺžka dát `L` |
| +4 | `L` | blok ako v TAP: príznak, dáta, XOR |

Hlavička a dáta vnútri `#10` sú usporiadané rovnako ako v [TAP](#tap). Obvyklý zápis súboru — dva bloky `#10` (hlavička a dáta) s pauzou 1000 ms.

## PZX

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Fuse a ďalšie |
| Autor formátu | Patrik Rak, verzia 1.0 |
| Osobitosť | Bloky v podstate opisujú impulzy |

Páska Perfect ZX Tape: bloky v podstate opisujú impulzy. Súbor začína blokom `PZXT`, major verzie 1.

**Blok**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 4 | značka | Štyri písmená. |
| +4 | 4 | veľkosť `S` | Počet bajtov ďalej. |
| +8 | `S` | telo | |

**Značky**

| Značka | Názov | Telo |
|---|---|---|
| `PZXT` | Header | major (1), minor (1), potom reťazce v ASCII, každý ukončený nulou: názov, potom dvojice „kľúč, hodnota“. |
| `PULS` | Pulses | Postupnosť impulzov: slovo; ak je bit 15 nastavený — ide o počítadlo opakovaní (bity 0–14), ďalej trvanie. |
| `DATA` | Data | `u32`: bit 31 — začiatočná úroveň, bity 0–30 — počet bitov; `u16` koniec (tail, v taktoch); `u8` p0 a `u8` p1 — počet impulzov v postupnostiach nuly a jednotky; p0 × `u16` trvania pre nulu; p1 × `u16` pre jednotku; dáta `⌈bitov / 8⌉` bajtov. |
| `PAUS` | Pause | `u32`: bit 31 — úroveň, bity 0–30 — trvanie v taktoch (3,5 MHz). |
| `BRWS` | Browse | Text bodu pretáčania. |
| `STOP` | Stop | Zastavenie pásky. |

**Štandardný zápis bloku TAP**

| Blok | Obsah |
|---|---|
| `PULS` | pilot: počítadlo `0x8000 \| n`, 2168, 667, 735; `n` = 8063 pre hlavičku (príznak < 128) a 3223 pre dáta |
| `DATA` | počet bitov = `dĺžka × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, nuly `855, 855`, jednotky `1710, 1710`, dáta bloku TAP |
| `PAUS` | 3 500 000 taktov (1 sekunda) |

## CSW

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum a ďalšie počítače s páskou |
| Autor formátu | Ramsoft, verzie 1.01 a 2.0 |
| Osobitosť | Len dĺžky impulzov, bez delenia na bloky |

Obdĺžnikový signál pásky: dĺžky impulzov vo vzorkách. Signatúra `Compressed Square Wave` + `0x1A`; verzia je v bajtoch `+0x17` (major) a `+0x18` (minor).

**Verzia 1**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x19 | 2 | frekvencia | Vzoriek za sekundu. |
| +0x1B | 1 | kompresia | 1 — RLE. |
| +0x1C | 1 | príznaky | Bit 0 — počiatočná úroveň. |
| +0x1D | 3 | rezerva | Nuly. |
| +0x20 | … | dáta | RLE |

**Verzia 2**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x19 | 4 | frekvencia | Vzoriek za sekundu. |
| +0x1D | 4 | impulzy | Počet impulzov. |
| +0x21 | 1 | kompresia | 1 — RLE, 2 — Z-RLE (RLE zbalené pomocou zlib). |
| +0x22 | 1 | príznaky | Bit 0 — počiatočná úroveň. |
| +0x23 | 1 | rozšírenie `H` | Dĺžka rozšírenia hlavičky. |
| +0x24 | 16 | program | Názov programu, ASCII. |
| +0x34 | `H` | rozšírenie | Preskočí sa. |
| +0x34 + `H` | … | dáta | RLE / Z-RLE |

**RLE.** Bajt je dĺžka impulzu vo vzorkách. Bajt 0: dĺžka sa nezmestila do bajtu, je v nasledujúcich štyroch bajtoch (`u32`).

**Hľadanie blokov ROM.** Dĺžka v taktoch = vzorky × 3 500 000 / frekvencia. Impulzy sa berú po dvojiciach a porovnávajú s pilotom toho istého bloku: pilot 2168 (aspoň 256 impulzov, rýchlosť 80–125 %), synchronizácia 667 + 735, bit 0: 855 + 855, bit 1: 1710 + 1710.

**Turbo bloky.** Ak majú bity po pilote a synchronizácii ROM inú dĺžku, dvojice impulzov sa rozdelia do dvoch skupín. Blok sa prijme, len ak je XOR všetkých bajtov 0, a zapíše sa ako `#11` s nameranými dĺžkami.

## WAV

Zvuková nahrávka: `RIFF`, dĺžka, `WAVE`, potom časti „4 písmená, dĺžka `u32`, dáta“ (nepárna dĺžka sa dopĺňa bajtom).

`fmt `: `+0` druh (1 PCM, 3 float, `$FFFE`: druh je v prvých dvoch bajtoch GUID na `+24`), `+2` kanály, `+4` frekvencia (`u32`), `+14` bitov na vzorku. `data`: vzorky; 8 bitov bez znamienka (stred 128), ostatné so znamienkom. Dĺžka 0 alebo väčšia ako súbor znamená dáta do konca súboru.

**Impulzy.** Stred a rozkmit signálu sa berú v okolí ±1,5 ms. Zmena úrovne sa počíta, keď signál prejde za stred o časť rozkmitu; jej okamih je prechod stredom s presnosťou na časť vzorky. Potom sa bloky hľadajú ako v [CSW](#csw).

---

# Disky iných systémov

## DSK

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum +3 a +2A; Amstrad CPC; Amstrad PCW (formát 3) |
| Emulátory a nástroje | CPCEMU, emulátory CPC a +3; SAMdisk a HxCFloppyEmu vytvárajú Extended DSK |

Obraz disku Amstrad CPC / ZX Spectrum +3 vo formáte CPCEMU (`MV - CPCEMU`) alebo Extended (`EXTENDED CPC DSK`). Je to kontajner: vnútri je súborový systém +3DOS (variant CP/M 2.2) alebo iné rozloženie (SAM Coupé, KDI).

Signatúra: začiatok `MV - CPC` (prvých 8 bajtov) alebo `EXTENDED CPC DSK` (prvých 16).

### Kontajner

**Blok Disk-Info (256 bajtov, `+0x00`)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 34 | signatúra | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` alebo `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | tvorca | Názov programu. |
| +0x30 | 1 | valce | |
| +0x31 | 1 | strany | |
| +0x32 | 2 | veľkosť stopy | Len CPCEMU: celková veľkosť stopy s blokom Track-Info (rovnaká pre všetky). |
| +0x34 | valce × strany | veľkosti stôp | Len Extended: vyšší bajt veľkosti (veľkosť = hodnota × 256, 0 — stopa nie je naformátovaná). Nie viac ako 204 záznamov. |

Stopy idú v poradí „valec, strana“.

**Blok Track-Info (256 bajtov pred dátami stopy)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 12 | signatúra | `Track-Info\r\n`. |
| +0x10 | 1 | stopa | Číslo valca. |
| +0x11 | 1 | strana | |
| +0x12 | 2 | — | V Extended — rýchlosť a režim zápisu. |
| +0x14 | 1 | kód veľkosti | N pre formátovanie. |
| +0x15 | 1 | počet sektorov | Nie viac ako 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | bajt-výplň | |
| +0x18 | 8 × n | zoznam sektorov | Pozri nižšie. |

**Záznam sektora (8 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | dĺžka dát | Skutočná dĺžka dát (len v Extended) |

| Parameter | Význam |
|---|---|
| Veľkosť sektora | CPCEMU — `128 << N` (N ≤ 8); Extended — pole dĺžky |
| Poradie dát | Dáta sektorov ležia za sebou za Track-Info v poradí zoznamu |

**Prázdny disk +3 (40 × 1)**

| Parameter | Význam |
|---|---|
| Stôp × strán | 40 × 1 |
| Sektory | 9, R = 1…9 po 512 bajtov (N = 2) |
| GAP#3 | `0x2A` |
| Výplň | `0xE5` |
| Veľkosť stopy | `0x1300` (256 + 9 × 512) |
| Veľkosť súboru | 194 816 bajtov |
| Záznam formátu v zavádzacom sektore | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, jedna strana, 40 stôp, 9 sektorov, N = 2, 1 rezervovaná stopa, blok 1 KB, 2 bloky adresára, GAP `2A`/`52`) |
| Voľné | 173 KB |

Bajt 15 záznamu formátu je „checksum fiddle byte“: ak je súčet všetkých 512 bajtov sektora rovný 3 modulo 256, disk +3 sa považuje za zavádzací (DOS BOOT číta sektor na `FE00h` a vstupuje na `FE10h`; príručka +3, kap. 8, č. 27; seasip.info „Amstrad CP/M disc formats“).

### Súborový systém +3DOS

**Záznam o formáte disku** (špecifikácia, 10 bajtov) leží v sektore s najnižším číslom (min R) stopy 0 strany 0. Ak je jeho prvý bajt `0xE5`, platí štandardný záznam +3.

| Posun | Pole | Prípustné hodnoty |
|---|---|---|
| +0 | typ formátu | 0 (+3, Amstrad) alebo 3 (PCW, dve strany). |
| +1 | strany (bity 0–1) | 0 — jedna strana; 1 — dve, striedajú sa; 2 — dve, postupne (PCW: strana 0 smerom von, strana 1 späť). Bit 7 — dvojitá hustota stôp (double track). |
| +2 | stôp na stranu | 1…83 |
| +3 | sektorov na stope | 1…18 |
| +4 | kód veľkosti sektora | 2 (512 bajtov) |
| +5 | rezervovaných stôp | |
| +6 | posun bloku (BSH) | 1…4: blok `128 << hodnota` bajtov |
| +7 | blokov pre adresár | nie 0 a menej ako všetkých blokov |
| +8, +9 | GAP čítania/zápisu a formátovania | |

Formát disku sa určuje podľa najmenšieho R na stope 0 strane 0.

| Minimálne R | Formát |
|---|---|
| `0xC1` | CPC Data (žiadne rezervované stopy) |
| `0x41` | CPC System (2 rezervované stopy) |
| inak | Podľa záznamu o formáte |

Formát CPC: do 40 stôp, 9 sektorov po 512 bajtov, blok 1024 bajtov, adresár 2 bloky. Prvý bajt záznamu `EB`/`E9` (skok PC/MSX) alebo `SDOS` na posune 204 (MDOS) znamená, že disk nie je +3.

Odvodené veličiny:

| Veličina | Výpočet |
|---|---|
| Blokov | `(stôp × počet strán − rezervované) × sektorov × 512 / veľkosť bloku`. |
| Ukazovatele blokov | Ak je blokov viac ako 255 — 8 ukazovateľov po 2 bajty v zázname, inak 16 po 1 bajte. |
| Záznamov adresára | `blokov adresára × veľkosť bloku / 32`. |
| EXM | `(ukazovateľov × veľkosť bloku / 16384) − 1`; záber záznamu nie menší ako 16 KB. |

**Záznam adresára (32 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | používateľ | 0…15 — súbor; `0xE5` — zmazaný; ostatné — nie súbor. |
| +1 | 8 | názov | 7 bitov; bit 7 — atribúty. |
| +9 | 3 | prípona | 7 bitov; bit 7 — atribúty (R/O, SYS, archívny). |
| +12 | 1 | EX | Nižších 5 bitov — číslo logického extentu. |
| +13 | 1 | S1 | Nepoužíva sa. |
| +14 | 1 | S2 | Nižších 6 bitov — vyššia časť čísla extentu: extent = `S2 × 32 + EX`. |
| +15 | 1 | RC | Počet záznamov po 128 bajtov v poslednom extente (nie viac ako 0x80). |
| +16 | 16 | bloky | Čísla blokov (bajty alebo slová); nulové sa preskakujú. |

Súbor — záznamy jedného používateľa, názvu a prípony, usporiadané podľa extentu. Fyzický záznam pokrýva `EXM + 1` logických extentov. Veľkosť súboru: `(extent posledného záznamu × 128 + RC) × 128`, ale nie viac, než je blokov.

**Hlavička PLUS3DOS (128 bajtov) na začiatku súboru**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 8 | signatúra | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | vydanie | 1. |
| +10 | 1 | verzia | 0. |
| +11 | 4 | veľkosť súboru | Spolu s hlavičkou. Nie menej ako 128. |
| +15 | 1 | typ | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | dĺžka | Dát. |
| +18 | 2 | parameter 1 | Automatické spustenie riadku (Program) / štartovacia adresa (Code) / názov poľa. |
| +20 | 2 | parameter 2 | Program: dĺžka bez premenných; Code: pri páskových programoch 32768. |
| +22 | 105 | — | Nepoužíva sa, nuly. |
| +127 | 1 | kontrolný súčet | Súčet bajtov `+0…+126` modulo 256. |

**Hlavička AMSDOS (Amstrad CPC), 128 bajtov.** Súbor bez hlavičky PLUS3DOS môže mať hlavičku AMSDOS.

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 1 | používateľ (0…15) |
| +1 | 8 | názov |
| +9 | 3 | prípona (bajty 1–11 — tlačiteľné ASCII, bit 7 sa ignoruje) |
| +18 | 1 | typ: bity 1–3 — 0 BASIC, 1 binárny, 2 obrazovka, 3 ASCII; bit 0 — ochrana |
| +21 | 2 | adresa zavedenia |
| +24 | 2 | logická dĺžka |
| +26 | 2 | vstupný bod |
| +64 | 3 | dĺžka súboru (24 bitov) |
| +67 | 2 | kontrolný súčet: súčet bajtov `+0…+66` (16 bitov); nulová hlavička sa nepočíta |

**Zápis súboru.** Dáta: hlavička PLUS3DOS (ak je) + dáta, dopĺňajú sa do záznamu 128 bajtov bajtom `0x1A`; zvyšok bloku sa vyplní `0xE5`. EX a S2 uchovávajú vyšší logický extent, ktorý záznam dosahuje; RC — počet záznamov v ňom. Zmazanie nastaví `0xE5` do bajtu používateľa všetkých záznamov súboru.

**Ochrana proti kopírovaniu.** Nepravidelné rozloženie stôp, ukazovatele mimo disku, jeden blok u dvoch súborov, jeden extent dvakrát — príznaky ochrany; takéto disky nemajú obvyklý adresár.

## D80, D40

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s Didaktik 40/80, Didaktik Gama a Didaktik M |
| Stroje a DOS | Didaktik 80 a Didaktik 40 so systémom MDOS (Česko, Slovensko) |
| Zdroj | Kniha „Rutiny ROM D40“ (George K., Proxima, 1993) |

Disky Didaktik 80 a Didaktik 40 so systémom MDOS.

| Parameter | Význam |
|---|---|
| Signatúra | `SDOS` na posune 204 zavádzacieho sektora |
| Počet sektorov | od 15 do 1705 |
| Veľkosť obrazu | `sektorov × 512` (368 640 pre 40 × 2 × 9, 737 280 pre 80 × 2 × 9) |
| Prípony | `d80`, `d40`; obraz môže byť orezaný na celý počet sektorov od 14 do 1705 |

**Rozloženie.** Sektor 512 bajtov. Logický sektor `n` leží v súbore na posune `n × 512`; strany sa striedajú podľa valcov.

| Logické sektory | Účel |
|---|---|
| 0 | Zavádzací sektor. |
| 1–5 | FAT (5 sektorov). |
| 6–13 | Adresár: 128 záznamov po 32 bajtov. |
| 14… | Dáta súborov. |

**Zavádzací sektor**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x80 | 8 | záznam jednotky A | Pozri „Záznam jednotky“ nižšie. |
| +0x8C | 8 | záznam jednotky B | to isté pre druhú jednotku. |
| +0xB0 | 8 | záznam formátu | Ako jednotka A: značka. |
| +0xB1 (177) | 1 | príznaky formátu | Bit 4 — dve strany; bit 3 — naformátovaný na Didaktik 40; bit 2 pri 80-stopových. |
| +0xB2 (178) | 1 | stôp na stranu | |
| +0xB3 (179) | 1 | sektorov na stope | |
| +0xB4 (180) | 1 | | 0. Kópia formátu v `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | menovka | Názov disku. |
| +0xCA (202) | 2 | náhodný identifikátor | Odlišuje disky s rovnakým názvom. |
| +0xCC (204) | 4 | `SDOS` | Signatúra. |

**Záznam jednotky (8 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | značka | `0x81` — jednotka, ktorá disk naformátovala. |
| +1 | 1 | príznaky |  |
| +2 | 1 | stôp |  |
| +3 | 1 | sektorov | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | príznaky |  |
| +6 | 1 | stôp |  |
| +7 | 1 | sektorov |  |

Spolu sektorov: `stôp × strán × sektorov`; nie viac ako 1705 (5 × 341 záznamov FAT) a viac ako 14.

**FAT (12 bitov, jeden záznam na logický sektor).** V každom sektore FAT je 341 záznamov. Dvojica susedných záznamov A, B zaberá 3 bajty: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. Posledný (341.) záznam sektora zaberá posledné dva bajty, nižšia polovica bajtu 511 sa nepoužíva (na skutočných diskoch `0xD`). Záznam `n` leží v sektore `1 + n / 341`.

| Hodnota | Význam |
|---|---|
| `0x000` | Voľný sektor. |
| `0x002`…`0xBFF` | Nasledujúci sektor reťazca. |
| `0xC00` | Jediný sektor prázdneho (nulovej dĺžky) súboru. |
| `0xDDD` | Rezervovaný: zavedenie, FAT, adresár a sektory za koncom disku. |
| `0xDFF` | Sektor označený pri formátovaní ako chybný. |
| `0xE00`–`0xFFF` | Posledný sektor súboru: `0xE00 + (dĺžka % 512)`. |

**Záznam adresára (32 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 1 | typ | `P` program, `B` bajty, `N` číselné pole, `C` znakové pole, `S` snímka, `Q` postupnosť; `0xE5` — zmazaný. Pripúšťa sa ľubovoľné tlačiteľné ASCII (`0x21–0x7E`). |
| +0x01 | 10 | názov | Doplnený nulami. |
| +0x0B | 2 | dĺžka (nižších 16 bitov) | |
| +0x0D | 2 | parameter 1 | Štart; pri `P` — riadok automatického spustenia. |
| +0x0F | 2 | parameter 2 | Pri `P` — dĺžka bez premenných. |
| +0x11 | 2 | prvý sektor | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | atribúty | Bity HSPARWED (bit 7 — H … bit 0 — D). Pri nových súboroch `0x0F` (R, W, E, D). |
| +0x15 | 1 | dĺžka (vyšší bajt) | Spolu 24 bitov. |
| +0x16 | 10 | — | Nepoužíva sa (`0xE5`). |

Záznam celý z `0xE5` alebo celý z núl — nepoužitý.

**Zápis súboru.** Nový súbor zaberie nižšie voľné sektory (`FRBLOCK` v MDOS). Posledný sektor dostane hodnotu `0xE00 + (dĺžka % 512)`, prázdny súbor — jeden sektor s hodnotou `0xC00`. Dáta posledného sektora sa dopĺňajú nulami. Zmazanie nastaví `0xE5` do typu.

**Prázdny disk**

| Parameter | Význam |
|---|---|
| Typy | D40 (40 stôp, 360 KB) alebo D80 (80 stôp, 720 KB) |
| Strany, sektorov na stope | Dve strany, 9 sektorov |
| Zavádzací sektor | Záznam jednotky A so značkou `0x81`, jednotky B s iným typom; menovka; dva náhodné bajty; `SDOS` |
| Sektory 0–5 | Nulové |
| FAT | Nižšia polovica posledného bajtu každého sektora `0xD`; záznamy `0xDDD` pre sektory 0–13 a pre všetky za koncom disku |
| Posledný bajt sektora FAT | `0x0D`, ak je posledný záznam sektora voľný, a `0xDD`, ak je to `0xDDD`: tak to vychádza v poslednom sektore FAT pri D80 a v troch posledných pri D40 |
| Adresár a dáta | Vyplnené `0xE5` |

MDOS nemá pre FAT kontrolný súčet.

## MBD, MBH

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s MB-02 a MB-02+ |
| Stroje a DOS | Radič MB-02 (a MB-03), systém BS-DOS |

Systém BS-DOS radiča MB-02 (a MB-03).

| Prípona | Čo |
|---|---|
| `.mbd` | Obraz diskety: sektory po 1024 bajtov, číslované od 0 v poradí, v akom ležia v súbore. Veľkosť súboru sa rovná `stôp × strán × sektorov × 1024` |
| `.mbh` | Obraz pevného disku: rad slotov po 2 MiB (2 097 152 bajtov), každý — disk `.mbd`, doplnený bajtom `0xFF`. Veľkosť je násobkom 2 MiB |

**Zavádzací sektor (slot 0; hodnoty — slová little-endian, okrem vyznačených)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 2 | skok (JR) | Na zavádzací kód; na nových diskoch `18 7E`. |
| +0x02 | 2 | signatúra | `80 02`. |
| +0x04 | 2 | stôp | Nie 0. |
| +0x06 | 2 | sektorov na stope | Nie 0. |
| +0x08 | 2 | strán | 1 alebo 2. |
| +0x0A | 2 | sektorov v klastri | 1. |
| +0x0C | 2 | prvý sektor zoznamu adresárov | |
| +0x0E | 2 | sektorov FAT (jedna kópia) | 1…4. |
| +0x10 | 2 | dĺžka FAT v bajtoch | `⌈dĺžka / 1024⌉` sa rovná predchádzajúcemu poľu; nie menej ako `2 × počet sektorov`. |
| +0x12 | 2 | prvý sektor FAT, kópia 1 | |
| +0x14 | 2 | prvý sektor FAT, kópia 2 | |
| +0x16 | 4 | konštanty | Účel nie je známy; zvyčajne `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | sektory 2–4 FAT, kópia 1 | Čísla sektorov (po bajtoch); na novom disku `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | sektory 2–4 FAT, kópia 2 | Na novom disku `07`, `08`, `09`. |
| +0x20 | 6 | konštanty | Účel nie je známy; zvyčajne `00 01 01 00 00 00`. |
| +0x26 | 26 | menovka disku | |
| +0x40 | 32 | náhodné bajty | Identifikátor disku. |

Sektory FAT a zoznamu adresárov ležia na disku (od sektora 2); celkový počet sektorov nie je väčší ako slot (2 MiB).

**FAT.** Jedno slovo na logický sektor (počet slov sa rovná počtu sektorov). Pre sektory 0 a 1 záznamy nie sú: slovo 0 nesie kontrolný bajt, slovo 1 — `0xFF00`.

- Kontrolný bajt — vyšší bajt slova 0 (bajt 1 tabuľky) — súčet bajtov tabuľky od posunu 2 po dĺžku FAT modulo 256. Kópie FAT sú dve.
- Hodnota slova FAT:

| Slovo | Význam |
|---|---|
| `0x0000` | Voľný |
| `0xFFFF` | Za koncom disku |
| Bit 15 | Obsadený |
| Bit 15 a bit 14 nastavené | Bity 0–13 dávajú nasledujúci sektor reťazca |
| Bit 14 vynulovaný | Posledný sektor: bity 0–13 dávajú počet obsadených bajtov v ňom (1…1024) |

**Zoznam adresárov.** Reťazec sektorov od `+0x0C`; na každé číslo adresára 4 bajty.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | príznaky | Bit 7 — adresár existuje |
| +1 | 1 | — | Účel nie je známy (pri koreni na novom disku `0x06`) |
| +2 | 2 | prvý sektor | Bity 0–13 — prvý sektor adresára |

Čísla 0…255; 0 — koreň.

**Adresár.** Reťazec sektorov po 32 záznamov po 32 bajtov. Slot 0 — hlavička samotného adresára.

| Posun | Veľkosť | Pole (slot 0) |
|---|---|---|
| +0 | 1 | príznaky `0x80` |
| +1 | 2 | čas (slovo MS-DOS) |
| +3 | 2 | dátum (slovo MS-DOS) |
| +5 | 1 | číslo nadradeného adresára (adresár rovnajúci sa sám sebe — najvyšší) |
| +6 | 26 | názov adresára |

Záznamy súborov (sloty 1…):

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | príznaky | Bit 7 — záznam obsadený; bit 5 — pásková hlavička je správna; bit 4 — je telo. Bit 7 vynulovaný — zmazaný. |
| +1 | 2 | čas | Slovo MS-DOS. |
| +3 | 2 | dátum | Slovo MS-DOS. |
| +5 | 17 | pásková hlavička | Pozri nižšie. |
| +22 | 2 | adresa | Odkiaľ je telo uložené (pri programoch `PROG`, `0x5CCB`). |
| +24 | 4 | dĺžka tela | 32 bitov. |
| +28 | 1 | príznak bloku tela | `0xFF`. |
| +29 | 1 | atribúty | Na známych diskoch 0. |
| +30 | 2 | prvý sektor | |

**Pásková hlavička v zázname (17 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +5 | 1 | typ | 0–3. |
| +6 | 10 | názov |  |
| +16 | 2 | dĺžka |  |
| +18 | 2 | parameter 1 |  |
| +20 | 2 | parameter 2 |  |

Záznam zo samých núl — prázdny slot. Súbor sa číta podľa reťazca FAT; súčet „(sektorov − 1) × 1024 + bajtov v poslednom“ sa rovná dĺžke v adresári. Názov súboru — do 10 bajtov, názov adresára — do 26.

**Prázdna disketa**

| Parameter | Význam |
|---|---|
| Veľkosť | 82 stôp × 2 strany × 11 sektorov = 1804 sektorov (1 847 296 bajtov) |
| Zavádzací sektor | `18 7E 80 02`, geometria, konštanty, menovka, 32 náhodných bajtov |
| FAT | Sektory 2–5 (kópia 1) a 6–9 (kópia 2), po 4 sektory, dĺžka `0x1000` |
| Zoznam adresárov | Sektor 10 |
| Koreňový adresár | Sektor 11, názov `..noname..` |
| Sektory za koncom disku vo FAT | `0xFFFF` |
| Zvyšok obrazu | Nuly |

## MGT

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s +D alebo DISCiPLE; SAM Coupé |
| Stroje a DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); rovnaké rozloženie má SAM Coupé (SAMDOS, MasterDOS) — pozri [SAM Coupé](#sam-coupé) |
| Emulátory | Fuse (+D, DISCiPLE), SimCoupé |

Disky +D (MGT) a DISCiPLE (G+DOS). Veľkosť obrazu — 819 200 bajtov (80 stôp × 2 strany × 10 sektorov × 512), prípona `mgt`.

**Rozloženie**

| Čo | Význam |
|---|---|
| Súbor | Stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak ďalej. |
| Adresa sektora | Bajt stopy: nižších 7 bitov — valec 0–79, bit 7 — strana 1; sektor 1–10. |
| Posun v obraze | `((valec × 2 + strana) × 10 + sektor − 1) × 512`. |
| Adresár | Strana 0, stopy 0–3: 40 sektorov, 80 záznamov po 256 bajtov, dva v sektore. |
| Dáta | Strana 0 stopy 4–79 (760 sektorov), potom celá strana 1 (800): 1560 sektorov. |
| Sektor dát | 510 bajtov súboru a dva bajty väzby: nasledujúca stopa, nasledujúci sektor (0, 0 — koniec reťazca). |

Alokačná tabuľka neexistuje: obsadenosť je zjednotenie 195-bajtových máp sektorov všetkých záznamov adresára. Počet sektorov súboru — od 1 do 1560.

**Záznam adresára (256 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | typ | Bity 0–4 — typ; bit 6 — ochrana; bit 7 — skrytý; 0 — záznam je voľný. |
| +1 | 10 | názov | Doplnený medzerami. |
| +11 | 2 | počet sektorov | big-endian. |
| +13 | 1 | prvá stopa | |
| +14 | 1 | prvý sektor | |
| +15 | 195 | mapa sektorov | Bit 0 bajtu 15 — stopa 4 sektor 1 strany 0; poradie bitov — nižší prvý, potom sektory v poradí dátovej oblasti. |
| +210 | 46 | podľa typu | Pozri nižšie. |

Pre typy s hlavičkou (1 BASIC, 2 a 3 polia, 4 CODE, 7 SCREEN$) bajty `+211…+219` duplikujú 9-bajtovú hlavičku, ktorá leží na začiatku prvého sektora súboru:

| Posun záznamu | Veľkosť | Pole | BASIC | pole | CODE |
|---|---|---|---|---|---|
| +211 | 1 | typ páskovej hlavičky | | | |
| +212 | 2 | dĺžka | áno | áno | áno |
| +214 | 2 | štart | 23755 | | áno (`param1`) |
| +216 | 2 | | dĺžka bez premenných (`param2`) | názov poľa (`param1`) | nepoužíva sa (`0xFFFF`, ako G+DOS) |
| +218 | 2 | | automatické spustenie (`param1`) | nepoužíva sa | adresa automatického spustenia |

Registre snímok sa uchovávajú v `+220…+241`. Dĺžka snímky: 49 152 (48K) alebo 131 073 (128K) bajtov.

**Typy súborov**

| Kód | Názov |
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

Typy 14 a 15 nie sú definované. SCREEN$ — 6912 bajtov na adrese 16384.

**Hlavička SAM (9 bajtov na začiatku prvého sektora súboru)**

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 1 | typ |
| +1 | 2 | dĺžka modulo 16384 |
| +3 | 2 | posun štartu |
| +5 | 2 | `FF FF` |
| +7 | 1 | dĺžka v stránkach |
| +8 | 1 | štartovacia stránka |

| Čo | Význam |
|---|---|
| Dĺžka súboru SAM podľa záznamu adresára | `bajt +239 × 16384 + (slovo +240 & 0x3FFF)` |
| Riadok automatického spustenia SAM BASIC | Slovo na posune záznamu `+243`, ak bajt `+242` nie je `0xFF` a samotné slovo nie je `0xFFFF` |

Pre typy 1, 2, 3, 4, 7 a typy SAM je prvých 9 bajtov dát súboru hlavička. Pre ostatné typy je súbor celý reťazec sektorov.

**Osobitosti**

- Pri +D je záznam 0 obyčajný súbor; pri MasterDOS jeho bajty 210–219 uchovávajú názov disku.
- Ak bajt 255 záznamu 0 nie je 0, adresár je dlhší ako 4 stopy (MasterDOS, Betados): dodatočné stopy ležia tam, kde mapy sektorov.

## SAM Coupé

| Kde sa používa | |
|---|---|
| Počítače | SAM Coupé |
| Stroje a DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emulátory | SimCoupé (kontajner SAD) |
| Nástroje | SAMdisk a HxCFloppyEmu vytvárajú Extended DSK |

Disky SAM Coupé (SAMDOS, MasterDOS) sú usporiadané ako [MGT](#mgt): 80 stôp × 2 strany × 10 sektorov × 512, adresár SAMDOS. Kontajnery môžu byť zbalené gzipom.

| Kontajner | Príznak | Rozloženie |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 bajtov, adresár SAM/+D | Stopy so stranami, ako v MGT. |
| `.sad` (SimCoupé) | Začiatok `Aley's disk backup` | Hlavička 22 bajtov, 819 200 bajtov sektorov: strana 0 (stopy 0–79), potom strana 1. |
| Extended DSK (CPCEMU) | Signatúra DSK, rozloženie SAM | Sektory sa berú z DSK. |

**SAD**

| Posun | Veľkosť | Pole |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | strán (2) |
| +0x13 | 1 | stôp (80) |
| +0x14 | 1 | sektorov na stope (10) |
| +0x15 | 1 | veľkosť sektora / 64 (8 = 512 bajtov) |
| +0x16 | 819 200 | sektory: posun stopy `(strana × 80 + valec) × 5120`, sektory v poradí |

Veľkosť súboru — `22 + 819 200`.

**Rozloženie SAM v DSK**

| Podmienka | Význam |
|---|---|
| Strany | Jedna alebo dve |
| Stopy 0–3 strany 0 | Aspoň na jednej z nich sú sektory s R = 1…10 po 512 bajtov |
| Dodatočne (jedno z dvoch) | Počet valcov nie menší ako 70; alebo prvý sektor adresára vyzerá ako adresár SAM: každý z prvých dvoch záznamov je voľný alebo so známym typom 1–31 a tlačiteľným 10-znakovým názvom, aspoň jeden je obsadený |
| Ostatné stopy | Môžu byť akékoľvek (ochrana proti kopírovaniu, nenaformátované stopy) |

Podmienka podľa počtu valcov odlišuje disk SAM od chráneného disku +3 s rovnakým rozložením (napríklad Final Fight — 45 stôp). Ak v Extended DSK chýbajú stopy alebo sektory, chýbajúce sektory sa považujú za nulové.

Súbor SAM (SAM BAS, SAM CODE, SAM SCR$ atď.) sa uchováva s 9-bajtovou hlavičkou (pozri [MGT](#mgt)).

## OPD

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s Opus Discovery |
| Stroje a DOS | Opus Discovery (Opus Supplies, 1984) |
| Emulátory | Fuse |
| Prípony | `.opd`, `.opu` |
| Zdroje | `opus.rs` z dskmanager-rust (vzorec posunu sektora, záznamy adresára, značka konca) |

Disky Opus Discovery (Opus Supplies, 1984).

| Parameter | Význam |
|---|---|
| Veľkosť | Celý počet stôp po 18 sektorov po 256 bajtov (nie viac ako 4096 stôp) |
| Záznam disku | Na začiatku adresára na posune `+0x100` leží záznam `FF 00 00 00 nn 00 …`, kde `nn` je posledný sektor adresára, 1…15 |

**Veľkosti**

| Stôp × strán | Veľkosť, bajtov |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Zavádzací sektor (sektor 0 obrazu, 256 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `18 05` | JR na zavádzací kód. |
| +2 | 1 | stôp na stranu | |
| +3 | 1 | sektorov na stope | 18. |
| +4 | 1 | príznaky | `0x40` — sektory po 256 bajtov; `0x10` — dve strany. |
| +5 | 2 | identifikátor disku | Dva bajty. |
| +7 | 24 | zavádzač geometrie | Stály. |
| ďalej | | `FF` | Do konca sektora. |

Geometria sa berie z `+2` a bitu `0x10` príznakov; je správna, ak sa `stôp × strán × 4608` rovná veľkosti súboru.

**Logické sektory.** Adresár a súbory sa adresujú logickými sektormi `n`; fyzický `s = n + 1` (za zavádzacím sektorom). Idú po všetkých stopách strany 0, potom po strane 1, a v súbore obrazu ležia strany každej stopy vedľa seba. Posun v súbore:

`((stopa × strán + strana) × 18 + sektor_na_stope) × 256`, kde `strana = s / (stôp × 18)`, `stopa = (s / 18) mod stôp`, `sektor_na_stope = s mod 18`.

Na jednej strane je to jednoducho `s × 256`.

**Adresár.** Od logického sektora 0: záznamy po 16 bajtov.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | bajtov v poslednom sektore − 1 | Len nižší bajt, vyšší 0. |
| +2 | 2 | prvý sektor | |
| +4 | 2 | posledný sektor | |
| +6 | 10 | názov | |

- Záznam 0 — samotný disk: názov — menovka, slová `00FF`, `0000` (prvý sektor) a posledný sektor adresára (6 na plnom disku: 7 sektorov, 111 súborov; 3 alebo 1 na malých).
- Názov začínajúci sa `E5` (alebo záznam z jedného opakujúceho sa bajtu) — voľný záznam.
- Záznam s posledným sektorom `FFFF` — značka konca: za súbormi adresár obsahuje `FF 00 nn nn FF FF` a menovku (počet sektorov disku v poli prvého sektora; značiek môže byť viac).
- Záznamy súborov idú husto, v poradí prvých sektorov; voľné miesto — medzery medzi súbormi. Súbor je súvislý, veľkosť spolu s hlavičkou `(posledný − prvý) × 256 + slovo0 + 1`.
- Záznam patrí disku, ak `slovo0 < 256`, prvý sektor nie je menší ako počet sektorov adresára, prvý nie je väčší ako posledný a posledný je vnútri disku.
- Alokačná tabuľka neexistuje.
- Na niektorých diskoch (Scene+ 056) je prvý sektor adresára prepísaný kópiou zavádzacieho sektora: prvé 2 bajty `18 05`, sektor 0 sa rovná sektoru 1; adresár sa potom číta od druhého sektora, menovka sa berie zo značky konca.

**Hlavička súboru (7 bajtov).** Súbory z BASICu začínajú páskovou hlavičkou:

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 1 | typ: 0 program, 1 číselné pole, 2 znakové pole, 3 kód |
| +1 | 2 | dĺžka dát |
| +3 | 2 | parameter 1: riadok automatického spustenia (program) alebo adresa (kód) |
| +5 | 2 | parameter 2: dĺžka programu bez premenných |

Hlavička je správna, ak je typ 0–3 a dĺžka sa rovná počtu dát (alebo je o 1 menšia). Inak je súbor bez hlavičky (text Tasword, PRINT#, nastavenia, výpisy BASICu). Program bez automatického spustenia nesie riadok `0x8000` a vyšší.

## KDI

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s Kempston Disk Interface |
| Stroje a DOS | Kempston Disk Interface (tiež Sandy DISCO / FDD), systém KDOS; disky Watford SP-DOS sú usporiadané rovnako |
| Zdroj | `disk-kdos.js` emulátora ZX-M8XXX |

Disky Kempston Disk Interface (KDOS).

**Kontajner**

| Parameter | Význam |
|---|---|
| Formát | Extended DSK (tvorcovia SAMdisk, HxCFloppyEmu), pozri [DSK](#dsk) |
| Stôp × strán | 80 × 2 |
| Sektory | 10 po 512 bajtov, čísla sektorov R = 0…9 (od nuly), C — stopa, H — strana |
| Nadbytočné stopy | Po 80 stopách môžu ležať nadbytočné (v jednej vzorke 83) |
| Počet blokov | `min(valcov, 80) × 10` |

**Príznaky KDI**

| Príznak | Význam |
|---|---|
| Stopa 20 strany 0 | Obsahuje sektory R = 0…9 po 512 bajtov |
| Sektor 0 stopy | Záznam disku (podmienky nižšie) |

| Záznam disku (sektor 0) | Podmienka |
|---|---|
| Prvé tri bajty | Nuly |
| Bitová mapa blokov | Sú obsadené bloky 200–204 a bajt hneď za mapou (`+0xC4`, „bloky“ 800…807) sa rovná `FF` |
| Prvý sektor adresára (R = 1) | Skladá sa zo záznamov: celý `A5`, alebo celý nuly, alebo `00 00` a typ nie väčší ako 3 v bajte 2; prvý záznam celý `A5` alebo typ nie väčší ako 3 |

**Bloky**

| Parameter | Význam |
|---|---|
| Veľkosť bloku | 1024 bajtov, dva sektory |
| Číslovanie | Podľa strán stopy: stopa `t`, strana `s` nesú bloky `(2t + s) × 5 … +4`, blok `5i + k` — sektory `2k` a `2k + 1` tejto strany stopy |
| Spolu | 800 blokov |

**Adresár.** Stopa 20, strana 0 (bloky 200…204).

Sektor 0 — záznam disku:

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | menovka | |
| +0x0D | 4 | `00 00 00 80` | Hodnota `0x80` na posune `+0x10`, ostatné nuly. |
| +0x11 | 10 | nuly | |
| +0x1B | 9 | geometria | `A5 32 50 09 01 00 00 20 03`: 0x50 — stôp (80), 9 — posledný sektor. |
| +0x24 | | `A5` | Do `+0x60`. |
| +0x60 | 100 | bitová mapa blokov | Bloky 0…799. Bit 0 prvého bajtu — blok 0; bit 1 — blok obsadený. |
| +0xC4 | | `FF` | Do `+0x100`. |
| +0x100 | 144 | tabuľka hašov | Po bajte na pozíciu adresára: haš názvu, 0 — pozícia je voľná. |

Mapa sa zhoduje s blokmi súborov plus blokmi adresára (na disku SP-DOS ešte bloky 0…9 — systémová oblasť).

**Haš názvu** (ROM K-DOS 2.1, `$14D6`): pre každý z 10 bajtov názvu `C = RLCA(bajt XOR C)`, počnúc `C = 0`; výsledok 0 sa nahradí 1. Pri názve `AUTO` je to `93`.

Sektory 1…9 — záznamy po 32 bajtov (16 v sektore, 144 v adresári). Formát zaleje adresár bajtom `A5`; neobsadený záznam je celý `A5` (alebo nuly).

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | typ | 0 program, 1 číselné pole, 2 znakové pole, 3 kód. |
| +3 | 10 | názov | |
| +13 | 2 | dĺžka | |
| +15 | 2 | parameter 1 | Automatické spustenie (program) alebo adresa (kód); pri poli — bajt názvu. |
| +17 | 2 | parameter 2 | Dĺžka programu bez premenných. |
| +19 | 3 | nuly | |
| +22 | 1 | blokov | |
| +23 | 2 | prvý blok | |
| +25 | 7 | nuly | |

Záznam patrí disku, ak `prvý + blokov ≤ bloky disku` a `blokov × 1024 ≥ dĺžka`. Program bez automatického spustenia — parameter 1 `0x8000`.

**Súbor.** Bloky idúce za sebou (zoznam blokov neexistuje), bez hlavičky; dáta — prvých `dĺžka` bajtov, zvyšok posledného bloku je nulový. Nový súbor KDOS zaberie prvý vhodný voľný úsek mapy. Súbory SP-DOS ležia nie v poradí adresára. Veľkosť súboru — nie viac ako 64 blokov (65 535 bajtov).

**Výplň**

| Čo | Význam |
|---|---|
| Voľné bloky a nepoužitý adresár | Zaliate `A5` |
| Hlavička stopy EDSK | Bajt-výplň `E5`, GAP `0x52` (SAMdisk; HxCFloppyEmu má `0x4E`) |

Účel ostatných stálych bajtov záznamu disku a záznamu súboru, ako aj uloženie polí nie sú známe.

## IS-DOS

| Kde sa používa | |
|---|---|
| Počítače | Klony Spectrum s IS-DOS: Pentagon, ATM, Scorpion |
| Stroje a DOS | Iskra Soft DOS na ZX Spectrum a ATM |
| Zdroje | Plugin xISD pre Far (`iSDOS.hpp`); článok v Info Guide #07 |

Iskra Soft DOS (ZX Spectrum a ATM).

**Kontajnery**

| Kontajner | Rozloženie |
|---|---|
| [FDI](#fdi) | 5 sektorov po 1024 bajtov na stope, číslovanie 1–4 a 9, zavádzací sektor začína `18 5E` |
| [UDI](#udi) | S rovnakým rozložením |
| [TD0](#td0) | S rovnakým rozložením |
| Surový IMG | Bloky za sebou (`sv_image.com`, oddiel pevného disku) |

**Bloky.** Disk sa adresuje blokmi po 256 bajtov.

| Kontajner | Blok `c` |
|---|---|
| FDI, UDI, TD0 | Štvrtina `c mod 4` sektora číslo `(c mod 20) / 4` lineárnej stopy `c / 20` (sektory v poradí čísel R; xISD berie poradie z tabuľky sektorov na `+0x40` zavádzacieho bloku a vie sektory po 256 a 512 bajtov) |
| IMG | Bajty `c × 256 …` |

**Príznaky**

| Kontajner | Príznak |
|---|---|
| FDI, UDI, TD0 | Zavádzací sektor `18 5E` v prvom sektore po 1024 bajtov stopy 0 |
| Surový IMG | Dĺžka nie menšia ako 768 a násobok 256; značka `DSK` na posune 10 alebo 13; prvé dva bajty `00 00` alebo `18 5E`; koreňový adresár (slovo na `+0x14`) vnútri obrazu |

**Zavádzací blok (blok 0)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (v surovom obraze je prípustné `00 00`). |
| +2 | 8 alebo 11 | názov zväzku | 8 znakov pred značkou `DSK` na `+10`, alebo 11 znakov pred značkou `DSK` na `+13` (od 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | blokov na disku | 0 — ako veľkosť obrazu. Viac, než je v obraze, — obraz je orezaný. |
| +0x14 | 2 | blok koreňového adresára | 3 alebo 4. Nie 0. |

**Mapa voľných blokov.** Počnúc blokom 1, po bite na blok, najvyšší bit prvý, v bloku 256 bajtov = 2048 bitov; počet blokov mapy `⌈blokov disku / 2048⌉`. Bit nastavený — blok je obsadený.

**Adresár.** Adresár je súbor zo záznamov po 32 bajtov. Prvý záznam — hlavička samotného adresára (záznam, ktorý drží rodič, ale so skutočnou veľkosťou). Záznam s prvým bajtom názvu 0 je voľný (xISD sa namiesto toho pozerá na bit `0x01` atribútov). Ak je v hlavičke veľkosť menšia ako pri rodičovi, platí menšia (adresár sa zmenšil).

**Záznam (32 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 8 | názov | cp866, doplnený medzerami. |
| +8 | 3 | prípona | cp866. |
| +11 | 1 | atribúty | Pozri nižšie. |
| +12 | 2 | adresa zavedenia | Pre súbor-kód; 0 — dáta. |
| +14 | 3 | dĺžka | 24 bitov; pri priečinku len 16 bitov (`+14…+15`). |
| +17 | 2 | prvý blok | Pri fragmentovanom súbore — blok tabuľky extentov. |
| +19 | 1 | | V xISD — `systemFlag`. |
| +20 | 6 | | V xISD — rezerva. |
| +26 | 2 | kontrolný súčet súboru | |
| +30 | 2 | dátum vytvorenia | Slovo MS-DOS: `rrrrrrrm mmmddddd`, rok od 1980. |

**Atribúty (`+11`)**

| Bit / hodnota | Význam |
|---|---|
| `0x01` | Záznam existuje; vynulovaný — súbor zmazaný. |
| `0x20` | Priečinok. |
| `0x40` | Súbor je súvislý od prvého bloku; inak — tabuľka extentov. |
| `0xFF` | Systémové súbory `device.sys` a `boot.sys`; nezmazaný a nie priečinok. |

Bloky zmazaných súborov môžu byť obsadené inými súbormi.

**Tabuľka extentov** (jeden blok): bajt — počet extentov (nie viac ako 85), ďalej po 3 bajty: prvý blok (16 bitov) a počet blokov (8 bitov). Bloky súboru — za sebou idúce extenty, presne toľko, koľko treba dĺžke.

**Kontrolný súčet súboru.** Súčet všetkých bajtov súboru (16 bitov, modulo 65 536) plus uložená hodnota v zázname majú dať 0 (`ch+2.com` v IS-DOS). Hodnota 0 v zázname — „súčet nie je“.

---

# Microdrive a Sinclair QL

## MDR

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s Interface 1 |
| Stroje a DOS | ZX Interface 1 a ZX Microdrive (ZX Spectrum) |
| Emulátory | Fuse, Spectaculator, ZXSpin |

Cartridge ZX Microdrive (Interface 1) vo forme súboru FUSE, Spectaculator, ZXSpin. Veľkosť súboru: od 10 do 254 celých sektorov po 543 bajtov, plus voliteľne jeden bajt ochrany proti zápisu (`n × 543` alebo `n × 543 + 1`; posledný bajt ≠ 0 — ochrana zapnutá).

**Sektor (543 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | HDFLAG | Bit 0 je nastavený pri naformátovanom sektore. |
| +1 | 1 | HDNUMB | Číslo sektora (po FORMAT ide od 254 do 1). |
| +2 | 2 | — | Nepoužíva sa. |
| +4 | 10 | HDNAME | Názov cartridge (menovka). |
| +14 | 1 | HDCHK | Kontrolný súčet bajtov `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 vynulovaný; bit 1 — posledný záznam súboru (EOF); bit 2 vynulovaný pri súbore PRINT. |
| +16 | 1 | RECNUM | Číslo záznamu v súbore. |
| +17 | 2 | RECLEN | Obsadených bajtov dát (do 512). |
| +19 | 10 | RECNAM | Názov súboru. |
| +29 | 1 | DESCHK | Kontrolný súčet bajtov `+15…+28`. |
| +30 | 512 | dáta | |
| +542 | 1 | DCHK | Kontrolný súčet 512 bajtov dát (ak RECLEN ≠ 0). |

**Kontrolný súčet**: súčet bajtov modulo 255 (ako cyklus ROM s `ADD A,(HL)` a `ADC A,1`).

**Druhy sektorov**

| Druh | Príznak |
|---|---|
| Gap | HDFLAG bit 0 vynulovaný, alebo prvých 15 bajtov `FF` (nenaformátovaný). |
| Damaged | nesedí kontrolný súčet hlavičky alebo deskriptora. |
| Bad | RECFLG bit 1 (EOF) a RECLEN 0: sektor označený FORMAT ako zlý, alebo prázdny posledný záznam, ktorý zapisuje CLOSE. |
| Free | bit 1 RECFLG a bit 1 vyššieho bajtu RECLEN sú oba vynulované. |
| Used | všetky ostatné; dáta sa kontrolujú podľa DCHK (RECLEN 0 — bez kontroly). |

**Súbor.** Súbor — záznamy s číslami 0…EOF s jedným názvom RECNAM. Všetky záznamy okrem posledného obsahujú po 512 bajtov. Súbor uložený `SAVE *` (nie PRINT) má na začiatku prvého záznamu 9-bajtovú hlavičku.

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 1 | typ (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | dĺžka |
| +3 | 2 | začiatok |
| +5 | 2 | dĺžka programu bez premenných |
| +7 | 2 | riadok automatického spustenia (`0xFFFF` — nie je) |

Zmazanie (ako ERASE) vynuluje RECFLG a RECLEN všetkých záznamov s týmto názvom; ostatné polia sa zachovajú.

**Cartridge po FORMAT**

| Parameter | Význam |
|---|---|
| Sektorov | 254, číslovanie 254…1 |
| HDFLAG | 1 pri každom |
| Názov cartridge | Do 10 znakov, medzery |
| Záznamy | Všetky voľné (RECFLG a RECLEN = 0) |
| Dáta | Vyplnené `0xFC` |
| Posledný bajt (ochrana) | 0 |
| Veľkosť | 137 923 bajtov |

## QL IMG

| Kde sa používa | |
|---|---|
| Počítače | Sinclair QL; QPC2 a iné emulátory QL |
| Stroje a DOS | Sinclair QL (QDOS, SMSQ/E), diskety |
| Emulátory | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Prípona | `.img` |

Diskety Sinclair QL v súbore `.img`: surové sektory, stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak ďalej. Veľkosť: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) alebo 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) bajtov.

**Sektor 0 (všetky slová big-endian)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatúra | `QL5A` alebo `QL5B`. |
| +0x04 | 10 | menovka | Doplnená medzerami. |
| +0x0E | 2 | náhodné slovo | |
| +0x10 | 4 | počítadlo aktualizácií | |
| +0x14 | 2 | voľných sektorov | (pri novom disku 1434) |
| +0x16 | 2 | funkčných sektorov | |
| +0x18 | 2 | spolu sektorov | Rovná sa `stôp × sektorov na valec`. |
| +0x1A | 2 | sektorov na stope (`spt`) | 1…18. |
| +0x1C | 2 | sektorov na valec (`spc`) | `2 × spt`. |
| +0x1E | 2 | stôp (valcov) | `stôp × spc × 512` = veľkosť súboru. |
| +0x20 | 2 | sektorov na klaster (`allc`) | 1…64, delí počet sektorov. |
| +0x22 | 2 | koniec adresára: sektor | |
| +0x24 | 2 | koniec adresára: bajt | |
| +0x26 | 2 | posun (`soff`) | Skosenie sektorov od stopy k stope. |
| +0x28 | `spc` | tabuľka „logický → fyzický“ | Bajt: bit 7 — strana, nižších 7 bitov — sektor na stope. |
| +0x3A | | tabuľka „fyzický → logický“ | |
| +0x4C | | rezerva | |
| +0x60 | 3 × klastre | mapa | Pozri nižšie. |

**Logické sektory.** Logický sektor `ls` leží na stope `ls / spc`; bajt `tabuľka[ls mod spc]` dáva stranu (bit 7) a sektor, a sektor sa posúva o `stopa × soff` modulo `spt`. Posun v súbore: `((stopa × 2 + strana) × spt + sektor) × 512`. Tabuľka je permutácia, nulový záznam sa rovná 0.

**Mapa.** Tri bajty na klaster: 12 bitov — číslo súboru-vlastníka a 12 bitov — blok (číslo klastra v súbore).

| Pole | Výpočet |
|---|---|
| vlastník | `(b0 << 4) \| (b1 >> 4)` |
| blok | `((b1 & 0x0F) << 8) \| b2` |

| Vlastník | Význam |
|---|---|
| `0x000` | Adresár. |
| `0xF80` | Samotná mapa. |
| `0xFDx` | Voľný klaster (x — nižšia polovica bajtu zmazaného súboru). |
| `0xFEF` | Chybný. |
| `0xFFF` | Nepatrí nikomu. |

Reťazce neexistujú: súbor — to sú klastre, ktoré vlastní, podľa čísla bloku. Prvých `ceil((0x60 + 3 × klastre) / 512)` sektorov (so zaokrúhlením na klaster) je obsadených mapou.

**Adresár** — súbor číslo 0. Záznam po 64 bajtov, záznam `n` — súbor `n` (záznam 0 — slot hlavičky samotného adresára). Súbor začína kópiou svojho záznamu (64 bajtov), potom idú dáta.

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | dĺžka | S 64-bajtovou hlavičkou súboru. |
| +0x04 | 1 | prístup | |
| +0x05 | 1 | typ | 0 dáta, 1 spustiteľný, 2 premiestniteľný, 255 adresár druhej úrovne. |
| +0x06 | 4 | dátová oblasť | Pre spustiteľné. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | dĺžka názvu | Nie viac ako 36. |
| +0x10 | 36 | názov | |
| +0x34 | 4 | dátum aktualizácie | V sekundách QL (od 1. januára 1961). |
| +0x38 | 2 | verzia | |
| +0x3A | 2 | číslo súboru | |
| +0x3C | 4 | dátum zálohy | |

Záznam s dĺžkou 0 a dĺžkou názvu 0 — voľný. Podadresáre (typ 255) nesú názov celý: názov adresára, `_`, názov súboru (`dd_file`).

**Súbory QL na PC**

| Formát | Príznak |
|---|---|
| Q-emuLator (tiež QPC2 v5, SMSQmulator) | Hlavička z 30 bajtov (pozri nižšie), ďalej dáta |
| XTcc (kompilátor XTC68, qltools `-x`) | Dáta, potom `XTcc` a dátová oblasť (big-endian, 4 bajty); typ 1 |
| Inak | Dáta typu 0 |

**Hlavička Q-emuLator (30 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 18 | signatúra | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | dĺžka hlavičky | V 16-bitových slovách: 15 → 30 bajtov. |
| +20 | 1 | prístup | Bajt `+4` hlavičky QDOS. |
| +21 | 1 | typ | Bajt `+5` hlavičky QDOS. |
| +22 | 4 | dátová oblasť | Big-endian; bajty `+6…+9` hlavičky QDOS. |
| +26 | 4 | extra | Bajty `+10…+13` hlavičky QDOS. |

**Prázdny disk DD (720 KB)**

| Parameter | Význam |
|---|---|
| Voľných sektorov | 1434 z 1440 |
| Sektorov na stope | 9 |
| Sektorov na valec | 18 |
| Stôp | 80 |
| Sektorov v klastri | 3 |
| Klastrov | 480 |
| Posun | 5 |
| Tabuľka „logický → fyzický“ | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Spätná tabuľka | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Rezerva | `FF` |
| Mapa | Klaster 0 — mapa (`0xF80`), klaster 1 — adresár, ostatné 2…479 — voľné (`0xFDF`, blok `0xFFF`) |
| Koniec adresára (`+0x22`, `+0x24`) | (0, 64): adresár — jeden slot hlavičky |

## MDV

| Kde sa používa | |
|---|---|
| Počítače | Sinclair QL; emulátory QL |
| Stroje a DOS | Sinclair QL, cartridge Microdrive |
| Emulátory | QLay, MAME, sQLux, Q-emuLator |

Cartridge QL Microdrive vo formáte QLay (tiež MAME, sQLux, Q-emuLator). Veľkosť súboru — 174 930 bajtov (255 záznamov po 686 bajtov).

**Záznam (686 bajtov), jeden na sektor**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 10 | preambula sektora | Nuly. |
| +10 | 2 | `FF FF` | Bez `FF FF` — záznam nie je naformátovaný. |
| +12 | 1 | príznak hlavičky | `FF`. |
| +13 | 1 | číslo sektora | 0…254; opakovanie — chyba. |
| +14 | 10 | názov cartridge | Doplnený medzerami. |
| +24 | 2 | náhodné slovo | |
| +26 | 2 | kontrolný súčet hlavičky | `0x0F0F` plus súčet bajtov `+12…+25`, little-endian. |
| +28 | 10 | preambula bloku | Nuly. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | číslo súboru | |
| +41 | 1 | číslo bloku | |
| +42 | 2 | kontrolný súčet hlavičky bloku | Z bajtov `+40…+41`. |
| +44 | 6 | preambula dát | Nuly. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | dáta | |
| +564 | 2 | kontrolný súčet dát | Z 512 bajtov dát. |
| +566 | 120 | výplň | `0x5A`. |

**Kontrolný súčet**: `0x0F0F` plus súčet bajtov modulo 65 536, little-endian. Pri niektorých vzorkách je súčet hlavičky urobený pre iné číslo sektora.

**Sektor 0 — mapa** (v hlavičke bloku číslo súboru `0x80`, blok 0, v samotnej mape — `0xF8`): dva bajty na sektor — súbor a blok.

| Hodnota | Význam |
|---|---|
| `0xF8` | Samotná mapa |
| `0xFD` | Voľný sektor |
| `0xFE` / `0xFF` | Chybný alebo chýbajúci |

Posledná dvojica (255) uchováva v nižšom bajte posledný pridelený sektor. Pre sektor 0 je v mape `(0xF8, 0)`. Voľný blok: `FD 00`, dáta nuly.

**Adresár** — súbor 0 (bloky v poradí): 64-bajtová hlavička, prvé dlhé slovo — dĺžka adresára; ďalej záznamy po 64 bajtov, ako na diskete QL (pozri [QL IMG](#ql-img)). Dĺžka je násobkom 64 a vojde sa do blokov, záznamov nie je viac ako `0xF80`. Súbor — jeho bloky v poradí čísel; jeho prvých 64 bajtov — hlavička. Sektor 1 prázdneho cartridge — adresár z jednej hlavičky (dĺžka 64).

QDOS maže súbor tak, že vynuluje dĺžku a dĺžku názvu v zázname a uvoľní mapu; hlavičky blokov uvoľnených sektorov uchovávajú staré čísla súborov, preto príslušnosť bloku určuje mapa.

## QXL.WIN

| Kde sa používa | |
|---|---|
| Počítače | Sinclair QL; karta QXL pre PC, QPC2 |
| Stroje a DOS | Sinclair QL: súbor `QXL.WIN` so súborovým systémom QLWA („QL WinAccess“) |
| Programy | Karta QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Zdroje | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

Pevný disk QL so súborovým systémom QLWA („QL WinAccess“): súbor `QXL.WIN` programov QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. Súbor začína `QLWA`, najmenej 64 bajtov.

**Rozloženie**

| Parameter | Význam |
|---|---|
| Skupiny | Po `spg` sektorov po 512 bajtov; skupina `g` leží na posune `g × spg × 512` |

**Hlavička (sektor 0, big-endian)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatúra | `QLWA`. |
| +0x04 | 2 | dĺžka názvu | |
| +0x06 | 20 | názov zväzku | Doplnený medzerami. |
| +0x1A | 2 | rezerva | |
| +0x1C | 2 | náhodné slovo formátu | |
| +0x1E | 2 | počítadlo aktualizácií | |
| +0x20 | 2 | striedanie | |
| +0x22 | 2 | sektorov v skupine (`spg`) | Nie 0. |
| +0x24 | 2 | sektorov na stope | |
| +0x26 | 2 | stôp na valec | |
| +0x28 | 2 | valcov | |
| +0x2A | 2 | skupín | Nie menej ako 2; `0x40 + 2 × skupín` sa zmestí do súboru. |
| +0x2C | 2 | voľných skupín | |
| +0x2E | 2 | sektorov na mapu | 0 — neuvedené; inak `0x40 + 2 × skupín ≤ sektorov × 512`. |
| +0x30 | 2 | počet máp | |
| +0x32 | 2 | prvá voľná skupina | |
| +0x34 | 2 | koreňový adresár (skupina) | Nie 0 a menej ako počet skupín. |
| +0x36 | 4 | dĺžka koreňového adresára | S 64-bajtovým slotom hlavičky; od 64 do 16 MiB. |
| +0x3A | 4 | prvý sektor oddielu | |
| +0x3E | 2 | valec parkovania | |
| +0x40 | 2 × skupín | mapa | Po slove na skupinu: nasledujúca skupina v reťazci; 0 — koniec. |

Skupina 0 — hlavička a mapa (reťazec z toľkých skupín, koľko mapa potrebuje). Voľné skupiny sú spojené do reťazca, začiatok — `+0x32`. Súbor (a adresár) — reťazec skupín od prvej, ktorá je zapísaná v slove „číslo súboru“ (`+0x3A`) záznamu adresára. Prvých 64 bajtov súboru — slot hlavičky, potom dáta.

**Adresár.** 64-bajtové záznamy QDOS ako na diskete (dĺžka s hlavičkou, prístup, typ, dátová oblasť, extra, názov 2 + 36, dátumy, verzia, prvá skupina); dĺžka 0 — zmazaný záznam. Záznam typu 255 — podadresár. Záznamy podadresára nesú názov celý (názov adresára a `_` vpredu, `dd_file`).

**Prázdny disk**

| Parameter | Význam |
|---|---|
| Sektorov v skupine | 4 |
| Skupín | `sektorov / 4` |
| Mapa | Zaberá `⌈(0x40 + 2 × skupín) / 512⌉` sektorov |
| Koreň | Skupina nasledujúca za mapou |
| Voľné skupiny | Reťazcom za koreňom |
| Striedanie, geometria, valec parkovania | 0 |
| Počet máp | 1 |
| Koreňový adresár | Len 64 bajtov |

---

# Programy

## NEX

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum Next |
| Stroje a DOS | ZX Spectrum Next (NextZXOS) |
| Nástroje | sjasmplus (`SAVENEX`), zavádzače NEX |
| Zdroje | wiki.specnext.dev „NEX file format“ (V1.2, hlavička opísaná do `+140`) a „Alternative NEX file formats“ (V1.3 — rozšírenie od Peda, polia od `+142`); `sjasm/io_nex.cpp` zo sjasmplus (zapisuje V1.3 pri `SAVENEX CFG3`) |

Program ZX Spectrum Next, verzie V1.0–V1.3. Súbor začína `Next`, potom verzia `V1.x`; hlavička zaberá 512 bajtov.

**Hlavička (512 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | verzia | `V1.0`…`V1.3`. |
| +8 | 1 | požadovaná RAM | 0 — 768 KB, 1 — 1792 KB. |
| +9 | 1 | počet bánk | Rovná sa počtu nenulových bajtov tabuľky bánk. |
| +10 | 1 | obrazovky | Príznaky zavádzacích obrazoviek (nižšie). |
| +11 | 1 | farba okraja | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0 — len zavedenie. |
| +16 | 2 | — | |
| +18 | 112 | tabuľka bánk | Bajt na banku 0–111: nie 0 — banka je v súbore. |
| +130 | 1 | zavádzací pruh | |
| +131 | 1 | farba pruhu | |
| +132 | 1 | oneskorenie po banke | |
| +133 | 1 | oneskorenie pred štartom | |
| +134 | 1 | zachovať registre | |
| +135 | 3 | verzia jadra | Jadro ľubovoľné, ak 0.0.0. |
| +138 | 1 | farba HiRes (port 255); posun palety Layer 2 pre 320/640 | |
| +139 | 1 | vstupná banka | Stránka na `#C000`. |
| +140 | 2 | deskriptor súboru | |
| +142 | 1 | V1.3: vypnutie zbernice rozšírenia | |
| +143 | 1 | V1.3: je CRC | |
| +144 | 4 | V1.3: posun bánk | |
| +148 | 2 | V1.3: adresa vyrovnávacej pamäte príkazového riadka | |
| +150 | 2 | V1.3: veľkosť vyrovnávacej pamäte | |
| +152 | 1 | V1.3: typ druhej obrazovky | Pri príznaku `0x40`: 1 — Layer 2 320×256, 2 — 640×256, 3 — dlaždicová mapa (v banke 5, samostatný blok neexistuje). |
| +153 | 1 | V1.3: je Copper | |
| +154 | 4 | V1.3: registre dlaždíc | |
| +158 | 1 | V1.3: Y zavádzacieho pruhu | |
| +159 | 349 | — | Nepoužíva sa (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Príznaky obrazoviek (`+10`)**

| Bit | Obrazovka |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 bajtov) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: typ druhej obrazovky v `+152` |
| `0x80` | palety niet |

**Poradie blokov za hlavičkou**

| Č. | Blok | Veľkosť a podmienka |
|---|---|---|
| 1 | Paleta | 512 bajtov, ak nie je príznak `0x80` a obrazovka Layer 2, LoRes, alebo V1.3 druhá obrazovka 1–3 |
| 2 | Zavádzacie obrazovky | V poradí: Layer 2, ULA, LoRes, HiRes, HiCol, potom V1.3 Layer 2 320×256 alebo 640×256 (po 81 920 bajtov) |
| 3 | Kód Copperu | 2048 bajtov (V1.3, bajt `+153` nie 0) |
| 4 | Banky | Po 16 384 bajtov v poradí `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, len tie, čo sú označené v tabuľke. Vo V1.3 pole `posun bánk` ukazuje na začiatok prvej banky |
| 5 | Zvyšok | Všetko za poslednou bankou |

**CRC (V1.3)**

| Parameter | Význam |
|---|---|
| Podmienka | Verzia V1.3 a bajt `+143` nie 0 |
| Algoritmus | CRC-32C (Castagnoliho polynóm `0x82F63B78`, zrkadlený, počiatočné a koncové XOR `0xFFFFFFFF`) |
| Dáta | Všetky bajty za hlavičkou, potom prvých 508 bajtov hlavičky |
| Porovnáva sa s | Poľom `+508` |

## SPG

| Kde sa používa | |
|---|---|
| Počítače | TS-Config (ZX-Evolution) |
| Stroje a DOS | TS-Config (TS-Labs): program `SpectrumProg` |
| Zavádzače | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Zdroje | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

Program TS-Config (`SpectrumProg`). Signatúra — reťazec `SpectrumProg` (12 bajtov) na posune `+0x20`. Verzia v `+0x2C`: `0x10`, `0x11` — 1.x; 0, 1, 2 — 0.x (pluginy Wild Commander).

### Verzia 1.x (hlavička 1024 bajtov)

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 32 | názov | Text po nulu. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | verzia | Vyššia polovica bajtu — major, nižšia — minor. |
| +0x2D | 1 | deň | |
| +0x2E | 1 | mesiac | |
| +0x2F | 1 | rok − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | stránka na `#C000` | |
| +0x35 | 1 | príznaky | Bity 0–1 — frekvencia: 0 — 3,5 MHz, 1 — 7, 2 — 14, 3 — „14+“; bit 2 — prerušenia zapnuté. |
| +0x36 | 2 | adresa správcu stránok | 0 — nie je (na tejto adrese 32 bajtov). |
| +0x38 | 2 | adresa rezidenta | 16 bajtov. |
| +0x3A | 2 | počet blokov | Nie viac ako 256. |
| +0x3C | 1 | sekundy | |
| +0x3D | 1 | minúty | |
| +0x3E | 1 | hodiny | |
| +0x3F | 9 | V1.1: polia obrázka | Bajt 0: bit 0 — obrázok je; bity 1–2 — balenie; bit 3 — čaká na kláves; bity 4–5 — grafický režim. Bajt 1 — video stránka, bajt 2 — veľkosť `(hodnota + 1) × 512`. |
| +0x50 | 32 | tvorca | Text. |
| +0x100 | 3 × 256 | deskriptory blokov | Pozri nižšie. |

**Deskriptor bloku (3 bajty)**

| Bajt | Bity | Význam |
|---|---|---|
| 0 | 0–4 | Adresa vnútri stránky, delená 512. |
| 0 | 7 | Posledný blok. |
| 1 | 0–4 | Veľkosť mínus 1, delená 512 (veľkosť = `(hodnota + 1) × 512`). |
| 1 | 6–7 | Balenie: 0 — nie, 1 — MegaLZ, 2 — Hrust 1, 3 — neznáme. |
| 2 | | Stránka RAM. |

Bloky idú hneď za hlavičkou, každý zaberá v súbore toľko, koľko hovorí deskriptor (zbalený sa dopĺňa). Blok sa zavádza do stránky; adresa v pamäti: stránka 5 — `#4000 + posun`, 2 — `#8000 + …`, ostatné — `#C000 + …`. Rozbalenie je obmedzené zvyškom stránky.

### Verzia 0.x (hlavička 512 bajtov)

| Posun | Veľkosť | Pole |
|---|---|---|
| +0x00 | 32 | názov |
| +0x2C | 1 | verzia (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | invertovaný CRC |
| +0x31 | 2 | adresa portu XI |
| +0x33 | 1 | hodnota portu |
| +0x40 | 2 | PC |
| +0x42 | 1 | stránka na `#C000` (podľa masky 7, pri 0.2 — 15) |
| +0x43 | 1 | príznak |
| +0x44 | 2 | adresa správcu stránok |
| +0x46 | 1 | deň |
| +0x47 | 1 | mesiac |
| +0x48 | 1 | rok − 2000 |
| +0x49 | 1 | číslo zostavy |
| +0x4A | 2 | SP |
| +0x4C | 2 | adresa premenných |
| +0x4E | 2 | dĺžka premenných (nie viac ako 320) |
| +0x80 | 4 × do 15 | deskriptory blokov (pozri nižšie) |
| +0xC0 | do 320 | premenné: zavádzajú sa do stránky 5 na adresu `+0x4C` (0 — `#5B00`) |
| +0x200 | | bloky za sebou |

**Deskriptor bloku (4 bajty)**

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 2 | adresa |
| +2 | 1 | veľkosť v 2 KB |
| +3 | 1 | stránka |

Deskriptory sa berú po dvojiciach s krokom: v 0.0 a 0.1 každý druhý (cez 8 bajtov), v 0.2 — každý (cez 4 bajty); zoznam končí adresou pod `#9A00`. Veľkosť bloku `veľkosť × 2048`, pri prvom bloku plus 1536. Bloky 0.x nie sú zbalené. Stránka — `bajt & maska`.

### Rozbaľovače MegaLZ a Hrust

Zdroje: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), rozbaľovače `mhmt` pre Z80.

**MegaLZ** (`mhmt -mlz`). Prvý bajt — literál. Ďalej prúd bitov (bajt sa číta, keď sú potrebné jeho bity; najvyšší bit prvý), prekladaný bajtmi:

| Kód | Akcia |
|---|---|
| `1` + bajt | literál |
| `0 00` + 3 bity abc | 1 bajt zo vzdialenosti `8 − abc` |
| `0 01` + bajt b | 2 bajty zo vzdialenosti `256 − b` |
| `0 10` + `<disp>` | 3 bajty |
| `0 11` + unárne počítadlo | počítadlo `n` začína od 1 a rastie s každým nulovým bitom po prvú jednotku; `n = 9` — koniec, `n = 8` — chyba; dĺžka = `2 + 2^n + n bitov`; potom `<disp>` |

`<disp>`: bit 0 a bajt b — vzdialenosť `256 − b`; bit 1, štyri bity abcd a bajt b — vzdialenosť `0x1100 − abcd × 256 − b`.

**Hrust 1 bez hlavičky `HR`** (`mhmt -hst`). Prúd 16-bitových slov little-endian, bity od najvyššieho; nasledujúce slovo sa číta, hneď ako je použitý posledný bit predchádzajúceho. Najprv slovo bitov, potom literálový bajt, ďalej kódy až po značku konca (`011 00 00 0001111`). Pred každým kódom okrem literálu stojí bit 0; v tabuľke je vynechaný, a v značke konca je prvý.

| Kód | Akcia |
|---|---|
| `1` + bajt | literál (za sebou, kým sa číta 1) |
| `00` + 3 bity abc | 1 bajt zo vzdialenosti `8 − abc` |
| `01 00` + bajt b | 2 bajty, vzdialenosť `768 − b` |
| `01 01` + bajt b | 2 bajty, vzdialenosť `512 − b` |
| `01 10` + bajt b | `b < 0xE0` — 2 bajty, vzdialenosť `256 − b`; `b = 0xFE` — rozšíriť okno dlhých posunov (počítadlo 2…8, potom 1); inak „vsuvka“: bajt zo vzdialenosti `256 − ((rol(b) xor 2) − 15)`, potom literál, potom bajt z tej istej vzdialenosti |
| `01 11` + 5 bitov | 2 bajty, vzdialenosť `32 − hodnota` |
| `10` | dĺžka 3 |
| `11 00 1` + 4 bity | „vsuvka“ zo vzdialenosti `16 − hodnota` |
| `11 00 01` + 4 bity | `(hodnota + 6) × 2` literálových bajtov |
| `11 00 00` + 7 bitov | hodnota 15 — koniec; menej ako 15 — dĺžka `(hodnota << 8) \| bajt`; viac — dĺžka = hodnota |
| `11 01` | dĺžka 4 |
| `11 10` | dĺžka 5 |
| `11 11` | dĺžka 6 plus skupiny po 2 bity, kým je skupina rovná 3 a súčet je menší ako 15 |

Po dĺžke (okrem vsuviek a značky) ide vzdialenosť: `00` + bajt b — `512 − b`; `01` + bajt b — pri `b < 0xE0` vzdialenosť `256 − b`, inak vsuvka (prípustná len dĺžka 3); `10` + 5 bitov — `32 − hodnota`; `11` — „široké okno“: `hi = 2^wide − bity(wide)`, vzdialenosť `(hi << 8) − bajt`.

## ZX81 .p/.z81

| Kde sa používa | |
|---|---|
| Počítače | Sinclair ZX81, Timex Sinclair 1000 |
| Emulátory | EightyOne (`.z81` — snímka EightyOne) a iné emulátory ZX81 |

Programy ZX81 (`.p`, `.81`, `.z81`). Kontrolné súčty neexistujú.

**Formát `.p`.** Súbor — to je pamäť ZX81 od VERSN (`#4009`) po E_LINE − 1: systémové premenné (116 bajtov, do `#407D`), program od `#407D` po D_FILE, obrazovka (display file) od D_FILE po VARS a premenné od VARS po E_LINE (končia `0x80`).

Systémové premenné ZX81 (adresa = `#4009 + posun`):

| Posun | Veľkosť | Názov | Účel |
|---|---|---|---|
| +0 | 1 | VERSN | Hry ho menia |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | Koniec programu, začiatok obrazovky |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Začiatok premenných |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | Koniec uloženého |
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
| +32 | 2 | NXTLIN | Nasledujúci riadok po LOAD (automatické spustenie) |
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

Podmienky správneho `.p`:

| Podmienka | Význam |
|---|---|
| Dĺžka súboru | Dlhší ako 116 bajtov (`#407D − #4009`) |
| Hranice | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ dĺžka súboru` (za E_LINE môže súbor obsahovať nadbytočné) |
| VERSN a bajt na D_FILE | Hry ich menia, hodnoty nie sú pevné |

**Automatické spustenie.** NXTLIN ukazuje na začiatok riadku programu — program sa pri zavedení spustí od tohto riadku.

**Nestandardný `.p`.** Hry na 1 KB uchovávajú kód v premenných a systémové premenné sú neobvyklé. Príznaky takého súboru:

| Podmienka | Význam |
|---|---|
| E_LINE (posun 11) | Ukazuje presne na koniec súboru (`dĺžka = E_LINE − #4009`) |
| Dĺžka | Viac ako 116 |
| E_LINE | Nie menej ako `#407D` |

**Snímka `.z81` (EightyOne).** Textový súbor začínajúci `[`.

| Prvok | Význam |
|---|---|
| Oddiel | `[MEMORY]` |
| Riadok `MEMRANGE štart koniec` | Hex; za ním bajty v hex cez medzeru |
| `*NNNN VV` | NNNN (hex) kópií bajtu VV |
| Zloženie | Pamäť zahŕňa `#4009` až po E_LINE; z nej sa extrahuje obraz `.p` |

## ZX80 .o

| Kde sa používa | |
|---|---|
| Počítače | Sinclair ZX80 |
| Emulátory | EightyOne a iné emulátory ZX80 |

Programy ZX80 (`.o`, `.80`). Kontrolné súčty neexistujú.

Súbor — pamäť ZX80 od `#4000` (ERR_NR) po E_LINE − 1: 40 bajtov systémových premenných, program od `#4028` po VARS, premenné (končia `0x80`) od VARS po E_LINE. Obrazovka za E_LINE sa neukladá.

| Podmienka | Význam |
|---|---|
| Dĺžka | Nie menej ako 40 |
| Hranice | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ dĺžka súboru` |
| VARS | Slovo na posune 8 |
| E_LINE | Slovo na posune 10 |

Systémové premenné ZX80 (adresa = `#4000 + posun`):

| Posun | Veľkosť | Názov |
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

# Cartridge

## IF2 ROM

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s Interface 2 |
| Emulátory | Emulátory ZX Spectrum s podporou Interface 2 |

Obraz ROM cartridge: prípona `rom`, veľkosť presne 16 384 bajtov. Cartridge sa pripája namiesto ROM na adrese 0.

## Timex DCK

| Kde sa používa | |
|---|---|
| Počítače | Timex TC2068 / TS2068 |
| Zdroje | Warajevo; libspectrum `dck.c` |

Prípona `dck`. Celý súbor — celé bloky, aspoň jeden; posledný blok končí na poslednom bajte súboru.

**Blok**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | banka | 0 — DOCK, 254 — EXROM, 255 — HOME. |
| +1 | 8 | typy 8-kilobajtových kusov | Po kuse na `#0000`, `#2000`, … `#E000`: 0 — nie; 1 — RAM bez dát; 2 — ROM s dátami; 3 — RAM s dátami. |
| +9 | 8192 × počet kusov typu 2 a 3 | dáta | V poradí kusov. |

---

# Snímky pamäte

Snímky pamäte a registrov. SNA, Z80, SLT a SP nemajú signatúru, formát sa určuje podľa prípony (`sna`, `snx`, `z80`, `slt`, `sp`); SZX začína `ZXST`. Kontrolné súčty vo všetkých formátoch neexistujú, okrem Adler-32 v stránkach zlib formátu SZX.

## SNA, SNX

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 48K a 128K |
| Emulátory | Mnohé emulátory ZX Spectrum |
| Prípony | `.sna`, `.snx` (SNX — ten istý formát) |

**Hlavička (27 bajtov)**

| Posun | Veľkosť | Pole |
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
| +19 | 1 | prerušenia: bit 2 (IFF1 a IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bity 0–1) |
| +26 | 1 | okraj (bity 0–2) |

**Veľkosti a rozloženie**

| Veľkosť súboru | Obsah |
|---|---|
| 49 179 | 48K: hlavička a 49 152 bajtov RAM od `#4000`. PC leží na zásobníku na adrese `SP`. |
| 131 103 | 128K: rozloženie nižšie, päť ostatných stránok. |
| 147 487 | 128K, keď je na `#C000` stránka 5 alebo 2: za ňou idú všetkých šesť ostatných stránok. |

**Rozloženie 128K**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x0000 | 27 | hlavička | Ako pri 48K. |
| +0x001B | 49 152 | RAM | Stránky 5, 2 a stránka na `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | port `7FFD` |  |
| +0xC01E | 1 | príznak TR-DOS | Nie 0 — pripojená ROM TR-DOS. |
| +0xC01F | 5 × 16 384 alebo 6 × 16 384 | ostatné stránky | Šesť — keď je na `#C000` stránka 5 alebo 2. |

Ostatné stránky idú podľa čísel 0, 1, 3, 4, 6, 7 (bez tej, čo je na `#C000`; stránky 5 a 2 sa v zozname neopakujú).

Obrazovka — 6912 bajtov banky 5, alebo banky 7, ak port `7FFD` ukazuje tieňovú obrazovku (bit 3) v 128K.

## Z80

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex a iné (podľa tabuľky režimov hardvéru) |
| Emulátory | Takmer všetky emulátory ZX Spectrum |
| Verzie | 1, 2, 3 (World of Spectrum) |

Verzia sa určuje podľa obsahu hlavičky: PC ≠ 0 — verzia 1; inak podľa dĺžky dodatočnej hlavičky (23 — verzia 2; 54 alebo 55 — verzia 3).

**Hlavička (30 bajtov)**

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0 — verzia 2 alebo 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (nižších 7 bitov) |
| +12 | 1 | príznaky: bit 0 — vyšší bit R; bity 1–3 — okraj; bit 5 — pamäť je komprimovaná (len v1). Hodnota 255 sa číta ako 1. |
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
| +29 | 1 | IM (bity 0–1); ostatné bity — joystick a ďalšie |

**Verzia 1**

| Parameter | Význam |
|---|---|
| Podmienka | PC ≠ 0 |
| Stroj | 48K: 49 152 bajtov hneď za hlavičkou |
| Kompresia | Bit 5 `+12`; prúd končí značkou `00 ED ED 00` |
| Stránky | 5, 2, 0 |

**Kompresia RLE**

| Postupnosť | Význam |
|---|---|
| `ED ED n b` | `n` kópií bajtu `b` |
| Ostatné | Bajty tak, ako sú |

**Verzie 2 a 3**

| Posun | Veľkosť | Pole |
|---|---|---|
| +30 | 2 | dĺžka dodatočnej hlavičky: 23 — verzia 2; 54 alebo 55 — verzia 3 |
| +32 | 2 | PC |
| +34 | 1 | režim hardvéru (tabuľka nižšie) |
| +35 | 1 | port `7FFD` |
| +36 | 1 | `0xFF` — Interface 1 ROM zapnutá |
| +37 | 1 | bit 7 — hardvér „zmenený“ (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, T-stavy a ďalšie |
| +86 | 1 | port `1FFD` (pri dĺžke 55, pre +3 a +2A) |

Stránky začínajú za hlavičkou (`32 + dĺžka`).

| Pole stránky | Veľkosť | Popis |
|---|---|---|
| dĺžka dát | 2 | `0xFFFF` — stránka bez kompresie, 16 384 bajtov |
| číslo stránky | 1 | |
| dáta | | RLE bez značky konca |

Po rozbalení stránka zaberá 16 384 bajtov.

| Stroj | Priradenie stránok bankám |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K a vyššie | `3…10 → 0…7` |
| Ostatné stránky (ROM) | Nepatria do RAM |

**Režimy hardvéru**

| Kód | Verzia 2 | Verzia 3 |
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

Stroje 128K a vyššie používajú stránky 0–7.

## SLT

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 48K a 128K |
| Stroje a programy | Super Level Loader (viacúrovňové hry); x128 / Z80 (Lunter) |
| Základ | Z80 verzie 2 alebo 3 s pridanou tabuľkou úrovní |

Prípona `slt`. Je to Z80 verzie 2 alebo 3, pri ktorom za poslednou stránkou ide značka `00 00 00 53 4C 54` (`\0\0\0SLT`). Štruktúra Z80 a RLE — pozri [Z80](#z80).

**Tabuľka záznamov (po 8 bajtov)**

| Prvok | Veľkosť | Popis |
|---|---|---|
| typ | 2 | Koniec tabuľky — záznam s typom 0 |
| úroveň | 2 | |
| dĺžka | 4 | |

Nie viac ako 1024 záznamov. Potom dáta záznamov za sebou.

| Typ | Názov | Dáta |
|---|---|---|
| 1 | level | úroveň, komprimovaná RLE Z80 |
| 2 | slt instructions | bez kompresie |
| 3 | slt screen | 6912 bajtov bez kompresie alebo RLE; po rozbalení 6912 |
| 4 | slt picture | bez kompresie |
| 5 | slt pokes | bez kompresie |

## SP

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K a 48K |
| Emulátory | VGASpec (španielsky emulátor) |
| Zdroj | libspectrum `sp.c` |

Prípona `sp`; súbor začína `SP`.

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | dĺžka výpisu |
| +4 | 2 | počiatočná adresa výpisu |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F, potom A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F, potom A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | nepoužíva sa |
| +34 | 1 | okraj (bity 0–2) |
| +35 | 1 | nepoužíva sa |
| +36 | 2 | príznaky: bit 0 — IFF1, bit 2 — IFF2, režim prerušení: bit 3 → IM 0, inak bit 1 → IM 2, inak IM 1 |
| +38 | dĺžka | RAM od počiatočnej adresy |

| Podmienka | Význam |
|---|---|
| Hranice | `začiatok + dĺžka ≤ #10000` |
| Bajty pod `#4000` | Patria ROM |
| Výpis končí na `#8000` alebo skôr | Stroj 16K |
| Inak | 48K |

## SZX

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE a iné (podľa kódov strojov) |
| Emulátory | Spectaculator (ZX-State), Fuse |
| Zdroje | Špecifikácia spectaculator.com „ZX-State“, libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). Súbor začína `ZXST`.

| Posun | Veľkosť | Pole |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | kód stroja |
| +7 | 1 | príznaky |
| +8 | | bloky: identifikátor (4), veľkosť (4), dáta |

Hlavné bloky:

| Blok | Minimum | Obsah |
|---|---|---|
| `Z80R` | 29 | Registre Z80, pozri nižšie. Úplný blok — 37 bajtov; Fuse inú dĺžku neprijíma. |
| `SPCR` | 3 | Porty Spectrum, pozri nižšie. Úplný blok — 8 bajtov. |
| `RAMP` | 3 | Stránka pamäte, pozri nižšie. |
| `CRTR` | — | Tvorca, pozri nižšie. |

**Blok `Z80R`**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | AF | Nižší bajt — F. |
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
| +29 | 4 | takty | Od začiatku snímky. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | príznaky |  |
| +35 | 2 | MEMPTR |  |

**Blok `SPCR`**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | okraj | Bity 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` pri +2A, +3, +3e a Scorpion, `EFF7` pri Pentagon 1024 (tak ich čítajú Fuse a Xpeccy+). |
| +3 | 1 | `FE` | Posledný výstup do portu `FE` (od verzie 1.1). |
| +4 | 4 | rezerva |  |

**Blok `RAMP`**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | príznaky | Bit 0 — komprimované zlib. |
| +2 | 1 | číslo stránky | Fuse prijíma do 63. |
| +3 | … | dáta | 16 384 bajtov alebo prúd zlib. |

**Blok `CRTR`**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 32 | názov |  |
| +32 | 2 | verzia major |  |
| +34 | 2 | verzia minor |  |
| +36 | … | dáta | Dáta tvorcu. |

**Staré súbory libspectrum.** libspectrum do 0.5.0 vrátane zapisoval do `Z80R` A skôr než F (v AF a AF'). Takéto súbory sa poznajú podľa podpisu `libspectrum: x.y.z` v dátach `CRTR` (verzia `0.y.z` s `y < 5` alebo `0.5.0`; štvrté číslo, ako pri Fuse, sa neberie do úvahy); A a F sú v nich vymenené.

Stránka zlib: hlavička (metóda 8, kontrolný súčet hlavičky je deliteľný 31), deflate, kontrolný súčet Adler-32.

**Kódy strojov**

| Kód | Stroj | Kód | Stroj |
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

Rozloženie 128K (stránky 0–7) majú všetky stroje okrem 0, 1, 8, 9, 12, 15. Bajt 2 bloku `SPCR` — `1FFD` pre kódy 4, 5, 6 a 10 (Scorpion) a `EFF7` pre kód 14 (Pentagon 1024). Kódy strojov sa zhodujú s libspectrum.

---

# Nosiče

## SD image

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum Next, ZX Spectrum s divMMC, ZX-Uno |
| Stroje a DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emulátory | Emulátory s podporou DivMMC a Next |

Sektorový výpis karty (`.img`, `.mmc`, `.sd`; tiež `.hdf` s zväzkom FAT) s oddielom FAT12, FAT16 alebo FAT32. Sektory po 512 bajtov.

**Kde leží zväzok**

| Prípad | Pravidlo |
|---|---|
| Súbor — [HDF](#hdf) (`RS-IDE`) | Základ posunov — „posun dát“ hlavičky. HDF s príznakom „polovičné sektory“ (8 bitov) nemá zväzok FAT |
| Sektor 0 (od základu), `+0x1FE…+0x1FF` = `55 AA` | Tabuľka oddielov MBR: 4 záznamy po 16 bajtov, počnúc `+0x1BE`. Používa sa prvý oddiel s typom z `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, varianty LBA), ktorý má `LBA ≠ 0`, počet sektorov ≠ 0, začiatok vnútri súboru a správny zavádzací sektor FAT |
| Inak | Zväzok začína sektorom 0 („superfloppy“) |

**Záznam oddielu MBR (16 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 1 | príznak zavádzania | |
| +1 | 3 | CHS začiatku | Typicky `01 01 00`. |
| +4 | 1 | typ | Pozri vyššie. |
| +5 | 3 | CHS konca | Typicky `FE FF FF`. |
| +8 | 4 | LBA začiatku | Sektorov po 512 bajtov. |
| +12 | 4 | počet sektorov | |

**Zavádzací sektor FAT**

| Posun | Veľkosť | Pole | Prípustné hodnoty |
|---|---|---|---|
| +0x0B | 2 | bajtov na sektor | mocnina dvoch, 512…4096 |
| +0x0D | 1 | sektorov na klaster | mocnina dvoch, 1…128 |
| +0x0E | 2 | rezervovaných sektorov | nie 0 |
| +0x10 | 1 | počet FAT | 1…4 |
| +0x11 | 2 | záznamov koreňa | FAT12/16 — nie 0; FAT32 — 0 |
| +0x13 | 2 | sektorov spolu (16 bitov) | presne jedno z dvoch polí (16 bitov alebo 32 bitov) nie je 0 |
| +0x16 | 2 | sektorov na FAT (FAT12/16) | 0 — je to FAT32 |
| +0x20 | 4 | sektorov spolu (32 bitov) | |
| +0x24 | 4 | sektorov na FAT (FAT32) | nie 0; `sektorov × bajtov × 8` nie viac ako `2^32` |
| +0x2A | 2 | verzia (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, záloha zavádzacieho sektora (FAT32) | menej ako počet rezervovaných |
| +0x1FE | 2 | `55 AA` | povinné |

Začiatok dát: `rezervované + FAT × sektorov na FAT + koreň (32 × záznamov / bajtov na sektor)`. Typ FAT sa určuje podľa počtu klastrov. Krátke názvy 8.3 sa uchovávajú v CP866 (pozri [TRD](#názvy-a-kódovanie-cp866)).

**Typické rozloženie karty pre Next**

| Čo | Význam |
|---|---|
| MBR | Jeden záznam oddielu: začiatok LBA 63, do konca karty. Typ `0x0C` (FAT32 LBA) od 512 MB, `0x0E` (FAT16 LBA) menej. CHS začiatku `01 01 00`, konca `FE FF FF`. Podpis `55 AA`. |
| Oddiel | FAT32 od 512 MB, inak FAT16, menovka `ZXNEXT`. |
| Polia „geometria“ zavádzacieho sektora | `+0x18` = 63 sektorov na stopu, `+0x1A` = 255 hláv, `+0x1C` (4 bajty) = 63 skrytých sektorov (posun oddielu); pri FAT32 to isté v záložnom zavádzacom sektore (sektor 6 oddielu). |

## HDF

| Kde sa používa | |
|---|---|
| Počítače | ZX Spectrum s divIDE, ZXATASP; +3e s IDE |
| Stroje a DOS | Disky IDE: divIDE, ZXATASP, +3e (IDEDOS); zväzok FAT (esxDOS, DivIDE, DivMMC) |
| Emulátory a nástroje | RAMsoft HDF pre IDE v emulátoroch (Fuse, ZEsarUX, EightyOne), hdfmonkey |

Obraz pevného disku IDE rodiny RS-IDE (Ramsoft RealSpectrum; zapisujú ho Fuse, ZEsarUX, EightyOne, hdfmonkey): hlavička a sektory disku IDE za sebou.

**Hlavička (`0x80` bajtov; čísla little-endian)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 7 | signatúra | `RS-IDE` a `0x1A`. |
| +0x07 | 1 | revízia | BCD: `0x10` (1.0) alebo `0x11` (1.1). |
| +0x08 | 1 | príznaky | Bit 0: uložený je len nižší bajt každého 16-bitového slova („polovičné“ sektory, 8-bitové rozhrania). |
| +0x09 | 2 | posun dát | Zvyčajne `0x80`; od `0x80` do veľkosti súboru. |
| +0x0B | 11 | rezervované | |
| +0x16 | 106 (`0x6A`) | začiatok odpovede ATA `IDENTIFY DEVICE` | Slová 0…52. |

**Slová IDENTIFY**

| Slová | Čo |
|---|---|
| 1 | Valce |
| 3 | Hlavy |
| 6 | Sektorov na stope |
| 10–19 | Sériové číslo |
| 27–46 | Model (reťazce ATA: v slove sú znaky preusporiadané, doplnené medzerami) |

**Obsah.** Dáta disku od `posunu dát`: zväzok FAT (esxDOS, DivIDE, DivMMC; MBR s oddielom FAT alebo FAT bez MBR, pozri [SD image](#sd-image)) alebo disk +3e IDEDOS.

**Typická hlavička nového obrazu**

| Pole | Význam |
|---|---|
| revízia | `0x11` |
| príznaky | 0 |
| posun dát | `0x80` |
| IDENTIFY slovo 0 | `0x0040` |
| slovo 1 (valce) | `sektorov / (16 × 63)`, od 1 do 16 383 |
| slovo 3 (hlavy) | 16 |
| slovo 6 (sektorov na stope) | 63 |
| slovo 47 | 1 |
| slovo 49 | `0x0200` |

### +3e IDEDOS

Tabuľka oddielov +3e (ResiDOS, `idedos.h`, idedosfs).

**Kde je tabuľka**

| Parameter | Význam |
|---|---|
| Hľadanie | Medzi prvými 64 sektormi disku záznam, ktorého názov je `PLUSIDEDOS` (16 znakov, doplnené medzerami) a typ 1 |
| Začiatok systému | Valec 0, hlava 0, sektor 1 alebo hlava 1 (v nultom sektore MBR, „extended IDEDOS“) |
| Veľkosť sektora | 512 bajtov |
| Veľkosť sektora 256 | Pri „polovičných“ diskoch (príznak hlavičky) a pri diskoch, kde za každým bajtom stojí nulový („interleaved“, 8-bitové rozhranie bez príznaku) |

**Záznam tabuľky (64 bajtov)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x00 | 16 | názov | |
| +0x10 | 1 | typ | 0 — voľný záznam. |
| +0x11 | 2 | začiatočný valec | |
| +0x13 | 1 | začiatočná hlava | |
| +0x14 | 2 | koncový valec | |
| +0x16 | 1 | koncová hlava | |
| +0x17 | 4 | najväčší logický sektor | Pri systémovom oddiele — veľkosť tabuľky v sektoroch mínus 1. |
| +0x20 | 32 | dáta podľa typu | Pozri nižšie. |

**Dáta systémového oddielu (od `+0x20` záznamu)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0x20 | 2 | valcov | |
| +0x22 | 1 | hláv | Nie 0 |
| +0x23 | 1 | sektorov na stope | Nie 0 |
| +0x24 | 2 | sektorov na valec | |
| +0x26 | 2 | najväčšie číslo oddielu | |

Počet záznamov: `min(najväčšie číslo + 1, veľkosť tabuľky / 64, 4096)`. Oddiel začína sektorom `(valec × hláv + hlava) × sektorov na stope`; dĺžka — do koncového (valec, hlava) vrátane.

**Typy oddielov**

| Typ | Názov | Typ | Názov |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | iný | Other |

Typy `0xFE` a vyššie sú rezervované.

**Blok parametrov +3DOS (XDPB, od `+0x20` záznamu)**

| Posun | Veľkosť | Pole | Popis |
|---|---|---|---|
| +0 | 2 | SPT | Záznamov po 128 bajtov na stopu. |
| +2 | 1 | BSH | Posun bloku: veľkosť bloku `128 << BSH`; prípustné 3…7. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Maska extentu. |
| +5 | 2 | DSM | Najväčšie číslo bloku; blokov `DSM + 1`. |
| +7 | 2 | DRM | Najväčšie číslo záznamu adresára. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Blokov adresára = počet vedúcich jednotiek slova `AL0·256 + AL1`; nie 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Rezervovaných stôp. |
| ďalej | | PSH, PHM | |

**Podmienky bloku parametrov**

| Podmienka | Význam |
|---|---|
| `SPT` | Nie 0 |
| `DRM + 1` | Nie viac ako `blokov adresára × veľkosť bloku / 32` |
| `DSM` | Nie menej ako blokov adresára |
| Rezervované stopy a bloky | `OFF × SPT × 128 + blokov × veľkosť bloku` sa zmestia do oddielu a do disku |

**Adresár.** Záznamy po 32 bajtov — ako CP/M (pozri [DSK](#dsk)): používateľ (viac ako 15 — nie súbor), názov, prípona, extent, S1, S2, RC, bloky (bajty, a pri 256 blokoch a viac — slová, po 8). Súbory majú hlavičky PLUS3DOS a AMSDOS, ako na [DSK](#dsk).

---

# Register kontrolných súčtov a kódovaní

| Téma | Kde je opísané |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, blok ROM | [TAP](#tap) |
| UDI: CRC-32, tri varianty | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| BS-DOS FAT | [MBD, MBH](#mbd-mbh) |
| Hlavičky +3DOS a AMSDOS | [DSK](#dsk) |
| Súbor IS-DOS | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| MDOS FAT (kontrolný súčet neexistuje) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 a ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| Kódovanie CP866 | [TRD](#názvy-a-kódovanie-cp866) |
