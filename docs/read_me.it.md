# Spectrum Navigator — guida rapida

Spectrum Navigator (`sn`) è un file manager a due pannelli in stile FAR per le immagini
di Sinclair e computer compatibili: TRD, SCL, TAP, TZX, DSK, MGT, QL e altri. Funziona
su Windows e Linux, in una finestra propria.

Copyright © 2026 Faster.
Basato su ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Installazione

- **Windows.** Prima di decomprimere, rimuovete dallo `.zip` il contrassegno «scaricato da Internet»:
  «Proprietà» → «Sblocca» (oppure `Unblock-File` in PowerShell). Decomprimetelo in una qualsiasi
  cartella e avviate `sn.exe`. Non serve alcuna installazione.
- **Linux.** Pacchetto `.deb`: `sudo apt install ./spectrum-navigator_*.deb`, poi
  «Spectrum Navigator» nel menu o il comando `sn`. Oppure l'archivio `.tar.gz`: decomprimetelo e
  avviate `./sn`.
- **macOS** (Apple Silicon, macOS 11 o successivo). Aprite il `.dmg` e trascinate «Spectrum Navigator»
  in Applicazioni. Il programma è firmato senza certificato Apple, quindi macOS lascia passare
  l'immagine scaricata attraverso Gatekeeper solo a mano: al primo avvio premete «Fine», poi
  Impostazioni di Sistema → Privacy e sicurezza → «Apri comunque». Se il pulsante non c'è,
  nel Terminale: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Primi passi

1. Avviate il programma: a sinistra e a destra compaiono le cartelle del computer.
2. Con le frecce scegliete un'immagine (ad esempio `game.trd`) e premete `Enter`: l'immagine si apre
   come una cartella. `Enter` su `..` (o `Ctrl+PgUp`) per tornare indietro.
3. `Tab` cambia pannello. Contrassegnate i file (`Ins` o spazio) e premete `F5`: vengono
   copiati nell'altro pannello (sul PC come file Hobeta, `Alt+F5` — così come sono).
4. `F3` mostra un file (testo, hex, listato BASIC), `F1` è la guida, `F10` è il menu.

## Tasti principali

| Tasto | Azione |
|---|---|
| `F1` | guida (indice, collegamenti, `Backspace` — indietro) |
| `F2` | nuova immagine (TRD, SCL, TAP, TZX, DSK, MGT, scheda SD, ecc.) |
| `F3` / `Alt+F3` | visualizza / come testo |
| `F4` | parametri del file |
| `F5` / `Alt+F5` | copia / senza intestazione Hobeta |
| `F6` | sposta nell'altro pannello |
| `F7` | nuova cartella (in un'immagine — compatta i file senza spazi vuoti) |
| `F8` | elimina |
| `F9` | rinomina |
| `F10` | menu (al suo interno *Commands* → *About* — informazioni sul programma) |
| `Ctrl+X` | esci |
| `Alt+F1` / `Alt+F2` | scelta dell'unità per il pannello sinistro / destro |
| `Alt+F7` | cerca file, anche dentro le immagini di dischi e nastri (casella `Inside images`) |
| `Ctrl+Q` / `Ctrl+L` | anteprima rapida / informazioni nell'altro pannello |
| `Shift+Enter` | esegui un file (in un'immagine — l'immagine stessa) in un emulatore, vedi «Impostazioni» |
| `Ins`, spazio / `*` / `Ctrl+A` | contrassegna un file / inverti il contrassegno / contrassegna tutti i file |
| `Shift+↑` / `Shift+↓` | contrassegna spostandosi lungo l'elenco |
| `+` / `-` | contrassegna / rimuovi il contrassegno con una maschera |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | ordinamento: nome / estensione / dimensione / data / nessuno; una nuova pressione inverte l'ordine (una lettera nell'angolo del pannello: `n` `x` `s` `d` `u`, maiuscola — inverso) |
| `Ctrl+U` | scambia i pannelli |
| `Alt+F11` | confronta i pannelli: contrassegna i file assenti nell'altro pannello o con dimensione diversa |
| `Alt+F12` | cronologia di cartelle e immagini |
| `Alt+C` / `Alt+P` | TRD: azzera i settori inutilizzati / compatta e ritaglia l'immagine |

Nel visualizzatore (`F3`): `F4` — modalità (testo, hex, BASIC), `F7` — ricerca di testo o byte
(`F3 00 C9`), `Shift+F7` — occorrenza successiva, `F8` — codifica.

Se i tasti F o Alt non arrivano (desktop remoto): `Esc`, poi una cifra
(`1`…`0` = `F1`…`F10`) o una lettera (= `Alt`+lettera).

## Scelta dell'unità

`Alt+F1` / `Alt+F2` aprono il menu «Drive», come in FAR:

- su Windows — lettere delle unità con tipo, dimensione e spazio libero, su Linux — `/`, la cartella home
  e i punti di mount;
- sotto — le cartelle preferite dal file delle impostazioni (nell'ordine in cui sono scritte), con i tasti
  `1`…`9`, `0`;
- in fondo — i cataloghi *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* e *sinclairql.net*.

Tasti:

- `Enter`, un clic, la lettera dell'unità o una cifra — andare lì, `Esc` — chiudere;
- la scelta di un sito (zxart.ee, vtrd.in, zxaaa.net) e `Ctrl+R` su di esso rileggono solo gli elenchi di
  quel sito; gli altri restano in memoria.

Se `Alt+F1`/`Alt+F2` viene intercettato dal desktop (GNOME, KDE, Xfce), lo stesso menu
si apre con `F10` → *Left* o *Right* → *Change drive*.

## Catalogo zxart.ee

Il primo dei cataloghi in fondo al menu delle unità (`Alt+F1`/`Alt+F2`) è *zxart.ee*: il catalogo dei
programmi del sito nel pannello, in sola lettura.

**Struttura**

- La radice contiene le cartelle delle piattaforme: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL,
  ZX80, ZX81, TS-Config, ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Piattaforma → categorie di primo livello che contengono suoi programmi (nella colonna Info — il numero
  di programmi).
- Categoria → cartelle per lettera: `#`, `0-9`, `A`…`Z` (in una categoria piccola — solo quelle non
  vuote).
- Lettera → programmi `Titolo (anno)(autori)`: `19xx` — anno sconosciuto, `-` — nessun autore.
- Programma → file di tutte le versioni, estratti dagli archivi, con i nomi dell'esportazione:
  `versione(lingua)(hardware)(Tape 1 of 2, Side A)[flag anno editore].estensione`, dove `[a …]` è una
  ripubblicazione o un duplicato, `[h …]` è un hack/adattamento, `[tr RU …]` è una traduzione.
- Testi e immagini, come nell'esportazione, non vengono mostrati.
- Una versione che, oltre alle immagini, contiene loader, dati, file Hobeta o cartelle è una cartella con
  quel nome e con i nomi originali dei file (i file si trovano a vicenda per nome); uno zip dentro un
  archivio è una cartella.
- I programmi per i quali il sito non indica l'hardware non rientrano in nessuna piattaforma: li trova
  `Alt+F7` nella radice.

**Tasti**

- `Enter` — aprire, `..` — salire (dal livello più alto — tornare alla cartella del PC).
- `Enter` su un'immagine, uno zip o un'immagine SD (`.img`, `.mmc`, `.sd`) — aprire la sua copia dalla
  cache, in sola lettura (`<<` o `..` per tornare indietro; per modificare, copiatela sul PC con `F5`).
  Allo stesso modo si aprono un'immagine SD e uno zip che si trovano dentro un'immagine SD.
- `F3` — visualizzare.
- `F5` — copiare un file, una cartella, una versione o un intero programma (come cartella con il suo nome)
  nell'altro pannello.
- `Alt+F7` — cercare per titolo (in una piattaforma — solo tra i suoi programmi).
- `Ctrl+L` — anno, autori, categoria, descrizione.
- `Ctrl+R` — interrogare di nuovo il sito (come la scelta del catalogo nel menu delle unità).
- L'ordinamento è come nelle cartelle del PC (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); nessun ordinamento —
  l'ordine del sito.

**Copia di sezioni intere**

- `F5` su una cartella di piattaforma, categoria o lettera (e su più cartelle contrassegnate) copia tutti i
  suoi programmi in una cartella del PC o in un'immagine SD come nell'esportazione:
  `Piattaforma/Categoria/Lettera/Titolo (anno)(autori)/file` (a partire dal livello selezionato).
  Nelle immagini dello Spectrum le cartelle non vengono copiate.
- Prima i programmi vengono contati e viene posta la domanda «Copy N programs from zxart.ee (one download
  per release)?»; oltre 1000 — con l'avviso che ci vorrà molto tempo.
- La finestra mostra «Programs i of N», i byte ricevuti, la velocità e il tempo restante.
- `Esc` interrompe tra un file e l'altro — ciò che è stato copiato resta. Un nuovo `F5` salta i programmi i
  cui file sono già tutti al loro posto (sul PC — della stessa dimensione) e prosegue.
- Le versioni a pagamento («paid») e quelle senza file non vengono scaricate e sono elencate alla fine.
- Una cartella o un programma che il sito non fornisce (HTTP 500) è indicato alla fine dal suo numero
  nell'elenco e dai vicini («program 3 of 54 (between "A" and "B")»); il resto viene copiato.

**Download e cache**

- Una versione viene scaricata una volta sola e conservata in una cache: fino a 256 MB, nella cartella
  temporanea; su Linux — `~/.cache/spectrum-navigator/zxart`.
- Il caricamento avviene come operazione lunga, `Esc` annulla. Un elenco lungo viene letto a pagine
  (`Pages 3 of 8` e una barra per pagine), il download — per byte.
- Un elenco troncato dal limite è segnalato nella riga di stato: `Showing N of M`.
- Il proxy viene preso dalle variabili `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` — eccezioni),
  su Windows in loro assenza — il proxy di sistema.

## Catalogo vtrd.in

La riga successiva del menu delle unità è *vtrd.in* (Virtual TR-DOS), anch'essa in sola lettura.

**Sezioni**

- *System* — programmi di sistema per categorie.
- *Demoz* — demo: Russian, Other e per anno → party.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — lettera → rivista → numero.
- *GS* — programmi per General Sound.

**Tasti**

- `Enter` su un programma — scaricare il suo zip nella cache e aprirlo in sola lettura.
- `F3` — visualizzare.
- `F5` — copiare un file o una cartella in una cartella del PC, in un'immagine SD o in un'altra immagine.
- `Alt+F7` — cercare per titolo.
- `Ctrl+L` — autore, versione, descrizione.
- `Ctrl+R` — interrogare di nuovo il sito (come la scelta del catalogo nel menu delle unità).

## Catalogo zxaaa.net

La riga successiva del menu delle unità è *zxaaa.net*, in sola lettura.

**Sezioni**

- *Demos*, *Gifts*, *Cracktros* — cartelle per lettera `#`, `0-9`, `A`…`Z`; la colonna Info mostra l'anno.
- *Groups* — le pagine dei gruppi.
- *Intros* — intro per gruppo.
- *Discs* — raccolte di dischi.

**Come viene letto**

- Un gruppo la cui pagina è divisa per anni o parti è una cartella con sottocartelle `1998`, `1999`…
- Un elenco viene letto quando si apre la sua cartella e resta fino a
  `Ctrl+R` o a una nuova scelta del catalogo nel menu delle unità.
- I link del database sono firmati e scadono: allora la pagina dell'elenco viene riletta da sola.

**Tasti**

- `Enter` su un file — scaricarlo nella cache e aprirlo in sola lettura.
- `F3` — visualizzare.
- `F5` — un file, un gruppo, una lettera o una sezione in una cartella del PC, SD o immagine.
- `Alt+F7` — cercare nelle pagine già lette.
- `Ctrl+L` — titolo, anno, autore, party, città, indirizzo.

## Catalogo ZXDB

La riga successiva del menu delle unità è *ZXDB* (il database aperto di Spectrum Computing), in sola
lettura.

**Database**

- Le liste vengono da un indice locale. La prima apertura chiede «scaricare il database (27 MB) da
  github.com» (un dump MySQL, ~1,5 s di lettura, un indice di ~1,5 MB nella cache); poi la rete non serve.
- `Ctrl+R` nella radice aggiorna il database; `F5` lo aggiorna da sé prima di copiare se GitHub ne ha uno
  più recente.
- `Ctrl+L` nella radice — la data del database e il numero di programmi.

**Struttura**

- La radice contiene macchine: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, altre.
- Macchina → lettere (`#`, `0-9`, `A`…`Z`) → programmi «Titolo (anno)(editore)» → i file delle loro
  release (nastri, dischi, snapshot, archivi).
- I programmi con distribuzione negata e quelli mai usciti non hanno file (la riga di stato dice perché).

**Tasti**

- `Enter` su un file — scaricarlo nella cache (cartella `zxdb`; zxinfo.dk/media, spectrumcomputing.co.uk,
  worldofspectrum.org) e aprirlo in sola lettura.
- `F3` — visualizzare.
- `F5` — un file, programma, lettera, macchina o l'intero catalogo in una cartella del PC, SD o immagine.
- `Alt+F7` — cercare i titoli.

## Catalogo TOSEC

La riga successiva del menu delle unità è *TOSEC* (l'insieme TOSEC di software per ZX Spectrum, mirror di
settembre 2023 su archive.org), in sola lettura.

**Struttura**

- La radice contiene la cartella Sinclair → le macchine QL, ZX Spectrum, ZX81 (come nell’albero TOSEC; QL
  e ZX81 sono gli insiemi aperti del 2012, ZX80 non ha un insieme aperto).
- Macchina → categorie (Games, Demos, Music…) → lettere → cartelle dei titoli → file (nominati secondo la
  convenzione TOSEC).
- L'elenco di una categoria viene letto alla prima apertura (Games richiede circa mezzo minuto) e
  conservato nella cache.

**Tasti**

- `Enter` su un'immagine — scaricarla nella cache e aprirla in sola lettura.
- `F3` — visualizzare.
- `F5` — un file, titolo, lettera, categoria o l'intero catalogo in una cartella del PC, SD o immagine.
- `Alt+F7` — cercare i titoli nella categoria.
- `Ctrl+R` nella radice rilegge le categorie, dentro una categoria il suo elenco.

## Catalogo sinclairql.net

L'ultima riga del menu delle unità è *sinclairql.net*, in sola lettura: i programmi per Sinclair QL della raccolta THE DISTRIBUTION.
- Games contiene i giochi, un archivio ciascuno; Programs i programmi nelle sezioni della raccolta (CLUBQL, GRAPHICS, PSION, UTILS…).
- Il sito tiene tutto in un solo archivio di 3 GB. SN legge solo il suo elenco dei file (2 MB, una volta) e i file che si aprono o si copiano.
- `Enter` apre un archivio, `F3` mostra un file, `F5` copia file e cartelle: ciò che c'è già viene saltato.
- `Alt+F7` cerca i nomi nella cartella corrente e sotto, `Ctrl+R` rilegge l'elenco.
- I documenti, le riviste e le immagini disco della raccolta non vengono mostrati.

## Copiare dai cataloghi

`F5` funziona allo stesso modo da ogni catalogo:

- Sopra la barra, una riga «Copied N, there N, failed N» conta ciò che è stato copiato, ciò che c'era già
  e gli errori; per zxart.ee anche «not offered N»: versioni senza file.
- Un file già al suo posto non viene scaricato se è intero: della dimensione indicata dall'elenco del sito
  o, senza dimensione, uno zip che si apre.
- Lo scaricato viene scritto in un `.sn-part` temporaneo e rinominato, così un'interruzione non lascia file
  a metà e un nuovo `F5` riprende da dove si era fermato.
- TOSEC e ZXDB cercano prima ciò che c'è già (la riga «Checking»): «Files» e il tempo restante contano
  solo ciò che va scaricato.
- Il tempo restante segue la dimensione media dei file scaricati e la velocità.
- Le risposte 5xx e 429 e le connessioni interrotte vengono ripetute dopo 2, 4 e 8 s (o dopo Retry-After).
- Un server che non risponde viene escluso fino alla fine della copia se il file ne ha un altro.
- Ciò che non riesce viene elencato alla fine; il resto viene copiato.

## Formati (in breve)

- TR-DOS: TRD, SCL, FDI, FDD, file Hobeta; UDI e TD0 (sola lettura); nastri TAP, TZX e PZX, CSW e WAV (sola lettura); cartucce ZX Microdrive MDR (F2 ne crea una vuota);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 crea anche un disco rigido MBH), +D/DISCiPLE MGT, Opus Discovery OPD (F2 crea), Kempston Disk Interface KDI (F2 crea), dischi SAM Coupé;
- Sinclair QL: dischetti IMG, cartucce MDV, dischi rigidi QXL.WIN (con cartelle; F2 ne crea uno vuoto);
- dischi IS-DOS (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, snapshot Z80/SLT/SNA/SNX/SP/SZX, cartucce IF2 ROM e Timex DCK (sola lettura);
- programmi ZX81 (`.p`, `.z81`) e ZX80 (`.o`): righe (variabili di sistema, BASIC, schermo, variabili) e listato BASIC con `F3` (sola lettura);
- immagini di schede SD (FAT12/16/32), dischi rigidi HDF (FAT — con scrittura e F2; +3e IDEDOS — sola lettura) e archivi ZIP, TAR, 7Z e RAR — come cartelle.

I dettagli su ciascun formato sono nella guida (`F1` → *Image formats*) e in
[formats.it.md](formats.it.md).

## Impostazioni

Le impostazioni sono memorizzate nel file `sn.toml` (in precedenza `config.cfg`, che viene ancora letto):

- accanto al programma (`sn.exe`, `sn`), se il file è lì — copia portatile (zip per Windows,
  `.tar.gz` per Linux);
- Windows, cartella del programma non scrivibile: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (pacchetto `.deb`): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Il programma vi salva da solo le cartelle e le modalità dei pannelli, la finestra e i colori — all'uscita e con
`Shift+F9`; le vostre righe (`[keys]`, `[favorites]`, commenti) non vengono toccate. Colori —
`F10` → *Options* → *Colors*. Esempio di righe personali:

```toml
[keys]                      # tasti personali oltre a quelli standard
"alt+q" = "Quit"

[favorites]                 # cartelle preferite del menu delle unità (Alt+F1/Alt+F2);
                            # i percorsi seguenti sono un esempio, sostituiteli con i vostri
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter esegue un file nell'emulatore;
                            # il percorso è un esempio, indicate il vostro emulatore
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — percorso completo del file

[emulator.ext]              # emulatore personale per un'estensione
nex = 'C:\Emul\CSpect\CSpect.exe'
```

In una stringa tra virgolette doppie `\` si scrive `\\`; tra virgolette singole — così com'è. `~` è la cartella
home. Gli errori nel file vengono mostrati nella riga in basso e il programma usa i valori predefiniti.
