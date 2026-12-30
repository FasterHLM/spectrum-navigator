# Formáty podporované programom Spectrum Navigator

Pri každom formáte: čo to je, ako je obraz usporiadaný a čo s ním SN vie robiť.

- **Čítanie**: obraz sa otvorí ako priečinok (Enter), súbory možno prezerať (F3) a kopírovať von (F5).
- **Zápis**: do obrazu možno kopírovať súbory, mazať ich, premenovávať, meniť parametre (F4) a menovku (Alt+L).
- **Vytvorenie**: prázdny obraz sa vytvorí cez F2.

Typ obrazu sa určuje podľa obsahu, prípona je len nápoveda.

Bajtová stavba každého formátu (hlavičky, adresáre, kontrolné súčty) je v [formats-spec.sk.md](formats-spec.sk.md).

## Súhrnná tabuľka

| Formát | Systém | Čítanie | Zápis | Vytvorenie |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, jeden súbor | ✅ | — | — |
| [FDI](#fdi) | TR-DOS, IS-DOS | ✅ | ✅ TR-DOS | — |
| [FDD](#fdd) | TR-DOS (Scorpion) | ✅ | ✅ | — |
| [UDI](#udi) | TR-DOS, IS-DOS | ✅ | — | — |
| [TD0](#td0) | TR-DOS, IS-DOS | ✅ | — | — |
| [TAP](#tap) | páska | ✅ | ✅ | ✅ |
| [TZX](#tzx) | páska | ✅ | ✅ | ✅ |
| [PZX](#pzx) | páska (Perfect ZX Tape) | ✅ | ✅ | ✅ |
| [CSW](#csw) | páska (Compressed Square Wave) | ✅ | — | — |
| [WAV](#wav) | páska (zvuková nahrávka) | ✅ | — | — |
| [MDR](#mdr) | ZX Microdrive | ✅ | ✅ | ✅ |
| [DSK](#dsk) | +3DOS, CPC | ✅ | ✅ | ✅ |
| [D80, D40](#d80-d40) | Didaktik MDOS | ✅ | ✅ | ✅ |
| [MBD, MBH](#mbd-mbh) | MB-02 BS-DOS | ✅ | ✅ | ✅ |
| [MGT](#mgt) | +D / DISCiPLE | ✅ | ✅ | ✅ |
| [SAD, DSK, MGT (SAM)](#sam-coupé) | SAM Coupé | ✅ | ✅ | ✅ |
| [IMG (QL)](#diskety-ql) | Sinclair QL | ✅ | ✅ | ✅ |
| [MDV](#mdv) | QL Microdrive | ✅ | ✅ | ✅ |
| [WIN](#qxlwin) | QL, pevný disk | ✅ | ✅ | ✅ |
| [IS-DOS](#is-dos) | IS-DOS | ✅ | — | — |
| [OPD](#opd) | Opus Discovery | ✅ | ✅ | ✅ |
| [KDI](#kdi) | Kempston Disk Interface | ✅ | ✅ | ✅ |
| [NEX](#nex) | ZX Spectrum Next | ✅ | — | — |
| [SPG](#spg) | TS-Config | ✅ | — | — |
| [Z80, SLT, SNA, SNX, SP, SZX](#snímky) | snímky pamäte | ✅ | — | — |
| [P, Z81, O](#zx81-a-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#cartridge) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#obrazy-sd-kariet) | SD karta, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | pevný disk IDE: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archív | ✅ | ✅ obrazy vnútri | — |
| [TAR](#tar) | archív | ✅ | — | — |
| [7Z](#7z) | archív | ✅ | — | — |
| [RAR](#rar) | archív | ✅ | — | — |

---

## TR-DOS

Spoločné pre všetky obrazy TR-DOS:
- Stĺpce: názov (8 znakov), typ, štart, dĺžka, sektory.
- F4 mení názov, typ a parametre, F9 — názov a typ, Alt+L — menovku (11 znakov, TR-DOS zobrazuje 8).
- Na PC sa súbory kopírujú ako Hobeta (`name.$c`), cez Alt+F5 — ako surové dáta.
- Z PC: Hobeta podľa vlastnej hlavičky, ostatné súbory po kusoch do 255 sektorov.

### TRD

Bajtový výpis disku Beta Disk bez služobného značenia.
- Sektory po 256 bajtov, 16 na stope, strany sa striedajú: stopa 0 strana 0, stopa 0 strana 1 atď. Plný disk 80×2 zaberá 655 360 bajtov, súbor môže byť kratší.
- Adresár zaberá stopu 0, sektory 1–8: 128 záznamov po 16 bajtov (názov, typ, štart, dĺžka, sektory, prvý sektor a stopa).
- Systémový sektor 9: prvý voľný sektor, typ disku, počet súborov, voľné sektory, menovka.

SN vie: čítanie, zápis, vytvorenie (80 alebo 40 stôp). Alt+C vynuluje nepoužívané sektory, Alt+P zhutní disk a skráti súbor (oba príkazy sú aj v ponuke Files). F7 posunie súbory k sebe.

### SCL

Archív súborov TR-DOS bez prázdneho miesta.
- Signatúra `SINCLAIR`, počet súborov, hlavičky po 14 bajtov (ako záznam adresára TRD bez sektora a stopy).
- Potom dáta súborov po celých sektoroch a 4 bajty súčtu všetkých predchádzajúcich bajtov.

SN vie: čítanie, zápis, vytvorenie prázdneho archívu. Poškodený SCL sa otvorí len na čítanie.

### Hobeta

Jeden súbor TR-DOS s 17-bajtovou hlavičkou: názov, typ, štart, dĺžka, dĺžka v sektoroch a kontrolný súčet. Typ súboru sa dostane do prípony (`.$c`, `.$b`).

SN kopíruje Hobeta do obrazov a z nich, Alt+R na súbore PC premení Hobeta na surový súbor a naopak.

### FDI

Obraz z emulátora UKV Spectrum Debugger.
- Hlavička `FDI`, počet valcov a strán, posuny textu a dát.
- Pre každú stopu — zoznam sektorov: C, H, R, N, príznaky CRC a posun dát. Preto FDI uchováva nestandardné čísla a veľkosti sektorov.

SN vie: čítanie a zápis disku TR-DOS. Ak je v sektore 9 menovka TR-DOS, ale dáta disku sú pokazené (zavádzacie disky s vlastným formátom), obraz sa otvorí len na čítanie. Disk IS-DOS vo FDI sa otvorí ako [IS-DOS](#is-dos).

### FDD

Obraz Scorpion/MOA so signatúrou `SPM DISK`. V hlavičke je počet stôp, potom tabuľka stôp a hlavičky sektorov s adresami ich dát.

SN vie: čítanie a zápis.

### UDI

Ultra Disk Image z emulátora Unreal Speccy.
- Signatúra `UDI!`, veľkosť súboru, počet valcov a strán.
- Stopy sa ukladajú ako surový prúd bajtov MFM, tak ako ho vidí radič VG93, s mapou synchrobajtov. Na konci CRC32.

SN nájde sektory podľa ich adresných značiek a číta disk ako TR-DOS alebo IS-DOS. Len čítanie. Zo sektora ľubovoľnej veľkosti sa berie prvých 256 bajtov, tak ako to robí TR-DOS. Chránené disky, disky CP/M a PC bez adresára sa neotvoria. Komprimovaný variant `udi!` nie je podporovaný (medzi vzorkami nie je).
Kontrolný súčet sa overuje: štandardný CRC32 alebo variant Unreal Speccy (počiatočná hodnota 0). Nezhoda nebráni otvoreniu obrazu, ale v súhrne a v Ctrl+L sa objaví „CRC error“. Mnohé vzorky zo siete majú CRC, ktoré nesedí so žiadnym variantom, preto značka nie vždy znamená poškodenie dát. Disk IS-DOS v UDI sa nazýva „IS-DOS disk (UDI)“.

### TD0

Obraz programu Teledisk (Sydex).
- `TD` — bez kompresie, `td` — s kompresiou LZHUF po 12-bajtovej hlavičke.
- Môže byť komentár. Dáta sektorov sú uložené tak, ako sú, ako opakovanie 2-bajtovej vzorky alebo komprimované RLE.

SN číta oba druhy a zobrazí disk ako TR-DOS alebo IS-DOS (pre IS-DOS je v súhrne „TD0“). Len čítanie. Ak je obraz odrezaný, prečítajú sa zachované stopy. Kontroluje sa CRC hlavičky, komentára, stôp a sektorov; nezhoda nebráni otvoreniu obrazu, ale dá „CRC error“ v súhrne a v Ctrl+L. Disk „More Mandy“ (zavádzací sektor `18 05`, sektory po 512 bajtov) nie je IS-DOS, ale vlastný formát, neotvorí sa.

---

## Pásky

### TAP

Reťazec blokov: 2 bajty dĺžky, príznak (`#00` hlavička, `#FF` dáta), dáta a kontrolný súčet XOR. Hlavička ROM — 17 bajtov: typ, názov (10), dĺžka, parametre 1 a 2.

SN zobrazuje bloky s ich hlavičkami: názov, typ, štart, dĺžka. Čítanie, zápis, vytvorenie prázdnej pásky.

### TZX

Presná kópia kazety: signatúra `ZXTape!` + `#1A`, verzia, potom bloky s jednobajtovým identifikátorom.
- Štandardné bloky (`#10`) fungujú ako v TAP.
- Súbor v turbo blokoch (`#11`: hlavička ROM a dáta dĺžky, ktorú udáva) sa zobrazí ako bežný súbor, jeho dáta ako riadok `Turbo data`: F3, F5 a premenovanie fungujú ako v TAP.
- Ostatné (turbo, pauza, text atď.) sa kopírujú len do iného TZX, na PC — ako TZX z jedného bloku.
- Riadiace bloky (skupina, skok, cyklus, volanie, výber) sa nekopírujú.

Čítanie, zápis, vytvorenie prázdnej pásky.

### PZX

Páska Perfect ZX Tape (Patrik Rak, verzia 1.0): bloky zo štyroch písmen značky, 32-bitovej dĺžky a dát. `PZXT` — hlavička s názvom a údajmi, `PULS` — impulzy, `DATA` — bity ako postupnosti impulzov, `PAUS` — pauza, `BRWS` — bod pretáčania, `STOP` — zastavenie pásky.
- Súbor s rýchlosťou ROM (pilot `PULS`, `DATA` s impulzmi ROM 855 a 1710, `PAUS`) sa zobrazí jedným riadkom, ako blok TAP: hlavička s názvom, typom, štartom a dĺžkou, potom dáta. F3, F5, F6 (premenovanie hlavičky), F8 fungujú ako v TAP.
- Každý iný blok (`PULS`, `DATA` s inými impulzmi, `PAUS`, `BRWS`, `STOP`, neznámy) je samostatný riadok. Kopíruje sa len do inej pásky PZX, na PC — ako PZX z jedného bloku. Prvý riadok (`PZXT`) sa zmazať nesmie.
- Súbor PZX z PC sa kopíruje do PZX blok po bloku; súbory TAP a iných obrazov — ako súbory: hlavička a dáta s pilotom 8063 a 3223 impulzov, koncovkou 945 taktov a pauzou jednu sekundu.

Čítanie, zápis, vytvorenie prázdnej pásky (F2).

### CSW

Páska zaznamenaná ako dĺžky impulzov (Compressed Square Wave, Ramsoft, verzie 1 a 2; kompresia RLE a Z-RLE).
- SN nájde v impulzoch bloky uložené z ROM a zobrazí ich ako riadky, rovnako ako v TZX: hlavička s názvom, typom, začiatkom a dĺžkou, potom dáta. Rýchlosť magnetofónu sa môže líšiť od bežnej. F3 a F5 fungujú ako v TAP.
- Blok turbo zavádzača s pilotom ROM a správnym kontrolným súčtom sa stane turbo blokom TZX (`#11`). Zvyšok signálu (iné zavádzače, ochrany, poškodené miesta) je riadok `CSW`. Kopíruje sa len do TZX, ako blok `#18` s rovnakými impulzmi, na PC ako TZX s jedným blokom.
- Ticho medzi blokmi sa ako riadok nezobrazuje: stane sa pauzou predchádzajúceho bloku.
- Súbor CSW z PC sa kopíruje do TZX blok po bloku, do iných obrazov ako súbory.

Len na čítanie.

### WAV

Zvuková nahrávka pásky: PCM 8, 16, 24 a 32 bitov alebo float 32 bitov, od 8000 Hz, do 128 MB.
- SN prevedie zvuk na impulzy a hľadá v nich bloky ako v CSW: riadky, F3, F5 a kopírovanie sú rovnaké. Brum, posunutá nula, tichá nahrávka a nepresná rýchlosť neprekážajú; silné skreslenie a výpadky dajú blok s nesprávnym kontrolným súčtom.
- Zo stereo nahrávky sa berie kanál, ktorý sa číta lepšie.
- WAV bez jediného bloku pásky zostáva bežným súborom. Pásky ZX81 a iných počítačov sa nerozpoznajú.

Len na čítanie.

---

## MDR

Kazeta ZX Microdrive (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 sektorov po 543 bajtov a bajt ochrany proti zápisu, spolu 137 923 bajtov. Kratšie súbory a súbory bez tohto bajtu sa tiež otvoria.
- Sektor: hlavička s číslom a názvom kazety, deskriptor záznamu, 512 bajtov dát, kontrolné súčty.

SN zobrazuje súbory ako na páske: názov (10), typ P N C B, `#` — súbor PRINT (OPEN #), `?` — poškodený súbor. Názov kazety je menovka.
- Zápis: kopírovanie, F4, F9, mazanie (ako ERASE), Alt+L. Kontrolné súčty sa prepočítavajú.
- F2 vytvorí prázdnu kazetu tak, ako to robí FORMAT.
- Len čítanie, ak je poškodený súbor, je zapnutá ochrana proti zápisu alebo kazeta nikdy nebola formátovaná.

---

## DSK

Obraz disku ZX Spectrum +3 (a Amstrad CPC): CPCEMU (`MV - CPCEMU`) alebo Extended (`EXTENDED CPC DSK`).
- Informačný blok disku, potom pred každou stopou `Track-Info` so zoznamom sektorov: C, H, R, N, ST1, ST2, v Extended — skutočná dĺžka.
- Štandardný disk +3: 40 stôp × 9 sektorov × 512 bajtov, súborový systém +3DOS (ako CP/M). Súbory majú 128-bajtovú hlavičku `PLUS3DOS`.

SN zobrazuje `NÁZOV.PRÍ`, typ, štart, dĺžku, používateľa. F4 upravuje hlavičku +3DOS. Na PC — Hobeta (do 65 280 bajtov) alebo, cez Alt+F5, súbor s hlavičkou PLUS3DOS. Súbory CPC s hlavičkou AMSDOS sa zobrazia s typom A.
- Len čítanie: disk s nestandardným rozložením stôp, adresár s pascami ochrany proti kopírovaniu, pokazený záznam parametrov disku.
- F2 vytvorí prázdny disk +3 (173 KB).

---

## D80, D40

Disky Didaktik 80/40 so systémom MDOS.
- Surový výpis: sektory po 512 bajtov, 9 na stope, 2 strany, strany sa striedajú. D40 — 360 KB, D80 — 720 KB.
- Zavádzací sektor: formát, menovka, `SDOS`. Potom 12-bitová FAT (jeden záznam na logický sektor), adresár na 128 záznamov, dáta od sektora 14.

SN zobrazuje názov (10), typ, štart, dĺžku, riadok automatického spustenia. F4 mení typ a parametre, F9 — názov a typ. Čítanie, zápis, vytvorenie (menovka — názov obrazu). Disk skrátený pod svoje rozloženie sa otvorí len na čítanie.

---

## MBD, MBH

Systém BS-DOS radiča MB-02 (a MB-03).
- Sektory po 1024 bajtov, číslované od 0 v poradí obrazu.
- `.mbd` — disketa. `.mbh` — pevný disk: rad slotov po 2 MB, každý — disk `.mbd`, doplnený `#FF`.

SN zobrazuje priečinky vnútri obrazu (Enter, `<<` hore), na pevnom disku najprv jeho disky.
- Zápis: F4 typ a parametre, F9 (názov priečinka do 26 znakov), F7 nový priečinok, F8 zmaže priečinok so všetkým obsahom.
- Priečinky sa kopírujú oboma smermi (PC, SD, iný MBD).
- `.mbh` väčší ako 32 MB sa číta a zapisuje na mieste, po jednom disku s 2 MB.
- F2 vytvorí prázdnu disketu MBD (1,8 MB) alebo pevný disk MBH z 1, 2, 4, 8, 10 alebo 16 takýchto diskov (predvolene 10, to je 20 MB, ako `formatted_hdd.mbh` z Unreal Speccy). Všetky disky majú menovku — názov súboru, každý má vlastný identifikátor.

---

## MGT

Disky +D a DISCiPLE (G+DOS).
- 819 200 bajtov: 80 stôp × 2 strany × 10 sektorov × 512 bajtov, strany sa striedajú.
- Adresár na stopách 0–3 strany 0: 80 záznamov po 256 bajtov.
- Každý sektor súboru uchováva 510 bajtov dát a odkaz na nasledujúci sektor. Alokačná tabuľka neexistuje: obsadenosť sa berie z 195-bajtových máp sektorov v záznamoch adresára.

SN zobrazuje názov (10), typ (P N C B S, Z — snímka, `*` — ostatné), štart, dĺžku, riadok. F4, F9, kopírovanie ako na páske. SCREEN$ sa stane Code. Snímky a ostatné typy sa kopírujú tak, ako sú, len na PC a do iných MGT. Vytvorenie: prázdny disk 800 KB bez menovky.

---

## SAM Coupé

Disky SAM Coupé (SAMDOS, MasterDOS): rozloženie ako pri MGT.
- `.mgt` a `.dsk` po 800 KB — surový výpis.
- `.sad` — obraz SimCoupé: signatúra `Aley's disk backup`, geometria, potom sektory.
- Extended DSK. Všetky varianty môžu byť komprimované gzipom.

Súbory SAM (SAM BAS, SAM CODE, SAM SCR$ atď.) sa kopírujú na PC bez 9-bajtovej hlavičky (`name.samcode`), do diskov MGT — tak, ako sú, do ostatných obrazov sa nekopírujú. Obraz sa ukladá vo svojom formáte, gzip sa pritom odstráni. Extended DSK s divnými alebo chýbajúcimi stopami sa otvorí len na čítanie. Vytvorenie: SAD a jednoduchý DSK po 800 KB.

---

## Sinclair QL

### Diskety QL

Súbor `.img` so signatúrou `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) alebo `QL5B` (HD, 1440 KB).
- Sektor 0: menovka, počet voľných a všetkých sektorov, geometria a alokačná tabuľka logických sektorov podľa stôp (ako v qltools).

SN zobrazuje názov (36), typ (DAT, EXE, REL, DIR), dĺžku, dátovú oblasť.
- F4 typ a dátová oblasť, F9, Alt+L.
- Na PC idú súbory EXE a REL s hlavičkou Q-emuLator. Z PC sa typ obnoví podľa tejto hlavičky alebo koncovky XTcc.
- Súbory Spectra sa ukladajú na disk QL ako dáta (`game.$c` → `game_c`).
- Disk s adresárom druhej úrovne sa otvorí len na čítanie.
- Vytvorenie: disketa 720 KB.

### MDV

Kazeta QL Microdrive vo formáte QLay (aj MAME, sQLux, Q-emuLator): 255 záznamov po 686 bajtov, po jednom na sektor. V zázname je hlavička sektora s názvom kazety, hlavička bloku, 512 bajtov dát a kontrolné súčty.

Funguje ako disketa QL. Kontrolné súčty sa zachovávajú. Vytvorenie: prázdna kazeta.

### QXL.WIN

Pevný disk QL so súborovým systémom QLWA (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Skupiny sektorov po 512 bajtov.
- Sektor 0: `QLWA`, názov zväzku (20), geometria, počet skupín, voľné skupiny, koreňový adresár. Ďalej tabuľka väzieb skupín.

SN zobrazuje priečinky (adresáre druhej úrovne) a zapisuje rovnako ako SMSQ/E: kopírovanie s priečinkami, F7, F9 (premenuje priečinok aj s obsahom), F8, F4, Alt+L.
- Disk do 32 MB sa drží v pamäti, väčší sa číta a zapisuje na mieste.
- Poškodený disk (skupina v dvoch reťazcoch, pokazený reťazec voľných skupín, príliš hlboké priečinky) sa otvorí len na čítanie.
- Vytvorenie: veľkosť 1–64 MB (v obraze SD do 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum a ATM).
- Vo FDI: sektory po 1024 bajtov, 5 na stope, zavádzací sektor začína `18 5E`.
- V IMG: bloky za sebou (sv_image.com, oddiel pevného disku).
- Aj v UDI a TD0.
- Súborový systém: mapa voľných blokov, adresáre s priečinkami, záznamy majú dátum, atribúty a kontrolný súčet.

SN zobrazuje priečinky, zmazané súbory (ako zmazané), voľné miesto podľa mapy. Stĺpce: `Názov.Prí`, T (C — kód s adresou zavedenia), štart, dĺžka, dátum. Ctrl+L na súbore: dátum, atribúty, kontrola kontrolného súčtu. Len čítanie.
- Na PC a do SD sa súbory a priečinky kopírujú ako surové bajty s názvami cp866.
- Do iných obrazov Spectra sa dostane len kód s adresou zavedenia (ako CODE).

---

## OPD

Disky Opus Discovery (Opus Supplies, 1984), aj `.opu`.
- Surové sektory po 256 bajtov, 18 na stope, bez hlavičky. Varianty: 40 × 1 (184 320 bajtov), 80 × 1 (368 640), 80 × 2 (737 280).
- Sektor 0 — zavádzací: `18 05`, počet stôp, sektorov, príznaky (bit 4 — dve strany).
- Logické sektory idú po zavádzacom cez všetky stopy strany 0, potom strany 1. V súbore obrazu ležia strany každej stopy vedľa seba.
- Adresár od logického sektora 0: záznamy po 16 bajtov (bajtov v poslednom sektore − 1, prvý a posledný sektor, názov 10). Záznam 0 — samotný disk a jeho menovka.
- Súbor zaberá súvislý úsek, bitová mapa neexistuje. Súbory z BASICu začínajú 7-bajtovou hlavičkou (typ, dĺžka, parametre 1 a 2).

- Adresár je uložený husto a v poradí sektorov: disk, súbory, značka konca (posledný sektor `#FFFF`, v poli prvého sektora — počet sektorov disku). Voľné miesto — medzery medzi súbormi.

SN zobrazuje názov, typ (P N C B, D — dáta bez hlavičky), štart, dĺžku, riadok automatického spustenia. Ctrl+L — sektory súboru. Kopírovanie von — ako súbory pásky, dáta bez hlavičky — surovými bajtmi (`name.$d!`).
- Zápis, ako v ROM Opus: nový súbor sa uloží na začiatok najväčšej voľnej medzery; ak sa nezmestí — „disk je plný“. Mazanie (F8) odstráni záznam a zhutní adresár. F6 premenúva, F4 mení typ a parametre, Alt+L — menovku, F7 posunie súbory k sebe. Názvy na disku sa neopakujú.
- Disk, ktorý má v adresári za súbormi odpad, sa otvorí len na čítanie.
- Ak je prvý sektor adresára (záznam disku a až 15 súborov) prepísaný kópiou zavádzacieho sektora (Scene+ 056), disk sa otvorí len na čítanie: adresár sa číta od druhého sektora, menovka sa berie zo značky konca, o strate sa hovorí v súhrne.
- Súbory bez hlavičky (text Tasword, PRINT#, nastavenia, výpisy BASICu) majú typ D — to nie je chyba: iný variant hlavičky sa vo vzorkách nenašiel.
- Vytvorenie: 40 × 1, 80 × 1 alebo 80 × 2 stôp, menovka — názov súboru. Zavádzací sektor je prevzatý zo skutočných diskov.

---

## KDI

Disky Kempston Disk Interface (tiež Sandy DISCO / FDD; DOS sa volá KDOS; disky Watford SP-DOS sú usporiadané rovnako). Popis formátu sa nepodarilo nájsť: pravidlá sú obnovené zo štyroch vzoriek (disky s hrami KDOS, návod Sandy DISCO, disk SP-DOS) a na všetkých sedia.
- Kontajner — Extended DSK (tvorcovia SAMdisk, HxCFloppyEmu): 80 stôp, 2 strany, 10 sektorov po 512 bajtov, čísla sektorov R = 0…9 (od nuly), C — stopa, H — strana. Po 80 stopách môžu ležať zbytočné (v jednej vzorke 83).
- Blok — 1024 bajtov, dva sektory. Bloky sa číslujú podľa strán stopy: stopa t, strana s nesú bloky (2t + s) × 5 … +4, blok 5i + k — sektory 2k a 2k + 1 tejto strany stopy. Spolu 800 blokov.
- Adresár — stopa 20, strana 0 (bloky 200…204). Sektor 0 — záznam disku: menovka od bajtu 3, geometria od 0x1B (`A5 32 50 09 01 …`) a bitová mapa blokov od 0x60 (100 bajtov, bit 0 prvého bajtu — blok 0, jednotka — obsadený; bity za 800. blokom sú nastavené). Mapa na všetkých vzorkách sedí s blokmi súborov plus blokmi adresára (na disku SP-DOS ešte bloky 0…9 — systémová oblasť).
- Sektory 1…9 — záznamy po 32 bajtov (16 v sektore, 144 spolu). Formát zaleje adresár bajtom `A5`; neobsadený záznam je celý `A5`. Záznam súboru: `00 00`, typ (0 program, 1 číselné pole, 2 znakové pole, 3 kód), názov 10 bajtov, dĺžka (slovo), parameter 1 (riadok automatického spustenia programu alebo adresa kódu), parameter 2 (dĺžka programu bez premenných), 3 nuly, počet blokov (bajt), prvý blok (slovo).
- Súbor — bloky idúce za sebou (všetkých 131 súborov vzoriek; záznam pre zoznam blokov neexistuje), bez hlavičky; dáta — prvých `dĺžka` bajtov, zvyšok posledného bloku je nulový. Nový súbor KDOS zaberie **prvý vhodný** voľný úsek mapy: na K48 a SA_IN idú súbory v poradí adresára a blokov, na K128 ležia jednoblokové zavádzače v medzere pred adresárom (bloky 189, 197…199), kam sa veľký súbor nezmestil (odišiel za adresár) — to je „prvý vhodný“. Súbory SP-DOS ležia nie v poradí adresára.
- Voľné bloky a nepoužitý adresár sú zaliate `A5`; v hlavičke stopy EDSK je bajt-výplň `E5`, GAP `0x52` (SAMdisk; HxCFloppyEmu má `0x4E`). Záznam disku: `00 00 00`, menovka, `00 00 00 80` od 0x10, nuly, `A5 32 50 09 01 00 00 20 03` od 0x1B, `A5` do 0x60, mapa, `FF` do 0x100, od 0x100 — 144 bajtov, po jednom na pozíciu adresára: haš názvu, 0 — pozícia je voľná. Haš z ROM K-DOS 2.1 (`$14D6`): `C = RLCA(bajt XOR C)` cez 10 bajtov názvu, 0 sa nahradí 1; pre `AUTO` je to `93`. Popis je v zavádzači ZX-M8XXX (`disk-kdos.js`), na všetkých pozíciách piatich vzoriek sedí.
- Nezistené: čo znamenajú ostatné stále bajty záznamu disku a záznamu súboru a ako sa ukladajú polia (vo vzorkách ich niet).

SN zobrazuje názov, typ (P N C B), štart, dĺžku, riadok automatického spustenia. Ctrl+L — menovka, voľné bloky, bloky súboru. Kopírovanie von a do iných obrazov — ako súbory pásky (program s riadkom automatického spustenia, kód s adresou). F5 na `.kdi` rozloží jeho súbory do iného obrazu. Obraz sa rozpozná podľa obsahu aj v `.dsk`; Extended DSK s iným obsahom sa otvorí ako predtým.
- Zápis a vytvorenie sú urobené podľa týchto pravidiel, **ale neoverené na skutočnom KDOS ani v emulátoroch** — nie je čím to tu overiť. Nový súbor sa uloží do prvého voľného úseku mapy, ktorý ho pojme (nezmestí sa — „disk je plný“; súbor nie dlhší ako 65535 bajtov, teda 64 blokov), záznam — na prvú pozíciu adresára s nulovým bajtom v tabuľke, tam sa zapíše aj haš názvu (všetkých 144 obsadených — „adresár je plný“); názvy sa neopakujú. Mazanie (F8), ako v K-DOS, uvoľní bloky, zaleje záznam `A5` a vynuluje jeho bajt v tabuľke; ostatné záznamy sa neposúvajú. F6 premenúva (haš sa prepočíta), F4 mení typ a parametre, Alt+L — menovku, F7 posunie súbory k sebe (v poradí blokov, adresár sa nemení).
- Vytvorenie (F2): disk 80 × 2, Extended DSK s tvorcom `SN`; hlavičky stôp a záznam disku sedia s prázdnymi vzorkami (menovka — názov súboru, v mape sú obsadené bloky 200…204, všetko ostatné `A5`).

---

## Programy a snímky

### NEX

Program ZX Spectrum Next (verzie 1.0–1.3).
- Hlavička 512 bajtov: `Next`, verzia, RAM, počet bánk, obrazovky, SP, PC, tabuľka bánk.
- Potom paleta, zavádzacie obrazovky (Layer 2, ULA, LoRes, HiRes, HiCol), kód Copperu a banky po 16 KB.

SN zobrazuje hlavičku (F3) a riadky: hlavička, obrazovky, banky. F5 kopíruje riadky na PC (`.bin`) alebo do obrazov ako CODE. Len čítanie.

### SPG

Program TS-Config (`SpectrumProg`).
- Verzia 1.x: hlavička 1024 bajtov (názov, verzia, dátum, PC, SP, stránka, frekvencia procesora, až 256 popisov blokov), potom bloky komprimované MegaLZ alebo Hrust alebo bez kompresie.
- Verzia 0.x (pluginy Wild Commander): hlavička 512 bajtov.

SN zobrazuje hlavičku a bloky (stránka, adresa, dĺžka, kompresia) a rozbaľuje ich pri prezeraní a kopírovaní. Len čítanie.

### Snímky

Snímky pamäte a registrov:
- **SNA**: 27 bajtov hlavičky a 49 152 bajtov, PC leží na zásobníku. Vo variante 128K pribudnú PC, port `7FFD`, príznak TR-DOS a ostatné banky. **SNX** sa otvorí ako SNA.
- **Z80**: verzie 1 (hlavička 30 bajtov, kompresia RLE `ED ED n b`), 2 a 3 (dodatočná hlavička 23, 54 alebo 55 bajtov, stránky po blokoch).
- **SZX** (ZX-State, Spectaculator): bloky so značkami, komprimované zlib.
- **SP** (VGASpec, španielsky emulátor): hlavička 38 bajtov (`SP`, dĺžka a adresa výpisu, registre, okraj, príznaky) a RAM 48 KB od `#4000`.
- **SLT** (Super Level Loader): Z80 verzie 2 alebo 3, za poslednou stránkou značka `00 00 00 SLT`, tabuľka záznamov (typ, úroveň, dĺžka) a ich dáta. Úrovne a zavádzacia obrazovka sa zobrazujú riadkami `level N`, `slt screen` (kompresia RLE Z80 sa odstráni).

SN zobrazuje riadky: registre (text, SP z hlavičky), obrazovka (banka 5 alebo 7 podľa portu `7FFD`), stránky RAM. F5: na PC `registers.txt`, `screen.scr`, `page5_4000.bin`, do obrazov — CODE na adresu stránky. Len čítanie.

### ZX81 a ZX80

Programy ZX81 `.p` (a `.z81`) a ZX80 `.o`: systémové premenné, BASIC, pri ZX81 ešte obrazovka, potom premenné.

SN zobrazuje tabuľku systémových premenných, výpis BASICu a text obrazovky. F5 ich kopíruje na PC (`sysvars.bin`, `program.bin` atď.), do obrazov Spectra — ako CODE od adresy 16393 (ZX81) alebo 16384 (ZX80). Len čítanie.

Vo výpise ZX80 sú kódy `#40`–`#7F` a `#C0`–`#D2` (v ROM pre ne nie sú znaky ani slová: ide o strojový kód za REM a riadiace klávesy) zobrazené bodkou `·`, nie `?`, pretože `?` je skutočný znak s kódom `#0F`.

### Cartridge

- **ROM**: cartridge Interface 2, 16 384 bajtov, pripája sa namiesto ROM na adrese 0.
- **DCK**: cartridge Timex TC/TS 2068 (Warajevo). Bloky: 9-bajtová hlavička (banka DOCK, EXROM alebo HOME a typ každého 8-KB kusa), potom dáta kusov.

SN zobrazuje ROM ako jeden riadok, DCK — po kusoch s dátami. F3 — informácie a mapa bánk, F5 — na PC alebo do obrazov ako CODE. Len čítanie.

---

## Nosiče a archívy

### Obrazy SD kariet

Sektorový výpis karty (`.img`, `.mmc`, `.sd`) s oddielom FAT12, FAT16 alebo FAT32. Používa sa s DivMMC (esxDOS) a ZX Spectrum Next.

SN otvorí prvý oddiel FAT ako priečinok a zapisuje priamo do obrazu: F5, F6, F7, F8, F9, otázka o nahradení zhodných názvov. Pred zápisom treba obraz zatvoriť v emulátore. Obraz SD alebo zip vnútri obrazu SD sa otvorí len na čítanie z kópie. Vytvorenie: karta od 512 MB do 32 GB.

### HDF

Obraz pevného disku IDE (RS-IDE; zapisujú ho Fuse, ZEsarUX, EightyOne, hdfmonkey). Hlavička 128 bajtov: `RS-IDE` a `#1A`, verzia (1.0 alebo 1.1), príznaky, posun dát (zvyčajne `#80`), začiatok odpovede ATA IDENTIFY (geometria, model). Ďalej sektory disku za sebou.
- **FAT** (esxDOS, DivIDE, DivMMC): MBR s oddielom FAT alebo FAT bez MBR. Obraz sa otvorí ako [obraz SD karty](#obrazy-sd-kariet): čítanie, zápis, F7, F8, F9. Vytvorenie (F2): od 32 MB do 2 GB, MBR a jeden oddiel FAT16 (od 512 MB FAT32).
- **+3e IDEDOS** (tabuľka oddielov `PLUSIDEDOS` na začiatku disku alebo za MBR): oddiely sa zobrazujú ako priečinky, oddiel +3DOS (typ 3) sa otvorí a zobrazí súbory rovnako ako [DSK](#dsk): názov, typ, štart, dĺžka, používateľ. F3 a F5 (na PC a do iných obrazov) fungujú. Len čítanie: do disku IDEDOS SN nezapisuje. Oddiely iných typov (swap, FAT16, TR-DOS atď.) sú v zozname, ale neotvoria sa.
- 8-bitové disky (príznak v hlavičke — „polovičné“ sektory, alebo každý bajt cez nulový) sa čítajú ako IDEDOS; FAT v nich SN nehľadá a nič do nich nezapisuje.
- Disk väčší ako 32 MB sa číta na mieste, bez načítania do pamäte. Akýkoľvek iný obsah SN neotvorí a v správe uvedie geometriu z hlavičky.

### ZIP

Archív sa otvorí ako priečinok len na čítanie. Obraz vnútri archívu sa otvorí na všetko, ako zvyčajne, a zmeny sa uložia späť do archívu, ostatné súbory sa nedotknú. V paneloch katalógov (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC) sa archívy a obrazy otvárajú len na čítanie. Názvy v archíve bez príznaku UTF-8 sa čítajú ako CP866. Súbor, ktorý archív uchováva s chybou (nesprávna veľkosť alebo CRC), sa pri kopírovaní z katalógu uloží tak, ako to robí 7-Zip, a v správe sa pomenuje.

### TAR

Archív tar (ustar, GNU, PAX) sa otvorí ako priečinok, ako [ZIP](#zip), ale celý len na čítanie: aj obrazy v ňom sa otvoria len na čítanie, do tar SN nezapisuje. Komprimovaný tar (`.tar.gz`, `.tgz`) sa neotvorí. Na zxart.ee sa vydanie v tar zobrazí ako priečinok s jeho súbormi.

### 7Z

Archív 7z (LZMA, LZMA2, PPMd, BZip2, Deflate) sa otvorí ako priečinok, ako [TAR](#tar), celý len na čítanie; súbor sa rozbalí, keď sa číta. Archív s heslom sa nečíta. Na zxart.ee sa vydanie v 7z zobrazí ako priečinok s jeho súbormi.

### RAR

Archív RAR (verzie 1.5 až 5) sa otvorí rovnako ako [7Z](#7z), celý len na čítanie; rozbaľuje ho vstavaná knižnica UnRAR. Archív s heslom sa nečíta.
