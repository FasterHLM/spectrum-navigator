# Spectrum Navigator — stručná příručka

Spectrum Navigator (`sn`) — dvoupanelový správce souborů ve stylu FAR pro obrazy
Sinclair a kompatibilních počítačů: TRD, SCL, TAP, TZX, DSK, MGT, QL a dalších. Běží
ve Windows a Linuxu, ve vlastním okně.

Copyright © 2026 Faster.
Založeno na ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Instalace

- **Windows.** Před rozbalením z archivu `.zip` odstraňte označení „staženo z internetu“:
  „Vlastnosti“ → „Odblokovat“ (nebo `Unblock-File` v PowerShellu). Rozbalte do libovolné
  složky a spusťte `sn.exe`. Instalace není potřeba.
- **Linux.** Balíček `.deb`: `sudo apt install ./spectrum-navigator_*.deb`, poté
  „Spectrum Navigator“ v nabídce nebo příkaz `sn`. Nebo archiv `.tar.gz`: rozbalit a
  spustit `./sn`.
- **macOS** (Apple Silicon, macOS 11 a novější). Otevřete `.dmg` a přetáhněte „Spectrum Navigator“
  do složky Aplikace. Program je podepsán bez certifikátu Apple, proto stažený obraz macOS
  pustí přes Gatekeeper jen ručně: při prvním spuštění stiskněte „Hotovo“, potom
  Nastavení systému → Soukromí a zabezpečení → „Přesto otevřít“. Pokud tlačítko chybí,
  v Terminálu: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## První kroky

1. Spusťte program: vlevo a vpravo jsou složky počítače.
2. Šipkami vyberte obraz (například `game.trd`) a stiskněte `Enter` — obraz se otevře
   jako složka. `Enter` na `..` (nebo `Ctrl+PgUp`) — návrat zpět.
3. `Tab` přepíná panely. Označte soubory (`Ins` nebo mezerník) a stiskněte `F5` — zkopírují
   se do druhého panelu (na PC jako soubory Hobeta, `Alt+F5` — tak, jak jsou).
4. `F3` — prohlížení souboru (text, hex, výpis BASICu), `F1` — nápověda, `F10` — nabídka.

## Hlavní klávesy

| Klávesa | Akce |
|---|---|
| `F1` | nápověda (obsah, odkazy, `Backspace` — zpět) |
| `F2` | nový obraz (TRD, SCL, TAP, TZX, DSK, MGT, SD karta a další) |
| `F3` / `Alt+F3` | prohlížení / jako text |
| `F4` | parametry souboru |
| `F5` / `Alt+F5` | kopírovat / bez hlavičky Hobeta |
| `F6` | přesunout do druhého panelu |
| `F7` | nová složka (v obrazu — posunout soubory k sobě) |
| `F8` | smazat |
| `F9` | přejmenovat |
| `F10` | nabídka (v ní *Commands* → *About* — o programu) |
| `Ctrl+X` | konec |
| `Alt+F1` / `Alt+F2` | výběr disku pro levý / pravý panel |
| `Alt+F7` | hledání souborů, i uvnitř obrazů disků a pásek (volba `Inside images`) |
| `Ctrl+Q` / `Ctrl+L` | rychlé prohlížení / informace v druhém panelu |
| `Shift+Enter` | spustit soubor (v obrazu — samotný obraz) v emulátoru, viz „Nastavení“ |
| `Ins`, mezerník / `*` / `Ctrl+A` | označit soubor / invertovat označení / označit všechny soubory |
| `Shift+↑` / `Shift+↓` | označovat při pohybu po seznamu |
| `+` / `-` | označit / zrušit označení podle masky |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | řazení: název / přípona / velikost / datum / bez řazení; opakované stisknutí — opačné pořadí (písmeno v rohu panelu: `n` `x` `s` `d` `u`, velké — opačné) |
| `Ctrl+U` | vyměnit panely |
| `Alt+F11` | porovnat panely: označit soubory, které v druhém panelu chybí nebo mají jinou velikost |
| `Alt+F12` | historie složek a obrazů |
| `Alt+C` / `Alt+P` | TRD: vynulovat nepoužité sektory / zhutnit a zkrátit obraz |

V prohlížení (`F3`): `F4` — režim (text, hex, BASIC), `F7` — hledání textu nebo bajtů
(`F3 00 C9`), `Shift+F7` — další shoda, `F8` — kódování.

Pokud se klávesy F nebo Alt k programu nedostanou (vzdálená plocha): `Esc`, poté číslice
(`1`…`0` = `F1`…`F10`) nebo písmeno (= `Alt`+písmeno).

## Výběr disku

`Alt+F1` / `Alt+F2` otevírají nabídku „Drive“, jako ve FARu:

- ve Windows — písmena disků s typem, velikostí a volným místem, v Linuxu — `/`, domovská složka a přípojné body;
- níže — oblíbené složky ze souboru nastavení (v pořadí zápisu) s klávesami `1`…`9`, `0`;
- na konci — katalogy *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* a *sinclairql.net*.

Klávesy:

- `Enter`, kliknutí, písmeno disku nebo číslice — přejít, `Esc` — zavřít;
- výběr webu (zxart.ee, vtrd.in, zxaaa.net) a `Ctrl+R` na něm znovu načtou seznamy jen tohoto webu, ostatní zůstanou v paměti.

Pokud `Alt+F1`/`Alt+F2` zachytává pracovní prostředí (GNOME, KDE, Xfce), stejná nabídka
se otevře přes `F10` → *Left* nebo *Right* → *Change drive*.

## Katalog zxart.ee

První z katalogů na konci nabídky disků (`Alt+F1`/`Alt+F2`) — *zxart.ee*: katalog programů webu
v panelu, pouze pro čtení.

**Struktura**

- Kořen — složky platforem: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL, ZX80, ZX81, TS-Config,
  ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Platforma → horní kategorie, kde jsou její programy (ve sloupci Info — počet programů).
- Kategorie → složky podle písmen: `#`, `0-9`, `A`…`Z` (v malé kategorii — jen neprázdné).
- Písmeno → programy `Název (rok)(autoři)`: `19xx` — rok neznámý, `-` — bez autorů.
- Program → soubory všech vydání, rozbalené z archivů, s názvy z exportu:
  `verze(jazyk)(hardware)(Tape 1 of 2, Side A)[příznak rok vydavatel].přípona`, kde `[a …]` — znovuvydání
  nebo duplikát, `[h …]` — crack/úprava, `[tr RU …]` — překlad.
- Texty a obrázky se stejně jako v exportu nezobrazují.
- Vydání, ve kterém jsou kromě obrazů i zavaděče, data, soubory Hobeta nebo složky, je složka s takovým názvem a
  původními názvy souborů (soubory se navzájem nacházejí podle názvů); zip uvnitř archivu — složka.
- Programy, u kterých web neuvádí hardware, nepatří do žádné platformy — najde je
  `Alt+F7` v kořeni.

**Klávesy**

- `Enter` — otevřít, `..` — výše (z nejvyšší úrovně — zpět do složky PC).
- `Enter` na obrazu, zipu nebo obrazu SD (`.img`, `.mmc`, `.sd`) — otevřít jeho kopii z mezipaměti pouze pro
  čtení (`<<` nebo `..` — zpět; chcete-li měnit, zkopírujte `F5` na PC). Stejně se otevírají obraz SD a
  zip, které leží uvnitř obrazu SD.
- `F3` — prohlížení.
- `F5` — kopírovat soubor, složku, vydání nebo celý program (složkou s jeho názvem) do druhého panelu.
- `Alt+F7` — hledání podle názvu (v platformě — jen mezi jejími programy).
- `Ctrl+L` — rok, autoři, kategorie, popis.
- `Ctrl+R` — zeptat se webu znovu (stejně i výběr katalogu v nabídce disků).
- Řazení — jako ve složkách PC (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); bez řazení — pořadí webu.

**Kopírování sekcí**

- `F5` na složce platformy, kategorie nebo písmene (i na několika označených) zkopíruje všechny její programy do
  složky PC nebo do obrazu SD, jako v exportu: `Platforma/Kategorie/Písmeno/Název (rok)(autoři)/soubory`
  (od zvolené úrovně). Do obrazů Spectra se složky nekopírují.
- Nejprve se programy spočítají a položí se otázka „Copy N programs from zxart.ee (one download per
  release)?“; je-li jich více než 1000 — s upozorněním, že to potrvá dlouho.
- Okno ukazuje „Programs i of N“, přijaté bajty, rychlost a zbývající čas.
- `Esc` zastaví mezi soubory — zkopírované zůstane. Opakované `F5` přeskočí programy, jejichž všechny
  soubory už jsou na místě (na PC — stejné velikosti), a pokračuje.
- Placená („paid“) vydání a vydání bez souboru se nestahují a vyjmenují se na konci.
- Složka nebo program, který web nevydá (HTTP 500), je na konci pojmenován číslem v seznamu a sousedy
  („program 3 of 54 (between "A" and "B")“); zbytek se zkopíruje.

**Stahování a mezipaměť**

- Vydání se stáhne jednou a uchová se v mezipaměti: do 256 MB, v dočasné složce; v Linuxu —
  `~/.cache/spectrum-navigator/zxart`.
- Stahování probíhá jako dlouhá operace, `Esc` — zrušení. Dlouhý seznam se čte po stránkách
  (`Pages 3 of 8` a pruh podle stránek), stahování — po bajtech.
- Seznam zkrácený podle limitu se označí ve stavovém řádku: `Showing N of M`.
- Proxy — z proměnných `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` — výjimky), ve Windows
  bez nich — systémová proxy.

## Katalog vtrd.in

Další řádek nabídky disků — *vtrd.in* (Virtual TR-DOS), také pouze pro čtení.

**Sekce**

- *System* — systémové programy podle kategorií.
- *Demoz* — dema: Russian, Other a podle let → dávky.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — písmeno → časopis → číslo.
- *GS* — programy pro General Sound.

**Klávesy**

- `Enter` na programu — stáhnout jeho zip do mezipaměti a otevřít pouze pro čtení.
- `F3` — prohlížení.
- `F5` — kopírovat soubor nebo složku do složky PC, obrazu SD nebo jiného obrazu.
- `Alt+F7` — hledání podle názvů.
- `Ctrl+L` — autor, verze, popis.
- `Ctrl+R` — zeptat se webu znovu (stejně i výběr katalogu v nabídce disků).

## Katalog zxaaa.net

Další řádek nabídky disků — *zxaaa.net*, pouze pro čtení.

**Sekce**

- *Demos*, *Gifts*, *Cracktros* — složky podle písmen `#`, `0-9`, `A`…`Z`; ve sloupci Info — rok.
- *Groups* — stránky skupin.
- *Intros* — intra podle skupin.
- *Discs* — sbírky disků.

**Jak se čte**

- Skupina, jejíž stránka je rozdělena podle let nebo částí, je složka s podsložkami `1998`, `1999`…
- Seznam se čte při otevření složky a uchovává se do `Ctrl+R` nebo nového výběru katalogu v nabídce disků.
- Odkazy na soubory v databázi jsou podepsané a zastarávají: pak se stránka seznamu načte znovu sama.

**Klávesy**

- `Enter` na souboru — stáhnout ho do mezipaměti a otevřít pro čtení.
- `F3` — prohlížení.
- `F5` — soubor, skupinu, písmeno nebo sekci do složky PC, SD nebo obrazu.
- `Alt+F7` — hledání v již načtených stránkách.
- `Ctrl+L` — název, rok, autor, párty, město, adresa.

## Katalog ZXDB

Další řádek nabídky disků — *ZXDB* (otevřená databáze Spectrum Computing), pouze pro čtení.

**Databáze**

- Seznamy se berou z lokálního indexu. Při prvním otevření se program zeptá „stáhnout databázi (27 MB) z
  github.com“ (výpis MySQL, ~1,5 s na zpracování, index ~1,5 MB v mezipaměti); dále síť není potřeba.
- `Ctrl+R` v kořeni aktualizuje databázi; `F5` před kopírováním aktualizuje databázi sám, pokud je na GitHubu novější.
- `Ctrl+L` v kořeni — datum databáze a počet programů.

**Struktura**

- Kořen — stroje: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, ostatní.
- Stroj → písmena (`#`, `0-9`, `A`…`Z`) → programy „Název (rok)(vydavatel)“ → soubory vydání (pásky,
  disky, snímky, archivy).
- Programy zakázané k šíření a nevydané programy soubory nemají (důvod je ve stavovém řádku).

**Klávesy**

- `Enter` na souboru — stáhnout ho do mezipaměti (složka `zxdb`; servery zxinfo.dk/media, spectrumcomputing.co.uk,
  worldofspectrum.org) a otevřít pro čtení.
- `F3` — prohlížení.
- `F5` — soubor, program, písmeno, stroj nebo celý katalog do složky PC, SD nebo obrazu.
- `Alt+F7` — hledání podle názvů.

## Katalog TOSEC

Další řádek nabídky disků — *TOSEC* (sada TOSEC pro ZX Spectrum, zářijové zrcadlo 2023 na
archive.org), pouze pro čtení.

**Struktura**

- Kořen — složka Sinclair → stroje QL, ZX Spectrum, ZX81 (jako ve stromu TOSEC; QL a ZX81 — otevřené
  sady z roku 2012, pro ZX80 otevřená sada neexistuje).
- Stroj → kategorie (Games, Demos, Music…) → písmena → složky názvů → soubory (názvy podle konvence TOSEC).
- Seznam kategorie se čte při prvním otevření (Games — asi půl minuty) a uchovává se v mezipaměti.

**Klávesy**

- `Enter` na obrazu — stáhnout ho do mezipaměti a otevřít pro čtení.
- `F3` — prohlížení.
- `F5` — soubor, název, písmeno, kategorii nebo celý katalog do složky PC, SD nebo obrazu.
- `Alt+F7` — hledání podle názvů v kategorii.
- `Ctrl+R` v kořeni znovu načte kategorie, uvnitř kategorie — její seznam.

## Katalog sinclairql.net

Poslední řádek nabídky disků — *sinclairql.net*, pouze pro čtení: programy pro Sinclair QL ze sady THE DISTRIBUTION.
- Games — hry, každá v jednom archivu; Programs — programy podle částí sady (CLUBQL, GRAPHICS, PSION, UTILS…).
- Web má vše v jednom archivu o velikosti 3 GB. SN z něj čte jen seznam souborů (2 MB, jednou) a soubory, které otevřete nebo kopírujete.
- `Enter` otevře archiv, `F3` zobrazí soubor, `F5` kopíruje soubory a složky: co už existuje, se přeskočí.
- `Alt+F7` hledá názvy v aktuální složce a pod ní, `Ctrl+R` načte seznam znovu.
- Dokumenty, časopisy a obrazy disků ze sady se nezobrazují.

## Kopírování z katalogů

`F5` z kteréhokoli katalogu funguje stejně:

- Nad pruhem — řádek „Copied N, there N, failed N“: zkopírováno, už existovalo, chyby; pro zxart.ee ještě
  „not offered N“ — vydání bez souboru.
- Soubor, který už leží na místě, se nestahuje, pokud je celý: má velikost ze seznamu webu, a
  pokud velikost není známa — zip, který lze otevřít.
- Stažené se zapisuje do dočasného `.sn-part` a přejmenuje se, proto po zastavení nezůstanou
  poloviční soubory a opakované `F5` pokračuje od místa zastavení.
- TOSEC a ZXDB před kopírováním zkontrolují, co už existuje (řádek „Checking“): „Files“ a zbývající čas
  počítají jen to, co je třeba stáhnout.
- Zbývající čas — podle průměrné velikosti již stažených souborů a rychlosti.
- Odpovědi serveru 5xx a 429 a přerušení spojení se opakují po 2, 4 a 8 s (nebo po Retry-After).
- Server, který neodpovídá, se přeskočí do konce kopírování, pokud má soubor jiný server.
- Co se nepodařilo, vyjmenuje se na konci, zbytek se zkopíruje.

## Formáty (stručně)

- TR-DOS: TRD, SCL, FDI, FDD, soubory Hobeta; UDI a TD0 (pouze pro čtení); pásky TAP, TZX a PZX, CSW a WAV (pouze pro čtení); kazety ZX Microdrive MDR (F2 vytvoří prázdnou);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 vytvoří i pevný disk MBH), +D/DISCiPLE MGT, Opus Discovery OPD (F2 vytvoří), Kempston Disk Interface KDI (F2 vytvoří), disky SAM Coupé;
- Sinclair QL: diskety IMG, kazety MDV, pevné disky QXL.WIN (se složkami; F2 vytvoří prázdný);
- disky IS-DOS (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, snímky Z80/SLT/SNA/SNX/SP/SZX, cartridge IF2 ROM a Timex DCK (pouze pro čtení);
- programy ZX81 (`.p`, `.z81`) a ZX80 (`.o`): řádky (systémové proměnné, BASIC, obrazovka, proměnné) a výpis BASICu přes `F3` (pouze pro čtení);
- obrazy SD karet (FAT12/16/32), pevné disky HDF (FAT — se zápisem a F2; +3e IDEDOS — pouze pro čtení) a archivy ZIP, TAR, 7Z a RAR — jako složky.

Podrobnosti o každém formátu jsou v nápovědě (`F1` → *Image formats*) a v
[formats.cz.md](formats.cz.md).

## Nastavení

Nastavení se ukládá do souboru `sn.toml` (dříve — `config.cfg`, stále se čte):

- vedle programu (`sn.exe`, `sn`), pokud tam soubor je, — přenosná kopie (zip pro Windows,
  `.tar.gz` pro Linux);
- Windows, složka programu není zapisovatelná: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (balíček `.deb`): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Program tam sám ukládá složky a režimy panelů, okno a barvy — při ukončení a přes
`Shift+F9`; vaše vlastní řádky (`[keys]`, `[favorites]`, komentáře) ponechá beze změny. Barvy —
`F10` → *Options* → *Colors*. Příklad vlastních řádků:

```toml
[keys]                      # vlastní klávesy nad standardními
"alt+q" = "Quit"

[favorites]                 # oblíbené složky nabídky disků (Alt+F1/Alt+F2);
                            # cesty níže jsou vzor, nahraďte je vlastními
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter spustí soubor v emulátoru;
                            # cesta je vzor, uveďte svůj emulátor
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — úplná cesta k souboru

[emulator.ext]              # vlastní emulátor pro příponu
nex = 'C:\Emul\CSpect\CSpect.exe'
```

V řetězci v dvojitých uvozovkách se `\` píše jako `\\`; v jednoduchých — tak, jak je. `~` — domovská
složka. Chyby v souboru se zobrazí ve spodním řádku, program použije výchozí hodnoty.
