# Spectrum Navigator

**Italiano** · [Русский](README.ru.md) · [English](README.en.md) · [Español](README.es.md) · [Slovenčina](README.sk.md) · [Čeština](README.cz.md) · [Polski](README.pl.md)

File manager a due pannelli in stile FAR per le immagini dei computer Sinclair e compatibili.
Sviluppo di [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Guida — [read_me.it.md](docs/read_me.it.md) e `F1` nel programma; le altre lingue e la descrizione dei formati — nella sezione «Formati».

## Installazione

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, la guida `read_me`, la panoramica dei formati `formats` e la loro
  descrizione `formats-spec` in 7 lingue (ru, en, es, it, sk, cz, pl). Prima di estrarre: «Proprietà» dell'archivio → «Sblocca»
  (altrimenti SmartScreen bloccherà l'avvio). Non serve installazione.
- **Linux** — `.deb` (comando `sn`, voce nel menu) o `.tar.gz` (`sn`, `sn.toml` e gli stessi documenti).
  Ubuntu 22.04 / Debian 12 e successivi, desktop grafico.
- **macOS** (Apple Silicon) — `.dmg`: trascinare «Spectrum Navigator» in Applicazioni (gli stessi documenti sono nell'immagine). Il programma
  è firmato senza certificato Apple: al primo avvio, Impostazioni di Sistema → Privacy e sicurezza → «Apri comunque». macOS 11 o successivo.
  Il `.dmg` scaricato va fatto passare attraverso Gatekeeper a mano.
  Se il pulsante «Apri comunque» non c'è, nel Terminale: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formati

| Formato | Sistema | Scrittura | Creazione (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — e IS-DOS) | ✅ TR-DOS | — |
| Hobeta | file TR-DOS sul PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | nastri | ✅ | ✅ |
| CSW | nastri (impulsi) | — | — |
| WAV | registrazioni di nastri | — | — |
| MDR | cartucce ZX Microdrive | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (dischetto, disco rigido) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: dischetti, cartucce Microdrive, dischi rigidi QXL.WIN | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | dischi IS-DOS | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | snapshot della memoria | — | — |
| P, Z81, O | programmi ZX81, ZX80 | — | — |
| ROM, DCK | cartucce Interface 2, Timex | — | — |
| IMG, MMC, SD | immagini di schede SD (FAT12/16/32) | ✅ | ✅ |
| HDF | dischi rigidi IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Tutte le immagini si aprono come cartelle (`Enter`) e si copiano all'esterno (`F5`). Il tipo viene determinato dal contenuto,
l'estensione è solo un suggerimento.

Documentazione:

| Lingua | Guida | Formati | Descrizione |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Funzionalità

- **Le immagini come cartelle.** Immagini, archivi zip, tar, 7z e rar, schede SD e HDF si aprono come cartelle; copia, spostamento, eliminazione,
  ridenominazione tra PC, immagini e SD in entrambe le direzioni; `F4` — parametri del file (tipo, inizio, lunghezza),
  `Alt+L` — etichetta del disco. I file TR-DOS sul PC sono Hobeta (`Alt+F5` — senza intestazione, `Alt+R` — conversione avanti e indietro).
- **Nuove immagini** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 e SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, dischetti, cartucce e dischi rigidi QL, schede SD (FAT32) e HDF (FAT).
- **TR-DOS:** `F7` compatta i file senza spazi, `Alt+C` azzera i settori inutilizzati, `Alt+P` comprime e ritaglia l'immagine.
- **Visualizzatore** (`F3`): testo, hex, listato BASIC (ZX Spectrum, SAM Coupé, ZX81, ZX80), catalogo e mappa dell'immagine; ricerca di testo e
  di byte; codifiche CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Ricerca di file** (`Alt+F7`), anche all'interno di immagini di dischi e nastri; `Alt+S` — ricerca rapida nel pannello.
- **Cataloghi di programmi nel pannello** (menu delle unità, sola lettura):
  - [zxart.ee](https://zxart.ee) — piattaforme → categorie → lettere → programmi → release;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — demo, regali, crack intro, gruppi, intro, raccolte di dischi;
  - [sinclairql.net](https://sinclairql.net/repository.html) — programmi per Sinclair QL di THE DISTRIBUTION: 223 giochi e oltre 1200 archivi di programmi;
  - [ZXDB](https://github.com/zxdb/ZXDB) (il database aperto di [Spectrum Computing](https://spectrumcomputing.co.uk)) — indice locale creato dal dump di GitHub (27 MB, una sola volta);
  - TOSEC da archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (settembre 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) e [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` apre un file dalla cache, `F5` copia un file, un programma, una lettera o un'intera sezione in una cartella del PC, sulla SD o in
  un'immagine; ciò che è già scaricato viene saltato, una copia interrotta riprende premendo di nuovo `F5`; `Ctrl+R` o
  la scelta del catalogo nel menu delle unità rilegge gli elenchi di quel sito.
- **Emulatore:** `Shift+Enter` avvia un file (per un file in un'immagine — l'immagine stessa) con il comando di `sn.toml`.
- **Interfaccia come in FAR:** menu, barra dei tasti, menu delle unità con cartelle preferite, guida `F1`, visualizzazione
  rapida e pannello informazioni, modalità dei pannelli, confronto dei pannelli, cronologia delle cartelle, combinazioni di colori,
  tasti personalizzati; mouse; selezione con maschera, ordinamento; le operazioni lunghe vengono eseguite in background e si possono annullare. Se i tasti F
  non arrivano (desktop remoto): `Esc`, poi una cifra o una lettera.

## Tasti

| Tasto | Azione |
|---|---|
| `Enter` / `Ctrl+PgUp` | entra / esci |
| `F1` | guida |
| `F2` | nuova immagine |
| `F3` / `Alt+F3` | visualizza / come testo |
| `F4` | parametri del file |
| `F5` / `Alt+F5` | copia / senza intestazione Hobeta |
| `F6` / `F9` | sposta / rinomina |
| `F7` / `F8` | nuova cartella (in un'immagine — compatta i file senza spazi) / elimina |
| `F10` | menu |
| `Alt+F1` / `Alt+F2` | menu delle unità del pannello sinistro / destro |
| `Alt+F7` / `Alt+S` | ricerca di file / ricerca rapida nel pannello |
| `Alt+L` | etichetta del disco |
| `Alt+C` / `Alt+P` | TRD: azzera i settori inutilizzati / comprimi e ritaglia l'immagine |
| `Alt+R` | file sul PC: Hobeta ↔ file senza intestazione |
| `Shift+Enter` | avvia un file (per un file in un'immagine — l'immagine stessa) nell'emulatore indicato nella sezione `[emulator]` di `sn.toml` |
| `Ins`, spazio, `Ctrl+T` / `*` / `Ctrl+A` | contrassegna un file / inverti i contrassegni / contrassegna tutti i file |
| `+` / `-` | contrassegna / rimuovi il contrassegno con una maschera |
| `Shift+↑` / `Shift+↓` | contrassegna spostandosi nell'elenco |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | ordinamento: nome / estensione / dimensione / data / nessun ordinamento; premendo di nuovo si inverte l'ordine (nella cornice del pannello una lettera: n x s d u, maiuscola — ordine inverso) |
| `Ctrl+1` … `Ctrl+4` | modalità del pannello: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | visualizzazione rapida / informazioni |
| `Ctrl+R` | rileggi il pannello (in un catalogo di sito — interroga di nuovo il sito) |
| `Ctrl+U` | scambia i pannelli |
| `Alt+F11` | confronta i pannelli: contrassegna i file assenti nell'altro pannello o con dimensione diversa |
| `Alt+F12` | cronologia di cartelle e immagini |
| `Shift+F9` | salva le impostazioni |
| `Ctrl+X` | esci |

Nel visualizzatore (`F3`): `F4` — modalità (testo, hex, BASIC, catalogo dell'immagine), `F7` / `Shift+F7` — ricerca di testo o di byte hex
(`F3 00 C9`) / occorrenza successiva, `F8` — codifica.

## Impostazioni

Il file `sn.toml`:

- accanto al programma, se è presente;
- altrimenti in Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- in Linux — `~/.config/spectrum-navigator/sn.toml`;
- in macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Il programma lo salva all'uscita e con `Shift+F9`.

Che cosa si può configurare:

- **colori** — `F10` → Options → Colors;
- **emulatore** per `Shift+Enter` — sezione `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — percorso completo del file); `[emulator.ext]` — un comando specifico per un'estensione (`trd = "..."`);
- **tasti personalizzati** — sezione `[keys]`;
- **cartelle preferite** del menu delle unità — sezione `[favorites]`.

Per i dettagli — la guida.

## Compilazione

Servono Rust 1.88+ e un compilatore C++ (per la libreria UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ di MinGW-w64: in `..\mingw64` o nel PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (servono gli Xcode Command Line Tools).

## Autori

FasterHLM, Claude (Anthropic). Basato su ZX Spectrum Navigator di RomanRom2.

## Licenza

MIT, vedere [LICENSE](LICENSE). I sorgenti di UnRAR in `vendor/` hanno la propria licenza UnRAR.
