# Formáty podporované programem Spectrum Navigator

U každého formátu: co to je, jak je obraz uspořádán a co s ním SN umí.

- **Čtení**: obraz se otevře jako složka (Enter), soubory lze prohlížet (F3) a kopírovat ven (F5).
- **Zápis**: do obrazu lze kopírovat soubory, mazat je, přejmenovávat, měnit parametry (F4) a jmenovku (Alt+L).
- **Vytvoření**: prázdný obraz se vytvoří přes F2.

Typ obrazu se určuje podle obsahu, přípona je jen nápověda.

Bajtová stavba každého formátu (hlavičky, adresáře, kontrolní součty) je v [formats-spec.cz.md](formats-spec.cz.md).

## Souhrnná tabulka

| Formát | Systém | Čtení | Zápis | Vytvoření |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, jeden soubor | ✅ | — | — |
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
| [Z80, SLT, SNA, SNX, SP, SZX](#snímky) | snímky paměti | ✅ | — | — |
| [P, Z81, O](#zx81-a-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#cartridge) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#obrazy-sd-karet) | SD karta, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | pevný disk IDE: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archiv | ✅ | ✅ obrazy uvnitř | — |
| [TAR](#tar) | archiv | ✅ | — | — |
| [7Z](#7z) | archiv | ✅ | — | — |
| [RAR](#rar) | archiv | ✅ | — | — |

---

## TR-DOS

Společné pro všechny obrazy TR-DOS:
- Sloupce: název (8 znaků), typ, start, délka, sektory.
- F4 mění název, typ a parametry, F9 — název a typ, Alt+L — jmenovka (11 znaků, TR-DOS zobrazuje 8).
- Na PC se soubory kopírují jako Hobeta (`name.$c`), přes Alt+F5 — jako surová data.
- Z PC: Hobeta podle vlastní hlavičky, ostatní soubory po kusech do 255 sektorů.

### TRD

Bajtový výpis disku Beta Disk bez služebního značení.
- Sektory po 256 bajtech, 16 na stopě, strany se střídají: stopa 0 strana 0, stopa 0 strana 1 atd. Plný disk 80×2 zabírá 655 360 bajtů, soubor může být kratší.
- Adresář zabírá stopu 0, sektory 1–8: 128 záznamů po 16 bajtech (název, typ, start, délka, sektory, první sektor a stopa).
- Systémový sektor 9: první volný sektor, typ disku, počet souborů, volné sektory, jmenovka.

SN umí: čtení, zápis, vytvoření (80 nebo 40 stop). Alt+C vynuluje nepoužité sektory, Alt+P zhutní disk a zkrátí soubor (oba příkazy jsou i v nabídce Files). F7 posune soubory k sobě.

### SCL

Archiv souborů TR-DOS bez prázdného místa.
- Signatura `SINCLAIR`, počet souborů, hlavičky po 14 bajtech (jako záznam adresáře TRD bez sektoru a stopy).
- Poté data souborů po celých sektorech a 4 bajty součtu všech předchozích bajtů.

SN umí: čtení, zápis, vytvoření prázdného archivu. Poškozený SCL se otevře jen pro čtení.

### Hobeta

Jeden soubor TR-DOS s 17bajtovou hlavičkou: název, typ, start, délka, délka v sektorech a kontrolní součet. Typ souboru se dostane do přípony (`.$c`, `.$b`).

SN kopíruje Hobeta do obrazů a z nich, Alt+R na souboru PC změní Hobeta na surový soubor a naopak.

### FDI

Obraz z emulátoru UKV Spectrum Debugger.
- Hlavička `FDI`, počet válců a stran, posuny textu a dat.
- Pro každou stopu — seznam sektorů: C, H, R, N, příznaky CRC a posun dat. Proto FDI uchovává nestandardní čísla a velikosti sektorů.

SN umí: čtení a zápis disku TR-DOS. Pokud je v sektoru 9 jmenovka TR-DOS, ale data disku jsou pokažená (zaváděcí disky s vlastním formátem), obraz se otevře jen pro čtení. Disk IS-DOS ve FDI se otevře jako [IS-DOS](#is-dos).

### FDD

Obraz Scorpion/MOA se signaturou `SPM DISK`. V hlavičce je počet stop, poté tabulka stop a hlavičky sektorů s adresami jejich dat.

SN umí: čtení a zápis.

### UDI

Ultra Disk Image z emulátoru Unreal Speccy.
- Signatura `UDI!`, velikost souboru, počet válců a stran.
- Stopy se ukládají jako surový proud bajtů MFM, tak jak jej vidí řadič VG93, s mapou synchrobajtů. Na konci CRC32.

SN najde sektory podle jejich adresních značek a čte disk jako TR-DOS nebo IS-DOS. Jen čtení. Ze sektoru libovolné velikosti se bere prvních 256 bajtů, tak jak to dělá TR-DOS. Chráněné disky, disky CP/M a PC bez adresáře se neotevřou. Komprimovaná varianta `udi!` není podporována (mezi vzorky není).
Kontrolní součet se ověřuje: standardní CRC32 nebo varianta Unreal Speccy (počáteční hodnota 0). Neshoda nebrání otevření obrazu, ale v souhrnu a v Ctrl+L se objeví „CRC error“. Mnohé vzorky ze sítě mají CRC, které nesedí s žádnou variantou, proto značka ne vždy znamená poškození dat. Disk IS-DOS v UDI se nazývá „IS-DOS disk (UDI)“.

### TD0

Obraz programu Teledisk (Sydex).
- `TD` — bez komprese, `td` — s kompresí LZHUF za 12bajtovou hlavičkou.
- Může být komentář. Data sektorů jsou uložena tak, jak jsou, jako opakování 2bajtového vzoru nebo komprimovaná RLE.

SN čte oba druhy a zobrazí disk jako TR-DOS nebo IS-DOS (pro IS-DOS je v souhrnu „TD0“). Jen čtení. Je-li obraz ořezaný, přečtou se zachované stopy. Kontroluje se CRC hlavičky, komentáře, stop a sektorů; neshoda nebrání otevření obrazu, ale dá „CRC error“ v souhrnu a v Ctrl+L. Disk „More Mandy“ (zaváděcí sektor `18 05`, sektory po 512 bajtech) není IS-DOS, ale vlastní formát, neotevře se.

---

## Pásky

### TAP

Řetězec bloků: 2 bajty délky, příznak (`#00` hlavička, `#FF` data), data a kontrolní součet XOR. Hlavička ROM — 17 bajtů: typ, název (10), délka, parametry 1 a 2.

SN zobrazuje bloky s jejich hlavičkami: název, typ, start, délka. Čtení, zápis, vytvoření prázdné pásky.

### TZX

Přesná kopie kazety: signatura `ZXTape!` + `#1A`, verze, poté bloky s jednobajtovým identifikátorem.
- Standardní bloky (`#10`) fungují jako v TAP.
- Soubor v turbo blocích (`#11`: hlavička ROM a data délky, kterou udává) se zobrazí jako běžný soubor, jeho data jako řádek `Turbo data`: F3, F5 a přejmenování fungují jako v TAP.
- Ostatní (turbo, pauza, text atd.) se kopírují jen do jiného TZX, na PC — jako TZX z jednoho bloku.
- Řídicí bloky (skupina, skok, cyklus, volání, výběr) se nekopírují.

Čtení, zápis, vytvoření prázdné pásky.

### PZX

Páska Perfect ZX Tape (Patrik Rak, verze 1.0): bloky ze čtyř písmen značky, 32bitové délky a dat. `PZXT` — hlavička s názvem a údaji, `PULS` — impulzy, `DATA` — bity jako posloupnosti impulzů, `PAUS` — pauza, `BRWS` — bod přetáčení, `STOP` — zastavení pásky.
- Soubor s rychlostí ROM (pilot `PULS`, `DATA` s impulzy ROM 855 a 1710, `PAUS`) se zobrazí jedním řádkem, jako blok TAP: hlavička s názvem, typem, startem a délkou, poté data. F3, F5, F6 (přejmenování hlavičky), F8 fungují jako v TAP.
- Každý jiný blok (`PULS`, `DATA` s jinými impulzy, `PAUS`, `BRWS`, `STOP`, neznámý) je samostatný řádek. Kopíruje se jen do jiné pásky PZX, na PC — jako PZX z jednoho bloku. První řádek (`PZXT`) se mazat nesmí.
- Soubor PZX z PC se kopíruje do PZX blok po bloku; soubory TAP a jiných obrazů — jako soubory: hlavička a data s pilotem 8063 a 3223 impulzů, koncovkou 945 taktů a pauzou jednu sekundu.

Čtení, zápis, vytvoření prázdné pásky (F2).

### CSW

Páska zaznamenaná jako délky impulzů (Compressed Square Wave, Ramsoft, verze 1 a 2; komprese RLE a Z-RLE).
- SN najde v impulzech bloky uložené z ROM a zobrazí je jako řádky, stejně jako v TZX: hlavička s názvem, typem, začátkem a délkou, potom data. Rychlost magnetofonu se může lišit od běžné. F3 a F5 fungují jako v TAP.
- Blok turbo zavaděče s pilotem ROM a správným kontrolním součtem se stane turbo blokem TZX (`#11`). Zbytek signálu (jiné zavaděče, ochrany, poškozená místa) je řádek `CSW`. Kopíruje se jen do TZX, jako blok `#18` se stejnými impulzy, na PC jako TZX s jedním blokem.
- Ticho mezi bloky se jako řádek nezobrazuje: stane se pauzou předchozího bloku.
- Soubor CSW z PC se kopíruje do TZX blok po bloku, do jiných obrazů jako soubory.

Pouze pro čtení.

### WAV

Zvuková nahrávka pásky: PCM 8, 16, 24 a 32 bitů nebo float 32 bitů, od 8000 Hz, do 128 MB.
- SN převede zvuk na impulzy a hledá v nich bloky jako v CSW: řádky, F3, F5 a kopírování jsou stejné. Brum, posunutá nula, tichá nahrávka a nepřesná rychlost nevadí; silné zkreslení a výpadky dají blok s nesprávným kontrolním součtem.
- Ze stereo nahrávky se bere kanál, který se čte lépe.
- WAV bez jediného bloku pásky zůstává běžným souborem. Pásky ZX81 a jiných počítačů se nerozpoznají.

Pouze pro čtení.

---

## MDR

Kazeta ZX Microdrive (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 sektorů po 543 bajtech a bajt ochrany proti zápisu, celkem 137 923 bajtů. Kratší soubory a soubory bez tohoto bajtu se také otevřou.
- Sektor: hlavička s číslem a názvem kazety, deskriptor záznamu, 512 bajtů dat, kontrolní součty.

SN zobrazuje soubory jako na pásce: název (10), typ P N C B, `#` — soubor PRINT (OPEN #), `?` — poškozený soubor. Název kazety je jmenovka.
- Zápis: kopírování, F4, F9, mazání (jako ERASE), Alt+L. Kontrolní součty se přepočítávají.
- F2 vytvoří prázdnou kazetu tak, jak to dělá FORMAT.
- Jen čtení, pokud je poškozený soubor, je zapnutá ochrana proti zápisu nebo kazeta nikdy nebyla formátována.

---

## DSK

Obraz disku ZX Spectrum +3 (a Amstrad CPC): CPCEMU (`MV - CPCEMU`) nebo Extended (`EXTENDED CPC DSK`).
- Informační blok disku, poté před každou stopou `Track-Info` se seznamem sektorů: C, H, R, N, ST1, ST2, v Extended — skutečná délka.
- Standardní disk +3: 40 stop × 9 sektorů × 512 bajtů, souborový systém +3DOS (jako CP/M). Soubory mají 128bajtovou hlavičku `PLUS3DOS`.

SN zobrazuje `NÁZEV.PŘÍ`, typ, start, délku, uživatele. F4 upravuje hlavičku +3DOS. Na PC — Hobeta (do 65 280 bajtů) nebo, přes Alt+F5, soubor s hlavičkou PLUS3DOS. Soubory CPC s hlavičkou AMSDOS se zobrazí s typem A.
- Jen čtení: disk s nestandardním rozložením stop, adresář s pastmi ochrany proti kopírování, pokažený záznam parametrů disku.
- F2 vytvoří prázdný disk +3 (173 KB).

---

## D80, D40

Disky Didaktik 80/40 se systémem MDOS.
- Surový výpis: sektory po 512 bajtech, 9 na stopě, 2 strany, strany se střídají. D40 — 360 KB, D80 — 720 KB.
- Zaváděcí sektor: formát, jmenovka, `SDOS`. Poté 12bitová FAT (jeden záznam na logický sektor), adresář na 128 záznamů, data od sektoru 14.

SN zobrazuje název (10), typ, start, délku, řádek automatického spuštění. F4 mění typ a parametry, F9 — název a typ. Čtení, zápis, vytvoření (jmenovka — název obrazu). Disk zkrácený pod své rozložení se otevře jen pro čtení.

---

## MBD, MBH

Systém BS-DOS řadiče MB-02 (a MB-03).
- Sektory po 1024 bajtech, číslované od 0 v pořadí obrazu.
- `.mbd` — disketa. `.mbh` — pevný disk: řada slotů po 2 MB, každý — disk `.mbd`, doplněný `#FF`.

SN zobrazuje složky uvnitř obrazu (Enter, `<<` nahoru), na pevném disku nejprve jeho disky.
- Zápis: F4 typ a parametry, F9 (název složky do 26 znaků), F7 nová složka, F8 smaže složku se vším obsahem.
- Složky se kopírují oběma směry (PC, SD, jiný MBD).
- `.mbh` větší než 32 MB se čte a zapisuje na místě, po jednom disku o 2 MB.
- F2 vytvoří prázdnou disketu MBD (1,8 MB) nebo pevný disk MBH z 1, 2, 4, 8, 10 nebo 16 takových disků (výchozí 10, to je 20 MB, jako `formatted_hdd.mbh` z Unreal Speccy). Všechny disky mají jmenovka — název souboru, každý má vlastní identifikátor.

---

## MGT

Disky +D a DISCiPLE (G+DOS).
- 819 200 bajtů: 80 stop × 2 strany × 10 sektorů × 512 bajtů, strany se střídají.
- Adresář na stopách 0–3 strany 0: 80 záznamů po 256 bajtech.
- Každý sektor souboru uchovává 510 bajtů dat a odkaz na další sektor. Alokační tabulka neexistuje: obsazenost se bere z 195bajtových map sektorů v záznamech adresáře.

SN zobrazuje název (10), typ (P N C B S, Z — snímek, `*` — ostatní), start, délku, řádek. F4, F9, kopírování jako na pásce. SCREEN$ se stane Code. Snímky a ostatní typy se kopírují tak, jak jsou, jen na PC a do jiných MGT. Vytvoření: prázdný disk 800 KB bez jmenovky.

---

## SAM Coupé

Disky SAM Coupé (SAMDOS, MasterDOS): rozložení jako u MGT.
- `.mgt` a `.dsk` po 800 KB — surový výpis.
- `.sad` — obraz SimCoupé: signatura `Aley's disk backup`, geometrie, poté sektory.
- Extended DSK. Všechny varianty mohou být komprimovány gzipem.

Soubory SAM (SAM BAS, SAM CODE, SAM SCR$ atd.) se kopírují na PC bez 9bajtové hlavičky (`name.samcode`), do disků MGT — tak, jak jsou, do ostatních obrazů se nekopírují. Obraz se ukládá ve svém formátu, gzip se přitom odstraní. Extended DSK se zvláštními nebo chybějícími stopami se otevře jen pro čtení. Vytvoření: SAD a jednoduchý DSK po 800 KB.

---

## Sinclair QL

### Diskety QL

Soubor `.img` se signaturou `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) nebo `QL5B` (HD, 1440 KB).
- Sektor 0: jmenovka, počet volných a všech sektorů, geometrie a alokační tabulka logických sektorů podle stop (jako v qltools).

SN zobrazuje název (36), typ (DAT, EXE, REL, DIR), délku, datovou oblast.
- F4 typ a datová oblast, F9, Alt+L.
- Na PC jdou soubory EXE a REL s hlavičkou Q-emuLator. Z PC se typ obnoví podle této hlavičky nebo koncovky XTcc.
- Soubory Spectra se ukládají na disk QL jako data (`game.$c` → `game_c`).
- Disk s adresářem druhé úrovně se otevře jen pro čtení.
- Vytvoření: disketa 720 KB.

### MDV

Kazeta QL Microdrive ve formátu QLay (také MAME, sQLux, Q-emuLator): 255 záznamů po 686 bajtech, po jednom na sektor. V záznamu je hlavička sektoru s názvem kazety, hlavička bloku, 512 bajtů dat a kontrolní součty.

Funguje jako disketa QL. Kontrolní součty se zachovávají. Vytvoření: prázdná kazeta.

### QXL.WIN

Pevný disk QL se souborovým systémem QLWA (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Skupiny sektorů po 512 bajtech.
- Sektor 0: `QLWA`, název svazku (20), geometrie, počet skupin, volné skupiny, kořenový adresář. Dále tabulka vazeb skupin.

SN zobrazuje složky (adresáře druhé úrovně) a zapisuje stejně jako SMSQ/E: kopírování se složkami, F7, F9 (přejmenuje složku i s obsahem), F8, F4, Alt+L.
- Disk do 32 MB se drží v paměti, větší se čte a zapisuje na místě.
- Poškozený disk (skupina ve dvou řetězcích, pokažený řetězec volných skupin, příliš hluboké složky) se otevře jen pro čtení.
- Vytvoření: velikost 1–64 MB (v obrazu SD do 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum a ATM).
- Ve FDI: sektory po 1024 bajtech, 5 na stopě, zaváděcí sektor začíná `18 5E`.
- V IMG: bloky za sebou (sv_image.com, oddíl pevného disku).
- Také v UDI a TD0.
- Souborový systém: mapa volných bloků, adresáře se složkami, záznamy mají datum, atributy a kontrolní součet.

SN zobrazuje složky, smazané soubory (jako smazané), volné místo podle mapy. Sloupce: `Název.Pří`, T (C — kód s adresou zavedení), start, délka, datum. Ctrl+L na souboru: datum, atributy, kontrola kontrolního součtu. Jen čtení.
- Na PC a do SD se soubory a složky kopírují jako surové bajty s názvy cp866.
- Do jiných obrazů Spectra se dostane jen kód s adresou zavedení (jako CODE).

---

## OPD

Disky Opus Discovery (Opus Supplies, 1984), také `.opu`.
- Surové sektory po 256 bajtech, 18 na stopě, bez hlavičky. Varianty: 40 × 1 (184 320 bajtů), 80 × 1 (368 640), 80 × 2 (737 280).
- Sektor 0 — zaváděcí: `18 05`, počet stop, sektorů, příznaky (bit 4 — dvě strany).
- Logické sektory jdou za zaváděcím přes všechny stopy strany 0, poté strany 1. V souboru obrazu leží strany každé stopy vedle sebe.
- Adresář od logického sektoru 0: záznamy po 16 bajtech (bajtů v posledním sektoru − 1, první a poslední sektor, název 10). Záznam 0 — samotný disk a jeho jmenovka.
- Soubor zabírá souvislý úsek, bitová mapa neexistuje. Soubory z BASICu začínají 7bajtovou hlavičkou (typ, délka, parametry 1 a 2).

- Adresář je uložen hustě a v pořadí sektorů: disk, soubory, značka konce (poslední sektor `#FFFF`, v poli prvního sektoru — počet sektorů disku). Volné místo — mezery mezi soubory.

SN zobrazuje název, typ (P N C B, D — data bez hlavičky), start, délku, řádek automatického spuštění. Ctrl+L — sektory souboru. Kopírování ven — jako soubory pásky, data bez hlavičky — surovými bajty (`name.$d!`).
- Zápis, jako v ROM Opus: nový soubor se uloží na začátek největší volné mezery; pokud se nevejde — „disk je plný“. Mazání (F8) odstraní záznam a zhutní adresář. F6 přejmenovává, F4 mění typ a parametry, Alt+L — jmenovka, F7 posune soubory k sobě. Názvy na disku se neopakují.
- Disk, který má v adresáři za soubory odpad, se otevře jen pro čtení.
- Pokud je první sektor adresáře (záznam disku a až 15 souborů) přepsán kopií zaváděcího sektoru (Scene+ 056), disk se otevře jen pro čtení: adresář se čte od druhého sektoru, jmenovka se bere ze značky konce, o ztrátě se hovoří v souhrnu.
- Soubory bez hlavičky (text Tasword, PRINT#, nastavení, výpisy BASICu) mají typ D — to není chyba: jiná varianta hlavičky se ve vzorcích nenašla.
- Vytvoření: 40 × 1, 80 × 1 nebo 80 × 2 stop, jmenovka — název souboru. Zaváděcí sektor je převzat ze skutečných disků.

---

## KDI

Disky Kempston Disk Interface (také Sandy DISCO / FDD; DOS se jmenuje KDOS; disky Watford SP-DOS jsou uspořádány stejně). Popis formátu se nepodařilo najít: pravidla jsou obnovena ze čtyř vzorků (disky s hrami KDOS, návod Sandy DISCO, disk SP-DOS) a na všech sedí.
- Kontejner — Extended DSK (tvůrci SAMdisk, HxCFloppyEmu): 80 stop, 2 strany, 10 sektorů po 512 bajtech, čísla sektorů R = 0…9 (od nuly), C — stopa, H — strana. Za 80 stopami mohou ležet nadbytečné (v jednom vzorku 83).
- Blok — 1024 bajtů, dva sektory. Bloky se číslují podle stran stopy: stopa t, strana s nesou bloky (2t + s) × 5 … +4, blok 5i + k — sektory 2k a 2k + 1 této strany stopy. Celkem 800 bloků.
- Adresář — stopa 20, strana 0 (bloky 200…204). Sektor 0 — záznam disku: jmenovka od bajtu 3, geometrie od 0x1B (`A5 32 50 09 01 …`) a bitová mapa bloků od 0x60 (100 bajtů, bit 0 prvního bajtu — blok 0, jednička — obsazen; bity za 800. blokem jsou nastaveny). Mapa na všech vzorcích sedí s bloky souborů plus bloky adresáře (na disku SP-DOS ještě bloky 0…9 — systémová oblast).
- Sektory 1…9 — záznamy po 32 bajtech (16 v sektoru, 144 celkem). Formát zaplní adresář bajtem `A5`; neobsazený záznam je celý `A5`. Záznam souboru: `00 00`, typ (0 program, 1 číselné pole, 2 znakové pole, 3 kód), název 10 bajtů, délka (slovo), parametr 1 (řádek automatického spuštění programu nebo adresa kódu), parametr 2 (délka programu bez proměnných), 3 nuly, počet bloků (bajt), první blok (slovo).
- Soubor — bloky jdoucí za sebou (všech 131 souborů vzorků; záznam pro seznam bloků neexistuje), bez hlavičky; data — prvních `délka` bajtů, zbytek posledního bloku je nulový. Nový soubor KDOS zabere **první vhodný** volný úsek mapy: na K48 a SA_IN jdou soubory v pořadí adresáře a bloků, na K128 leží jednoblokové zavaděče v mezeře před adresářem (bloky 189, 197…199), kam se velký soubor nevešel (odešel za adresář) — to je „první vhodný“. Soubory SP-DOS neleží v pořadí adresáře.
- Volné bloky a nepoužitý adresář jsou zaplněny `A5`; v hlavičce stopy EDSK je bajt-výplň `E5`, GAP `0x52` (SAMdisk; HxCFloppyEmu má `0x4E`). Záznam disku: `00 00 00`, jmenovka, `00 00 00 80` od 0x10, nuly, `A5 32 50 09 01 00 00 20 03` od 0x1B, `A5` do 0x60, mapa, `FF` do 0x100, od 0x100 — 144 bajtů, po jednom na pozici adresáře: hash názvu, 0 — pozice je volná. Hash z ROM K-DOS 2.1 (`$14D6`): `C = RLCA(bajt XOR C)` přes 10 bajtů názvu, 0 se nahradí 1; pro `AUTO` je to `93`. Popis je v zavaděči ZX-M8XXX (`disk-kdos.js`), na všech pozicích pěti vzorků sedí.
- Nezjištěno: co znamenají ostatní stálé bajty záznamu disku a záznamu souboru a jak se ukládají pole (ve vzorcích nejsou).

SN zobrazuje název, typ (P N C B), start, délku, řádek automatického spuštění. Ctrl+L — jmenovka, volné bloky, bloky souboru. Kopírování ven a do jiných obrazů — jako soubory pásky (program s řádkem automatického spuštění, kód s adresou). F5 na `.kdi` rozloží jeho soubory do jiného obrazu. Obraz se rozpozná podle obsahu i v `.dsk`; Extended DSK s jiným obsahem se otevře jako dříve.
- Zápis a vytvoření jsou provedeny podle těchto pravidel, **ale neověřeny na skutečném KDOS ani v emulátorech** — není čím to tady ověřit. Nový soubor se uloží do prvního volného úseku mapy, který jej pojme (nevejde se — „disk je plný“; soubor není delší než 65535 bajtů, tedy 64 bloků), záznam — na první pozici adresáře s nulovým bajtem v tabulce, tam se zapíše i hash názvu (všech 144 obsazeno — „adresář je plný“); názvy se neopakují. Mazání (F8), jako v K-DOS, uvolní bloky, zaplní záznam `A5` a vynuluje jeho bajt v tabulce; ostatní záznamy se neposouvají. F6 přejmenovává (hash se přepočítá), F4 mění typ a parametry, Alt+L — jmenovka, F7 posune soubory k sobě (v pořadí bloků, adresář se nemění).
- Vytvoření (F2): disk 80 × 2, Extended DSK s tvůrcem `SN`; hlavičky stop a záznam disku sedí s prázdnými vzorky (jmenovka — název souboru, v mapě jsou obsazeny bloky 200…204, vše ostatní `A5`).

---

## Programy a snímky

### NEX

Program ZX Spectrum Next (verze 1.0–1.3).
- Hlavička 512 bajtů: `Next`, verze, RAM, počet bank, obrazovky, SP, PC, tabulka bank.
- Poté paleta, zaváděcí obrazovky (Layer 2, ULA, LoRes, HiRes, HiCol), kód Copperu a banky po 16 KB.

SN zobrazuje hlavičku (F3) a řádky: hlavička, obrazovky, banky. F5 kopíruje řádky na PC (`.bin`) nebo do obrazů jako CODE. Jen čtení.

### SPG

Program TS-Config (`SpectrumProg`).
- Verze 1.x: hlavička 1024 bajtů (název, verze, datum, PC, SP, stránka, frekvence procesoru, až 256 popisů bloků), poté bloky komprimované MegaLZ nebo Hrust nebo bez komprese.
- Verze 0.x (pluginy Wild Commander): hlavička 512 bajtů.

SN zobrazuje hlavičku a bloky (stránka, adresa, délka, komprese) a rozbaluje je při prohlížení a kopírování. Jen čtení.

### Snímky

Snímky paměti a registrů:
- **SNA**: 27 bajtů hlavičky a 49 152 bajtů, PC leží na zásobníku. Ve variantě 128K přibudou PC, port `7FFD`, příznak TR-DOS a ostatní banky. **SNX** se otevře jako SNA.
- **Z80**: verze 1 (hlavička 30 bajtů, komprese RLE `ED ED n b`), 2 a 3 (dodatečná hlavička 23, 54 nebo 55 bajtů, stránky po blocích).
- **SZX** (ZX-State, Spectaculator): bloky se značkami, komprimované zlib.
- **SP** (VGASpec, španělský emulátor): hlavička 38 bajtů (`SP`, délka a adresa výpisu, registry, okraj, příznaky) a RAM 48 KB od `#4000`.
- **SLT** (Super Level Loader): Z80 verze 2 nebo 3, za poslední stránkou značka `00 00 00 SLT`, tabulka záznamů (typ, úroveň, délka) a jejich data. Úrovně a zaváděcí obrazovka se zobrazují řádky `level N`, `slt screen` (komprese RLE Z80 se odstraní).

SN zobrazuje řádky: registry (text, SP z hlavičky), obrazovka (banka 5 nebo 7 podle portu `7FFD`), stránky RAM. F5: na PC `registers.txt`, `screen.scr`, `page5_4000.bin`, do obrazů — CODE na adresu stránky. Jen čtení.

### ZX81 a ZX80

Programy ZX81 `.p` (a `.z81`) a ZX80 `.o`: systémové proměnné, BASIC, u ZX81 ještě obrazovka, poté proměnné.

SN zobrazuje tabulku systémových proměnných, výpis BASICu a text obrazovky. F5 je kopíruje na PC (`sysvars.bin`, `program.bin` atd.), do obrazů Spectra — jako CODE od adresy 16393 (ZX81) nebo 16384 (ZX80). Jen čtení.

Ve výpisu ZX80 jsou kódy `#40`–`#7F` a `#C0`–`#D2` (v ROM pro ně nejsou znaky ani slova: jde o strojový kód za REM a řídicí klávesy) zobrazeny tečkou `·`, ne `?`, protože `?` je skutečný znak s kódem `#0F`.

### Cartridge

- **ROM**: cartridge Interface 2, 16 384 bajtů, připojuje se místo ROM na adrese 0.
- **DCK**: cartridge Timex TC/TS 2068 (Warajevo). Bloky: 9bajtová hlavička (banka DOCK, EXROM nebo HOME a typ každého 8KB kusu), poté data kusů.

SN zobrazuje ROM jako jeden řádek, DCK — po kusech s daty. F3 — informace a mapa bank, F5 — na PC nebo do obrazů jako CODE. Jen čtení.

---

## Nosiče a archivy

### Obrazy SD karet

Sektorový výpis karty (`.img`, `.mmc`, `.sd`) s oddílem FAT12, FAT16 nebo FAT32. Používá se s DivMMC (esxDOS) a ZX Spectrum Next.

SN otevře první oddíl FAT jako složku a zapisuje přímo do obrazu: F5, F6, F7, F8, F9, otázka o nahrazení shodných názvů. Před zápisem je třeba obraz zavřít v emulátoru. Obraz SD nebo zip uvnitř obrazu SD se otevře jen pro čtení z kopie. Vytvoření: karta od 512 MB do 32 GB.

### HDF

Obraz pevného disku IDE (RS-IDE; zapisují jej Fuse, ZEsarUX, EightyOne, hdfmonkey). Hlavička 128 bajtů: `RS-IDE` a `#1A`, verze (1.0 nebo 1.1), příznaky, posun dat (obvykle `#80`), začátek odpovědi ATA IDENTIFY (geometrie, model). Dále sektory disku za sebou.
- **FAT** (esxDOS, DivIDE, DivMMC): MBR s oddílem FAT nebo FAT bez MBR. Obraz se otevře jako [obraz SD karty](#obrazy-sd-karet): čtení, zápis, F7, F8, F9. Vytvoření (F2): od 32 MB do 2 GB, MBR a jeden oddíl FAT16 (od 512 MB FAT32).
- **+3e IDEDOS** (tabulka oddílů `PLUSIDEDOS` na začátku disku nebo za MBR): oddíly se zobrazují jako složky, oddíl +3DOS (typ 3) se otevře a zobrazí soubory stejně jako [DSK](#dsk): název, typ, start, délka, uživatel. F3 a F5 (na PC a do jiných obrazů) fungují. Jen čtení: do disku IDEDOS SN nezapisuje. Oddíly jiných typů (swap, FAT16, TR-DOS atd.) jsou v seznamu, ale neotevřou se.
- 8bitové disky (příznak v hlavičce — „poloviční“ sektory, nebo každý bajt přes nulový) se čtou jako IDEDOS; FAT v nich SN nehledá a nic do nich nezapisuje.
- Disk větší než 32 MB se čte na místě, bez načtení do paměti. Jakýkoli jiný obsah SN neotevře a ve zprávě uvede geometrii z hlavičky.

### ZIP

Archiv se otevře jako složka jen pro čtení. Obraz uvnitř archivu se otevře pro všechno, jako obvykle, a změny se uloží zpět do archivu, ostatní soubory se nedotknou. V panelech katalogů (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC) se archivy a obrazy otevírají jen pro čtení. Názvy v archivu bez příznaku UTF-8 se čtou jako CP866. Soubor, který archiv uchovává s chybou (nesprávná velikost nebo CRC), se při kopírování z katalogu uloží tak, jak to dělá 7-Zip, a ve zprávě se pojmenuje.

### TAR

Archiv tar (ustar, GNU, PAX) se otevře jako složka, jako [ZIP](#zip), ale celý jen pro čtení: i obrazy v něm se otevřou jen pro čtení, do tar SN nezapisuje. Komprimovaný tar (`.tar.gz`, `.tgz`) se neotevře. Na zxart.ee se vydání v tar zobrazí jako složka s jeho soubory.

### 7Z

Archiv 7z (LZMA, LZMA2, PPMd, BZip2, Deflate) se otevře jako složka, jako [TAR](#tar), celý jen pro čtení; soubor se rozbalí, když se čte. Archiv s heslem se nečte. Na zxart.ee se vydání v 7z zobrazí jako složka s jeho soubory.

### RAR

Archiv RAR (verze 1.5 až 5) se otevře stejně jako [7Z](#7z), celý jen pro čtení; rozbaluje ho vestavěná knihovna UnRAR. Archiv s heslem se nečte.
