# Formáty souborů ZX Spectrum a Sinclair

## Obsah

- [Značení](#značení)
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
- [Disky jiných systémů](#disky-jiných-systémů)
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
- [Snímky paměti](#snímky-paměti)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Nosiče](#nosiče)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Rejstřík kontrolních součtů a kódování](#rejstřík-kontrolních-součtů-a-kódování)

---

# Značení

| Značení | Význam |
|---|---|
| Pořadí bajtů | little-endian (nejprve nižší bajt), pokud není v oddílu uvedeno jinak |
| big-endian | jen tam, kde je to v oddílu uvedeno (pole QL a řady dalších formátů) |
| `+0x0E` | posun od začátku struktury, šestnáctkově |
| Velikost | desítkově, v bajtech |
| `#FF`, `0xFF` | šestnáctková čísla |

# TR-DOS

Disk Beta Disk / TR-DOS a jeho kontejnery. Společné struktury (adresace, adresář, typy souborů, systémový sektor) jsou popsány jednou, v oddílu [TRD](#trd); ostatní formáty této rodiny na něj odkazují.

## TRD

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM a další klony ZX Spectrum s řadičem Beta Disk |
| Emulátory | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 a další |

Surový obraz disku Beta Disk: sektory za sebou. TR-DOS (Technology Research DOS) je základní souborový systém klonů Spectra s Beta Disk. Stejný adresář a systémový sektor se používají v kontejnerech [FDI](#fdi), [FDD](#fdd), [UDI](#udi), [TD0](#td0); kontejnery se liší jen způsobem hledání sektoru podle čísla. Adresář je i v [SCL](#scl).

**Příznak TRD**

| Příznak | Hodnota |
|---|---|
| Délka | alespoň `0x900` bajtů |
| Systémový sektor | v sektoru 8 stopy 0 (`+0x800`) je platný systémový sektor |
| Přípona | nepoužívá se |

**Rozložení**

| Parametr | Hodnota |
|---|---|
| Posun sektoru | `lineární_stopa × 4096 + sektor × 256` |
| Střídání stran | stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak dále |
| Plný disk | 80 válců × 2 strany = 160 lineárních stop = 655 360 bajtů |
| Ořezaný obraz | konec obrazu může chybět; chybějící sektory se považují za nulové |
| Počet stop | větší z hodnot „délka souboru, zaokrouhlená nahoru na 4096“ a hodnoty podle typu disku (`0x16` → 160, `0x17` a `0x18` → 80, `0x19` → 40) |

**Geometrie**

| Co | Hodnota |
|---|---|
| Sektor | 256 bajtů, 16 na stopě |
| Stop | 160 lineárních (80 válců, 2 strany) nebo 80 (40 válců) |
| Velikost plného obrazu | 655 360 (80×2) nebo 327 680 (40×2) bajtů |
| Prokládání | žádné, sektory jdou podle čísel 0…15 |

**Prázdný zformátovaný disk**

| Co | Hodnota |
|---|---|
| Obsah | nuly, poté systémový sektor |
| Válců | 40 nebo 80 |
| První volný sektor | 0 |
| První volná stopa | 1 |
| Typ disku | `0x16` pro 80 válců, `0x17` pro 40 |
| Počet souborů | 0 |
| Volných sektorů | `(válce × 2 − 1) × 16` (2544 nebo 1264) |
| Příznak TR-DOS | `0x10` |
| Jmenovka (11 bajtů) | doplňuje se mezerami |

### Adresace TR-DOS

| Parametr | Hodnota |
|---|---|
| Lineární stopa | `válec × 2 + strana` |
| Sektor | 256 bajtů, 16 na stopě |
| Číslo sektoru v řadiči | R = 1…16 |
| Číslo sektoru v tabulkách | 0…15 (R − 1); číslo v závorkách — R |

### Adresář TR-DOS

Adresář zabírá 8 sektorů (stopa 0, sektory 0–7), po 16 záznamech po 16 bajtech. Nejvýše 128 záznamů.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | název | Název souboru, doplněný mezerami. První bajt 0 — konec adresáře, 1 — soubor smazán. |
| +0x08 | 1 | typ | Písmeno typu (viz tabulka níže). |
| +0x09 | 2 | start | Adresa startu; u BASICu — celková délka dat (program a proměnné). |
| +0x0B | 2 | length | Délka v bajtech; u BASICu — délka samotného programu bez proměnných. |
| +0x0D | 1 | sectors | Délka souboru v sektorech. |
| +0x0E | 1 | sektor | Číslo prvního sektoru (0–15). |
| +0x0F | 1 | stopa | Číslo první lineární stopy. |

Soubor zabírá `sectors` sektorů za sebou, počítáno podle lineárních pozic `stopa × 16 + sektor`, tedy s přechodem přes hranice stop.

### Typy souborů TR-DOS

| Typ | Význam | Pole |
|---|---|---|
| `B` | BASIC | `start` — celková délka (program + proměnné), `length` — program. Za daty následuje konec s automatickým startem `80 AA lo hi` (číslo řádku). |
| `C` | kód | `start` — adresa, `length` — délka. |
| `D` | data (pole) | `start` — parametr pole, `length` — délka. Příznak pole leží v bajtu `+0x09`, tedy v nižším bajtu `start`: bit 6 = 1 — číselné pole, 0 — znakové; bajt `+0x0A` se nepoužívá. |
| `#` | proud (soubor PRINT) | jako data. |
| jakýkoli jiný | — | pole typu uchovává libovolný bajt; ostatní písmena se vykládají jako kód. |

V raných implementacích byla pole u BASICu zapsána obráceně (`start` — program, `length` — vše dohromady, konec za `length`). Takový soubor se pozná podle znaků: `length > start`, konec `80 AA` stojí na `length` a na `start` jej není.

### Systémový sektor TR-DOS

Stopa 0, sektor 8 („sektor 9“); `+0x800` v TRD.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 225 | — | Nepoužívá se (`+0x00…+0xE0`). |
| +0xE1 | 1 | první volný sektor | Číslo sektoru (0–15) na stopě z následujícího pole. |
| +0xE2 | 1 | první volná stopa | Lineární stopa. |
| +0xE3 | 1 | typ disku | Viz tabulka „Typy disku“ níže. |
| +0xE4 | 1 | počet souborů | Záznamů v adresáři (včetně smazaných). |
| +0xE5 | 2 | volných sektorů | |
| +0xE7 | 1 | příznak TR-DOS | Vždy `0x10`. |
| +0xE8 | 12 | — | Nepoužívá se (`+0xE8…+0xF3`). |
| +0xF4 | 1 | smazaných souborů | |
| +0xF5 | 11 | jmenovka | TR-DOS zobrazuje prvních 8 bajtů; poslední tři — tisknutelné ASCII (`0x20–0x7E`). |

**Typy disku (`+0xE3`)**

| Hodnota | Význam |
|---|---|
| `0x16` | 80 stop, dvě strany |
| `0x17` | 40 stop, dvě strany |
| `0x18` | 80 stop, jedna strana |
| `0x19` | 40 stop, jedna strana |

**Příznak disku TR-DOS**

| Pole | Podmínka |
|---|---|
| `+0xE3` | v rozsahu `0x16–0x19` |
| `+0xE4` | nejvýše 142 |
| `+0xE7` | `0x10` |

Správný disk obsahuje nejvýše 128 souborů. U nestandardních zaváděcích disků může být sektor 9 vynulován při `+0xE7 = 0x10`; adresář pak končí prvním záznamem, který má první bajt 0 nebo v názvu řídicí kód (kromě prvního bajtu 1).

### Zápis v TR-DOS

- Nový soubor se uloží do prvního volného sektoru (`+0xE1/+0xE2`), záznam se přidá na konec adresáře, čítač volných sektorů se zmenší.
- Smazání uloží `1` do prvního bajtu názvu a zvětší čítač smazaných.
- Zhutnění posune soubory k sobě a odstraní smazané záznamy.
- Jmenovka, název, typ a parametry jsou uloženy v záznamech adresáře a v systémovém sektoru.
- Zhutněný obraz lze ořezat před prvním volným sektorem (ale ne kratší než `0x900`).

### Názvy a kódování CP866

- Názvy v TR-DOS, na PC a ve FAT (krátké názvy), v [IS-DOS](#is-dos) jsou uloženy v CP866.
- Názvy Spectra — ASCII a sada ZX (`£` na `0x60`, `©` na `0x7F`).

| Kódy | Význam |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Pseudografika |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` a nezlomitelná mezera |
| `0x00–0x1F`, `0x7F` | Řídicí kódy |

## SCL

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Soubory TR-DOS (Beta Disk) v jednom archivu bez prázdného místa |
| Emulátory | UnrealSpeccy, Xpeccy, Fuse a další |

Archiv souborů TR-DOS bez prázdného místa: hlavička, záznamy adresáře, data souborů po celých sektorech, kontrolní součet. Typy souborů a pole záznamu — viz [TRD](#trd).

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatura | `SINCLAIR`. |
| +0x08 | 1 | počet souborů | 0–255. |
| +0x09 | 14 × N | záznamy | Záznamy souborů, viz níže. |
| za záznamy | součet `sectors × 256` | data | Data souborů za sebou, každý zabírá celý počet sektorů. |
| na konci | 4 | kontrolní součet | Viz níže. |

**Záznam souboru (14 bajtů)** — záznam adresáře TRD bez posledních dvou bajtů (sektor a stopa)

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | název | Název TR-DOS, doplněný mezerami. |
| +0x08 | 1 | typ | Písmeno typu. |
| +0x09 | 2 | start | Jako v adresáři TR-DOS. |
| +0x0B | 2 | length | Jako v adresáři TR-DOS. |
| +0x0D | 1 | sectors | Délka souboru v sektorech. |

Minimální délka souboru — `9 + 4` bajtů.

**Kontrolní součet.** Součet všech předchozích bajtů souboru (od začátku do konce dat), 32bitové číslo little-endian. V části obrazů je součet zapsán o 65 536 menší (chyba starých programů v Pascalu, které porovnávaly znaménková 32bitová čísla).

**Omezení**

- Až 255 souborů (v TRD, FDI a ostatních obrazech TR-DOS — až 128).
- Nový soubor se přidá na konec; při smazání se soubor fyzicky odstraní.

## Hobeta

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Samostatné soubory TR-DOS na PC |
| Přípony | `.$b`, `.$c`, `.$d`, `.$#` (písmeno typu TR-DOS) |

Jeden soubor TR-DOS s 17bajtovou hlavičkou. Přípona: `.$` a písmeno typu; u souboru bez hlavičky se k názvu přidává `!`. Typy a pole — viz [TRD](#trd).

Příznak formátu: délka není menší než 17 bajtů a kontrolní součet hlavičky sedí.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | název | Název TR-DOS. |
| +0x08 | 1 | typ | Písmeno typu. |
| +0x09 | 2 | start | Jako v adresáři TR-DOS. |
| +0x0B | 2 | length | Jako v adresáři TR-DOS. |
| +0x0D | 1 | — | Vždy 0: nižší bajt slova „obsazeno bajtů“ (`sectors × 256`) v `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Délka v sektorech (vyšší bajt téhož slova). |
| +0x0F | 2 | kontrolní součet | Viz níže. |
| +0x11 | … | data | Tělo souboru, doplněné nulami do `sectors × 256`. |

**Kontrolní součet**: z prvních 15 bajtů hlavičky (`h[0]…h[14]`) se sčítá `257 × h[i] + i`, výsledek modulo 65 536. Rovnocenný zápis: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Varianty zpracování**

| Program | Zvláštnosti |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | Při čtení součet neověřuje; sektory bere z `+0x0D`, pokud tam není 0, jinak z `+0x0E`; chybějící konec těla doplní nulami |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Čte `+0x0D…+0x0E` jako slovo a vyžaduje, aby se rovnalo `length` zaokrouhlené nahoru na 256 |

---

## FDI

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Stroje a DOS | Disky TR-DOS (Beta Disk), a také IS-DOS |
| Programy | UKV Spectrum Debugger, Spectaculator |
| Zvláštnost | Uchovává nestandardní čísla a velikosti sektorů |

Obraz UKV Spectrum Debugger / Spectaculator: hlavička, seznamy sektorů podle stop, data. Adresář, systémový sektor a typy souborů TR-DOS — viz [TRD](#trd).

**Hlavička**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 3 | signatura | `FDI`. |
| +0x03 | 1 | ochrana proti zápisu | Není 0 — obraz je chráněn proti zápisu. |
| +0x04 | 2 | válce | `válce × strany ≤ 256`. |
| +0x06 | 2 | strany | 2. |
| +0x08 | 2 | posun textu | |
| +0x0A | 2 | posun dat | Základ všech posunů dat sektorů. |
| +0x0C | 2 | délka dod. hlavičky | Dále začínají hlavičky stop. |
| +0x0E | `+0x0C` | dod. hlavička | |

Hned za ní jdou hlavičky stop (v pořadí `válec × 2 + strana`).

**Hlavička stopy (7 bajtů) a seznam sektorů**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 4 | posun stopy | Vzhledem k „posunu dat“. |
| +4 | 2 | vyhrazeno | |
| +6 | 1 | počet sektorů `n` | |
| +7 | 7 × n | sektory | Viz níže. |

Záznam sektoru (7 bajtů):

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C | Číslo válce. |
| +1 | 1 | H | Číslo strany. |
| +2 | 1 | R | Číslo sektoru. |
| +3 | 1 | N | Kód velikosti: velikost `128 << N`. |
| +4 | 1 | příznaky | Příznaky CRC a smazaných dat. |
| +5 | 2 | posun dat | Vzhledem k začátku dat stopy. |

Posun dat sektoru v souboru = `posun dat + posun stopy + posun sektoru`.

**Zvláštnosti**

- Sektory TR-DOS mají N = 1 (256 bajtů); sektor se hledá podle `R == číslo + 1`.
- Disk IS-DOS ve FDI: 5 sektorů po 1024 bajtech na stopě (číslování 1–4 a 9, nadbytečný sektor jako 105 jde poslední). První sektor stopy 0 o velikosti 1024 bajtů začíná `18 5E`.

## FDD

| Kde se používá | |
|---|---|
| Počítače | Scorpion ZS-256 a další klony s Beta Disk |
| Emulátory | Emulátor Scorpion (MOA) |
| Stroje a DOS | Disky TR-DOS |

Obraz emulátoru Scorpion (MOA). Adresář, systémový sektor a typy souborů TR-DOS — viz [TRD](#trd).

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatura | `SPM DISK`. |
| +0x08 | 22 | — | Pokračování řetězce: `SPM DISK (c) 1996 MOA v0.1` a mezery do 30 bajtů. |
| +0x1E | 1 | válce | Počet stop = `válce × 2`. |
| +0x1F | 1 | strany | 2. |
| +0x20 | 4 | — | Nuly. |
| +0x24 | 4 × počet stop | tabulka stop | Posuny hlaviček stop v souboru, po 4 bajtech (nejprve nižší), v pořadí „válec, poté strana“. Obvykle je zapsáno 170 záznamů (85 válců × 2), nadbytečné jsou nuly, takže první stopa začíná na `0x2CC`. |

**Hlavička stopy**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | počet sektorů | 16. |
| +2 | 30 × 8 | záznamy sektorů | 30 záznamů, prvních 16 je vyplněno, ostatní jsou nuly. |
| +242 | 16 × 256 | data | Celá stopa — 4338 bajtů. Data sektoru se najdou podle posunu v jeho záznamu. |

**Záznam sektoru (8 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C` — válec, `H` — 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | posun dat | Posun dat tohoto sektoru v souboru. |

Sektor se určuje polohou v tabulce: záznam `s` — sektor `s` (R = `s + 1`). Velikost sektoru 256 bajtů. Sektor 9 stopy 0 je systémový sektor TR-DOS.

## UDI

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emulátory | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Zvláštnost | Surové stopy MFM: hodí se i pro chráněné disky |

Ultra Disk Image emulátoru Unreal Speccy: surové stopy MFM. Adresář, systémový sektor a typy souborů TR-DOS — viz [TRD](#trd).

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatura | `UDI!`; `udi!` — komprimovaná varianta. |
| +0x04 | 4 | velikost | Velikost souboru bez závěrečného CRC32. |
| +0x08 | 1 | verze | |
| +0x09 | 1 | max válec | Válců = hodnota + 1. |
| +0x0A | 1 | max strana | Stran = hodnota + 1 (nejvýše 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | dod. hlavička | Délka; stopy začínají na `+0x10 + dod. hlavička`. |

Minimální délka souboru — 16 bajtů. Stopy jdou v pořadí „válec, poté strany“. Pro každou:

| Velikost | Pole | Popis |
|---|---|---|
| 1 | typ | 0 — MFM. |
| 2 | délka `len` | Bajtů proudu stopy. |
| `len` | proud | Surové bajty MFM. |
| `⌈len/8⌉` | mapa | Mapa synchrobajtů. |

Sektory se v proudu nacházejí podle značek.

| Prvek | Hodnota |
|---|---|
| Hlavička sektoru | `A1 FE C H R N crc crc` |
| Značka dat | `A1 FB` (nebo `F8`–`FA`) do 80 bajtů za hlavičkou |
| Data | `128 << N` bajtů |

**CRC32** na konci souboru. Vyskytují se tři varianty:

| Varianta | Popis |
|---|---|
| Chybné CRC Unreal Speccy | Registr se invertuje kolem každého bajtu a posouvá aritmeticky |
| Standardní CRC-32 | Polynom `0xEDB88320`, počáteční hodnota `0xFFFFFFFF` |
| Standardní, začátek 0 | Totéž, počáteční hodnota 0 |

## TD0

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 128 a klony s Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programy | Teledisk (Sydex), PC |
| Zvláštnost | Obrazy disků různých systémů, včetně komprimovaných (LZHUF) |
| Zdroje | MAME (`td0_dsk.cpp`), fluxfox, a2kit podle poznámek Dunfielda |

Obraz programu Teledisk (Sydex), včetně komprimované varianty.

**Hlavička (12 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 2 | signatura | `TD` — bez komprese, `td` — zbytek komprimován LZHUF. |
| +0x02 | 1 | číslo svazku | |
| +0x03 | 1 | kontrolní pole | |
| +0x04 | 1 | verze | 10…21. |
| +0x05 | 1 | rychlost | Bity 0–6 (nejvýše 2); bit 7 — samostatný příznak. |
| +0x06 | 1 | typ mechaniky | |
| +0x07 | 1 | krok | Bit 7 — je přítomen komentář. |
| +0x08 | 1 | příznak DOS | |
| +0x09 | 1 | strany | Nejvýše 2. |
| +0x0A | 2 | CRC hlavičky | CRC-16 z bajtů `+0x00…+0x09`. |

**Komprese (`td`)**

| Parametr | Hodnota |
|---|---|
| Co je komprimováno | Vše za 12 bajty hlavičky |
| Algoritmus | LZHUF (Okumura a Yoshizaki): adaptivní Huffmanovo kódování nad LZSS |
| Okno | 4096 bajtů, předvyplněné mezerami |
| Pořadí bitů | Čtou se od nejvyššího |

**Obsah za hlavičkou**

| № | Prvek | Obsah |
|---|---|---|
| 1 | Komentář (je-li v `+0x07` bit 7) | Blok komentáře |
| 2 | Stopy do hlavičky s počtem sektorů `0xFF` | Hlavička stopy, poté pro každý sektor hlavička sektoru a blok dat |

**Blok komentáře**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | CRC-16 | Počítá se z délky, data a textu. |
| +2 | 2 | `len` | Délka textu. |
| +4 | 1 | rok |  |
| +5 | 1 | měsíc |  |
| +6 | 1 | den |  |
| +7 | 1 | hodina |  |
| +8 | 1 | minuta |  |
| +9 | 1 | sekunda |  |
| +10 | `len` | text |  |

**Hlavička stopy (4 bajty)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | počet sektorů | `0xFF` — konec stop. |
| +1 | 1 | válec |  |
| +2 | 1 | strana | Bit 0. |
| +3 | 1 | CRC | Nižší bajt CRC-16 z prvních tří bajtů. |

**Hlavička sektoru (6 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | příznaky | Viz níže. |
| +5 | 1 | CRC | Nižší bajt CRC-16 dat sektoru. |

**Blok dat sektoru**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | délka | Délka bloku spolu s bajtem způsobu. |
| +2 | 1 | způsob | Viz níže. |
| +3 | délka − 1 | data |  |

**Způsoby uložení dat sektoru (první bajt bloku)**

| Způsob | Co se ukládá |
|---|---|
| 0 | Data tak, jak jsou. |
| 1 | Opakování: čítač (2 bajty) a vzor ze dvou bajtů. |
| 2 | Posloupnost dvojic: `k, n`; při `k = 0` — `n` bajtů tak, jak jsou, jinak se vzor z `2 × k` bajtů opakuje `n`krát. Opakování přesahující velikost sektoru se ořízne. |

Velikost sektoru `128 << N` (N nejvýše 6).

**Příznaky sektoru**

| Příznak | Význam |
|---|---|
| `0x02` | Chyba CRC |
| `0x04` | Smazaná data |
| `0x10` | Sektor není přidělen DOS |
| `0x20` | Chybí datové pole |

Sektor s `flags & 0x30 ≠ 0` data neobsahuje.

**CRC-16 Teledisk**: polynom `0xA097`, počáteční hodnota 0, nejvyšší bit první.

Disk „More Mandy“ (zaváděcí sektor `18 05`, sektory po 512 bajtech) je vlastní formát, ne IS-DOS. Pro IS-DOS je třeba zaváděcí sektor `18 5E` mezi sektory o 1024 bajtech stopy 0.

---

# Pásky

## TAP

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Téměř všechny emulátory ZX Spectrum |

Nejjednodušší formát pásky: řetězec bloků v podobě, v jaké je zapisuje ROM Spectra. Signatura neexistuje, přípona `.tap`; soubor se celý rozkládá na bloky.

**Blok**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | délka `w` | Počet bajtů dále (příznak + data + kontrolní bajt), `w ≥ 2`. |
| +2 | 1 | příznak | `0x00` — hlavička, `0xFF` — data; možné jsou i jiné hodnoty. |
| +3 | `w − 2` | data | |
| +2+w−1 | 1 | kontrolní bajt | XOR příznaku a všech bajtů dat. |

Blok je hlavička, pokud je příznak roven 0 a dat je přesně 17 bajtů.

**Hlavička ROM (17 bajtů dat)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | typ | 0 — Program, 1 — Number array, 2 — Character array, 3 — Bytes. |
| +1 | 10 | název | Doplněný mezerami. |
| +11 | 2 | délka dat | Následujícího bloku. |
| +13 | 2 | parametr 1 | Program: číslo řádku automatického spuštění (více než 9999 — bez automatického spuštění); Bytes: počáteční adresa; pole: název proměnné ve vyšším bajtu. |
| +15 | 2 | parametr 2 | Program: délka programu bez proměnných; Bytes: u páskových programů obvykle 32768. |

## TZX

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Spectaculator, Fuse a další |
| Zvláštnost | Přesný záznam kazety, včetně nestandardních zavaděčů |
| Zdroje | Specifikace TZX 1.20 (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

Přesný záznam kazety: bloky s různými způsoby kódování impulzů.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 8 | signatura | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Verze (1). |
| +0x09 | 1 | minor | Verze (20 pro TZX 1.20). |
| +0x0A | … | bloky | Bajt ID a tělo; délka těla je dána ID. |

Minimální délka souboru — 10 bajtů. Blok s neznámým ID má délku `4 + u32` (jako bloky rozšíření).

**Bloky (ID, značka, délka těla za ID)**

| ID | Značka | Délka těla |
|---|---|---|
| `#10` | Standard | `4 + u16 na posunu 2` (pauza 2, délka 2, data) |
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
| `#23` | Jump | 2 (i16 vzhledem k bloku) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n — u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (pole délky = 0; u části pásek je v něm 4) |
| `#2B` | Signal | 5 (pole délky = 1, úroveň) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + bajt 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 na 0x10` |
| `#40` | Snapshot | `4 + u24 na 1` |
| `#5A` | Glue | 9 |
| jiný | Unknown | `4 + u32` |

Bloky `#21`–`#28` řídí pořadí přehrávání. Relativní odkazy `i16` v blocích Jump, Call seq a Select se počítají v blocích.

Xpeccy+ (`tzxBodySize`) používá stejné délky a pravidlo rozšíření pro neznámé ID. Fuse (libspectrum) nezná bloky `#16`–`#19`, `#26`, `#27`, `#34` a `#40`.

**Standardní blok `#10`**

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 2 | pauza po bloku, ms |
| +2 | 2 | délka dat `L` |
| +4 | `L` | blok jako v TAP: příznak, data, XOR |

Hlavička a data uvnitř `#10` jsou uspořádány stejně jako v [TAP](#tap). Běžný zápis souboru — dva bloky `#10` (hlavička a data) s pauzou 1000 ms.

## PZX

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K/48K/128K/+2/+3, modely Timex a klony |
| Emulátory | Fuse a další |
| Autor formátu | Patrik Rak, verze 1.0 |
| Zvláštnost | Bloky v podstatě popisují impulzy |

Páska Perfect ZX Tape: bloky v podstatě popisují impulzy. Soubor začíná blokem `PZXT`, major verze 1.

**Blok**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 4 | značka | Čtyři písmena. |
| +4 | 4 | velikost `S` | Počet bajtů dále. |
| +8 | `S` | tělo | |

**Značky**

| Značka | Název | Tělo |
|---|---|---|
| `PZXT` | Header | major (1), minor (1), poté řetězce v ASCII, každý zakončený nulou: název, poté dvojice „klíč, hodnota“. |
| `PULS` | Pulses | Posloupnost impulzů: slovo; je-li nastaven bit 15 — jde o čítač opakování (bity 0–14), dále trvání. |
| `DATA` | Data | `u32`: bit 31 — počáteční úroveň, bity 0–30 — počet bitů; `u16` konec (tail, v taktech); `u8` p0 a `u8` p1 — počet impulzů v posloupnostech nuly a jedničky; p0 × `u16` trvání pro nulu; p1 × `u16` pro jedničku; data `⌈bitů / 8⌉` bajtů. |
| `PAUS` | Pause | `u32`: bit 31 — úroveň, bity 0–30 — trvání v taktech (3,5 MHz). |
| `BRWS` | Browse | Text bodu přetáčení. |
| `STOP` | Stop | Zastavení pásky. |

**Standardní zápis bloku TAP**

| Blok | Obsah |
|---|---|
| `PULS` | pilot: čítač `0x8000 \| n`, 2168, 667, 735; `n` = 8063 pro hlavičku (příznak < 128) a 3223 pro data |
| `DATA` | počet bitů = `délka × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, nuly `855, 855`, jedničky `1710, 1710`, data bloku TAP |
| `PAUS` | 3 500 000 taktů (1 sekunda) |

## CSW

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum a další počítače s páskou |
| Autor formátu | Ramsoft, verze 1.01 a 2.0 |
| Zvláštnost | Jen délky impulzů, bez dělení na bloky |

Obdélníkový signál pásky: délky impulzů ve vzorcích. Signatura `Compressed Square Wave` + `0x1A`; verze je v bajtech `+0x17` (major) a `+0x18` (minor).

**Verze 1**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x19 | 2 | frekvence | Vzorků za sekundu. |
| +0x1B | 1 | komprese | 1 — RLE. |
| +0x1C | 1 | příznaky | Bit 0 — počáteční úroveň. |
| +0x1D | 3 | rezerva | Nuly. |
| +0x20 | … | data | RLE |

**Verze 2**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x19 | 4 | frekvence | Vzorků za sekundu. |
| +0x1D | 4 | impulzy | Počet impulzů. |
| +0x21 | 1 | komprese | 1 — RLE, 2 — Z-RLE (RLE sbalené pomocí zlib). |
| +0x22 | 1 | příznaky | Bit 0 — počáteční úroveň. |
| +0x23 | 1 | rozšíření `H` | Délka rozšíření hlavičky. |
| +0x24 | 16 | program | Název programu, ASCII. |
| +0x34 | `H` | rozšíření | Přeskočí se. |
| +0x34 + `H` | … | data | RLE / Z-RLE |

**RLE.** Bajt je délka impulzu ve vzorcích. Bajt 0: délka se nevešla do bajtu, je v následujících čtyřech bajtech (`u32`).

**Hledání bloků ROM.** Délka v taktech = vzorky × 3 500 000 / frekvence. Impulzy se berou po dvojicích a porovnávají s pilotem téhož bloku: pilot 2168 (alespoň 256 impulzů, rychlost 80–125 %), synchronizace 667 + 735, bit 0: 855 + 855, bit 1: 1710 + 1710.

**Turbo bloky.** Mají-li bity po pilotu a synchronizaci ROM jinou délku, dvojice impulzů se rozdělí do dvou skupin. Blok se přijme, jen když je XOR všech bajtů 0, a zapíše se jako `#11` s naměřenými délkami.

## WAV

Zvuková nahrávka: `RIFF`, délka, `WAVE`, potom části „4 písmena, délka `u32`, data“ (lichá délka se doplňuje bajtem).

`fmt `: `+0` druh (1 PCM, 3 float, `$FFFE`: druh je v prvních dvou bajtech GUID na `+24`), `+2` kanály, `+4` frekvence (`u32`), `+14` bitů na vzorek. `data`: vzorky; 8 bitů bez znaménka (střed 128), ostatní se znaménkem. Délka 0 nebo větší než soubor znamená data do konce souboru.

**Impulzy.** Střed a rozkmit signálu se berou v okolí ±1,5 ms. Změna úrovně se počítá, když signál přejde za střed o část rozkmitu; její okamžik je průchod středem s přesností na část vzorku. Potom se bloky hledají jako v [CSW](#csw).

---

# Disky jiných systémů

## DSK

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum +3 a +2A; Amstrad CPC; Amstrad PCW (formát 3) |
| Emulátory a nástroje | CPCEMU, emulátory CPC a +3; SAMdisk a HxCFloppyEmu vytvářejí Extended DSK |

Obraz disku Amstrad CPC / ZX Spectrum +3 ve formátu CPCEMU (`MV - CPCEMU`) nebo Extended (`EXTENDED CPC DSK`). Jde o kontejner: uvnitř je souborový systém +3DOS (varianta CP/M 2.2) nebo jiné rozložení (SAM Coupé, KDI).

Signatura: začátek `MV - CPC` (prvních 8 bajtů) nebo `EXTENDED CPC DSK` (prvních 16).

### Kontejner

**Blok Disk-Info (256 bajtů, `+0x00`)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 34 | signatura | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` nebo `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | tvůrce | Název programu. |
| +0x30 | 1 | válce | |
| +0x31 | 1 | strany | |
| +0x32 | 2 | velikost stopy | Jen CPCEMU: celková velikost stopy s blokem Track-Info (stejná pro všechny). |
| +0x34 | válce × strany | velikosti stop | Jen Extended: vyšší bajt velikosti (velikost = hodnota × 256, 0 — stopa není zformátována). Nejvýše 204 záznamů. |

Stopy jdou v pořadí „válec, strana“.

**Blok Track-Info (256 bajtů před daty stopy)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 12 | signatura | `Track-Info\r\n`. |
| +0x10 | 1 | stopa | Číslo válce. |
| +0x11 | 1 | strana | |
| +0x12 | 2 | — | V Extended — rychlost a režim záznamu. |
| +0x14 | 1 | kód velikosti | N pro formátování. |
| +0x15 | 1 | počet sektorů | Nejvýše 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | bajt-výplň | |
| +0x18 | 8 × n | seznam sektorů | Viz níže. |

**Záznam sektoru (8 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | délka dat | Skutečná délka dat (jen v Extended) |

| Parametr | Hodnota |
|---|---|
| Velikost sektoru | CPCEMU — `128 << N` (N ≤ 8); Extended — pole délky |
| Pořadí dat | Data sektorů leží za sebou za Track-Info v pořadí seznamu |

**Prázdný disk +3 (40 × 1)**

| Parametr | Hodnota |
|---|---|
| Stop × stran | 40 × 1 |
| Sektory | 9, R = 1…9 po 512 bajtech (N = 2) |
| GAP#3 | `0x2A` |
| Výplň | `0xE5` |
| Velikost stopy | `0x1300` (256 + 9 × 512) |
| Velikost souboru | 194 816 bajtů |
| Záznam formátu v zaváděcím sektoru | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, jedna strana, 40 stop, 9 sektorů, N = 2, 1 vyhrazená stopa, blok 1 KB, 2 bloky adresáře, GAP `2A`/`52`) |
| Volno | 173 KB |

Bajt 15 záznamu formátu je „checksum fiddle byte“: pokud je součet všech 512 bajtů sektoru roven 3 modulo 256, disk +3 se považuje za zaváděcí (DOS BOOT čte sektor na `FE00h` a vstupuje na `FE10h`; příručka +3, kap. 8, č. 27; seasip.info „Amstrad CP/M disc formats“).

### Souborový systém +3DOS

**Záznam o formátu disku** (specifikace, 10 bajtů) leží v prvním podle čísla (min R) sektoru stopy 0 strany 0. Je-li jeho první bajt `0xE5`, platí standardní záznam +3.

| Posun | Pole | Přípustné hodnoty |
|---|---|---|
| +0 | typ formátu | 0 (+3, Amstrad) nebo 3 (PCW, dvě strany). |
| +1 | strany (bity 0–1) | 0 — jedna strana; 1 — dvě, střídají se; 2 — dvě, postupně (PCW: strana 0 ven, strana 1 zpět). Bit 7 — dvojitá hustota stop (double track). |
| +2 | stop na stranu | 1…83 |
| +3 | sektorů na stopě | 1…18 |
| +4 | kód velikosti sektoru | 2 (512 bajtů) |
| +5 | vyhrazených stop | |
| +6 | posun bloku (BSH) | 1…4: blok `128 << hodnota` bajtů |
| +7 | bloků pro adresář | ne 0 a méně než všech bloků |
| +8, +9 | GAP čtení/zápisu a formátování | |

Formát disku se určuje podle nejmenšího R na stopě 0 straně 0.

| Minimální R | Formát |
|---|---|
| `0xC1` | CPC Data (žádné vyhrazené stopy) |
| `0x41` | CPC System (2 vyhrazené stopy) |
| jinak | Podle záznamu o formátu |

Formát CPC: až 40 stop, 9 sektorů po 512 bajtech, blok 1024 bajtů, adresář 2 bloky. První bajt záznamu `EB`/`E9` (skok PC/MSX) nebo `SDOS` na posunu 204 (MDOS) znamená, že disk není +3.

Odvozené veličiny:

| Veličina | Výpočet |
|---|---|
| Bloků | `(stop × počet stran − vyhrazeno) × sektorů × 512 / velikost bloku`. |
| Ukazatele bloků | Je-li bloků více než 255 — 8 ukazatelů po 2 bajtech v záznamu, jinak 16 po 1 bajtu. |
| Záznamů adresáře | `bloků adresáře × velikost bloku / 32`. |
| EXM | `(ukazatelů × velikost bloku / 16384) − 1`; pokrytí záznamu není menší než 16 KB. |

**Záznam adresáře (32 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | uživatel | 0…15 — soubor; `0xE5` — smazán; ostatní — není soubor. |
| +1 | 8 | název | 7 bitů; bit 7 — atributy. |
| +9 | 3 | přípona | 7 bitů; bit 7 — atributy (R/O, SYS, archivní). |
| +12 | 1 | EX | Nižších 5 bitů — číslo logického extentu. |
| +13 | 1 | S1 | Nepoužívá se. |
| +14 | 1 | S2 | Nižších 6 bitů — vyšší část čísla extentu: extent = `S2 × 32 + EX`. |
| +15 | 1 | RC | Počet záznamů po 128 bajtech v posledním extentu (nejvýše 0x80). |
| +16 | 16 | bloky | Čísla bloků (bajty nebo slova); nulové se přeskakují. |

Soubor — záznamy jednoho uživatele, názvu a přípony, seřazené podle extentu. Fyzický záznam pokrývá `EXM + 1` logických extentů. Velikost souboru: `(extent posledního záznamu × 128 + RC) × 128`, ale ne více, než je bloků.

**Hlavička PLUS3DOS (128 bajtů) na začátku souboru**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 8 | signatura | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | vydání | 1. |
| +10 | 1 | verze | 0. |
| +11 | 4 | velikost souboru | Spolu s hlavičkou. Nejméně 128. |
| +15 | 1 | typ | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | délka | Dat. |
| +18 | 2 | parametr 1 | Automatické spuštění řádku (Program) / počáteční adresa (Code) / název pole. |
| +20 | 2 | parametr 2 | Program: délka bez proměnných; Code: u páskových programů 32768. |
| +22 | 105 | — | Nepoužívá se, nuly. |
| +127 | 1 | kontrolní součet | Součet bajtů `+0…+126` modulo 256. |

**Hlavička AMSDOS (Amstrad CPC), 128 bajtů.** Soubor bez hlavičky PLUS3DOS může mít hlavičku AMSDOS.

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 1 | uživatel (0…15) |
| +1 | 8 | název |
| +9 | 3 | přípona (bajty 1–11 — tisknutelné ASCII, bit 7 se ignoruje) |
| +18 | 1 | typ: bity 1–3 — 0 BASIC, 1 binární, 2 obrazovka, 3 ASCII; bit 0 — ochrana |
| +21 | 2 | adresa zavedení |
| +24 | 2 | logická délka |
| +26 | 2 | vstupní bod |
| +64 | 3 | délka souboru (24 bitů) |
| +67 | 2 | kontrolní součet: součet bajtů `+0…+66` (16 bitů); nulová hlavička se nepočítá |

**Zápis souboru.** Data: hlavička PLUS3DOS (je-li) + data, doplňují se na záznam 128 bajtů bajtem `0x1A`; zbytek bloku se vyplní `0xE5`. EX a S2 uchovávají vyšší logický extent, kterého záznam dosahuje; RC — počet záznamů v něm. Smazání uloží `0xE5` do bajtu uživatele všech záznamů souboru.

**Ochrana proti kopírování.** Nepravidelné rozložení stop, ukazatele mimo disk, jeden blok u dvou souborů, jeden extent dvakrát — znaky ochrany; takové disky nemají obvyklý adresář.

## D80, D40

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s Didaktik 40/80, Didaktik Gama a Didaktik M |
| Stroje a DOS | Didaktik 80 a Didaktik 40 se systémem MDOS (Česko, Slovensko) |
| Zdroj | Kniha „Rutiny ROM D40“ (George K., Proxima, 1993) |

Disky Didaktik 80 a Didaktik 40 se systémem MDOS.

| Parametr | Hodnota |
|---|---|
| Signatura | `SDOS` na posunu 204 zaváděcího sektoru |
| Počet sektorů | od 15 do 1705 |
| Velikost obrazu | `sektorů × 512` (368 640 pro 40 × 2 × 9, 737 280 pro 80 × 2 × 9) |
| Přípony | `d80`, `d40`; obraz může být ořezán na celý počet sektorů od 14 do 1705 |

**Rozložení.** Sektor 512 bajtů. Logický sektor `n` leží v souboru na posunu `n × 512`; strany se střídají podle válců.

| Logické sektory | Účel |
|---|---|
| 0 | Zaváděcí sektor. |
| 1–5 | FAT (5 sektorů). |
| 6–13 | Adresář: 128 záznamů po 32 bajtech. |
| 14… | Data souborů. |

**Zaváděcí sektor**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x80 | 8 | záznam mechaniky A | Viz „Záznam mechaniky“ níže. |
| +0x8C | 8 | záznam mechaniky B | totéž pro druhou mechaniku. |
| +0xB0 | 8 | záznam formátu | Jako mechanika A: značka. |
| +0xB1 (177) | 1 | příznaky formátu | Bit 4 — dvě strany; bit 3 — zformátováno na Didaktiku 40; bit 2 u 80stopých. |
| +0xB2 (178) | 1 | stop na stranu | |
| +0xB3 (179) | 1 | sektorů na stopě | |
| +0xB4 (180) | 1 | | 0. Kopie formátu v `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | jmenovka | Název disku. |
| +0xCA (202) | 2 | náhodný identifikátor | Odlišuje disky se stejným názvem. |
| +0xCC (204) | 4 | `SDOS` | Signatura. |

**Záznam mechaniky (8 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | značka | `0x81` — mechanika, která disk zformátovala. |
| +1 | 1 | příznaky |  |
| +2 | 1 | stop |  |
| +3 | 1 | sektorů | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | příznaky |  |
| +6 | 1 | stop |  |
| +7 | 1 | sektorů |  |

Celkem sektorů: `stop × stran × sektorů`; nejvýše 1705 (5 × 341 záznamů FAT) a více než 14.

**FAT (12 bitů, jeden záznam na logický sektor).** V každém sektoru FAT je 341 záznamů. Dvojice sousedních záznamů A, B zabírá 3 bajty: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. Poslední (341.) záznam sektoru zabírá poslední dva bajty, nižší půlbajt bajtu 511 se nepoužívá (na skutečných discích `0xD`). Záznam `n` leží v sektoru `1 + n / 341`.

| Hodnota | Význam |
|---|---|
| `0x000` | Volný sektor. |
| `0x002`…`0xBFF` | Další sektor řetězce. |
| `0xC00` | Jediný sektor prázdného (nulové délky) souboru. |
| `0xDDD` | Vyhrazeno: zavádění, FAT, adresář a sektory za koncem disku. |
| `0xDFF` | Sektor označený při formátování jako vadný. |
| `0xE00`–`0xFFF` | Poslední sektor souboru: `0xE00 + (délka % 512)`. |

**Záznam adresáře (32 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 1 | typ | `P` program, `B` bajty, `N` číselné pole, `C` znakové pole, `S` snímek, `Q` posloupnost; `0xE5` — smazán. Připouští se jakékoli tisknutelné ASCII (`0x21–0x7E`). |
| +0x01 | 10 | název | Doplněný nulami. |
| +0x0B | 2 | délka (nižších 16 bitů) | |
| +0x0D | 2 | parametr 1 | Start; u `P` — řádek automatického spuštění. |
| +0x0F | 2 | parametr 2 | U `P` — délka bez proměnných. |
| +0x11 | 2 | první sektor | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | atributy | Bity HSPARWED (bit 7 — H … bit 0 — D). U nových souborů `0x0F` (R, W, E, D). |
| +0x15 | 1 | délka (vyšší bajt) | Celkem 24 bitů. |
| +0x16 | 10 | — | Nepoužívá se (`0xE5`). |

Záznam celý z `0xE5` nebo celý z nul — nepoužit.

**Zápis souboru.** Nový soubor zabírá nejnižší volné sektory (`FRBLOCK` v MDOS). Poslední sektor dostane hodnotu `0xE00 + (délka % 512)`, prázdný soubor — jeden sektor s hodnotou `0xC00`. Data posledního sektoru se doplňují nulami. Smazání uloží `0xE5` do typu.

**Prázdný disk**

| Parametr | Hodnota |
|---|---|
| Typy | D40 (40 stop, 360 KB) nebo D80 (80 stop, 720 KB) |
| Strany, sektorů na stopě | Dvě strany, 9 sektorů |
| Zaváděcí sektor | Záznam mechaniky A se značkou `0x81`, mechaniky B s jiným typem; jmenovka; dva náhodné bajty; `SDOS` |
| Sektory 0–5 | Nulové |
| FAT | Nižší půlbajt posledního bajtu každého sektoru `0xD`; záznamy `0xDDD` pro sektory 0–13 a pro všechny za koncem disku |
| Poslední bajt sektoru FAT | `0x0D`, je-li poslední záznam sektoru volný, a `0xDD`, je-li to `0xDDD`: tak to vychází v posledním sektoru FAT u D80 a ve třech posledních u D40 |
| Adresář a data | Vyplněny `0xE5` |

MDOS nemá u FAT kontrolní součet.

## MBD, MBH

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s MB-02 a MB-02+ |
| Stroje a DOS | Řadič MB-02 (a MB-03), systém BS-DOS |

Systém BS-DOS řadiče MB-02 (a MB-03).

| Přípona | Co |
|---|---|
| `.mbd` | Obraz diskety: sektory po 1024 bajtech, číslované od 0 v tom pořadí, v jakém leží v souboru. Velikost souboru se rovná `stop × stran × sektorů × 1024` |
| `.mbh` | Obraz pevného disku: řada slotů po 2 MiB (2 097 152 bajtů), každý — disk `.mbd`, doplněný bajtem `0xFF`. Velikost je násobkem 2 MiB |

**Zaváděcí sektor (slot 0; hodnoty — slova little-endian, kromě označených)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 2 | skok (JR) | Na zaváděcí kód; na nových discích `18 7E`. |
| +0x02 | 2 | signatura | `80 02`. |
| +0x04 | 2 | stop | Ne 0. |
| +0x06 | 2 | sektorů na stopě | Ne 0. |
| +0x08 | 2 | stran | 1 nebo 2. |
| +0x0A | 2 | sektorů v clusteru | 1. |
| +0x0C | 2 | první sektor seznamu adresářů | |
| +0x0E | 2 | sektorů FAT (jedna kopie) | 1…4. |
| +0x10 | 2 | délka FAT v bajtech | `⌈délka / 1024⌉` se rovná předchozímu poli; ne méně než `2 × počet sektorů`. |
| +0x12 | 2 | první sektor FAT, kopie 1 | |
| +0x14 | 2 | první sektor FAT, kopie 2 | |
| +0x16 | 4 | konstanty | Účel není znám; obvykle `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | sektory 2–4 FAT, kopie 1 | Čísla sektorů (po bajtech); na novém disku `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | sektory 2–4 FAT, kopie 2 | Na novém disku `07`, `08`, `09`. |
| +0x20 | 6 | konstanty | Účel není znám; obvykle `00 01 01 00 00 00`. |
| +0x26 | 26 | jmenovka disku | |
| +0x40 | 32 | náhodné bajty | Identifikátor disku. |

Sektory FAT a seznamu adresářů leží na disku (od sektoru 2); celkový počet sektorů není větší než slot (2 MiB).

**FAT.** Jedno slovo na logický sektor (počet slov se rovná počtu sektorů). Pro sektory 0 a 1 záznamy nejsou: slovo 0 nese kontrolní bajt, slovo 1 — `0xFF00`.

- Kontrolní bajt — vyšší bajt slova 0 (bajt 1 tabulky) — součet bajtů tabulky od posunu 2 do délky FAT modulo 256. Kopie FAT jsou dvě.
- Hodnota slova FAT:

| Slovo | Význam |
|---|---|
| `0x0000` | Volný |
| `0xFFFF` | Za koncem disku |
| Bit 15 | Obsazen |
| Bity 15 a 14 nastaveny | Bity 0–13 dávají další sektor řetězce |
| Bit 14 vynulován | Poslední sektor: bity 0–13 dávají počet obsazených bajtů v něm (1…1024) |

**Seznam adresářů.** Řetězec sektorů od `+0x0C`; na každé číslo adresáře 4 bajty.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | příznaky | Bit 7 — adresář existuje |
| +1 | 1 | — | Účel není znám (u kořene na novém disku `0x06`) |
| +2 | 2 | první sektor | Bity 0–13 — první sektor adresáře |

Čísla 0…255; 0 — kořen.

**Adresář.** Řetězec sektorů po 32 záznamech po 32 bajtech. Slot 0 — hlavička samotného adresáře.

| Posun | Velikost | Pole (slot 0) |
|---|---|---|
| +0 | 1 | příznaky `0x80` |
| +1 | 2 | čas (slovo MS-DOS) |
| +3 | 2 | datum (slovo MS-DOS) |
| +5 | 1 | číslo nadřazeného adresáře (adresář rovný sám sobě je nejvyšší) |
| +6 | 26 | název adresáře |

Záznamy souborů (sloty 1…):

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | příznaky | Bit 7 — záznam obsazen; bit 5 — páskové záhlaví je správné; bit 4 — existuje tělo. Bit 7 vynulován — smazán. |
| +1 | 2 | čas | Slovo MS-DOS. |
| +3 | 2 | datum | Slovo MS-DOS. |
| +5 | 17 | páskové záhlaví | Viz níže. |
| +22 | 2 | adresa | Odkud bylo tělo uloženo (pro programy `PROG`, `0x5CCB`). |
| +24 | 4 | délka těla | 32 bitů. |
| +28 | 1 | příznak bloku těla | `0xFF`. |
| +29 | 1 | atributy | Na známých discích 0. |
| +30 | 2 | první sektor | |

**Páskové záhlaví v záznamu (17 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +5 | 1 | typ | 0–3. |
| +6 | 10 | název |  |
| +16 | 2 | délka |  |
| +18 | 2 | parametr 1 |  |
| +20 | 2 | parametr 2 |  |

Záznam ze samých nul — prázdný slot. Soubor se čte podle řetězce FAT; součet „(sektorů − 1) × 1024 + bajtů v posledním“ se rovná délce v adresáři. Název souboru — až 10 bajtů, název adresáře — až 26.

**Prázdná disketa**

| Parametr | Hodnota |
|---|---|
| Velikost | 82 stopy × 2 strany × 11 sektorů = 1804 sektorů (1 847 296 bajtů) |
| Zaváděcí sektor | `18 7E 80 02`, geometrie, konstanty, jmenovka, 32 náhodných bajtů |
| FAT | Sektory 2–5 (kopie 1) a 6–9 (kopie 2), po 4 sektorech, délka `0x1000` |
| Seznam adresářů | Sektor 10 |
| Kořenový adresář | Sektor 11, název `..noname..` |
| Sektory za koncem disku ve FAT | `0xFFFF` |
| Zbytek obrazu | Nuly |

## MGT

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s +D nebo DISCiPLE; SAM Coupé |
| Stroje a DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); stejné rozložení má SAM Coupé (SAMDOS, MasterDOS) — viz [SAM Coupé](#sam-coupé) |
| Emulátory | Fuse (+D, DISCiPLE), SimCoupé |

Disky +D (MGT) a DISCiPLE (G+DOS). Velikost obrazu — 819 200 bajtů (80 stop × 2 strany × 10 sektorů × 512), přípona `mgt`.

**Rozložení**

| Co | Hodnota |
|---|---|
| Soubor | Stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak dále. |
| Adresa sektoru | Bajt stopy: nižších 7 bitů — válec 0–79, bit 7 — strana 1; sektor 1–10. |
| Posun v obrazu | `((válec × 2 + strana) × 10 + sektor − 1) × 512`. |
| Adresář | Strana 0, stopy 0–3: 40 sektorů, 80 záznamů po 256 bajtech, dva v sektoru. |
| Data | Strana 0 stopy 4–79 (760 sektorů), poté celá strana 1 (800): 1560 sektorů. |
| Datový sektor | 510 bajtů souboru a dva bajty vazby: další stopa, další sektor (0, 0 — konec řetězce). |

Alokační tabulka neexistuje: obsazenost je sjednocením 195bajtových map sektorů všech záznamů adresáře. Počet sektorů souboru — od 1 do 1560.

**Záznam adresáře (256 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | typ | Bity 0–4 — typ; bit 6 — ochrana; bit 7 — skrytý; 0 — záznam je volný. |
| +1 | 10 | název | Doplněný mezerami. |
| +11 | 2 | počet sektorů | big-endian. |
| +13 | 1 | první stopa | |
| +14 | 1 | první sektor | |
| +15 | 195 | mapa sektorů | Bit 0 bajtu 15 — stopa 4 sektor 1 strany 0; pořadí bitů — nejprve nižší, poté sektory podle pořadí datové oblasti. |
| +210 | 46 | podle typu | Viz níže. |

U typů se záhlavím (1 BASIC, 2 a 3 pole, 4 CODE, 7 SCREEN$) bajty `+211…+219` duplikují 9bajtové záhlaví, které leží na začátku prvního sektoru souboru:

| Posun záznamu | Velikost | Pole | BASIC | pole | CODE |
|---|---|---|---|---|---|
| +211 | 1 | typ páskového záhlaví | | | |
| +212 | 2 | délka | ano | ano | ano |
| +214 | 2 | start | 23755 | | ano (`param1`) |
| +216 | 2 | | délka bez proměnných (`param2`) | název pole (`param1`) | nepoužívá se (`0xFFFF`, jako G+DOS) |
| +218 | 2 | | automatický start (`param1`) | nepoužívá se | adresa automatického spuštění |

Registry snímků jsou uloženy v `+220…+241`. Délka snímku: 49 152 (48K) nebo 131 073 (128K) bajtů.

**Typy souborů**

| Kód | Název |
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

Typy 14 a 15 nejsou definovány. SCREEN$ — 6912 bajtů na adrese 16384.

**Záhlaví SAM (9 bajtů na začátku prvního sektoru souboru)**

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 1 | typ |
| +1 | 2 | délka modulo 16384 |
| +3 | 2 | posun startu |
| +5 | 2 | `FF FF` |
| +7 | 1 | délka ve stránkách |
| +8 | 1 | startovní stránka |

| Co | Hodnota |
|---|---|
| Délka souboru SAM podle záznamu adresáře | `bajt +239 × 16384 + (slovo +240 & 0x3FFF)` |
| Řádek automatického spuštění SAM BASIC | Slovo na posunu záznamu `+243`, pokud bajt `+242` není `0xFF` a samo slovo není `0xFFFF` |

U typů 1, 2, 3, 4, 7 a typů SAM je prvních 9 bajtů dat souboru záhlaví. U ostatních typů je soubor celý řetězec sektorů.

**Zvláštnosti**

- U +D je záznam 0 běžný soubor; u MasterDOS jeho bajty 210–219 uchovávají název disku.
- Pokud bajt 255 záznamu 0 není 0, adresář je delší než 4 stopy (MasterDOS, Betados): další stopy leží tam, kde mapy sektorů.

## SAM Coupé

| Kde se používá | |
|---|---|
| Počítače | SAM Coupé |
| Stroje a DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emulátory | SimCoupé (kontejner SAD) |
| Nástroje | SAMdisk a HxCFloppyEmu vytvářejí Extended DSK |

Disky SAM Coupé (SAMDOS, MasterDOS) jsou uspořádány jako [MGT](#mgt): 80 stop × 2 strany × 10 sektorů × 512, adresář SAMDOS. Kontejnery mohou být zabaleny gzipem.

| Kontejner | Příznak | Rozložení |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 bajtů, adresář SAM/+D | Stopy se stranami, jako v MGT. |
| `.sad` (SimCoupé) | Začátek `Aley's disk backup` | Hlavička 22 bajtů, 819 200 bajtů sektorů: strana 0 (stopy 0–79), poté strana 1. |
| Extended DSK (CPCEMU) | Signatura DSK, rozložení SAM | Sektory se berou z DSK. |

**SAD**

| Posun | Velikost | Pole |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | stran (2) |
| +0x13 | 1 | stop (80) |
| +0x14 | 1 | sektorů na stopě (10) |
| +0x15 | 1 | velikost sektoru / 64 (8 = 512 bajtů) |
| +0x16 | 819 200 | sektory: posun stopy `(strana × 80 + válec) × 5120`, sektory podle pořadí |

Velikost souboru — `22 + 819 200`.

**Rozložení SAM v DSK**

| Podmínka | Hodnota |
|---|---|
| Strany | Jedna nebo dvě |
| Stopy 0–3 strany 0 | Alespoň na jedné z nich jsou sektory s R = 1…10 po 512 bajtech |
| Dodatečně (jedno ze dvou) | Počet válců není menší než 70; nebo první sektor adresáře vypadá jako adresář SAM: každý z prvních dvou záznamů je volný nebo se známým typem 1–31 a tisknutelným 10znakovým názvem, alespoň jeden je obsazen |
| Ostatní stopy | Mohou být libovolné (ochrana proti kopírování, nezformátované stopy) |

Podmínka podle počtu válců odlišuje disk SAM od chráněného disku +3 se stejným rozložením (například Final Fight — 45 stop). Pokud v Extended DSK chybějí stopy nebo sektory, chybějící sektory se považují za nulové.

Soubor SAM (SAM BAS, SAM CODE, SAM SCR$ atd.) se uchovává s 9bajtovým záhlavím (viz [MGT](#mgt)).

## OPD

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s Opus Discovery |
| Stroje a DOS | Opus Discovery (Opus Supplies, 1984) |
| Emulátory | Fuse |
| Přípony | `.opd`, `.opu` |
| Zdroje | `opus.rs` z dskmanager-rust (vzorec posunu sektoru, záznamy adresáře, značka konce) |

Disky Opus Discovery (Opus Supplies, 1984).

| Parametr | Hodnota |
|---|---|
| Velikost | Celý počet stop po 18 sektorech po 256 bajtech (nejvýše 4096 stop) |
| Záznam disku | Na začátku adresáře na posunu `+0x100` leží záznam `FF 00 00 00 nn 00 …`, kde `nn` je poslední sektor adresáře, 1…15 |

**Velikosti**

| Stop × stran | Velikost, bajtů |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Zaváděcí sektor (sektor 0 obrazu, 256 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `18 05` | JR na zaváděcí kód. |
| +2 | 1 | stop na stranu | |
| +3 | 1 | sektorů na stopě | 18. |
| +4 | 1 | příznaky | `0x40` — sektory po 256 bajtech; `0x10` — dvě strany. |
| +5 | 2 | identifikátor disku | Dva bajty. |
| +7 | 24 | zavaděč geometrie | Stálý. |
| dále | | `FF` | Do konce sektoru. |

Geometrie se bere z `+2` a bitu `0x10` příznaků; je správná, pokud se `stop × stran × 4608` rovná velikosti souboru.

**Logické sektory.** Adresář a soubory se adresují logickými sektory `n`; fyzický `s = n + 1` (za zaváděcím sektorem). Jdou přes všechny stopy strany 0, poté přes stranu 1, a v souboru obrazu leží strany každé stopy vedle sebe. Posun v souboru:

`((stopa × stran + strana) × 18 + sektor_na_stopě) × 256`, kde `strana = s / (stop × 18)`, `stopa = (s / 18) mod stop`, `sektor_na_stopě = s mod 18`.

Na jedné straně je to prostě `s × 256`.

**Adresář.** Od logického sektoru 0: záznamy po 16 bajtech.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | bajtů v posledním sektoru − 1 | Jen nižší bajt, vyšší 0. |
| +2 | 2 | první sektor | |
| +4 | 2 | poslední sektor | |
| +6 | 10 | název | |

- Záznam 0 — samotný disk: název — jmenovka, slova `00FF`, `0000` (první sektor) a poslední sektor adresáře (6 na plném disku: 7 sektorů, 111 souborů; 3 nebo 1 na malých).
- Název začínající `E5` (nebo záznam z jednoho opakujícího se bajtu) — volný záznam.
- Záznam s posledním sektorem `FFFF` — značka konce: za soubory obsahuje adresář `FF 00 nn nn FF FF` a jmenovku (počet sektorů disku v poli prvního sektoru; značek může být několik).
- Záznamy souborů jdou hustě, v pořadí prvních sektorů; volné místo — mezery mezi soubory. Soubor je souvislý, velikost spolu se záhlavím `(poslední − první) × 256 + slovo0 + 1`.
- Záznam patří disku, pokud `slovo0 < 256`, první sektor není menší než počet sektorů adresáře, první není větší než poslední a poslední leží uvnitř disku.
- Alokační tabulka neexistuje.
- Na některých discích (Scene+ 056) je první sektor adresáře přepsán kopií zaváděcího sektoru: první 2 bajty `18 05`, sektor 0 se rovná sektoru 1; adresář se pak čte od druhého sektoru, jmenovka se bere ze značky konce.

**Záhlaví souboru (7 bajtů).** Soubory z BASICu začínají páskovým záhlavím:

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 1 | typ: 0 program, 1 číselné pole, 2 znakové pole, 3 kód |
| +1 | 2 | délka dat |
| +3 | 2 | parametr 1: řádek automatického spuštění (program) nebo adresa (kód) |
| +5 | 2 | parametr 2: délka programu bez proměnných |

Záhlaví je správné, pokud je typ 0–3 a délka se rovná počtu dat (nebo je o 1 menší). Jinak je soubor bez záhlaví (text Tasword, PRINT#, nastavení, výpisy BASICu). Program bez automatického spuštění nese řádek `0x8000` a vyšší.

## KDI

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s Kempston Disk Interface |
| Stroje a DOS | Kempston Disk Interface (též Sandy DISCO / FDD), systém KDOS; disky Watford SP-DOS jsou uspořádány stejně |
| Zdroj | `disk-kdos.js` emulátoru ZX-M8XXX |

Disky Kempston Disk Interface (KDOS).

**Kontejner**

| Parametr | Hodnota |
|---|---|
| Formát | Extended DSK (tvůrci SAMdisk, HxCFloppyEmu), viz [DSK](#dsk) |
| Stop × stran | 80 × 2 |
| Sektory | 10 po 512 bajtech, čísla sektorů R = 0…9 (od nuly), C — stopa, H — strana |
| Nadbytečné stopy | Za 80 stopami mohou ležet nadbytečné (v jednom vzorku 83) |
| Počet bloků | `min(válců, 80) × 10` |

**Příznaky KDI**

| Příznak | Hodnota |
|---|---|
| Stopa 20 strany 0 | Obsahuje sektory R = 0…9 po 512 bajtech |
| Sektor 0 stopy | Záznam disku (podmínky níže) |

| Záznam disku (sektor 0) | Podmínka |
|---|---|
| První tři bajty | Nuly |
| Bitová mapa bloků | Jsou obsazeny bloky 200–204 a bajt hned za mapou (`+0xC4`, „bloky“ 800…807) se rovná `FF` |
| První sektor adresáře (R = 1) | Skládá se ze záznamů: celých `A5`, nebo celých nul, nebo `00 00` a typ nejvýše 3 v bajtu 2; první záznam celý `A5` nebo typ nejvýše 3 |

**Bloky**

| Parametr | Hodnota |
|---|---|
| Velikost bloku | 1024 bajtů, dva sektory |
| Číslování | Podle stran stopy: stopa `t`, strana `s` nesou bloky `(2t + s) × 5 … +4`, blok `5i + k` — sektory `2k` a `2k + 1` této strany stopy |
| Celkem | 800 bloků |

**Adresář.** Stopa 20, strana 0 (bloky 200…204).

Sektor 0 — záznam disku:

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | jmenovka | |
| +0x0D | 4 | `00 00 00 80` | Hodnota `0x80` na posunu `+0x10`, ostatní nuly. |
| +0x11 | 10 | nuly | |
| +0x1B | 9 | geometrie | `A5 32 50 09 01 00 00 20 03`: 0x50 — stop (80), 9 — poslední sektor. |
| +0x24 | | `A5` | Do `+0x60`. |
| +0x60 | 100 | bitová mapa bloků | Bloky 0…799. Bit 0 prvního bajtu — blok 0; bit 1 — blok obsazen. |
| +0xC4 | | `FF` | Do `+0x100`. |
| +0x100 | 144 | tabulka hashů | Po bajtu na pozici adresáře: hash názvu, 0 — pozice je volná. |

Mapa sedí s bloky souborů plus bloky adresáře (na disku SP-DOS ještě bloky 0…9 — systémová oblast).

**Hash názvu** (ROM K-DOS 2.1, `$14D6`): pro každý z 10 bajtů názvu `C = RLCA(bajt XOR C)`, počínaje `C = 0`; výsledek 0 se nahradí 1. U názvu `AUTO` je to `93`.

Sektory 1…9 — záznamy po 32 bajtech (16 v sektoru, 144 v adresáři). Formát zaplní adresář bajtem `A5`; neobsazený záznam je celý `A5` (nebo nuly).

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | typ | 0 program, 1 číselné pole, 2 znakové pole, 3 kód. |
| +3 | 10 | název | |
| +13 | 2 | délka | |
| +15 | 2 | parametr 1 | Automatické spuštění (program) nebo adresa (kód); u pole — bajt názvu. |
| +17 | 2 | parametr 2 | Délka programu bez proměnných. |
| +19 | 3 | nuly | |
| +22 | 1 | bloků | |
| +23 | 2 | první blok | |
| +25 | 7 | nuly | |

Záznam patří disku, pokud `první + bloků ≤ bloky disku` a `bloků × 1024 ≥ délka`. Program bez automatického spuštění — parametr 1 `0x8000`.

**Soubor.** Bloky jdoucí za sebou (seznam bloků neexistuje), bez záhlaví; data — prvních `délka` bajtů, zbytek posledního bloku je nulový. Nový soubor KDOS zabere první vhodný volný úsek mapy. Soubory SP-DOS neleží v pořadí adresáře. Velikost souboru — nejvýše 64 bloků (65 535 bajtů).

**Výplň**

| Co | Hodnota |
|---|---|
| Volné bloky a nepoužitý adresář | Zaplněny `A5` |
| Hlavička stopy EDSK | Bajt-výplň `E5`, GAP `0x52` (SAMdisk; HxCFloppyEmu má `0x4E`) |

Účel ostatních stálých bajtů záznamu disku a záznamu souboru, jakož i ukládání polí nejsou známy.

## IS-DOS

| Kde se používá | |
|---|---|
| Počítače | Klony Spectra s IS-DOS: Pentagon, ATM, Scorpion |
| Stroje a DOS | Iskra Soft DOS na ZX Spectrum a ATM |
| Zdroje | Plugin xISD pro Far (`iSDOS.hpp`); článek v Info Guide #07 |

Iskra Soft DOS (ZX Spectrum a ATM).

**Kontejnery**

| Kontejner | Rozložení |
|---|---|
| [FDI](#fdi) | 5 sektorů po 1024 bajtech na stopě, číslování 1–4 a 9, zaváděcí sektor začíná `18 5E` |
| [UDI](#udi) | Se stejným rozložením |
| [TD0](#td0) | Se stejným rozložením |
| Surový IMG | Bloky za sebou (`sv_image.com`, oddíl pevného disku) |

**Bloky.** Disk se adresuje bloky po 256 bajtech.

| Kontejner | Blok `c` |
|---|---|
| FDI, UDI, TD0 | Čtvrtina `c mod 4` sektoru číslo `(c mod 20) / 4` lineární stopy `c / 20` (sektory podle pořadí čísel R; xISD bere pořadí z tabulky sektorů na `+0x40` zaváděcího bloku a umí sektory po 256 a 512 bajtech) |
| IMG | Bajty `c × 256 …` |

**Příznaky**

| Kontejner | Příznak |
|---|---|
| FDI, UDI, TD0 | Zaváděcí sektor `18 5E` v prvním sektoru po 1024 bajtech stopy 0 |
| Surový IMG | Délka není menší než 768 a je násobkem 256; značka `DSK` na posunu 10 nebo 13; první dva bajty `00 00` nebo `18 5E`; kořenový adresář (slovo na `+0x14`) uvnitř obrazu |

**Zaváděcí blok (blok 0)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (v surovém obrazu je přípustné `00 00`). |
| +2 | 8 nebo 11 | název svazku | 8 znaků před značkou `DSK` na `+10`, nebo 11 znaků před značkou `DSK` na `+13` (od 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | bloků na disku | 0 — jako velikost obrazu. Více, než je v obrazu, — obraz je ořezán. |
| +0x14 | 2 | blok kořenového adresáře | 3 nebo 4. Ne 0. |

**Mapa volných bloků.** Počínaje blokem 1, po bitu na blok, nejvyšší bit první, v bloku 256 bajtů = 2048 bitů; počet bloků mapy `⌈bloků disku / 2048⌉`. Bit nastaven — blok je obsazen.

**Adresář.** Adresář je soubor ze záznamů po 32 bajtech. První záznam — hlavička samotného adresáře (záznam, který drží rodič, ale se skutečnou velikostí). Záznam s prvním bajtem názvu 0 — je volný (xISD se místo toho dívá na bit `0x01` atributů). Je-li v hlavičce velikost menší než u rodiče, platí menší (adresář se zmenšil).

**Záznam (32 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 8 | název | cp866, doplněný mezerami. |
| +8 | 3 | přípona | cp866. |
| +11 | 1 | atributy | Viz níže. |
| +12 | 2 | adresa zavedení | Pro soubor s kódem; 0 — data. |
| +14 | 3 | délka | 24 bitů; u složky jen 16 bitů (`+14…+15`). |
| +17 | 2 | první blok | U fragmentovaného souboru — blok tabulky extentů. |
| +19 | 1 | | V xISD — `systemFlag`. |
| +20 | 6 | | V xISD — rezerva. |
| +26 | 2 | kontrolní součet souboru | |
| +30 | 2 | datum vytvoření | Slovo MS-DOS: `rrrrrrrm mmmddddd`, rok od 1980. |

**Atributy (`+11`)**

| Bit / hodnota | Význam |
|---|---|
| `0x01` | Záznam existuje; vynulován — soubor je smazán. |
| `0x20` | Složka. |
| `0x40` | Soubor je souvislý od prvního bloku; jinak — tabulka extentů. |
| `0xFF` | Systémové soubory `device.sys` a `boot.sys`; není smazaný ani složka. |

Bloky smazaných souborů mohou být obsazeny jinými soubory.

**Tabulka extentů** (jeden blok): bajt — počet extentů (nejvýše 85), dále po 3 bajtech: první blok (16 bitů) a počet bloků (8 bitů). Bloky souboru — extenty jdoucí za sebou, přesně tolik, kolik je třeba pro délku.

**Kontrolní součet souboru.** Součet všech bajtů souboru (16 bitů, modulo 65 536) plus uložená hodnota v záznamu musí dát 0 (`ch+2.com` v IS-DOS). Hodnota 0 v záznamu — „součet není“.

---

# Microdrive a Sinclair QL

## MDR

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s Interface 1 |
| Stroje a DOS | ZX Interface 1 a ZX Microdrive (ZX Spectrum) |
| Emulátory | Fuse, Spectaculator, ZXSpin |

Kazeta ZX Microdrive (Interface 1) ve formě souboru FUSE, Spectaculator, ZXSpin. Velikost souboru: od 10 do 254 celých sektorů po 543 bajtech, plus podle volby jeden bajt ochrany proti zápisu (`n × 543` nebo `n × 543 + 1`; poslední bajt ≠ 0 — ochrana zapnuta).

**Sektor (543 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | HDFLAG | Bit 0 je nastaven u zformátovaného sektoru. |
| +1 | 1 | HDNUMB | Číslo sektoru (po FORMAT jde od 254 k 1). |
| +2 | 2 | — | Nepoužívá se. |
| +4 | 10 | HDNAME | Název kazety (jmenovka). |
| +14 | 1 | HDCHK | Kontrolní součet bajtů `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 vynulován; bit 1 — poslední záznam souboru (EOF); bit 2 vynulován u souboru PRINT. |
| +16 | 1 | RECNUM | Číslo záznamu v souboru. |
| +17 | 2 | RECLEN | Obsazeno bajtů dat (až 512). |
| +19 | 10 | RECNAM | Název souboru. |
| +29 | 1 | DESCHK | Kontrolní součet bajtů `+15…+28`. |
| +30 | 512 | data | |
| +542 | 1 | DCHK | Kontrolní součet 512 bajtů dat (pokud RECLEN ≠ 0). |

**Kontrolní součet**: součet bajtů modulo 255 (jako smyčka ROM s `ADD A,(HL)` a `ADC A,1`).

**Druhy sektorů**

| Druh | Příznak |
|---|---|
| Gap | HDFLAG bit 0 vynulován, nebo prvních 15 bajtů `FF` (nezformátováno). |
| Damaged | nesedí kontrolní součet hlavičky nebo deskriptoru. |
| Bad | RECFLG bit 1 (EOF) a RECLEN 0: sektor označený FORMAT jako vadný, nebo prázdný poslední záznam, který zapisuje CLOSE. |
| Free | bit 1 RECFLG a bit 1 vyššího bajtu RECLEN jsou oba vynulovány. |
| Used | všechny ostatní; data se ověřují podle DCHK (RECLEN 0 — bez kontroly). |

**Soubor.** Soubor — záznamy s čísly 0…EOF s jedním názvem RECNAM. Všechny záznamy kromě posledního obsahují po 512 bajtech. U souboru uloženého `SAVE *` (ne PRINT) je na začátku prvního záznamu 9bajtové záhlaví.

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 1 | typ (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | délka |
| +3 | 2 | začátek |
| +5 | 2 | délka programu bez proměnných |
| +7 | 2 | řádek automatického spuštění (`0xFFFF` — není) |

Smazání (jako ERASE) vynuluje RECFLG a RECLEN všech záznamů s tímto názvem; ostatní pole se zachovají.

**Kazeta po FORMAT**

| Parametr | Hodnota |
|---|---|
| Sektorů | 254, číslování 254…1 |
| HDFLAG | 1 u každého |
| Název kazety | Do 10 znaků, mezery |
| Záznamy | Všechny volné (RECFLG a RECLEN = 0) |
| Data | Vyplněna `0xFC` |
| Poslední bajt (ochrana) | 0 |
| Velikost | 137 923 bajtů |

## QL IMG

| Kde se používá | |
|---|---|
| Počítače | Sinclair QL; QPC2 a další emulátory QL |
| Stroje a DOS | Sinclair QL (QDOS, SMSQ/E), diskety |
| Emulátory | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Přípona | `.img` |

Diskety Sinclair QL v souboru `.img`: surové sektory, stopa 0 strana 0, stopa 0 strana 1, stopa 1 strana 0 a tak dále. Velikost: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) nebo 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) bajtů.

**Sektor 0 (všechna slova big-endian)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatura | `QL5A` nebo `QL5B`. |
| +0x04 | 10 | jmenovka | Doplněná mezerami. |
| +0x0E | 2 | náhodné slovo | |
| +0x10 | 4 | čítač aktualizací | |
| +0x14 | 2 | volných sektorů | (u nového disku 1434) |
| +0x16 | 2 | funkčních sektorů | |
| +0x18 | 2 | celkem sektorů | Rovná se `stop × sektorů na válec`. |
| +0x1A | 2 | sektorů na stopě (`spt`) | 1…18. |
| +0x1C | 2 | sektorů na válec (`spc`) | `2 × spt`. |
| +0x1E | 2 | stop (válců) | `stop × spc × 512` = velikost souboru. |
| +0x20 | 2 | sektorů na cluster (`allc`) | 1…64, dělí počet sektorů. |
| +0x22 | 2 | konec adresáře: sektor | |
| +0x24 | 2 | konec adresáře: bajt | |
| +0x26 | 2 | posun (`soff`) | Zkosení sektorů od stopy ke stopě. |
| +0x28 | `spc` | tabulka „logický → fyzický“ | Bajt: bit 7 — strana, nižších 7 bitů — sektor na stopě. |
| +0x3A | | tabulka „fyzický → logický“ | |
| +0x4C | | rezerva | |
| +0x60 | 3 × clusterů | mapa | Viz níže. |

**Logické sektory.** Logický sektor `ls` leží na stopě `ls / spc`; bajt `tabulka[ls mod spc]` dává stranu (bit 7) a sektor, a sektor se posouvá o `stopa × soff` modulo `spt`. Posun v souboru: `((stopa × 2 + strana) × spt + sektor) × 512`. Tabulka je permutace, nulový záznam se rovná 0.

**Mapa.** Tři bajty na cluster: 12 bitů — číslo souboru-vlastníka a 12 bitů — blok (číslo clusteru uvnitř souboru).

| Pole | Výpočet |
|---|---|
| vlastník | `(b0 << 4) \| (b1 >> 4)` |
| blok | `((b1 & 0x0F) << 8) \| b2` |

| Vlastník | Význam |
|---|---|
| `0x000` | Adresář. |
| `0xF80` | Samotná mapa. |
| `0xFDx` | Volný cluster (x — nižší půlbajt smazaného souboru). |
| `0xFEF` | Vadný. |
| `0xFFF` | Nepatří nikomu. |

Řetězce neexistují: soubor jsou clustery, které vlastní, podle čísla bloku. Prvních `ceil((0x60 + 3 × clusterů) / 512)` sektorů (zaokrouhleno na cluster) je obsazeno mapou.

**Adresář** — soubor číslo 0. Záznam po 64 bajtech, záznam `n` — soubor `n` (záznam 0 — slot hlavičky samotného adresáře). Soubor začíná kopií svého záznamu (64 bajtů), poté jdou data.

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | délka | Včetně 64bajtové hlavičky souboru. |
| +0x04 | 1 | přístup | |
| +0x05 | 1 | typ | 0 data, 1 spustitelný, 2 přemístitelný, 255 adresář druhé úrovně. |
| +0x06 | 4 | datová oblast | Pro spustitelné. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | délka názvu | Nejvýše 36. |
| +0x10 | 36 | název | |
| +0x34 | 4 | datum aktualizace | Ve vteřinách QL (od 1. ledna 1961). |
| +0x38 | 2 | verze | |
| +0x3A | 2 | číslo souboru | |
| +0x3C | 4 | datum zálohy | |

Záznam s délkou 0 a délkou názvu 0 — je volný. Podadresáře (typ 255) nesou celý název: název adresáře, `_`, název souboru (`dd_file`).

**Soubory QL na PC**

| Formát | Příznak |
|---|---|
| Q-emuLator (též QPC2 v5, SMSQmulator) | Záhlaví z 30 bajtů (viz níže), dále data |
| XTcc (kompilátor XTC68, qltools `-x`) | Data, poté `XTcc` a datová oblast (big-endian, 4 bajty); typ 1 |
| Jinak | Data typu 0 |

**Záhlaví Q-emuLator (30 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 18 | signatura | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | délka záhlaví | V 16bitových slovech: 15 → 30 bajtů. |
| +20 | 1 | přístup | Bajt `+4` záhlaví QDOS. |
| +21 | 1 | typ | Bajt `+5` záhlaví QDOS. |
| +22 | 4 | datová oblast | Big-endian; bajty `+6…+9` záhlaví QDOS. |
| +26 | 4 | extra | Bajty `+10…+13` záhlaví QDOS. |

**Prázdný disk DD (720 KB)**

| Parametr | Hodnota |
|---|---|
| Volných sektorů | 1434 z 1440 |
| Sektorů na stopě | 9 |
| Sektorů na válec | 18 |
| Stop | 80 |
| Sektorů v clusteru | 3 |
| Clusterů | 480 |
| Posun | 5 |
| Tabulka „logický → fyzický“ | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Zpětná tabulka | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Rezerva | `FF` |
| Mapa | Cluster 0 — mapa (`0xF80`), cluster 1 — adresář, ostatní 2…479 — volné (`0xFDF`, blok `0xFFF`) |
| Konec adresáře (`+0x22`, `+0x24`) | (0, 64): adresář je jediný slot hlavičky |

## MDV

| Kde se používá | |
|---|---|
| Počítače | Sinclair QL; emulátory QL |
| Stroje a DOS | Sinclair QL, kazety Microdrive |
| Emulátory | QLay, MAME, sQLux, Q-emuLator |

Kazeta QL Microdrive ve formátu QLay (též MAME, sQLux, Q-emuLator). Velikost souboru — 174 930 bajtů (255 záznamů po 686 bajtech).

**Záznam (686 bajtů), jeden na sektor**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 10 | preambule sektoru | Nuly. |
| +10 | 2 | `FF FF` | Není `FF FF` — záznam není zformátován. |
| +12 | 1 | příznak hlavičky | `FF`. |
| +13 | 1 | číslo sektoru | 0…254; opakování — chyba. |
| +14 | 10 | název kazety | Doplněný mezerami. |
| +24 | 2 | náhodné slovo | |
| +26 | 2 | kontrolní součet hlavičky | `0x0F0F` plus součet bajtů `+12…+25`, little-endian. |
| +28 | 10 | preambule bloku | Nuly. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | číslo souboru | |
| +41 | 1 | číslo bloku | |
| +42 | 2 | kontrolní součet hlavičky bloku | Z bajtů `+40…+41`. |
| +44 | 6 | preambule dat | Nuly. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | data | |
| +564 | 2 | kontrolní součet dat | Z 512 bajtů dat. |
| +566 | 120 | výplň | `0x5A`. |

**Kontrolní součet**: `0x0F0F` plus součet bajtů modulo 65 536, little-endian. U některých vzorků je součet hlavičky vytvořen pro jiné číslo sektoru.

**Sektor 0 — mapa** (v hlavičce bloku číslo souboru `0x80`, blok 0, v samotné mapě — `0xF8`): dva bajty na sektor — soubor a blok.

| Hodnota | Význam |
|---|---|
| `0xF8` | Samotná mapa |
| `0xFD` | Volný sektor |
| `0xFE` / `0xFF` | Vadný nebo chybějící |

Poslední dvojice (255) uchovává v nižším bajtu poslední vydaný sektor. Pro sektor 0 je v mapě `(0xF8, 0)`. Volný blok: `FD 00`, data nuly.

**Adresář** — soubor 0 (bloky podle pořadí): 64bajtová hlavička, první dlouhé slovo — délka adresáře; dále záznamy po 64 bajtech, jako na disketě QL (viz [QL IMG](#ql-img)). Délka je násobkem 64 a vejde se do bloků, záznamů je nejvýše `0xF80`. Soubor — jeho bloky podle pořadí čísel; jeho prvních 64 bajtů — hlavička. Sektor 1 prázdné kazety — adresář z jediné hlavičky (délka 64).

QDOS maže soubor tak, že vynuluje délku a délku názvu v záznamu a uvolní mapu; hlavičky bloků uvolněných sektorů uchovávají stará čísla souborů, proto příslušnost bloku určuje mapa.

## QXL.WIN

| Kde se používá | |
|---|---|
| Počítače | Sinclair QL; karta QXL pro PC, QPC2 |
| Stroje a DOS | Sinclair QL: soubor `QXL.WIN` se souborovým systémem QLWA („QL WinAccess“) |
| Programy | Karta QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Zdroje | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

Pevný disk QL se souborovým systémem QLWA („QL WinAccess“): soubor `QXL.WIN` programů QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. Soubor začíná `QLWA`, nejméně 64 bajtů.

**Rozložení**

| Parametr | Hodnota |
|---|---|
| Skupiny | Po `spg` sektorech po 512 bajtech; skupina `g` leží na posunu `g × spg × 512` |

**Hlavička (sektor 0, big-endian)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 4 | signatura | `QLWA`. |
| +0x04 | 2 | délka názvu | |
| +0x06 | 20 | název svazku | Doplněný mezerami. |
| +0x1A | 2 | rezerva | |
| +0x1C | 2 | náhodné slovo formátu | |
| +0x1E | 2 | čítač aktualizací | |
| +0x20 | 2 | prokládání | |
| +0x22 | 2 | sektorů ve skupině (`spg`) | Ne 0. |
| +0x24 | 2 | sektorů na stopě | |
| +0x26 | 2 | stop na válec | |
| +0x28 | 2 | válců | |
| +0x2A | 2 | skupin | Nejméně 2; `0x40 + 2 × skupin` se vejde do souboru. |
| +0x2C | 2 | volných skupin | |
| +0x2E | 2 | sektorů na mapu | 0 — neuvedeno; jinak `0x40 + 2 × skupin ≤ sektorů × 512`. |
| +0x30 | 2 | počet map | |
| +0x32 | 2 | první volná skupina | |
| +0x34 | 2 | kořenový adresář (skupina) | Ne 0 a méně než počet skupin. |
| +0x36 | 4 | délka kořenového adresáře | S 64bajtovým slotem hlavičky; od 64 do 16 MiB. |
| +0x3A | 4 | první sektor oddílu | |
| +0x3E | 2 | válec parkování | |
| +0x40 | 2 × skupin | mapa | Po slovu na skupinu: další skupina v řetězci; 0 — konec. |

Skupina 0 — hlavička a mapa (řetězec z tolika skupin, kolik mapa potřebuje). Volné skupiny jsou svázány do řetězce, začátek — `+0x32`. Soubor (a adresář) — řetězec skupin od první, která je zapsána ve slově „číslo souboru“ (`+0x3A`) záznamu adresáře. Prvních 64 bajtů souboru — slot hlavičky, poté data.

**Adresář.** 64bajtové záznamy QDOS jako na disketě (délka s hlavičkou, přístup, typ, datová oblast, extra, název 2 + 36, data, verze, první skupina); délka 0 — smazaný záznam. Záznam typu 255 — podadresář. Záznamy podadresáře nesou celý název (název adresáře a `_` vpředu, `dd_file`).

**Prázdný disk**

| Parametr | Hodnota |
|---|---|
| Sektorů ve skupině | 4 |
| Skupin | `sektorů / 4` |
| Mapa | Zabírá `⌈(0x40 + 2 × skupin) / 512⌉` sektorů |
| Kořen | Skupina následující za mapou |
| Volné skupiny | Řetězcem za kořenem |
| Prokládání, geometrie, válec parkování | 0 |
| Počet map | 1 |
| Kořenový adresář | Jen 64 bajtů |

---

# Programy

## NEX

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum Next |
| Stroje a DOS | ZX Spectrum Next (NextZXOS) |
| Nástroje | sjasmplus (`SAVENEX`), zavaděče NEX |
| Zdroje | wiki.specnext.dev „NEX file format“ (V1.2, hlavička popsána do `+140`) a „Alternative NEX file formats“ (V1.3 — rozšíření Peda, pole od `+142`); `sjasm/io_nex.cpp` ze sjasmplus (zapisuje V1.3 podle `SAVENEX CFG3`) |

Program ZX Spectrum Next, verze V1.0–V1.3. Soubor začíná `Next`, poté verze `V1.x`; hlavička zabírá 512 bajtů.

**Hlavička (512 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | verze | `V1.0`…`V1.3`. |
| +8 | 1 | vyžadovaná RAM | 0 — 768 KB, 1 — 1792 KB. |
| +9 | 1 | počet bank | Rovná se počtu nenulových bajtů tabulky bank. |
| +10 | 1 | obrazovky | Příznaky zaváděcích obrazovek (níže). |
| +11 | 1 | barva okraje | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0 — jen zavedení. |
| +16 | 2 | — | |
| +18 | 112 | tabulka bank | Bajt na banku 0–111: ne 0 — banka je v souboru. |
| +130 | 1 | pruh zavádění | |
| +131 | 1 | barva pruhu | |
| +132 | 1 | zpoždění po bance | |
| +133 | 1 | zpoždění před startem | |
| +134 | 1 | zachovat registry | |
| +135 | 3 | verze jádra | Jádro libovolné, je-li 0.0.0. |
| +138 | 1 | barva HiRes (port 255); posun palety Layer 2 pro 320/640 | |
| +139 | 1 | banka vstupu | Stránka na `#C000`. |
| +140 | 2 | souborový deskriptor | |
| +142 | 1 | V1.3: vypnutí sběrnice rozšíření | |
| +143 | 1 | V1.3: je CRC | |
| +144 | 4 | V1.3: posun bank | |
| +148 | 2 | V1.3: adresa vyrovnávací paměti příkazového řádku | |
| +150 | 2 | V1.3: velikost vyrovnávací paměti | |
| +152 | 1 | V1.3: typ druhé obrazovky | Při příznaku `0x40`: 1 — Layer 2 320×256, 2 — 640×256, 3 — dlaždicová mapa (v bance 5, samostatný blok neexistuje). |
| +153 | 1 | V1.3: je Copper | |
| +154 | 4 | V1.3: registry dlaždic | |
| +158 | 1 | V1.3: Y pruhu zavádění | |
| +159 | 349 | — | Nepoužívá se (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Příznaky obrazovek (`+10`)**

| Bit | Obrazovka |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 bajtů) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: typ druhé obrazovky v `+152` |
| `0x80` | bez palety |

**Pořadí bloků za hlavičkou**

| № | Blok | Velikost a podmínka |
|---|---|---|
| 1 | Paleta | 512 bajtů, pokud není příznak `0x80` a obrazovka je Layer 2, LoRes, nebo ve V1.3 druhá obrazovka 1–3 |
| 2 | Zaváděcí obrazovky | V pořadí: Layer 2, ULA, LoRes, HiRes, HiCol, poté V1.3 Layer 2 320×256 nebo 640×256 (po 81 920 bajtech) |
| 3 | Kód Copperu | 2048 bajtů (V1.3, bajt `+153` není 0) |
| 4 | Banky | Po 16 384 bajtech v pořadí `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, jen ty, které jsou označeny v tabulce. Ve V1.3 pole `posun bank` ukazuje začátek první banky |
| 5 | Zbytek | Vše za poslední bankou |

**CRC (V1.3)**

| Parametr | Hodnota |
|---|---|
| Podmínka | Verze V1.3 a bajt `+143` není 0 |
| Algoritmus | CRC-32C (Castagnoliho polynom `0x82F63B78`, zrcadlený, počáteční a konečné XOR `0xFFFFFFFF`) |
| Data | Všechny bajty za hlavičkou, poté prvních 508 bajtů hlavičky |
| Porovnává se s | Polem `+508` |

## SPG

| Kde se používá | |
|---|---|
| Počítače | TS-Config (ZX-Evolution) |
| Stroje a DOS | TS-Config (TS-Labs): program `SpectrumProg` |
| Zavaděče | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Zdroje | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

Program TS-Config (`SpectrumProg`). Signatura — řetězec `SpectrumProg` (12 bajtů) na posunu `+0x20`. Verze v `+0x2C`: `0x10`, `0x11` — 1.x; 0, 1, 2 — 0.x (pluginy Wild Commander).

### Verze 1.x (hlavička 1024 bajtů)

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 32 | název | Text do nuly. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | verze | Vyšší půlbajt — major, nižší — minor. |
| +0x2D | 1 | den | |
| +0x2E | 1 | měsíc | |
| +0x2F | 1 | rok − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | stránka na `#C000` | |
| +0x35 | 1 | příznaky | Bity 0–1 — frekvence: 0 — 3,5 MHz, 1 — 7, 2 — 14, 3 — „14+“; bit 2 — přerušení povolena. |
| +0x36 | 2 | adresa správce stránek | 0 — není (na této adrese 32 bajtů). |
| +0x38 | 2 | adresa rezidentu | 16 bajtů. |
| +0x3A | 2 | počet bloků | Nejvýše 256. |
| +0x3C | 1 | sekundy | |
| +0x3D | 1 | minuty | |
| +0x3E | 1 | hodiny | |
| +0x3F | 9 | V1.1: pole obrázku | Bajt 0: bit 0 — obrázek je; bity 1–2 — balení; bit 3 — čeká na klávesu; bity 4–5 — grafický režim. Bajt 1 — video stránka, bajt 2 — velikost `(hodnota + 1) × 512`. |
| +0x50 | 32 | tvůrce | Text. |
| +0x100 | 3 × 256 | deskriptory bloků | Viz níže. |

**Deskriptor bloku (3 bajty)**

| Bajt | Bity | Význam |
|---|---|---|
| 0 | 0–4 | Adresa uvnitř stránky, dělená 512. |
| 0 | 7 | Poslední blok. |
| 1 | 0–4 | Velikost minus 1, dělená 512 (velikost = `(hodnota + 1) × 512`). |
| 1 | 6–7 | Balení: 0 — žádné, 1 — MegaLZ, 2 — Hrust 1, 3 — neznámé. |
| 2 | | Stránka RAM. |

Bloky jdou hned za hlavičkou, každý zabírá v souboru tolik, kolik říká deskriptor (zabalený se doplňuje). Blok se zavádí do stránky; adresa v paměti: stránka 5 — `#4000 + posun`, 2 — `#8000 + …`, ostatní — `#C000 + …`. Rozbalení je omezeno zbytkem stránky.

### Verze 0.x (hlavička 512 bajtů)

| Posun | Velikost | Pole |
|---|---|---|
| +0x00 | 32 | název |
| +0x2C | 1 | verze (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | invertované CRC |
| +0x31 | 2 | adresa portu XI |
| +0x33 | 1 | hodnota portu |
| +0x40 | 2 | PC |
| +0x42 | 1 | stránka na `#C000` (podle masky 7, u 0.2 — 15) |
| +0x43 | 1 | příznak |
| +0x44 | 2 | adresa správce stránek |
| +0x46 | 1 | den |
| +0x47 | 1 | měsíc |
| +0x48 | 1 | rok − 2000 |
| +0x49 | 1 | číslo sestavení |
| +0x4A | 2 | SP |
| +0x4C | 2 | adresa proměnných |
| +0x4E | 2 | délka proměnných (nejvýše 320) |
| +0x80 | 4 × až 15 | deskriptory bloků (viz níže) |
| +0xC0 | až 320 | proměnné: zavádějí se do stránky 5 na adresu `+0x4C` (0 — `#5B00`) |
| +0x200 | | bloky za sebou |

**Deskriptor bloku (4 bajty)**

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 2 | adresa |
| +2 | 1 | velikost ve 2 KB |
| +3 | 1 | stránka |

Deskriptory se berou po dvojicích s krokem: v 0.0 a 0.1 každý druhý (přes 8 bajtů), v 0.2 — každý (přes 4 bajty); seznam končí adresou pod `#9A00`. Velikost bloku `velikost × 2048`, u prvního bloku plus 1536. Bloky 0.x nejsou zabaleny. Stránka — `bajt & maska`.

### Rozbalovače MegaLZ a Hrust

Zdroje: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), rozbalovače `mhmt` pro Z80.

**MegaLZ** (`mhmt -mlz`). První bajt — literál. Dále proud bitů (bajt se čte, když jsou potřeba jeho bity; nejvyšší bit první), proložený bajty:

| Kód | Akce |
|---|---|
| `1` + bajt | literál |
| `0 00` + 3 bity abc | 1 bajt ze vzdálenosti `8 − abc` |
| `0 01` + bajt b | 2 bajty ze vzdálenosti `256 − b` |
| `0 10` + `<disp>` | 3 bajty |
| `0 11` + unární čítač | čítač `n` začíná 1 a roste s každým nulovým bitem až do první jedničky; `n = 9` — konec, `n = 8` — chyba; délka = `2 + 2^n + n bitů`; poté `<disp>` |

`<disp>`: bit 0 a bajt b — vzdálenost `256 − b`; bit 1, čtyři bity abcd a bajt b — vzdálenost `0x1100 − abcd × 256 − b`.

**Hrust 1 bez záhlaví `HR`** (`mhmt -hst`). Proud 16bitových slov little-endian, bity od nejvyššího; další slovo se čte, jakmile je použit poslední bit předchozího. Nejprve slovo bitů, poté literální bajt, dále kódy až do značky konce (`011 00 00 0001111`). Před každým kódem kromě literálu stojí bit 0; v tabulce je vynechán, a ve značce konce je první.

| Kód | Akce |
|---|---|
| `1` + bajt | literál (za sebou, dokud se čte 1) |
| `00` + 3 bity abc | 1 bajt ze vzdálenosti `8 − abc` |
| `01 00` + bajt b | 2 bajty, vzdálenost `768 − b` |
| `01 01` + bajt b | 2 bajty, vzdálenost `512 − b` |
| `01 10` + bajt b | `b < 0xE0` — 2 bajty, vzdálenost `256 − b`; `b = 0xFE` — rozšířit okno dlouhých posunů (čítač 2…8, poté 1); jinak „vložka“: bajt ze vzdálenosti `256 − ((rol(b) xor 2) − 15)`, poté literál, poté bajt ze stejné vzdálenosti |
| `01 11` + 5 bitů | 2 bajty, vzdálenost `32 − hodnota` |
| `10` | délka 3 |
| `11 00 1` + 4 bity | „vložka“ ze vzdálenosti `16 − hodnota` |
| `11 00 01` + 4 bity | `(hodnota + 6) × 2` literálních bajtů |
| `11 00 00` + 7 bitů | hodnota 15 — konec; méně než 15 — délka `(hodnota << 8) \| bajt`; více — délka = hodnota |
| `11 01` | délka 4 |
| `11 10` | délka 5 |
| `11 11` | délka 6 plus skupiny po 2 bitech, dokud je skupina rovna 3 a součet je menší než 15 |

Za délkou (kromě vložek a značky) jde vzdálenost: `00` + bajt b — `512 − b`; `01` + bajt b — při `b < 0xE0` vzdálenost `256 − b`, jinak vložka (přípustná jen délka 3); `10` + 5 bitů — `32 − hodnota`; `11` — „široké okno“: `hi = 2^wide − bity(wide)`, vzdálenost `(hi << 8) − bajt`.

## ZX81 .p/.z81

| Kde se používá | |
|---|---|
| Počítače | Sinclair ZX81, Timex Sinclair 1000 |
| Emulátory | EightyOne (`.z81` — snímek EightyOne) a další emulátory ZX81 |

Programy ZX81 (`.p`, `.81`, `.z81`). Kontrolní součty neexistují.

**Formát `.p`.** Soubor je paměť ZX81 od VERSN (`#4009`) do E_LINE − 1: systémové proměnné (116 bajtů, do `#407D`), program od `#407D` do D_FILE, obrazovka (display file) od D_FILE do VARS a proměnné od VARS do E_LINE (končí `0x80`).

Systémové proměnné ZX81 (adresa = `#4009 + posun`):

| Posun | Velikost | Název | Účel |
|---|---|---|---|
| +0 | 1 | VERSN | Hry jej mění |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | Konec programu, začátek obrazovky |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Začátek proměnných |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | Konec uloženého |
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
| +32 | 2 | NXTLIN | Další řádek po LOAD (automatické spuštění) |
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

Podmínky správného `.p`:

| Podmínka | Hodnota |
|---|---|
| Délka souboru | Delší než 116 bajtů (`#407D − #4009`) |
| Meze | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ délka souboru` (za E_LINE může soubor obsahovat nadbytek) |
| VERSN a bajt na D_FILE | Hry je mění, hodnoty nejsou pevné |

**Automatické spuštění.** NXTLIN ukazuje na začátek řádku programu — program se při zavedení spustí od tohoto řádku.

**Nestandardní `.p`.** Hry na 1 KB uchovávají kód v proměnných a systémové proměnné jsou neobvyklé. Příznaky takového souboru:

| Podmínka | Hodnota |
|---|---|
| E_LINE (posun 11) | Ukazuje přesně na konec souboru (`délka = E_LINE − #4009`) |
| Délka | Větší než 116 |
| E_LINE | Není menší než `#407D` |

**Snímek `.z81` (EightyOne).** Textový soubor začínající `[`.

| Prvek | Hodnota |
|---|---|
| Oddíl | `[MEMORY]` |
| Řádek `MEMRANGE start konec` | Hex; za ním bajty v hex odděleně mezerou |
| `*NNNN VV` | NNNN (hex) kopií bajtu VV |
| Složení | Paměť zahrnuje `#4009` až po E_LINE; z ní se vyjímá obraz `.p` |

## ZX80 .o

| Kde se používá | |
|---|---|
| Počítače | Sinclair ZX80 |
| Emulátory | EightyOne a další emulátory ZX80 |

Programy ZX80 (`.o`, `.80`). Kontrolní součty neexistují.

Soubor — paměť ZX80 od `#4000` (ERR_NR) do E_LINE − 1: 40 bajtů systémových proměnných, program od `#4028` do VARS, proměnné (končí `0x80`) od VARS do E_LINE. Obrazovka za E_LINE se neukládá.

| Podmínka | Hodnota |
|---|---|
| Délka | Nejméně 40 |
| Meze | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ délka souboru` |
| VARS | Slovo na posunu 8 |
| E_LINE | Slovo na posunu 10 |

Systémové proměnné ZX80 (adresa = `#4000 + posun`):

| Posun | Velikost | Název |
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

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s Interface 2 |
| Emulátory | Emulátory ZX Spectrum s podporou Interface 2 |

Obraz ROM cartridge: přípona `rom`, velikost přesně 16 384 bajtů. Cartridge se připojuje místo ROM na adrese 0.

## Timex DCK

| Kde se používá | |
|---|---|
| Počítače | Timex TC2068 / TS2068 |
| Zdroje | Warajevo; libspectrum `dck.c` |

Přípona `dck`. Celý soubor — celé bloky, alespoň jeden; poslední blok končí posledním bajtem souboru.

**Blok**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | banka | 0 — DOCK, 254 — EXROM, 255 — HOME. |
| +1 | 8 | typy 8kilobajtových kusů | Po kusu na `#0000`, `#2000`, … `#E000`: 0 — není; 1 — RAM bez dat; 2 — ROM s daty; 3 — RAM s daty. |
| +9 | 8192 × počet kusů typu 2 a 3 | data | V pořadí kusů. |

---

# Snímky paměti

Snímky paměti a registrů. U SNA, Z80, SLT a SP signatura neexistuje, formát se určuje podle přípony (`sna`, `snx`, `z80`, `slt`, `sp`); SZX začíná `ZXST`. Kontrolní součty nejsou v žádném formátu, kromě Adler-32 ve stránkách zlib formátu SZX.

## SNA, SNX

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 48K a 128K |
| Emulátory | Mnohé emulátory ZX Spectrum |
| Přípony | `.sna`, `.snx` (SNX — stejný formát) |

**Hlavička (27 bajtů)**

| Posun | Velikost | Pole |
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
| +19 | 1 | přerušení: bit 2 (IFF1 a IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bity 0–1) |
| +26 | 1 | okraj (bity 0–2) |

**Velikosti a rozložení**

| Velikost souboru | Obsah |
|---|---|
| 49 179 | 48K: hlavička a 49 152 bajtů RAM od `#4000`. PC leží na zásobníku na adrese `SP`. |
| 131 103 | 128K: rozložení níže, pět ostatních stránek. |
| 147 487 | 128K, když je na `#C000` stránka 5 nebo 2: za ní jdou všech šest ostatních stránek. |

**Rozložení 128K**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x0000 | 27 | hlavička | Jako u 48K. |
| +0x001B | 49 152 | RAM | Stránky 5, 2 a stránka na `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | port `7FFD` |  |
| +0xC01E | 1 | příznak TR-DOS | Ne 0 — je připojena ROM TR-DOS. |
| +0xC01F | 5 × 16 384 nebo 6 × 16 384 | ostatní stránky | Šest — když je na `#C000` stránka 5 nebo 2. |

Ostatní stránky jdou podle čísel 0, 1, 3, 4, 6, 7 (bez té, která je na `#C000`; stránky 5 a 2 se v seznamu neopakují).

Obrazovka — 6912 bajtů banky 5, nebo banky 7, pokud port `7FFD` ukazuje stínovou obrazovku (bit 3) v 128K.

## Z80

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex a další (podle tabulky režimů hardwaru) |
| Emulátory | Téměř všechny emulátory ZX Spectrum |
| Verze | 1, 2, 3 (World of Spectrum) |

Verze se určuje podle obsahu hlavičky: PC ≠ 0 — verze 1; jinak podle délky dodatečné hlavičky (23 — verze 2; 54 nebo 55 — verze 3).

**Hlavička (30 bajtů)**

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0 — verze 2 nebo 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (nižších 7 bitů) |
| +12 | 1 | příznaky: bit 0 — vyšší bit R; bity 1–3 — okraj; bit 5 — paměť je komprimována (jen v1). Hodnota 255 se čte jako 1. |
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
| +29 | 1 | IM (bity 0–1); ostatní bity — joystick a další |

**Verze 1**

| Parametr | Hodnota |
|---|---|
| Podmínka | PC ≠ 0 |
| Stroj | 48K: 49 152 bajtů hned za hlavičkou |
| Komprese | Bit 5 `+12`; proud končí značkou `00 ED ED 00` |
| Stránky | 5, 2, 0 |

**Komprese RLE**

| Posloupnost | Význam |
|---|---|
| `ED ED n b` | `n` kopií bajtu `b` |
| Ostatní | Bajty tak, jak jsou |

**Verze 2 a 3**

| Posun | Velikost | Pole |
|---|---|---|
| +30 | 2 | délka dodatečné hlavičky: 23 — verze 2; 54 nebo 55 — verze 3 |
| +32 | 2 | PC |
| +34 | 1 | režim hardwaru (tabulka níže) |
| +35 | 1 | port `7FFD` |
| +36 | 1 | `0xFF` — ROM Interface 1 zapnuta |
| +37 | 1 | bit 7 — hardware „změněn“ (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, T-stavy a další |
| +86 | 1 | port `1FFD` (při délce 55, pro +3 a +2A) |

Stránky začínají za hlavičkou (`32 + délka`).

| Pole stránky | Velikost | Popis |
|---|---|---|
| délka dat | 2 | `0xFFFF` — stránka bez komprese, 16 384 bajtů |
| číslo stránky | 1 | |
| data | | RLE bez značky konce |

Po rozbalení zabírá stránka 16 384 bajtů.

| Stroj | Přiřazení stránek bankám |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K a vyšší | `3…10 → 0…7` |
| Ostatní stránky (ROM) | Nepatří do RAM |

**Režimy hardwaru**

| Kód | Verze 2 | Verze 3 |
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

Stroje 128K a vyšší používají stránky 0–7.

## SLT

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 48K a 128K |
| Stroje a programy | Super Level Loader (víceúrovňové hry); x128 / Z80 (Lunter) |
| Základ | Z80 verze 2 nebo 3 s přidanou tabulkou úrovní |

Přípona `slt`. Je to Z80 verze 2 nebo 3, u kterého za poslední stránkou jde značka `00 00 00 53 4C 54` (`\0\0\0SLT`). Struktura Z80 a RLE — viz [Z80](#z80).

**Tabulka záznamů (po 8 bajtech)**

| Prvek | Velikost | Popis |
|---|---|---|
| typ | 2 | Konec tabulky — záznam s typem 0 |
| úroveň | 2 | |
| délka | 4 | |

Nejvýše 1024 záznamů. Poté data záznamů za sebou.

| Typ | Název | Data |
|---|---|---|
| 1 | level | úroveň, komprimována RLE Z80 |
| 2 | slt instructions | bez komprese |
| 3 | slt screen | 6912 bajtů bez komprese nebo RLE; po rozbalení 6912 |
| 4 | slt picture | bez komprese |
| 5 | slt pokes | bez komprese |

## SP

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K a 48K |
| Emulátory | VGASpec (španělský emulátor) |
| Zdroj | libspectrum `sp.c` |

Přípona `sp`; soubor začíná `SP`.

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | délka výpisu |
| +4 | 2 | počáteční adresa výpisu |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F, poté A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F, poté A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | nepoužívá se |
| +34 | 1 | okraj (bity 0–2) |
| +35 | 1 | nepoužívá se |
| +36 | 2 | příznaky: bit 0 — IFF1, bit 2 — IFF2, režim přerušení: bit 3 → IM 0, jinak bit 1 → IM 2, jinak IM 1 |
| +38 | délka | RAM od počáteční adresy |

| Podmínka | Hodnota |
|---|---|
| Meze | `začátek + délka ≤ #10000` |
| Bajty pod `#4000` | Patří do ROM |
| Výpis končí na `#8000` nebo dříve | Stroj 16K |
| Jinak | 48K |

## SZX

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE a další (podle kódů strojů) |
| Emulátory | Spectaculator (ZX-State), Fuse |
| Zdroje | Specifikace spectaculator.com „ZX-State“, libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). Soubor začíná `ZXST`.

| Posun | Velikost | Pole |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | kód stroje |
| +7 | 1 | příznaky |
| +8 | | bloky: identifikátor (4), velikost (4), data |

Hlavní bloky:

| Blok | Minimum | Obsah |
|---|---|---|
| `Z80R` | 29 | Registry Z80, viz níže. Plný blok — 37 bajtů; Fuse jinou délku nepřijímá. |
| `SPCR` | 3 | Porty Spectra, viz níže. Plný blok — 8 bajtů. |
| `RAMP` | 3 | Stránka paměti, viz níže. |
| `CRTR` | — | Tvůrce, viz níže. |

**Blok `Z80R`**

| Posun | Velikost | Pole | Popis |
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
| +29 | 4 | takty | Od začátku snímku. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | příznaky |  |
| +35 | 2 | MEMPTR |  |

**Blok `SPCR`**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | okraj | Bity 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` u +2A, +3, +3e a Scorpionu, `EFF7` u Pentagonu 1024 (tak čtou Fuse a Xpeccy+). |
| +3 | 1 | `FE` | Poslední výstup do portu `FE` (od verze 1.1). |
| +4 | 4 | rezerva |  |

**Blok `RAMP`**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | příznaky | Bit 0 — komprimováno zlib. |
| +2 | 1 | číslo stránky | Fuse přijímá do 63. |
| +3 | … | data | 16 384 bajtů nebo proud zlib. |

**Blok `CRTR`**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 32 | název |  |
| +32 | 2 | verze major |  |
| +34 | 2 | verze minor |  |
| +36 | … | data | Data tvůrce. |

**Staré soubory libspectrum.** libspectrum do verze 0.5.0 včetně zapisoval do `Z80R` A dříve než F (v AF a AF'). Takové soubory se poznají podle podpisu `libspectrum: x.y.z` v datech `CRTR` (verze `0.y.z` s `y < 5` nebo `0.5.0`; čtvrté číslo, jako u Fuse, se nebere v úvahu); A a F jsou v nich prohozeny.

Stránka zlib: hlavička (metoda 8, kontrolní součet hlavičky je dělitelný 31), deflate, kontrolní součet Adler-32.

**Kódy strojů**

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

Rozložení 128K (stránky 0–7) mají všechny stroje kromě 0, 1, 8, 9, 12, 15. Bajt 2 bloku `SPCR` — `1FFD` pro kódy 4, 5, 6 a 10 (Scorpion) a `EFF7` pro kód 14 (Pentagon 1024). Kódy strojů se shodují s libspectrum.

---

# Nosiče

## SD image

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum Next, ZX Spectrum s divMMC, ZX-Uno |
| Stroje a DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emulátory | Emulátory s podporou DivMMC a Next |

Sektorový výpis karty (`.img`, `.mmc`, `.sd`; také `.hdf` se svazkem FAT) s oddílem FAT12, FAT16 nebo FAT32. Sektory po 512 bajtech.

**Kde leží svazek**

| Případ | Pravidlo |
|---|---|
| Soubor je [HDF](#hdf) (`RS-IDE`) | Základ posunů — „posun dat“ hlavičky. HDF s příznakem „poloviční sektory“ (8 bitů) svazek FAT nemá |
| Sektor 0 (od základu), `+0x1FE…+0x1FF` = `55 AA` | Tabulka oddílů MBR: 4 záznamy po 16 bajtech, počínaje `+0x1BE`. Použije se první oddíl s typem z `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, varianty LBA), u kterého `LBA ≠ 0`, počet sektorů ≠ 0, začátek leží uvnitř souboru a zaváděcí sektor FAT je správný |
| Jinak | Svazek začíná sektorem 0 („superfloppy“) |

**Záznam oddílu MBR (16 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 1 | příznak zavádění | |
| +1 | 3 | CHS začátku | Typicky `01 01 00`. |
| +4 | 1 | typ | Viz výše. |
| +5 | 3 | CHS konce | Typicky `FE FF FF`. |
| +8 | 4 | LBA začátku | Sektorů po 512 bajtech. |
| +12 | 4 | počet sektorů | |

**Zaváděcí sektor FAT**

| Posun | Velikost | Pole | Přípustné hodnoty |
|---|---|---|---|
| +0x0B | 2 | bajtů na sektor | mocnina dvou, 512…4096 |
| +0x0D | 1 | sektorů na cluster | mocnina dvou, 1…128 |
| +0x0E | 2 | vyhrazených sektorů | ne 0 |
| +0x10 | 1 | počet FAT | 1…4 |
| +0x11 | 2 | záznamů kořene | FAT12/16 — ne 0; FAT32 — 0 |
| +0x13 | 2 | sektorů celkem (16 bitů) | právě jedno ze dvou polí (16 bitů nebo 32 bitů) není 0 |
| +0x16 | 2 | sektorů na FAT (FAT12/16) | 0 — je to FAT32 |
| +0x20 | 4 | sektorů celkem (32 bitů) | |
| +0x24 | 4 | sektorů na FAT (FAT32) | ne 0; `sektorů × bajtů × 8` není více než `2^32` |
| +0x2A | 2 | verze (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, záložní kopie zaváděcího sektoru (FAT32) | méně než počet vyhrazených |
| +0x1FE | 2 | `55 AA` | povinně |

Začátek dat: `vyhrazeno + FAT × sektorů na FAT + kořen (32 × záznamů / bajtů na sektor)`. Typ FAT se určuje podle počtu clusterů. Krátké názvy 8.3 jsou uloženy v CP866 (viz [TRD](#názvy-a-kódování-cp866)).

**Typické rozložení karty pro Next**

| Co | Hodnota |
|---|---|
| MBR | Jeden záznam oddílu: začátek LBA 63, do konce karty. Typ `0x0C` (FAT32 LBA) od 512 MB, `0x0E` (FAT16 LBA) menší. CHS začátku `01 01 00`, konce `FE FF FF`. Podpis `55 AA`. |
| Oddíl | FAT32 od 512 MB, jinak FAT16, jmenovka `ZXNEXT`. |
| Pole „geometrie“ zaváděcího sektoru | `+0x18` = 63 sektorů na stopu, `+0x1A` = 255 hlav, `+0x1C` (4 bajty) = 63 skrytých sektorů (posun oddílu); u FAT32 totéž v záložním zaváděcím sektoru (sektor 6 oddílu). |

## HDF

| Kde se používá | |
|---|---|
| Počítače | ZX Spectrum s divIDE, ZXATASP; +3e s IDE |
| Stroje a DOS | Disky IDE: divIDE, ZXATASP, +3e (IDEDOS); svazek FAT (esxDOS, DivIDE, DivMMC) |
| Emulátory a nástroje | RAMsoft HDF pro IDE v emulátorech (Fuse, ZEsarUX, EightyOne), hdfmonkey |

Obraz pevného disku IDE rodiny RS-IDE (Ramsoft RealSpectrum; zapisují Fuse, ZEsarUX, EightyOne, hdfmonkey): hlavička a sektory disku IDE za sebou.

**Hlavička (`0x80` bajtů; čísla little-endian)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 7 | signatura | `RS-IDE` a `0x1A`. |
| +0x07 | 1 | revize | BCD: `0x10` (1.0) nebo `0x11` (1.1). |
| +0x08 | 1 | příznaky | Bit 0: uložen jen nižší bajt každého 16bitového slova („poloviční“ sektory, 8bitová rozhraní). |
| +0x09 | 2 | posun dat | Obvykle `0x80`; od `0x80` do velikosti souboru. |
| +0x0B | 11 | vyhrazeno | |
| +0x16 | 106 (`0x6A`) | začátek odpovědi ATA `IDENTIFY DEVICE` | Slova 0…52. |

**Slova IDENTIFY**

| Slova | Co |
|---|---|
| 1 | Válce |
| 3 | Hlavy |
| 6 | Sektorů na stopě |
| 10–19 | Sériové číslo |
| 27–46 | Model (řetězce ATA: ve slově jsou znaky prohozeny, doplněny mezerami) |

**Obsah.** Data disku od `posunu dat`: svazek FAT (esxDOS, DivIDE, DivMMC; MBR s oddílem FAT nebo FAT bez MBR, viz [SD image](#sd-image)) nebo disk +3e IDEDOS.

**Typická hlavička nového obrazu**

| Pole | Hodnota |
|---|---|
| revize | `0x11` |
| příznaky | 0 |
| posun dat | `0x80` |
| IDENTIFY slovo 0 | `0x0040` |
| slovo 1 (válce) | `sektorů / (16 × 63)`, od 1 do 16 383 |
| slovo 3 (hlavy) | 16 |
| slovo 6 (sektorů na stopě) | 63 |
| slovo 47 | 1 |
| slovo 49 | `0x0200` |

### +3e IDEDOS

Tabulka oddílů +3e (ResiDOS, `idedos.h`, idedosfs).

**Kde je tabulka**

| Parametr | Hodnota |
|---|---|
| Hledání | Mezi prvními 64 sektory disku záznam, jehož název je `PLUSIDEDOS` (16 znaků, doplněno mezerami) a typ 1 |
| Začátek systému | Válec 0, hlava 0, sektor 1 nebo hlava 1 (v nultém sektoru MBR, „extended IDEDOS“) |
| Velikost sektoru | 512 bajtů |
| Velikost sektoru 256 | U „polovičních“ disků (příznak hlavičky) a u disků, kde za každým bajtem stojí nulový („interleaved“, 8bitové rozhraní bez příznaku) |

**Záznam tabulky (64 bajtů)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x00 | 16 | název | |
| +0x10 | 1 | typ | 0 — volný záznam. |
| +0x11 | 2 | počáteční válec | |
| +0x13 | 1 | počáteční hlava | |
| +0x14 | 2 | koncový válec | |
| +0x16 | 1 | koncová hlava | |
| +0x17 | 4 | největší logický sektor | U systémového oddílu — velikost tabulky v sektorech minus 1. |
| +0x20 | 32 | data podle typu | Viz níže. |

**Data systémového oddílu (od `+0x20` záznamu)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0x20 | 2 | válců | |
| +0x22 | 1 | hlav | Ne 0 |
| +0x23 | 1 | sektorů na stopě | Ne 0 |
| +0x24 | 2 | sektorů na válec | |
| +0x26 | 2 | největší číslo oddílu | |

Počet záznamů: `min(největší číslo + 1, velikost tabulky / 64, 4096)`. Oddíl začíná sektorem `(válec × hlav + hlava) × sektorů na stopě`; délka — do koncového (válec, hlava) včetně.

**Typy oddílů**

| Typ | Název | Typ | Název |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | jiný | Other |

Typy `0xFE` a vyšší jsou vyhrazeny.

**Blok parametrů +3DOS (XDPB, od `+0x20` záznamu)**

| Posun | Velikost | Pole | Popis |
|---|---|---|---|
| +0 | 2 | SPT | Záznamů po 128 bajtech na stopu. |
| +2 | 1 | BSH | Posun bloku: velikost bloku `128 << BSH`; přípustné 3…7. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Maska extentu. |
| +5 | 2 | DSM | Největší číslo bloku; bloků `DSM + 1`. |
| +7 | 2 | DRM | Největší číslo záznamu adresáře. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Bloků adresáře = počet vedoucích jedniček slova `AL0·256 + AL1`; ne 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Vyhrazených stop. |
| dále | | PSH, PHM | |

**Podmínky bloku parametrů**

| Podmínka | Hodnota |
|---|---|
| `SPT` | Ne 0 |
| `DRM + 1` | Nejvýše `bloků adresáře × velikost bloku / 32` |
| `DSM` | Ne méně než bloků adresáře |
| Vyhrazené stopy a bloky | `OFF × SPT × 128 + bloků × velikost bloku` se vejdou do oddílu i do disku |

**Adresář.** Záznamy po 32 bajtech — jako CP/M (viz [DSK](#dsk)): uživatel (více než 15 — není soubor), název, přípona, extent, S1, S2, RC, bloky (bajty, a při 256 blocích a více — slova, po 8). Soubory mají záhlaví PLUS3DOS a AMSDOS, jako na [DSK](#dsk).

---

# Rejstřík kontrolních součtů a kódování

| Téma | Kde je popsáno |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, blok ROM | [TAP](#tap) |
| UDI: CRC-32, tři varianty | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| BS-DOS FAT | [MBD, MBH](#mbd-mbh) |
| Záhlaví +3DOS a AMSDOS | [DSK](#dsk) |
| Soubor IS-DOS | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| MDOS FAT (kontrolní součet neexistuje) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 a ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| Kódování CP866 | [TRD](#názvy-a-kódování-cp866) |
