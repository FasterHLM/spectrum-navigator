# Formati di file ZX Spectrum e Sinclair

## Indice

- [Convenzioni](#convenzioni)
- [TR-DOS](#tr-dos)
  - [TRD](#trd)
  - [SCL](#scl)
  - [Hobeta](#hobeta)
  - [FDI](#fdi)
  - [FDD](#fdd)
  - [UDI](#udi)
  - [TD0](#td0)
- [Nastri](#nastri)
  - [TAP](#tap)
  - [TZX](#tzx)
  - [PZX](#pzx)
  - [CSW](#csw)
  - [WAV](#wav)
- [Dischi di altri sistemi](#dischi-di-altri-sistemi)
  - [DSK](#dsk)
  - [D80, D40](#d80-d40)
  - [MBD, MBH](#mbd-mbh)
  - [MGT](#mgt)
  - [SAM Coupé](#sam-coupé)
  - [OPD](#opd)
  - [KDI](#kdi)
  - [IS-DOS](#is-dos)
- [Microdrive e Sinclair QL](#microdrive-e-sinclair-ql)
  - [MDR](#mdr)
  - [QL IMG](#ql-img)
  - [MDV](#mdv)
  - [QXL.WIN](#qxlwin)
- [Programmi](#programmi)
  - [NEX](#nex)
  - [SPG](#spg)
  - [ZX81 .p/.z81](#zx81-pz81)
  - [ZX80 .o](#zx80-o)
- [Cartucce](#cartucce)
  - [IF2 ROM](#if2-rom)
  - [Timex DCK](#timex-dck)
- [Snapshot di memoria](#snapshot-di-memoria)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Supporti](#supporti)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Indice di checksum e codifiche](#indice-di-checksum-e-codifiche)

---

# Convenzioni

| Notazione | Significato |
|---|---|
| Ordine dei byte | little-endian (prima il byte meno significativo), salvo diversa indicazione nella sezione |
| big-endian | solo dove indicato nella sezione (campi del QL e alcuni altri formati) |
| `+0x0E` | offset dall'inizio della struttura, in esadecimale |
| Dimensione | decimale, in byte |
| `#FF`, `0xFF` | numeri esadecimali |

# TR-DOS

Disco Beta Disk / TR-DOS e relativi contenitori. Le strutture comuni (indirizzamento, directory, tipi di file, settore di sistema) sono descritte una sola volta, nella sezione [TRD](#trd); gli altri formati di questa famiglia vi rimandano.

## TRD

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Macchine e DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM e altri cloni ZX Spectrum con controller Beta Disk |
| Emulatori | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 e altri |

Immagine grezza di un disco Beta Disk: settori in sequenza. TR-DOS (Technology Research DOS) è il file system principale dei cloni dello Spectrum con Beta Disk. La stessa directory e lo stesso settore di sistema sono usati nei contenitori [FDI](#fdi), [FDD](#fdd), [UDI](#udi), [TD0](#td0); i contenitori si distinguono solo per il modo di trovare un settore dal suo numero. La directory è presente anche in [SCL](#scl).

**Riconoscimento di TRD**

| Indizio | Valore |
|---|---|
| Lunghezza | almeno `0x900` byte |
| Settore di sistema | nel settore 8 della traccia 0 (`+0x800`) c'è un settore di sistema valido |
| Estensione | non usata |

**Disposizione**

| Parametro | Valore |
|---|---|
| Offset del settore | `traccia_lineare × 4096 + settore × 256` |
| Alternanza dei lati | traccia 0 lato 0, traccia 0 lato 1, traccia 1 lato 0 e così via |
| Disco completo | 80 cilindri × 2 lati = 160 tracce lineari = 655 360 byte |
| Immagine troncata | la coda dell'immagine può mancare; i settori mancanti sono considerati nulli |
| Numero di tracce | il maggiore tra «lunghezza del file divisa per 4096, arrotondata per eccesso» e il valore dato dal tipo di disco (`0x16` → 160, `0x17` e `0x18` → 80, `0x19` → 40) |

**Geometria**

| Cosa | Valore |
|---|---|
| Settore | 256 byte, 16 per traccia |
| Tracce | 160 lineari (80 cilindri, 2 lati) oppure 80 (40 cilindri) |
| Dimensione dell'immagine completa | 655 360 (80×2) o 327 680 (40×2) byte |
| Interleave | nessuno, i settori seguono la numerazione 0…15 |

**Disco formattato vuoto**

| Cosa | Valore |
|---|---|
| Contenuto | zeri, poi il settore di sistema |
| Cilindri | 40 o 80 |
| Primo settore libero | 0 |
| Prima traccia libera | 1 |
| Tipo di disco | `0x16` per 80 cilindri, `0x17` per 40 |
| Numero di file | 0 |
| Settori liberi | `(cilindri × 2 − 1) × 16` (2544 o 1264) |
| Flag TR-DOS | `0x10` |
| Etichetta (11 byte) | riempita con spazi |

### Indirizzamento TR-DOS

| Parametro | Valore |
|---|---|
| Traccia lineare | `cilindro × 2 + lato` |
| Settore | 256 byte, 16 per traccia |
| Numero di settore nel controller | R = 1…16 |
| Numero di settore nelle tabelle | 0…15 (R − 1); il numero tra parentesi è R |

### Directory TR-DOS

La directory occupa 8 settori (traccia 0, settori 0–7), con 16 voci da 16 byte ciascuno. Al massimo 128 voci.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | nome | Nome del file, riempito con spazi. Primo byte 0 — fine della directory, 1 — file eliminato. |
| +0x08 | 1 | tipo | Lettera del tipo (vedi la tabella sotto). |
| +0x09 | 2 | start | Indirizzo di avvio; per il BASIC — lunghezza totale dei dati (programma e variabili). |
| +0x0B | 2 | length | Lunghezza in byte; per il BASIC — lunghezza del solo programma, senza variabili. |
| +0x0D | 1 | sectors | Lunghezza del file in settori. |
| +0x0E | 1 | settore | Numero del primo settore (0–15). |
| +0x0F | 1 | traccia | Numero della prima traccia lineare. |

Il file occupa `sectors` settori consecutivi, contati per posizioni lineari `traccia × 16 + settore`, cioè attraversando il confine tra le tracce.

### Tipi di file TR-DOS

| Tipo | Significato | Campi |
|---|---|---|
| `B` | BASIC | `start` — lunghezza totale (programma + variabili), `length` — programma. Dopo i dati c'è la coda di autoavvio `80 AA lo hi` (numero di riga). |
| `C` | codice | `start` — indirizzo, `length` — lunghezza. |
| `D` | dati (array) | `start` — parametro dell'array, `length` — lunghezza. Il flag di array sta nel byte `+0x09`, cioè nel byte basso di `start`: bit 6 = 1 — array numerico, 0 — array di caratteri; il byte `+0x0A` non è usato. |
| `#` | flusso (file PRINT) | come i dati. |
| qualsiasi altro | — | il campo del tipo può contenere qualsiasi byte; le altre lettere sono trattate come codice. |

Nelle prime implementazioni i campi del BASIC erano scritti al contrario (`start` — programma, `length` — il tutto, la coda dopo `length`). Un file così si riconosce dai seguenti indizi: `length > start`, la coda `80 AA` si trova a `length` e a `start` non c'è.

### Settore di sistema TR-DOS

Traccia 0, settore 8 («settore 9»); `+0x800` in TRD.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 225 | — | Non usato (`+0x00…+0xE0`). |
| +0xE1 | 1 | primo settore libero | Numero del settore (0–15) sulla traccia indicata dal campo seguente. |
| +0xE2 | 1 | prima traccia libera | Traccia lineare. |
| +0xE3 | 1 | tipo di disco | Vedi la tabella «Tipi di disco» sotto. |
| +0xE4 | 1 | numero di file | Voci in directory (comprese quelle eliminate). |
| +0xE5 | 2 | settori liberi | |
| +0xE7 | 1 | flag TR-DOS | Sempre `0x10`. |
| +0xE8 | 12 | — | Non usato (`+0xE8…+0xF3`). |
| +0xF4 | 1 | file eliminati | |
| +0xF5 | 11 | etichetta | TR-DOS mostra i primi 8 byte; gli ultimi tre sono ASCII stampabile (`0x20–0x7E`). |

**Tipi di disco (`+0xE3`)**

| Valore | Significato |
|---|---|
| `0x16` | 80 tracce, due lati |
| `0x17` | 40 tracce, due lati |
| `0x18` | 80 tracce, un lato |
| `0x19` | 40 tracce, un lato |

**Riconoscimento di un disco TR-DOS**

| Campo | Condizione |
|---|---|
| `+0xE3` | nell'intervallo `0x16–0x19` |
| `+0xE4` | non superiore a 142 |
| `+0xE7` | `0x10` |

Un disco corretto contiene al massimo 128 file. Nei dischi di avvio non standard il settore 9 può essere azzerato con `+0xE7 = 0x10`; la directory allora termina alla prima voce con primo byte 0 o con un codice di controllo nel nome (escluso il primo byte 1).

### Scrittura in TR-DOS

- Un nuovo file va nel primo settore libero (`+0xE1/+0xE2`), la voce viene aggiunta in fondo alla directory, il contatore dei settori liberi diminuisce.
- L'eliminazione scrive `1` nel primo byte del nome e incrementa il contatore degli eliminati.
- La compattazione sposta i file senza vuoti e rimuove le voci eliminate.
- Etichetta, nome, tipo e parametri sono memorizzati nelle voci di directory e nel settore di sistema.
- Un'immagine compattata può essere troncata prima del primo settore libero (ma non sotto `0x900`).

### Nomi e codifica CP866

- I nomi in TR-DOS, su PC e in FAT (nomi brevi), in [IS-DOS](#is-dos) sono memorizzati in CP866.
- I nomi dello Spectrum sono ASCII e il set ZX (`£` su `0x60`, `©` su `0x7F`).

| Codici | Significato |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Caratteri semigrafici |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` e spazio non separabile |
| `0x00–0x1F`, `0x7F` | Codici di controllo |

## SCL

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Macchine e DOS | File TR-DOS (Beta Disk) in un unico archivio senza spazio vuoto |
| Emulatori | UnrealSpeccy, Xpeccy, Fuse e altri |

Archivio di file TR-DOS senza spazio vuoto: intestazione, voci di directory, dati dei file in settori interi, checksum. Per i tipi di file e i campi della voce vedi [TRD](#trd).

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | firma | `SINCLAIR`. |
| +0x08 | 1 | numero di file | 0–255. |
| +0x09 | 14 × N | voci | Voci dei file, vedi sotto. |
| dopo le voci | somma di `sectors × 256` | dati | Dati dei file in sequenza, ciascuno occupa un numero intero di settori. |
| in fondo | 4 | checksum | Vedi sotto. |

**Voce di file (14 byte)** — voce di directory TRD senza gli ultimi due byte (settore e traccia)

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | nome | Nome TR-DOS, riempito con spazi. |
| +0x08 | 1 | tipo | Lettera del tipo. |
| +0x09 | 2 | start | Come nella directory TR-DOS. |
| +0x0B | 2 | length | Come nella directory TR-DOS. |
| +0x0D | 1 | sectors | Lunghezza del file in settori. |

Lunghezza minima del file — `9 + 4` byte.

**Checksum.** Somma di tutti i byte precedenti del file (dall'inizio alla fine dei dati), numero a 32 bit little-endian. In alcune immagini la somma è scritta inferiore di 65 536 (errore di vecchi programmi Pascal che confrontavano numeri a 32 bit con segno).

**Limiti**

- Fino a 255 file (in TRD, FDI e altre immagini TR-DOS — fino a 128).
- Un nuovo file viene aggiunto in fondo; all'eliminazione il file viene rimosso fisicamente.

## Hobeta

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Macchine e DOS | File TR-DOS singoli su PC |
| Estensioni | `.$b`, `.$c`, `.$d`, `.$#` (lettera del tipo TR-DOS) |

Un singolo file TR-DOS con intestazione di 17 byte. Estensione: `.$` e la lettera del tipo; a un file senza intestazione si aggiunge `!` al nome. Per tipi e campi vedi [TRD](#trd).

Indizio del formato: lunghezza di almeno 17 byte e checksum dell'intestazione corretta.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | nome | Nome TR-DOS. |
| +0x08 | 1 | tipo | Lettera del tipo. |
| +0x09 | 2 | start | Come nella directory TR-DOS. |
| +0x0B | 2 | length | Come nella directory TR-DOS. |
| +0x0D | 1 | — | Sempre 0: byte basso della parola «byte occupati» (`sectors × 256`) in `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Lunghezza in settori (byte alto della stessa parola). |
| +0x0F | 2 | checksum | Vedi sotto. |
| +0x11 | … | dati | Corpo del file, riempito con zeri fino a `sectors × 256`. |

**Checksum**: sui primi 15 byte dell'intestazione (`h[0]…h[14]`) si somma `257 × h[i] + i`, risultato modulo 65 536. Scrittura equivalente: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Varianti di lettura**

| Programma | Particolarità |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | In lettura non verifica la somma; prende i settori da `+0x0D` se non è 0, altrimenti da `+0x0E`; riempie con zeri la coda mancante del corpo |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Legge `+0x0D…+0x0E` come parola e richiede che sia uguale a `length` arrotondata per eccesso a 256 |

---

## FDI

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Macchine e DOS | Dischi TR-DOS (Beta Disk) e anche IS-DOS |
| Programmi | UKV Spectrum Debugger, Spectaculator |
| Particolarità | Conserva numeri e dimensioni di settore non standard |

Immagine di UKV Spectrum Debugger / Spectaculator: intestazione, elenchi dei settori per traccia, dati. Per directory, settore di sistema e tipi di file TR-DOS vedi [TRD](#trd).

**Intestazione**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 3 | firma | `FDI`. |
| +0x03 | 1 | protezione da scrittura | Diverso da 0 — immagine protetta da scrittura. |
| +0x04 | 2 | cilindri | `cilindri × lati ≤ 256`. |
| +0x06 | 2 | lati | 2. |
| +0x08 | 2 | offset del testo | |
| +0x0A | 2 | offset dei dati | Base di tutti gli offset dei dati dei settori. |
| +0x0C | 2 | lunghezza dell'intestazione aggiuntiva | Dopo di essa iniziano le intestazioni delle tracce. |
| +0x0E | `+0x0C` | intestazione aggiuntiva | |

Subito dopo vengono le intestazioni delle tracce (nell'ordine `cilindro × 2 + lato`).

**Intestazione di traccia (7 byte) ed elenco dei settori**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 4 | offset della traccia | Rispetto a «offset dei dati». |
| +4 | 2 | riservato | |
| +6 | 1 | numero di settori `n` | |
| +7 | 7 × n | settori | Vedi sotto. |

Voce del settore (7 byte):

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | C | Numero del cilindro. |
| +1 | 1 | H | Numero del lato. |
| +2 | 1 | R | Numero del settore. |
| +3 | 1 | N | Codice di dimensione: dimensione `128 << N`. |
| +4 | 1 | flag | Flag di CRC e di dati eliminati. |
| +5 | 2 | offset dei dati | Rispetto all'inizio dei dati della traccia. |

Offset dei dati del settore nel file = `offset dei dati + offset della traccia + offset del settore`.

**Particolarità**

- I settori TR-DOS hanno N = 1 (256 byte); il settore si cerca con `R == numero + 1`.
- Disco IS-DOS in FDI: 5 settori da 1024 byte per traccia (numerazione 1–4 e 9, un settore in più come 105 viene per ultimo). Il primo settore della traccia 0 da 1024 byte inizia con `18 5E`.

## FDD

| Dove si usa | |
|---|---|
| Computer | Scorpion ZS-256 e altri cloni con Beta Disk |
| Emulatori | Emulatore Scorpion (MOA) |
| Macchine e DOS | Dischi TR-DOS |

Immagine dell'emulatore Scorpion (MOA). Per directory, settore di sistema e tipi di file TR-DOS vedi [TRD](#trd).

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | firma | `SPM DISK`. |
| +0x08 | 22 | — | Prosecuzione della stringa: `SPM DISK (c) 1996 MOA v0.1` e spazi fino a 30 byte. |
| +0x1E | 1 | cilindri | Numero di tracce = `cilindri × 2`. |
| +0x1F | 1 | lati | 2. |
| +0x20 | 4 | — | Zeri. |
| +0x24 | 4 × numero di tracce | tabella delle tracce | Offset delle intestazioni delle tracce nel file, 4 byte ciascuno (prima il byte basso), nell'ordine «cilindro, poi lato». Di solito sono scritte 170 voci (85 cilindri × 2), quelle in eccesso sono zeri, quindi la prima traccia inizia a `0x2CC`. |

**Intestazione di traccia**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | numero di settori | 16. |
| +2 | 30 × 8 | voci dei settori | 30 voci, le prime 16 sono compilate, le altre sono zeri. |
| +242 | 16 × 256 | dati | L'intera traccia — 4338 byte. I dati del settore si trovano all'offset indicato nella sua voce. |

**Voce del settore (8 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C` — cilindro, `H` — 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | offset dei dati | Offset dei dati di questo settore nel file. |

Il settore è determinato dalla posizione nella tabella: la voce `s` — settore `s` (R = `s + 1`). Dimensione del settore 256 byte. Il settore 9 della traccia 0 è il settore di sistema TR-DOS.

## UDI

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emulatori | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Particolarità | Tracce MFM grezze: va bene anche per i dischi protetti |

Ultra Disk Image dell'emulatore Unreal Speccy: tracce MFM grezze. Per directory, settore di sistema e tipi di file TR-DOS vedi [TRD](#trd).

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 4 | firma | `UDI!`; `udi!` — variante compressa. |
| +0x04 | 4 | dimensione | Dimensione del file senza il CRC32 finale. |
| +0x08 | 1 | versione | |
| +0x09 | 1 | max cilindro | Cilindri = valore + 1. |
| +0x0A | 1 | max lato | Lati = valore + 1 (non più di 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | intestazione aggiuntiva | Lunghezza; le tracce iniziano a `+0x10 + intestazione aggiuntiva`. |

Lunghezza minima del file — 16 byte. Le tracce sono nell'ordine «cilindro, poi lati». Per ciascuna:

| Dimensione | Campo | Descrizione |
|---|---|---|
| 1 | tipo | 0 — MFM. |
| 2 | lunghezza `len` | Byte del flusso della traccia. |
| `len` | flusso | Byte MFM grezzi. |
| `⌈len/8⌉` | mappa | Mappa dei byte di sincronizzazione. |

I settori si trovano nel flusso tramite i marcatori.

| Elemento | Valore |
|---|---|
| Intestazione del settore | `A1 FE C H R N crc crc` |
| Marcatore dei dati | `A1 FB` (oppure `F8`–`FA`) entro 80 byte dopo l'intestazione |
| Dati | `128 << N` byte |

**CRC32** in fondo al file. Si incontrano tre varianti:

| Variante | Descrizione |
|---|---|
| CRC errato di Unreal Speccy | Il registro viene invertito attorno a ogni byte e scorre in modo aritmetico |
| CRC-32 standard | Polinomio `0xEDB88320`, valore iniziale `0xFFFFFFFF` |
| Standard, inizio 0 | Come sopra, valore iniziale 0 |

## TD0

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 128 e cloni con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programmi | Teledisk (Sydex), PC |
| Particolarità | Immagini di dischi di sistemi diversi, anche compresse (LZHUF) |
| Fonti | MAME (`td0_dsk.cpp`), fluxfox, a2kit dagli appunti di Dunfield |

Immagine del programma Teledisk (Sydex), compresa la variante compressa.

**Intestazione (12 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 2 | firma | `TD` — senza compressione, `td` — il resto è compresso con LZHUF. |
| +0x02 | 1 | numero di volume | |
| +0x03 | 1 | campo di controllo | |
| +0x04 | 1 | versione | 10…21. |
| +0x05 | 1 | velocità | Bit 0–6 (non più di 2); il bit 7 è un flag a parte. |
| +0x06 | 1 | tipo di unità | |
| +0x07 | 1 | passo | Bit 7 — c'è un commento. |
| +0x08 | 1 | flag DOS | |
| +0x09 | 1 | lati | Non più di 2. |
| +0x0A | 2 | CRC dell'intestazione | CRC-16 sui byte `+0x00…+0x09`. |

**Compressione (`td`)**

| Parametro | Valore |
|---|---|
| Cosa è compresso | Tutto ciò che segue i 12 byte dell'intestazione |
| Algoritmo | LZHUF (Okumura e Yoshizaki): codifica di Huffman adattiva sopra LZSS |
| Finestra | 4096 byte, prerempita di spazi |
| Ordine dei bit | Letti a partire dal più significativo |

**Contenuto dopo l'intestazione**

| N. | Elemento | Contenuto |
|---|---|---|
| 1 | Commento (se in `+0x07` il bit 7 è impostato) | Blocco di commento |
| 2 | Tracce fino all'intestazione con numero di settori `0xFF` | Intestazione di traccia, poi per ogni settore un'intestazione di settore e un blocco di dati |

**Blocco di commento**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | CRC-16 | Calcolato su lunghezza, data e testo. |
| +2 | 2 | `len` | Lunghezza del testo. |
| +4 | 1 | anno |  |
| +5 | 1 | mese |  |
| +6 | 1 | giorno |  |
| +7 | 1 | ora |  |
| +8 | 1 | minuto |  |
| +9 | 1 | secondo |  |
| +10 | `len` | testo |  |

**Intestazione di traccia (4 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | numero di settori | `0xFF` — fine delle tracce. |
| +1 | 1 | cilindro |  |
| +2 | 1 | lato | Bit 0. |
| +3 | 1 | CRC | Byte basso del CRC-16 dei primi tre byte. |

**Intestazione di settore (6 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | flag | Vedi sotto. |
| +5 | 1 | CRC | Byte basso del CRC-16 dei dati del settore. |

**Blocco di dati del settore**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | lunghezza | Lunghezza del blocco, incluso il byte del metodo. |
| +2 | 1 | metodo | Vedi sotto. |
| +3 | lunghezza − 1 | dati |  |

**Metodi di memorizzazione dei dati del settore (primo byte del blocco)**

| Metodo | Cosa è memorizzato |
|---|---|
| 0 | Dati così come sono. |
| 1 | Ripetizione: contatore (2 byte) e un campione di due byte. |
| 2 | Sequenza di coppie: `k, n`; con `k = 0` — `n` byte così come sono, altrimenti un campione di `2 × k` byte viene ripetuto `n` volte. Una ripetizione che eccede la dimensione del settore viene troncata. |

Dimensione del settore `128 << N` (N non più di 6).

**Flag del settore**

| Flag | Significato |
|---|---|
| `0x02` | Errore di CRC |
| `0x04` | Dati eliminati |
| `0x10` | Settore non allocato dal DOS |
| `0x20` | Nessun campo dati |

Un settore con `flags & 0x30 ≠ 0` non contiene dati.

**CRC-16 Teledisk**: polinomio `0xA097`, valore iniziale 0, bit più significativo per primo.

Il disco «More Mandy» (settore di avvio `18 05`, settori da 512 byte) ha un formato proprio, non IS-DOS. Per IS-DOS serve un settore di avvio `18 5E` tra i settori da 1024 byte della traccia 0.

---

# Nastri

## TAP

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K/48K/128K/+2/+3, modelli Timex e cloni |
| Emulatori | Quasi tutti gli emulatori ZX Spectrum |

Il formato di nastro più semplice: una catena di blocchi nella forma in cui li scrive la ROM dello Spectrum. Non c'è firma, estensione `.tap`; il file viene scomposto interamente in blocchi.

**Blocco**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | lunghezza `w` | Numero di byte seguenti (flag + dati + byte di controllo), `w ≥ 2`. |
| +2 | 1 | flag | `0x00` — intestazione, `0xFF` — dati; sono possibili altri valori. |
| +3 | `w − 2` | dati | |
| +2+w−1 | 1 | byte di controllo | XOR del flag e di tutti i byte dei dati. |

Un blocco è un'intestazione se il flag è 0 e i dati sono esattamente 17 byte.

**Intestazione della ROM (17 byte di dati)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | tipo | 0 — Program, 1 — Number array, 2 — Character array, 3 — Bytes. |
| +1 | 10 | nome | Riempito con spazi. |
| +11 | 2 | lunghezza dei dati | Del blocco successivo. |
| +13 | 2 | parametro 1 | Program: numero di riga di autoavvio (oltre 9999 — nessun autoavvio); Bytes: indirizzo di partenza; array: nome della variabile nel byte alto. |
| +15 | 2 | parametro 2 | Program: lunghezza del programma senza variabili; Bytes: nei programmi su nastro di solito 32768. |

## TZX

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K/48K/128K/+2/+3, modelli Timex e cloni |
| Emulatori | Spectaculator, Fuse e altri |
| Particolarità | Registrazione esatta della cassetta, compresi i caricatori non standard |
| Fonti | Specifica TZX 1.20 (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

Registrazione esatta della cassetta: blocchi con diversi metodi di codifica degli impulsi.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 8 | firma | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Versione (1). |
| +0x09 | 1 | minor | Versione (20 per TZX 1.20). |
| +0x0A | … | blocchi | Byte ID e corpo; la lunghezza del corpo è determinata dall'ID. |

Lunghezza minima del file — 10 byte. Un blocco con ID sconosciuto ha lunghezza `4 + u32` (come i blocchi di estensione).

**Blocchi (ID, etichetta, lunghezza del corpo dopo l'ID)**

| ID | Etichetta | Lunghezza del corpo |
|---|---|---|
| `#10` | Standard | `4 + u16 all'offset 2` (pausa 2, lunghezza 2, dati) |
| `#11` | Turbo | `0x12 + u24 a 0x0F` |
| `#12` | Pure tone | 4 |
| `#13` | Pulses | `1 + 2·n` (n — byte 0) |
| `#14` | Pure data | `0x0A + u24 a 7` |
| `#15` | Direct rec | `8 + u24 a 5` |
| `#16` | C64 ROM | `4 + u32` |
| `#17` | C64 turbo | `4 + u32` |
| `#18` | CSW | `4 + u32` |
| `#19` | Generalized | `4 + u32` |
| `#20` | Pause | 2 |
| `#21` | Group start | `1 + n` (n — byte 0) |
| `#22` | Group end | 0 |
| `#23` | Jump | 2 (i16 relativo al blocco) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n — u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (il campo lunghezza = 0; in alcuni nastri contiene 4) |
| `#2B` | Signal | 5 (il campo lunghezza = 1, livello) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + byte 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 a 0x10` |
| `#40` | Snapshot | `4 + u24 a 1` |
| `#5A` | Glue | 9 |
| altro | Unknown | `4 + u32` |

I blocchi `#21`–`#28` controllano l'ordine di riproduzione. I riferimenti relativi `i16` nei blocchi Jump, Call seq e Select sono contati in blocchi.

Xpeccy+ (`tzxBodySize`) usa le stesse lunghezze e la stessa regola di estensione per un ID sconosciuto. Fuse (libspectrum) non conosce i blocchi `#16`–`#19`, `#26`, `#27`, `#34` e `#40`.

**Blocco standard `#10`**

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 2 | pausa dopo il blocco, ms |
| +2 | 2 | lunghezza dei dati `L` |
| +4 | `L` | blocco come in TAP: flag, dati, XOR |

Intestazione e dati all'interno di `#10` sono fatti come in [TAP](#tap). La registrazione abituale di un file è di due blocchi `#10` (intestazione e dati) con pausa di 1000 ms.

## PZX

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K/48K/128K/+2/+3, modelli Timex e cloni |
| Emulatori | Fuse e altri |
| Autore del formato | Patrik Rak, versione 1.0 |
| Particolarità | I blocchi descrivono in sostanza gli impulsi |

Nastro Perfect ZX Tape: i blocchi descrivono in sostanza gli impulsi. Il file inizia con un blocco `PZXT`, major della versione 1.

**Blocco**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 4 | tag | Quattro lettere. |
| +4 | 4 | dimensione `S` | Numero di byte seguenti. |
| +8 | `S` | corpo | |

**Tag**

| Tag | Etichetta | Corpo |
|---|---|---|
| `PZXT` | Header | major (1), minor (1), poi stringhe in ASCII, ciascuna terminata da zero: titolo, poi coppie «chiave, valore». |
| `PULS` | Pulses | Sequenza di impulsi: una parola; se il bit 15 è impostato è un contatore di ripetizioni (bit 0–14), poi la durata. |
| `DATA` | Data | `u32`: bit 31 — livello iniziale, bit 0–30 — numero di bit; `u16` coda (tail, in cicli di clock); `u8` p0 e `u8` p1 — numero di impulsi nelle sequenze dello zero e dell'uno; p0 × `u16` durate per lo zero; p1 × `u16` per l'uno; dati di `⌈bit / 8⌉` byte. |
| `PAUS` | Pause | `u32`: bit 31 — livello, bit 0–30 — durata in cicli di clock (3,5 MHz). |
| `BRWS` | Browse | Testo del punto di ricerca. |
| `STOP` | Stop | Arresto del nastro. |

**Registrazione standard di un blocco TAP**

| Blocco | Contenuto |
|---|---|
| `PULS` | pilota: contatore `0x8000 \| n`, 2168, 667, 735; `n` = 8063 per l'intestazione (flag < 128) e 3223 per i dati |
| `DATA` | numero di bit = `lunghezza × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, zeri `855, 855`, uni `1710, 1710`, dati del blocco TAP |
| `PAUS` | 3 500 000 cicli di clock (1 secondo) |

## CSW

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum e altri computer con nastro |
| Autore del formato | Ramsoft, versioni 1.01 e 2.0 |
| Particolarità | Solo lunghezze degli impulsi, senza divisione in blocchi |

L'onda quadra di un nastro: lunghezze degli impulsi in campioni. Firma `Compressed Square Wave` + `0x1A`; la versione è nei byte `+0x17` (major) e `+0x18` (minor).

**Versione 1**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x19 | 2 | frequenza | Campioni al secondo. |
| +0x1B | 1 | compressione | 1 — RLE. |
| +0x1C | 1 | flag | Bit 0 — livello iniziale. |
| +0x1D | 3 | riservato | Zeri. |
| +0x20 | … | dati | RLE |

**Versione 2**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x19 | 4 | frequenza | Campioni al secondo. |
| +0x1D | 4 | impulsi | Numero di impulsi. |
| +0x21 | 1 | compressione | 1 — RLE, 2 — Z-RLE (RLE compresso con zlib). |
| +0x22 | 1 | flag | Bit 0 — livello iniziale. |
| +0x23 | 1 | estensione `H` | Lunghezza dell'estensione dell'intestazione. |
| +0x24 | 16 | programma | Nome del programma, ASCII. |
| +0x34 | `H` | estensione | Viene saltata. |
| +0x34 + `H` | … | dati | RLE / Z-RLE |

**RLE.** Un byte è la lunghezza di un impulso in campioni. Byte 0: la lunghezza non sta in un byte ed è nei quattro byte successivi (`u32`).

**Ricerca dei blocchi della ROM.** Lunghezza in T = campioni × 3 500 000 / frequenza. Gli impulsi si prendono a coppie e si confrontano con il tono pilota dello stesso blocco: pilota 2168 (almeno 256 impulsi, velocità 80–125 %), sincronismo 667 + 735, bit 0: 855 + 855, bit 1: 1710 + 1710.

**Blocchi turbo.** Se dopo il tono pilota e il sincronismo della ROM i bit hanno un'altra lunghezza, le coppie di impulsi si dividono in due gruppi. Il blocco è accettato solo se lo XOR di tutti i byte è 0, e viene scritto come `#11` con le lunghezze misurate.

## WAV

Registrazione sonora: `RIFF`, lunghezza, `WAVE`, poi blocchi di 4 lettere, lunghezza `u32` e dati (una lunghezza dispari è completata con un byte).

`fmt `: `+0` tipo (1 PCM, 3 float, `$FFFE`: il tipo è nei primi due byte del GUID a `+24`), `+2` canali, `+4` frequenza (`u32`), `+14` bit per campione. `data`: i campioni; quelli a 8 bit senza segno (centro 128), gli altri con segno. Una lunghezza 0 o oltre il file significa dati fino alla fine del file.

**Impulsi.** Il centro e l'ampiezza del segnale si prendono entro ±1,5 ms. Un cambio di livello conta quando il segnale supera il centro di una parte dell'ampiezza; il suo momento è l'attraversamento del centro, con la precisione di una parte di campione. Poi i blocchi si cercano come in [CSW](#csw).

---

# Dischi di altri sistemi

## DSK

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum +3 e +2A; Amstrad CPC; Amstrad PCW (formato 3) |
| Emulatori e utility | CPCEMU, emulatori CPC e +3; SAMdisk e HxCFloppyEmu creano Extended DSK |

Immagine di disco Amstrad CPC / ZX Spectrum +3 nel formato CPCEMU (`MV - CPCEMU`) o Extended (`EXTENDED CPC DSK`). È un contenitore: all'interno c'è il file system +3DOS (variante di CP/M 2.2) o un'altra disposizione (SAM Coupé, KDI).

Firma: inizio `MV - CPC` (primi 8 byte) oppure `EXTENDED CPC DSK` (primi 16).

### Contenitore

**Blocco Disk-Info (256 byte, `+0x00`)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 34 | firma | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` oppure `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | creatore | Nome del programma. |
| +0x30 | 1 | cilindri | |
| +0x31 | 1 | lati | |
| +0x32 | 2 | dimensione della traccia | Solo CPCEMU: dimensione complessiva della traccia con il blocco Track-Info (uguale per tutte). |
| +0x34 | cilindri × lati | dimensioni delle tracce | Solo Extended: byte alto della dimensione (dimensione = valore × 256, 0 — traccia non formattata). Non più di 204 voci. |

Le tracce sono nell'ordine «cilindro, lato».

**Blocco Track-Info (256 byte prima dei dati della traccia)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 12 | firma | `Track-Info\r\n`. |
| +0x10 | 1 | traccia | Numero del cilindro. |
| +0x11 | 1 | lato | |
| +0x12 | 2 | — | In Extended — velocità e modo di registrazione. |
| +0x14 | 1 | codice di dimensione | N per la formattazione. |
| +0x15 | 1 | numero di settori | Non più di 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | byte di riempimento | |
| +0x18 | 8 × n | elenco dei settori | Vedi sotto. |

**Voce del settore (8 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | lunghezza dei dati | Lunghezza effettiva dei dati (solo in Extended) |

| Parametro | Valore |
|---|---|
| Dimensione del settore | CPCEMU — `128 << N` (N ≤ 8); Extended — campo lunghezza |
| Ordine dei dati | I dati dei settori seguono in sequenza dopo Track-Info nell'ordine dell'elenco |

**Disco +3 vuoto (40 × 1)**

| Parametro | Valore |
|---|---|
| Tracce × lati | 40 × 1 |
| Settori | 9, R = 1…9 da 512 byte (N = 2) |
| GAP#3 | `0x2A` |
| Riempimento | `0xE5` |
| Dimensione della traccia | `0x1300` (256 + 9 × 512) |
| Dimensione del file | 194 816 byte |
| Record di formato nel settore di avvio | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, un lato, 40 tracce, 9 settori, N = 2, 1 traccia riservata, blocco da 1 KB, 2 blocchi di directory, GAP `2A`/`52`) |
| Libero | 173 KB |

Il byte 15 del record di formato è il «checksum fiddle byte»: se la somma di tutti i 512 byte del settore è uguale a 3 modulo 256, il disco +3 è considerato avviabile (DOS BOOT legge il settore in `FE00h` ed entra in `FE10h`; manuale del +3, cap. 8, parte 27; seasip.info «Amstrad CP/M disc formats»).

### File system +3DOS

**Il record del formato del disco** (specifica, 10 byte) si trova nel settore con il numero più basso (min R) della traccia 0, lato 0. Se il suo primo byte è `0xE5`, vale il record standard del +3.

| Offset | Campo | Valori ammessi |
|---|---|---|
| +0 | tipo di formato | 0 (+3, Amstrad) o 3 (PCW, due lati). |
| +1 | lati (bit 0–1) | 0 — un lato; 1 — due, alternati; 2 — due, in sequenza (PCW: lato 0 verso l'esterno, lato 1 al ritorno). Il bit 7 — doppia densità delle tracce (double track). |
| +2 | tracce per lato | 1…83 |
| +3 | settori per traccia | 1…18 |
| +4 | codice di dimensione del settore | 2 (512 byte) |
| +5 | tracce riservate | |
| +6 | scorrimento del blocco (BSH) | 1…4: blocco di `128 << valore` byte |
| +7 | blocchi per la directory | non 0 e minore di tutti i blocchi |
| +8, +9 | GAP di lettura/scrittura e di formattazione | |

Il formato del disco è determinato dal più piccolo R sulla traccia 0 del lato 0.

| R minimo | Formato |
|---|---|
| `0xC1` | CPC Data (nessuna traccia riservata) |
| `0x41` | CPC System (2 tracce riservate) |
| altrimenti | Secondo il record di formato |

Formato CPC: fino a 40 tracce, 9 settori da 512 byte, blocco da 1024 byte, directory di 2 blocchi. Il primo byte del record `EB`/`E9` (salto PC/MSX) oppure `SDOS` all'offset 204 (MDOS) significa che il disco non è +3.

Grandezze derivate:

| Grandezza | Calcolo |
|---|---|
| Blocchi | `(tracce × numero di lati − riservate) × settori × 512 / dimensione del blocco`. |
| Puntatori ai blocchi | Se i blocchi sono più di 255 — 8 puntatori da 2 byte nella voce, altrimenti 16 da 1 byte. |
| Voci di directory | `blocchi della directory × dimensione del blocco / 32`. |
| EXM | `(puntatori × dimensione del blocco / 16384) − 1`; la copertura di una voce non è inferiore a 16 KB. |

**Voce di directory (32 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | utente | 0…15 — file; `0xE5` — eliminato; il resto — non è un file. |
| +1 | 8 | nome | 7 bit; il bit 7 — attributi. |
| +9 | 3 | estensione | 7 bit; il bit 7 — attributi (R/O, SYS, archivio). |
| +12 | 1 | EX | I 5 bit bassi — numero dell'extent logico. |
| +13 | 1 | S1 | Non usato. |
| +14 | 1 | S2 | I 6 bit bassi — parte alta del numero dell'extent: extent = `S2 × 32 + EX`. |
| +15 | 1 | RC | Numero di record da 128 byte nell'ultimo extent (non più di 0x80). |
| +16 | 16 | blocchi | Numeri dei blocchi (byte o parole); quelli nulli si saltano. |

Il file è formato dalle voci di un solo utente, nome ed estensione, ordinate per extent. Una voce fisica copre `EXM + 1` extent logici. Dimensione del file: `(extent dell'ultima voce × 128 + RC) × 128`, ma non più dei blocchi presenti.

**Intestazione PLUS3DOS (128 byte) all'inizio del file**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 8 | firma | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | rilascio | 1. |
| +10 | 1 | versione | 0. |
| +11 | 4 | dimensione del file | Intestazione inclusa. Non meno di 128. |
| +15 | 1 | tipo | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | lunghezza | Dei dati. |
| +18 | 2 | parametro 1 | Riga di autoavvio (Program) / indirizzo di partenza (Code) / nome dell'array. |
| +20 | 2 | parametro 2 | Program: lunghezza senza variabili; Code: nei programmi su nastro 32768. |
| +22 | 105 | — | Non usato, zeri. |
| +127 | 1 | checksum | Somma dei byte `+0…+126` modulo 256. |

**Intestazione AMSDOS (Amstrad CPC), 128 byte.** Un file senza intestazione PLUS3DOS può avere un'intestazione AMSDOS.

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 1 | utente (0…15) |
| +1 | 8 | nome |
| +9 | 3 | estensione (byte 1–11 — ASCII stampabile, il bit 7 è ignorato) |
| +18 | 1 | tipo: bit 1–3 — 0 BASIC, 1 binario, 2 schermo, 3 ASCII; bit 0 — protezione |
| +21 | 2 | indirizzo di caricamento |
| +24 | 2 | lunghezza logica |
| +26 | 2 | punto di ingresso |
| +64 | 3 | lunghezza del file (24 bit) |
| +67 | 2 | checksum: somma dei byte `+0…+66` (16 bit); un'intestazione nulla non viene considerata |

**Scrittura del file.** Dati: intestazione PLUS3DOS (se c'è) + dati, riempiti fino al record di 128 byte con il byte `0x1A`; il resto del blocco è riempito con `0xE5`. EX e S2 contengono l'extent logico più alto raggiunto dalla voce; RC — il numero di record in esso. L'eliminazione scrive `0xE5` nel byte dell'utente di tutte le voci del file.

**Protezione dalla copia.** Una marcatura irregolare delle tracce, puntatori fuori dal disco, un blocco in due file, un extent due volte — sono indizi di protezione; tali dischi non hanno una normale directory.

## D80, D40

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con Didaktik 40/80, Didaktik Gama e Didaktik M |
| Macchine e DOS | Didaktik 80 e Didaktik 40 con il sistema MDOS (Cechia, Slovacchia) |
| Fonte | Libro «Rutiny ROM D40» (George K., Proxima, 1993) |

Dischi Didaktik 80 e Didaktik 40 con il sistema MDOS.

| Parametro | Valore |
|---|---|
| Firma | `SDOS` all'offset 204 del settore di avvio |
| Numero di settori | da 15 a 1705 |
| Dimensione dell'immagine | `settori × 512` (368 640 per 40 × 2 × 9, 737 280 per 80 × 2 × 9) |
| Estensioni | `d80`, `d40`; l'immagine può essere troncata a un numero intero di settori da 14 a 1705 |

**Disposizione.** Settore da 512 byte. Il settore logico `n` si trova nel file all'offset `n × 512`; i lati si alternano per cilindri.

| Settori logici | Destinazione |
|---|---|
| 0 | Settore di avvio. |
| 1–5 | FAT (5 settori). |
| 6–13 | Directory: 128 voci da 32 byte. |
| 14… | Dati dei file. |

**Settore di avvio**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x80 | 8 | voce dell'unità A | Vedi «Voce dell'unità» sotto. |
| +0x8C | 8 | voce dell'unità B | lo stesso per l'altra unità. |
| +0xB0 | 8 | voce del formato | Come l'unità A: marcatore. |
| +0xB1 (177) | 1 | flag del formato | Bit 4 — due lati; bit 3 — formattato su Didaktik 40; bit 2 per i dischi a 80 tracce. |
| +0xB2 (178) | 1 | tracce per lato | |
| +0xB3 (179) | 1 | settori per traccia | |
| +0xB4 (180) | 1 | | 0. Copia del formato in `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | etichetta | Nome del disco. |
| +0xCA (202) | 2 | identificatore casuale | Distingue i dischi con lo stesso nome. |
| +0xCC (204) | 4 | `SDOS` | Firma. |

**Voce dell'unità (8 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | marcatore | `0x81` — l'unità che ha formattato il disco. |
| +1 | 1 | flag |  |
| +2 | 1 | tracce |  |
| +3 | 1 | settori | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | flag |  |
| +6 | 1 | tracce |  |
| +7 | 1 | settori |  |

Settori in totale: `tracce × lati × settori`; non più di 1705 (5 × 341 voci della FAT) e più di 14.

**FAT (12 bit, una voce per settore logico).** In ogni settore della FAT ci sono 341 voci. Una coppia di voci adiacenti A, B occupa 3 byte: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. L'ultima (la 341-esima) voce del settore occupa gli ultimi due byte, il nibble basso del byte 511 non è usato (nei dischi reali `0xD`). La voce `n` si trova nel settore `1 + n / 341`.

| Valore | Significato |
|---|---|
| `0x000` | Settore libero. |
| `0x002`…`0xBFF` | Settore successivo della catena. |
| `0xC00` | L'unico settore di un file vuoto (di lunghezza zero). |
| `0xDDD` | Riservato: avvio, FAT, directory e settori oltre la fine del disco. |
| `0xDFF` | Settore segnato come difettoso durante la formattazione. |
| `0xE00`–`0xFFF` | Ultimo settore del file: `0xE00 + (lunghezza % 512)`. |

**Voce di directory (32 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 1 | tipo | `P` programma, `B` byte, `N` array numerico, `C` array di caratteri, `S` snapshot, `Q` sequenza; `0xE5` — eliminato. È ammesso qualsiasi ASCII stampabile (`0x21–0x7E`). |
| +0x01 | 10 | nome | Riempito con zeri. |
| +0x0B | 2 | lunghezza (16 bit bassi) | |
| +0x0D | 2 | parametro 1 | Avvio; per `P` — riga di autoavvio. |
| +0x0F | 2 | parametro 2 | Per `P` — lunghezza senza variabili. |
| +0x11 | 2 | primo settore | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | attributi | Bit HSPARWED (bit 7 — H … bit 0 — D). Nei file nuovi `0x0F` (R, W, E, D). |
| +0x15 | 1 | lunghezza (byte alto) | 24 bit in tutto. |
| +0x16 | 10 | — | Non usato (`0xE5`). |

Una voce tutta di `0xE5` o tutta di zeri — non è usata.

**Scrittura del file.** Un nuovo file occupa i settori liberi più bassi (`FRBLOCK` in MDOS). L'ultimo settore riceve il valore `0xE00 + (lunghezza % 512)`, un file vuoto — un settore con il valore `0xC00`. I dati dell'ultimo settore sono riempiti con zeri. L'eliminazione scrive `0xE5` nel tipo.

**Disco vuoto**

| Parametro | Valore |
|---|---|
| Tipi | D40 (40 tracce, 360 KB) o D80 (80 tracce, 720 KB) |
| Lati, settori per traccia | Due lati, 9 settori |
| Settore di avvio | Voce dell'unità A con marcatore `0x81`, dell'unità B con un altro tipo; etichetta; due byte casuali; `SDOS` |
| Settori 0–5 | Nulli |
| FAT | Nibble basso dell'ultimo byte di ogni settore `0xD`; voci `0xDDD` per i settori 0–13 e per tutti quelli oltre la fine del disco |
| Ultimo byte del settore FAT | `0x0D` se l'ultima voce del settore è libera, e `0xDD` se è `0xDDD`: così risulta nell'ultimo settore FAT per D80 e negli ultimi tre per D40 |
| Directory e dati | Riempiti con `0xE5` |

MDOS non ha una checksum della FAT.

## MBD, MBH

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con MB-02 e MB-02+ |
| Macchine e DOS | Controller MB-02 (e MB-03), sistema BS-DOS |

Sistema BS-DOS del controller MB-02 (e MB-03).

| Estensione | Cosa |
|---|---|
| `.mbd` | Immagine di dischetto: settori da 1024 byte, numerati da 0 nell'ordine in cui si trovano nel file. La dimensione del file è `tracce × lati × settori × 1024` |
| `.mbh` | Immagine di disco rigido: una serie di slot da 2 MiB (2 097 152 byte), ciascuno — un disco `.mbd` riempito con il byte `0xFF`. La dimensione è multipla di 2 MiB |

**Settore di avvio (slot 0; i valori sono parole little-endian, salvo dove indicato)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 2 | salto (JR) | Al codice di avvio; nei dischi nuovi `18 7E`. |
| +0x02 | 2 | firma | `80 02`. |
| +0x04 | 2 | tracce | Non 0. |
| +0x06 | 2 | settori per traccia | Non 0. |
| +0x08 | 2 | lati | 1 o 2. |
| +0x0A | 2 | settori per cluster | 1. |
| +0x0C | 2 | primo settore dell'elenco delle directory | |
| +0x0E | 2 | settori della FAT (una copia) | 1…4. |
| +0x10 | 2 | lunghezza della FAT in byte | `⌈lunghezza / 1024⌉` è uguale al campo precedente; non meno di `2 × numero di settori`. |
| +0x12 | 2 | primo settore della FAT, copia 1 | |
| +0x14 | 2 | primo settore della FAT, copia 2 | |
| +0x16 | 4 | costanti | Scopo ignoto; di solito `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | settori 2–4 della FAT, copia 1 | Numeri dei settori (in byte); su un disco nuovo `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | settori 2–4 della FAT, copia 2 | Su un disco nuovo `07`, `08`, `09`. |
| +0x20 | 6 | costanti | Scopo ignoto; di solito `00 01 01 00 00 00`. |
| +0x26 | 26 | etichetta del disco | |
| +0x40 | 32 | byte casuali | Identificatore del disco. |

I settori della FAT e dell'elenco delle directory si trovano nel disco (dal settore 2); il numero totale di settori non supera lo slot (2 MiB).

**FAT.** Una parola per settore logico (il numero di parole è uguale al numero di settori). Per i settori 0 e 1 non ci sono voci: la parola 0 porta il byte di controllo, la parola 1 — `0xFF00`.

- Il byte di controllo — byte alto della parola 0 (byte 1 della tabella) — è la somma dei byte della tabella dall'offset 2 alla lunghezza della FAT modulo 256. Le copie della FAT sono due.
- Valore della parola della FAT:

| Parola | Significato |
|---|---|
| `0x0000` | Libero |
| `0xFFFF` | Oltre la fine del disco |
| Bit 15 | Occupato |
| Bit 15 e bit 14 impostati | I bit 0–13 danno il settore successivo della catena |
| Bit 14 azzerato | Ultimo settore: i bit 0–13 danno il numero di byte occupati in esso (1…1024) |

**Elenco delle directory.** Catena di settori a partire da `+0x0C`; per ogni numero di directory 4 byte.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | flag | Bit 7 — la directory esiste |
| +1 | 1 | — | Scopo ignoto (per la radice su un disco nuovo `0x06`) |
| +2 | 2 | primo settore | Bit 0–13 — primo settore della directory |

Numeri 0…255; 0 — la radice.

**Directory.** Catena di settori da 32 voci da 32 byte. Lo slot 0 — intestazione della directory stessa.

| Offset | Dimensione | Campo (slot 0) |
|---|---|---|
| +0 | 1 | flag `0x80` |
| +1 | 2 | ora (parola MS-DOS) |
| +3 | 2 | data (parola MS-DOS) |
| +5 | 1 | numero della directory padre (una directory uguale a se stessa — quella superiore) |
| +6 | 26 | nome della directory |

Voci dei file (slot 1…):

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | flag | Bit 7 — voce occupata; bit 5 — l'intestazione del nastro è valida; bit 4 — c'è il corpo. Bit 7 azzerato — eliminata. |
| +1 | 2 | ora | Parola MS-DOS. |
| +3 | 2 | data | Parola MS-DOS. |
| +5 | 17 | intestazione del nastro | Vedi sotto. |
| +22 | 2 | indirizzo | Da dove è stato salvato il corpo (per i programmi `PROG`, `0x5CCB`). |
| +24 | 4 | lunghezza del corpo | 32 bit. |
| +28 | 1 | flag del blocco del corpo | `0xFF`. |
| +29 | 1 | attributi | Nei dischi noti 0. |
| +30 | 2 | primo settore | |

**Intestazione del nastro nella voce (17 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +5 | 1 | tipo | 0–3. |
| +6 | 10 | nome |  |
| +16 | 2 | lunghezza |  |
| +18 | 2 | parametro 1 |  |
| +20 | 2 | parametro 2 |  |

Una voce di soli zeri — slot vuoto. Il file si legge seguendo la catena della FAT; la somma «(settori − 1) × 1024 + byte nell'ultimo» è uguale alla lunghezza in directory. Il nome del file è di al massimo 10 byte, il nome della directory — di al massimo 26.

**Dischetto vuoto**

| Parametro | Valore |
|---|---|
| Dimensione | 82 tracce × 2 lati × 11 settori = 1804 settori (1 847 296 byte) |
| Settore di avvio | `18 7E 80 02`, geometria, costanti, etichetta, 32 byte casuali |
| FAT | Settori 2–5 (copia 1) e 6–9 (copia 2), 4 settori ciascuna, lunghezza `0x1000` |
| Elenco delle directory | Settore 10 |
| Directory radice | Settore 11, nome `..noname..` |
| Settori oltre la fine del disco nella FAT | `0xFFFF` |
| Resto dell'immagine | Zeri |

## MGT

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con +D o DISCiPLE; SAM Coupé |
| Macchine e DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); la stessa disposizione nel SAM Coupé (SAMDOS, MasterDOS) — vedi [SAM Coupé](#sam-coupé) |
| Emulatori | Fuse (+D, DISCiPLE), SimCoupé |

Dischi +D (MGT) e DISCiPLE (G+DOS). Dimensione dell'immagine — 819 200 byte (80 tracce × 2 lati × 10 settori × 512), estensione `mgt`.

**Disposizione**

| Cosa | Valore |
|---|---|
| File | Traccia 0 lato 0, traccia 0 lato 1, traccia 1 lato 0 e così via. |
| Indirizzo del settore | Byte della traccia: i 7 bit bassi — cilindro 0–79, bit 7 — lato 1; settore 1–10. |
| Offset nell'immagine | `((cilindro × 2 + lato) × 10 + settore − 1) × 512`. |
| Directory | Lato 0, tracce 0–3: 40 settori, 80 voci da 256 byte, due per settore. |
| Dati | Lato 0 tracce 4–79 (760 settori), poi tutto il lato 1 (800): 1560 settori. |
| Settore di dati | 510 byte del file e due byte di collegamento: traccia successiva, settore successivo (0, 0 — fine della catena). |

Non c'è una tabella di allocazione: l'occupazione è l'unione delle mappe dei settori da 195 byte di tutte le voci di directory. Il numero di settori del file va da 1 a 1560.

**Voce di directory (256 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | tipo | Bit 0–4 — tipo; bit 6 — protezione; bit 7 — nascosto; 0 — voce libera. |
| +1 | 10 | nome | Riempito con spazi. |
| +11 | 2 | numero di settori | big-endian. |
| +13 | 1 | prima traccia | |
| +14 | 1 | primo settore | |
| +15 | 195 | mappa dei settori | Il bit 0 del byte 15 — traccia 4 settore 1 del lato 0; ordine dei bit — prima il meno significativo, poi i settori nell'ordine dell'area dati. |
| +210 | 46 | secondo il tipo | Vedi sotto. |

Per i tipi con intestazione (1 BASIC, 2 e 3 array, 4 CODE, 7 SCREEN$) i byte `+211…+219` duplicano l'intestazione di 9 byte che si trova all'inizio del primo settore del file:

| Offset della voce | Dimensione | Campo | BASIC | array | CODE |
|---|---|---|---|---|---|
| +211 | 1 | tipo dell'intestazione del nastro | | | |
| +212 | 2 | lunghezza | sì | sì | sì |
| +214 | 2 | start | 23755 | | sì (`param1`) |
| +216 | 2 | | lunghezza senza variabili (`param2`) | nome dell'array (`param1`) | non usato (`0xFFFF`, come G+DOS) |
| +218 | 2 | | autoavvio (`param1`) | non usato | indirizzo di autoavvio |

I registri degli snapshot sono memorizzati in `+220…+241`. Lunghezza dello snapshot: 49 152 (48K) o 131 073 (128K) byte.

**Tipi di file**

| Codice | Nome |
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

I tipi 14 e 15 non sono definiti. SCREEN$ — 6912 byte all'indirizzo 16384.

**Intestazione SAM (9 byte all'inizio del primo settore del file)**

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 1 | tipo |
| +1 | 2 | lunghezza modulo 16384 |
| +3 | 2 | offset di avvio |
| +5 | 2 | `FF FF` |
| +7 | 1 | lunghezza in pagine |
| +8 | 1 | pagina di avvio |

| Cosa | Valore |
|---|---|
| Lunghezza del file SAM secondo la voce di directory | `byte +239 × 16384 + (parola +240 & 0x3FFF)` |
| Riga di autoavvio di SAM BASIC | Parola all'offset della voce `+243`, se il byte `+242` non è `0xFF` e la parola stessa non è `0xFFFF` |

Per i tipi 1, 2, 3, 4, 7 e i tipi SAM i primi 9 byte dei dati del file sono l'intestazione. Per gli altri tipi il file è l'intera catena di settori.

**Particolarità**

- Nel +D la voce 0 è un normale file; in MasterDOS i suoi byte 210–219 contengono il nome del disco.
- Se il byte 255 della voce 0 non è 0, la directory è più lunga di 4 tracce (MasterDOS, Betados): le tracce aggiuntive si trovano dove ci sono le mappe dei settori.

## SAM Coupé

| Dove si usa | |
|---|---|
| Computer | SAM Coupé |
| Macchine e DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emulatori | SimCoupé (contenitore SAD) |
| Utility | SAMdisk e HxCFloppyEmu creano Extended DSK |

I dischi SAM Coupé (SAMDOS, MasterDOS) sono fatti come [MGT](#mgt): 80 tracce × 2 lati × 10 settori × 512, directory SAMDOS. I contenitori possono essere compressi con gzip.

| Contenitore | Indizio | Disposizione |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 byte, directory SAM/+D | Tracce con i lati, come in MGT. |
| `.sad` (SimCoupé) | Inizio `Aley's disk backup` | Intestazione di 22 byte, 819 200 byte di settori: lato 0 (tracce 0–79), poi lato 1. |
| Extended DSK (CPCEMU) | Firma DSK, disposizione SAM | I settori sono presi dal DSK. |

**SAD**

| Offset | Dimensione | Campo |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | lati (2) |
| +0x13 | 1 | tracce (80) |
| +0x14 | 1 | settori per traccia (10) |
| +0x15 | 1 | dimensione del settore / 64 (8 = 512 byte) |
| +0x16 | 819 200 | settori: offset della traccia `(lato × 80 + cilindro) × 5120`, settori in ordine |

Dimensione del file — `22 + 819 200`.

**Disposizione SAM nel DSK**

| Condizione | Valore |
|---|---|
| Lati | Uno o due |
| Tracce 0–3 del lato 0 | Almeno su una di esse ci sono settori con R = 1…10 da 512 byte |
| In aggiunta (una delle due) | Il numero di cilindri non è inferiore a 70; oppure il primo settore della directory sembra una directory SAM: ciascuna delle prime due voci è libera o con un tipo noto 1–31 e un nome stampabile di 10 caratteri, almeno una è occupata |
| Altre tracce | Possono essere qualsiasi (protezione dalla copia, tracce non formattate) |

La condizione sul numero di cilindri distingue un disco SAM da un disco +3 protetto con la stessa disposizione (per esempio Final Fight — 45 tracce). Se in un Extended DSK mancano tracce o settori, i settori mancanti sono considerati nulli.

Un file SAM (SAM BAS, SAM CODE, SAM SCR$ ecc.) è memorizzato con un'intestazione di 9 byte (vedi [MGT](#mgt)).

## OPD

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con Opus Discovery |
| Macchine e DOS | Opus Discovery (Opus Supplies, 1984) |
| Emulatori | Fuse |
| Estensioni | `.opd`, `.opu` |
| Fonti | `opus.rs` di dskmanager-rust (formula dell'offset del settore, voci di directory, marcatore di fine) |

Dischi Opus Discovery (Opus Supplies, 1984).

| Parametro | Valore |
|---|---|
| Dimensione | Numero intero di tracce da 18 settori da 256 byte (non più di 4096 tracce) |
| Voce del disco | All'inizio della directory all'offset `+0x100` c'è una voce `FF 00 00 00 nn 00 …`, dove `nn` è l'ultimo settore della directory, 1…15 |

**Dimensioni**

| Tracce × lati | Dimensione, byte |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Settore di avvio (settore 0 dell'immagine, 256 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | `18 05` | JR al codice di avvio. |
| +2 | 1 | tracce per lato | |
| +3 | 1 | settori per traccia | 18. |
| +4 | 1 | flag | `0x40` — settori da 256 byte; `0x10` — due lati. |
| +5 | 2 | identificatore del disco | Due byte. |
| +7 | 24 | caricatore della geometria | Costante. |
| in seguito | | `FF` | Fino alla fine del settore. |

La geometria si ricava da `+2` e dal bit `0x10` dei flag; è corretta se `tracce × lati × 4608` è uguale alla dimensione del file.

**Settori logici.** La directory e i file sono indirizzati con i settori logici `n`; il fisico è `s = n + 1` (dopo il settore di avvio). Procedono su tutte le tracce del lato 0, poi sul lato 1, mentre nel file dell'immagine i lati di ciascuna traccia sono affiancati. Offset nel file:

`((traccia × lati + lato) × 18 + settore_sulla_traccia) × 256`, dove `lato = s / (tracce × 18)`, `traccia = (s / 18) mod tracce`, `settore_sulla_traccia = s mod 18`.

Su un solo lato è semplicemente `s × 256`.

**Directory.** Dal settore logico 0: voci da 16 byte.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | byte nell'ultimo settore − 1 | Solo il byte basso, quello alto 0. |
| +2 | 2 | primo settore | |
| +4 | 2 | ultimo settore | |
| +6 | 10 | nome | |

- La voce 0 è il disco stesso: nome — etichetta, parole `00FF`, `0000` (primo settore) e l'ultimo settore della directory (6 su un disco pieno: 7 settori, 111 file; 3 o 1 su quelli piccoli).
- Un nome che inizia con `E5` (o una voce di un unico byte ripetuto) — è una voce libera.
- Una voce con ultimo settore `FFFF` — marcatore di fine: dopo i file la directory contiene `FF 00 nn nn FF FF` e l'etichetta (il numero di settori del disco nel campo del primo settore; i marcatori possono essere più d'uno).
- Le voci dei file sono compatte, nell'ordine dei primi settori; lo spazio libero — gli intervalli tra i file. Il file è continuo, dimensione con l'intestazione `(ultimo − primo) × 256 + parola0 + 1`.
- Una voce appartiene al disco se `parola0 < 256`, il primo settore non è inferiore al numero di settori della directory, il primo non supera l'ultimo, e l'ultimo è dentro il disco.
- Non c'è una tabella di allocazione.
- In alcuni dischi (Scene+ 056) il primo settore della directory è sovrascritto da una copia del settore di avvio: i primi 2 byte `18 05`, il settore 0 è uguale al settore 1; la directory allora si legge dal secondo settore, l'etichetta si prende dal marcatore di fine.

**Intestazione del file (7 byte).** I file da BASIC iniziano con un'intestazione di nastro:

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 1 | tipo: 0 programma, 1 array numerico, 2 array di caratteri, 3 codice |
| +1 | 2 | lunghezza dei dati |
| +3 | 2 | parametro 1: riga di autoavvio (programma) o indirizzo (codice) |
| +5 | 2 | parametro 2: lunghezza del programma senza variabili |

L'intestazione è corretta se il tipo è 0–3 e la lunghezza è uguale al numero di dati (o minore di 1). Altrimenti il file è senza intestazione (testo Tasword, PRINT#, impostazioni, listati BASIC). Un programma senza autoavvio porta la riga `0x8000` e superiori.

## KDI

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con Kempston Disk Interface |
| Macchine e DOS | Kempston Disk Interface (detto anche Sandy DISCO / FDD), sistema KDOS; i dischi Watford SP-DOS sono fatti allo stesso modo |
| Fonte | `disk-kdos.js` dell'emulatore ZX-M8XXX |

Dischi Kempston Disk Interface (KDOS).

**Contenitore**

| Parametro | Valore |
|---|---|
| Formato | Extended DSK (creatori SAMdisk, HxCFloppyEmu), vedi [DSK](#dsk) |
| Tracce × lati | 80 × 2 |
| Settori | 10 da 512 byte, numeri dei settori R = 0…9 (da zero), C — traccia, H — lato |
| Tracce in eccesso | Dopo le 80 tracce possono trovarsene di in più (in un esemplare 83) |
| Numero di blocchi | `min(cilindri, 80) × 10` |

**Indizi di KDI**

| Indizio | Valore |
|---|---|
| Traccia 20 del lato 0 | Contiene i settori R = 0…9 da 512 byte |
| Settore 0 della traccia | Voce del disco (condizioni sotto) |

| Voce del disco (settore 0) | Condizione |
|---|---|
| Primi tre byte | Zeri |
| Mappa a bit dei blocchi | Sono occupati i blocchi 200–204, e il byte subito dopo la mappa (`+0xC4`, «blocchi» 800…807) è uguale a `FF` |
| Primo settore della directory (R = 1) | È fatto di voci: tutta `A5`, oppure tutta di zeri, oppure `00 00` e tipo non superiore a 3 nel byte 2; la prima voce è tutta `A5` o ha tipo non superiore a 3 |

**Blocchi**

| Parametro | Valore |
|---|---|
| Dimensione del blocco | 1024 byte, due settori |
| Numerazione | Per lati della traccia: la traccia `t`, lato `s` portano i blocchi `(2t + s) × 5 … +4`, il blocco `5i + k` — i settori `2k` e `2k + 1` di questo lato della traccia |
| Totale | 800 blocchi |

**Directory.** Traccia 20, lato 0 (blocchi 200…204).

Il settore 0 è la voce del disco:

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | etichetta | |
| +0x0D | 4 | `00 00 00 80` | Il valore `0x80` all'offset `+0x10`, il resto zeri. |
| +0x11 | 10 | zeri | |
| +0x1B | 9 | geometria | `A5 32 50 09 01 00 00 20 03`: 0x50 — tracce (80), 9 — ultimo settore. |
| +0x24 | | `A5` | Fino a `+0x60`. |
| +0x60 | 100 | mappa a bit dei blocchi | Blocchi 0…799. Il bit 0 del primo byte — blocco 0; il bit 1 — blocco occupato. |
| +0xC4 | | `FF` | Fino a `+0x100`. |
| +0x100 | 144 | tabella degli hash | Un byte per posizione della directory: hash del nome, 0 — posizione libera. |

La mappa coincide con i blocchi dei file più i blocchi della directory (su un disco SP-DOS anche i blocchi 0…9 — area di sistema).

**Hash del nome** (ROM K-DOS 2.1, `$14D6`): per ciascuno dei 10 byte del nome `C = RLCA(byte XOR C)`, partendo da `C = 0`; il risultato 0 è sostituito da 1. Per il nome `AUTO` è `93`.

I settori 1…9 sono voci da 32 byte (16 per settore, 144 nella directory). La formattazione riempie la directory con il byte `A5`; una voce non occupata è tutta `A5` (o zeri).

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | tipo | 0 programma, 1 array numerico, 2 array di caratteri, 3 codice. |
| +3 | 10 | nome | |
| +13 | 2 | lunghezza | |
| +15 | 2 | parametro 1 | Autoavvio (programma) o indirizzo (codice); per l'array — byte del nome. |
| +17 | 2 | parametro 2 | Lunghezza del programma senza variabili. |
| +19 | 3 | zeri | |
| +22 | 1 | blocchi | |
| +23 | 2 | primo blocco | |
| +25 | 7 | zeri | |

Una voce appartiene al disco se `primo + blocchi ≤ blocchi del disco` e `blocchi × 1024 ≥ lunghezza`. Un programma senza autoavvio — parametro 1 `0x8000`.

**File.** Blocchi consecutivi (non c'è un elenco di blocchi), senza intestazione; i dati — i primi `lunghezza` byte, il resto dell'ultimo blocco è nullo. Un nuovo file KDOS occupa il primo tratto libero adatto della mappa. I file SP-DOS non sono nell'ordine della directory. Dimensione del file — non più di 64 blocchi (65 535 byte).

**Riempimento**

| Cosa | Valore |
|---|---|
| Blocchi liberi e directory inutilizzata | Riempiti con `A5` |
| Intestazione di traccia EDSK | Byte di riempimento `E5`, GAP `0x52` (SAMdisk; per HxCFloppyEmu `0x4E`) |

Lo scopo degli altri byte costanti della voce del disco e della voce del file, e la memorizzazione degli array, sono ignoti.

## IS-DOS

| Dove si usa | |
|---|---|
| Computer | Cloni dello Spectrum con IS-DOS: Pentagon, ATM, Scorpion |
| Macchine e DOS | Iskra Soft DOS su ZX Spectrum e ATM |
| Fonti | Plugin xISD per Far (`iSDOS.hpp`); articolo su Info Guide #07 |

Iskra Soft DOS (ZX Spectrum e ATM).

**Contenitori**

| Contenitore | Disposizione |
|---|---|
| [FDI](#fdi) | 5 settori da 1024 byte per traccia, numerazione 1–4 e 9, il settore di avvio inizia con `18 5E` |
| [UDI](#udi) | Con la stessa disposizione |
| [TD0](#td0) | Con la stessa disposizione |
| IMG grezza | Blocchi in sequenza (`sv_image.com`, partizione del disco rigido) |

**Blocchi.** Il disco è indirizzato a blocchi da 256 byte.

| Contenitore | Blocco `c` |
|---|---|
| FDI, UDI, TD0 | Quarto `c mod 4` del settore numero `(c mod 20) / 4` della traccia lineare `c / 20` (settori nell'ordine dei numeri R; xISD prende l'ordine dalla tabella dei settori a `+0x40` del blocco di avvio e gestisce settori da 256 e 512 byte) |
| IMG | Byte `c × 256 …` |

**Indizi**

| Contenitore | Indizio |
|---|---|
| FDI, UDI, TD0 | Settore di avvio `18 5E` nel primo settore da 1024 byte della traccia 0 |
| IMG grezza | Lunghezza non inferiore a 768 e multipla di 256; marcatore `DSK` all'offset 10 o 13; i primi due byte `00 00` o `18 5E`; la directory radice (parola a `+0x14`) dentro l'immagine |

**Blocco di avvio (blocco 0)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (in un'immagine grezza è ammesso `00 00`). |
| +2 | 8 o 11 | nome del volume | 8 caratteri prima del marcatore `DSK` a `+10`, oppure 11 caratteri prima del marcatore `DSK` a `+13` (dal 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | blocchi sul disco | 0 — come la dimensione dell'immagine. Più di quanti ce ne sono nell'immagine — l'immagine è troncata. |
| +0x14 | 2 | blocco della directory radice | 3 o 4. Non 0. |

**Mappa dei blocchi liberi.** A partire dal blocco 1, un bit per blocco, prima il bit più significativo, in un blocco di 256 byte = 2048 bit; il numero di blocchi della mappa `⌈blocchi del disco / 2048⌉`. Bit impostato — blocco occupato.

**Directory.** La directory è un file di voci da 32 byte. La prima voce è l'intestazione della directory stessa (la voce conservata nella directory padre, ma con la dimensione reale). Una voce con primo byte del nome 0 — è libera (xISD invece guarda il bit `0x01` degli attributi). Se nell'intestazione la dimensione è minore di quella nella directory padre, vale la minore (la directory si è ridotta).

**Voce (32 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 8 | nome | cp866, riempito con spazi. |
| +8 | 3 | estensione | cp866. |
| +11 | 1 | attributi | Vedi sotto. |
| +12 | 2 | indirizzo di caricamento | Per un file di codice; 0 — dati. |
| +14 | 3 | lunghezza | 24 bit; per una cartella solo 16 bit (`+14…+15`). |
| +17 | 2 | primo blocco | Per un file frammentato — blocco della tabella degli extent. |
| +19 | 1 | | In xISD — `systemFlag`. |
| +20 | 6 | | In xISD — riserva. |
| +26 | 2 | checksum del file | |
| +30 | 2 | data di creazione | Parola MS-DOS: `aaaaaaam mmmggggg`, anno dal 1980. |

**Attributi (`+11`)**

| Bit / valore | Significato |
|---|---|
| `0x01` | La voce esiste; azzerato — file eliminato. |
| `0x20` | Cartella. |
| `0x40` | Il file è continuo dal primo blocco; altrimenti — tabella degli extent. |
| `0xFF` | File di sistema `device.sys` e `boot.sys`; non eliminato e non cartella. |

I blocchi dei file eliminati possono essere occupati da altri file.

**Tabella degli extent** (un blocco): un byte — numero di extent (non più di 85), poi 3 byte ciascuno: primo blocco (16 bit) e numero di blocchi (8 bit). I blocchi del file — extent consecutivi, esattamente quanti servono alla lunghezza.

**Checksum del file.** La somma di tutti i byte del file (16 bit, modulo 65 536) più il valore memorizzato nella voce deve dare 0 (`ch+2.com` in IS-DOS). Il valore 0 nella voce — «nessuna somma».

---

# Microdrive e Sinclair QL

## MDR

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con Interface 1 |
| Macchine e DOS | ZX Interface 1 e ZX Microdrive (ZX Spectrum) |
| Emulatori | Fuse, Spectaculator, ZXSpin |

Cartuccia ZX Microdrive (Interface 1) in forma di file FUSE, Spectaculator, ZXSpin. Dimensione del file: da 10 a 254 settori interi da 543 byte, più, a scelta, un byte di protezione da scrittura (`n × 543` o `n × 543 + 1`; ultimo byte ≠ 0 — protezione attiva).

**Settore (543 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | HDFLAG | Il bit 0 è impostato in un settore formattato. |
| +1 | 1 | HDNUMB | Numero del settore (dopo FORMAT va da 254 a 1). |
| +2 | 2 | — | Non usato. |
| +4 | 10 | HDNAME | Nome della cartuccia (etichetta). |
| +14 | 1 | HDCHK | Checksum dei byte `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 azzerato; bit 1 — ultimo record del file (EOF); bit 2 azzerato per un file PRINT. |
| +16 | 1 | RECNUM | Numero del record nel file. |
| +17 | 2 | RECLEN | Byte di dati occupati (fino a 512). |
| +19 | 10 | RECNAM | Nome del file. |
| +29 | 1 | DESCHK | Checksum dei byte `+15…+28`. |
| +30 | 512 | dati | |
| +542 | 1 | DCHK | Checksum dei 512 byte di dati (se RECLEN ≠ 0). |

**Checksum**: somma dei byte modulo 255 (come il ciclo della ROM con `ADD A,(HL)` e `ADC A,1`).

**Tipi di settore**

| Tipo | Indizio |
|---|---|
| Gap | HDFLAG bit 0 azzerato, oppure i primi 15 byte `FF` (non formattato). |
| Damaged | la checksum dell'intestazione o del descrittore non torna. |
| Bad | RECFLG bit 1 (EOF) e RECLEN 0: un settore segnato da FORMAT come difettoso, oppure un ultimo record vuoto scritto da CLOSE. |
| Free | il bit 1 di RECFLG e il bit 1 del byte alto di RECLEN sono entrambi azzerati. |
| Used | tutti gli altri; i dati sono verificati con DCHK (RECLEN 0 — nessuna verifica). |

**File.** Il file è formato dai record numerati 0…EOF con un solo nome RECNAM. Tutti i record, tranne l'ultimo, contengono 512 byte. Un file salvato con `SAVE *` (non PRINT) ha all'inizio del primo record un'intestazione di 9 byte.

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 1 | tipo (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | lunghezza |
| +3 | 2 | inizio |
| +5 | 2 | lunghezza del programma senza variabili |
| +7 | 2 | riga di autoavvio (`0xFFFF` — nessuna) |

L'eliminazione (come ERASE) azzera RECFLG e RECLEN di tutti i record con quel nome; gli altri campi restano.

**Cartuccia dopo FORMAT**

| Parametro | Valore |
|---|---|
| Settori | 254, numerazione 254…1 |
| HDFLAG | 1 in ciascuno |
| Nome della cartuccia | Fino a 10 caratteri, spazi |
| Record | Tutti liberi (RECFLG e RECLEN = 0) |
| Dati | Riempiti con `0xFC` |
| Ultimo byte (protezione) | 0 |
| Dimensione | 137 923 byte |

## QL IMG

| Dove si usa | |
|---|---|
| Computer | Sinclair QL; QPC2 e altri emulatori QL |
| Macchine e DOS | Sinclair QL (QDOS, SMSQ/E), dischetti |
| Emulatori | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Estensione | `.img` |

Dischetti Sinclair QL in un file `.img`: settori grezzi, traccia 0 lato 0, traccia 0 lato 1, traccia 1 lato 0 e così via. Dimensione: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) o 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) byte.

**Settore 0 (tutte le parole big-endian)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 4 | firma | `QL5A` o `QL5B`. |
| +0x04 | 10 | etichetta | Riempita con spazi. |
| +0x0E | 2 | parola casuale | |
| +0x10 | 4 | contatore degli aggiornamenti | |
| +0x14 | 2 | settori liberi | (per un disco nuovo 1434) |
| +0x16 | 2 | settori utilizzabili | |
| +0x18 | 2 | settori in totale | Uguale a `tracce × settori per cilindro`. |
| +0x1A | 2 | settori per traccia (`spt`) | 1…18. |
| +0x1C | 2 | settori per cilindro (`spc`) | `2 × spt`. |
| +0x1E | 2 | tracce (cilindri) | `tracce × spc × 512` = dimensione del file. |
| +0x20 | 2 | settori per cluster (`allc`) | 1…64, divide il numero di settori. |
| +0x22 | 2 | fine della directory: settore | |
| +0x24 | 2 | fine della directory: byte | |
| +0x26 | 2 | skew (`soff`) | Skew dei settori da traccia a traccia. |
| +0x28 | `spc` | tabella «logico → fisico» | Byte: bit 7 — lato, i 7 bit bassi — settore sulla traccia. |
| +0x3A | | tabella «fisico → logico» | |
| +0x4C | | riserva | |
| +0x60 | 3 × cluster | mappa | Vedi sotto. |

**Settori logici.** Il settore logico `ls` si trova sulla traccia `ls / spc`; il byte `tabella[ls mod spc]` dà il lato (bit 7) e il settore, e il settore è spostato di `traccia × soff` modulo `spt`. Offset nel file: `((traccia × 2 + lato) × spt + settore) × 512`. La tabella è una permutazione, la voce zero è uguale a 0.

**Mappa.** Tre byte per cluster: 12 bit — numero del file proprietario e 12 bit — blocco (numero del cluster all'interno del file).

| Campo | Calcolo |
|---|---|
| proprietario | `(b0 << 4) \| (b1 >> 4)` |
| blocco | `((b1 & 0x0F) << 8) \| b2` |

| Proprietario | Significato |
|---|---|
| `0x000` | Directory. |
| `0xF80` | La mappa stessa. |
| `0xFDx` | Cluster libero (x — nibble basso del file cancellato). |
| `0xFEF` | Difettoso. |
| `0xFFF` | Non appartiene a nessuno. |

Non ci sono catene: il file è l'insieme dei cluster di cui è proprietario, ordinati per numero di blocco. I primi `ceil((0x60 + 3 × cluster) / 512)` settori (arrotondati al cluster) sono occupati dalla mappa.

**Directory** — il file numero 0. Voci da 64 byte, la voce `n` — file `n` (la voce 0 — slot dell'intestazione della directory stessa). Il file inizia con una copia della propria voce (64 byte), poi seguono i dati.

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 4 | lunghezza | Compresa l'intestazione del file di 64 byte. |
| +0x04 | 1 | accesso | |
| +0x05 | 1 | tipo | 0 dati, 1 eseguibile, 2 rilocabile, 255 directory di secondo livello. |
| +0x06 | 4 | area dati | Per gli eseguibili. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | lunghezza del nome | Non più di 36. |
| +0x10 | 36 | nome | |
| +0x34 | 4 | data di aggiornamento | In secondi QL (dal 1 gennaio 1961). |
| +0x38 | 2 | versione | |
| +0x3A | 2 | numero del file | |
| +0x3C | 4 | data del backup | |

Una voce con lunghezza 0 e lunghezza del nome 0 è libera. Le sottodirectory (tipo 255) portano il nome per intero: nome della directory, `_`, nome del file (`dd_file`).

**File QL su PC**

| Formato | Indizio |
|---|---|
| Q-emuLator (anche QPC2 v5, SMSQmulator) | Intestazione di 30 byte (vedi sotto), poi i dati |
| XTcc (compilatore XTC68, qltools `-x`) | Dati, poi `XTcc` e l'area dati (big-endian, 4 byte); tipo 1 |
| Altrimenti | Dati di tipo 0 |

**Intestazione di Q-emuLator (30 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 18 | firma | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | lunghezza dell'intestazione | In parole da 16 bit: 15 → 30 byte. |
| +20 | 1 | accesso | Byte `+4` dell'intestazione QDOS. |
| +21 | 1 | tipo | Byte `+5` dell'intestazione QDOS. |
| +22 | 4 | area dati | Big-endian; byte `+6…+9` dell'intestazione QDOS. |
| +26 | 4 | extra | Byte `+10…+13` dell'intestazione QDOS. |

**Disco DD vuoto (720 KB)**

| Parametro | Valore |
|---|---|
| Settori liberi | 1434 su 1440 |
| Settori per traccia | 9 |
| Settori per cilindro | 18 |
| Tracce | 80 |
| Settori per cluster | 3 |
| Cluster | 480 |
| Skew | 5 |
| Tabella «logico → fisico» | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Tabella inversa | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Riserva | `FF` |
| Mappa | Cluster 0 — la mappa (`0xF80`), cluster 1 — la directory, gli altri 2…479 — liberi (`0xFDF`, blocco `0xFFF`) |
| Fine della directory (`+0x22`, `+0x24`) | (0, 64): la directory è un solo slot di intestazione |

## MDV

| Dove si usa | |
|---|---|
| Computer | Sinclair QL; emulatori QL |
| Macchine e DOS | Sinclair QL, cartucce Microdrive |
| Emulatori | QLay, MAME, sQLux, Q-emuLator |

Cartuccia QL Microdrive nel formato QLay (anche MAME, sQLux, Q-emuLator). Dimensione del file — 174 930 byte (255 record da 686 byte).

**Record (686 byte), uno per settore**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 10 | preambolo del settore | Zeri. |
| +10 | 2 | `FF FF` | Senza `FF FF` — il record non è formattato. |
| +12 | 1 | flag dell'intestazione | `FF`. |
| +13 | 1 | numero del settore | 0…254; una ripetizione è un errore. |
| +14 | 10 | nome della cartuccia | Riempito con spazi. |
| +24 | 2 | parola casuale | |
| +26 | 2 | checksum dell'intestazione | `0x0F0F` più la somma dei byte `+12…+25`, little-endian. |
| +28 | 10 | preambolo del blocco | Zeri. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | numero del file | |
| +41 | 1 | numero del blocco | |
| +42 | 2 | checksum dell'intestazione del blocco | Sui byte `+40…+41`. |
| +44 | 6 | preambolo dei dati | Zeri. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | dati | |
| +564 | 2 | checksum dei dati | Sui 512 byte di dati. |
| +566 | 120 | riempimento | `0x5A`. |

**Checksum**: `0x0F0F` più la somma dei byte modulo 65 536, little-endian. In alcuni esemplari la somma dell'intestazione è calcolata per un altro numero di settore.

**Settore 0 — mappa** (nell'intestazione del blocco il numero del file `0x80`, blocco 0, nella mappa stessa — `0xF8`): due byte per settore — file e blocco.

| Valore | Significato |
|---|---|
| `0xF8` | La mappa stessa |
| `0xFD` | Settore libero |
| `0xFE` / `0xFF` | Difettoso o mancante |

L'ultima coppia (255) conserva nel byte basso l'ultimo settore assegnato. Per il settore 0 nella mappa c'è `(0xF8, 0)`. Blocco libero: `FD 00`, dati zero.

**Directory** — il file 0 (blocchi in ordine): intestazione di 64 byte, la prima long word — lunghezza della directory; poi voci da 64 byte, come nel dischetto QL (vedi [QL IMG](#ql-img)). La lunghezza è multipla di 64 e sta nei blocchi, le voci non sono più di `0xF80`. Il file — i suoi blocchi nell'ordine dei numeri; i suoi primi 64 byte — intestazione. Il settore 1 di una cartuccia vuota — una directory con la sola intestazione (lunghezza 64).

QDOS elimina un file azzerando nella voce la lunghezza e la lunghezza del nome e liberando la mappa; le intestazioni dei blocchi dei settori liberati conservano i vecchi numeri di file, perciò l'appartenenza del blocco la determina la mappa.

## QXL.WIN

| Dove si usa | |
|---|---|
| Computer | Sinclair QL; scheda QXL per PC, QPC2 |
| Macchine e DOS | Sinclair QL: file `QXL.WIN` con il file system QLWA («QL WinAccess») |
| Programmi | Scheda QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Fonti | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

Disco rigido QL con il file system QLWA («QL WinAccess»): file `QXL.WIN` dei programmi QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. Il file inizia con `QLWA`, non meno di 64 byte.

**Disposizione**

| Parametro | Valore |
|---|---|
| Gruppi | Di `spg` settori da 512 byte; il gruppo `g` si trova all'offset `g × spg × 512` |

**Intestazione (settore 0, big-endian)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 4 | firma | `QLWA`. |
| +0x04 | 2 | lunghezza del nome | |
| +0x06 | 20 | nome del volume | Riempito con spazi. |
| +0x1A | 2 | riserva | |
| +0x1C | 2 | parola casuale del formato | |
| +0x1E | 2 | contatore degli aggiornamenti | |
| +0x20 | 2 | interleave | |
| +0x22 | 2 | settori per gruppo (`spg`) | Non 0. |
| +0x24 | 2 | settori per traccia | |
| +0x26 | 2 | tracce per cilindro | |
| +0x28 | 2 | cilindri | |
| +0x2A | 2 | gruppi | Non meno di 2; `0x40 + 2 × gruppi` sta nel file. |
| +0x2C | 2 | gruppi liberi | |
| +0x2E | 2 | settori per mappa | 0 — non indicato; altrimenti `0x40 + 2 × gruppi ≤ settori × 512`. |
| +0x30 | 2 | numero di mappe | |
| +0x32 | 2 | primo gruppo libero | |
| +0x34 | 2 | directory radice (gruppo) | Non 0 e minore del numero di gruppi. |
| +0x36 | 4 | lunghezza della directory radice | Con lo slot di intestazione di 64 byte; da 64 a 16 MiB. |
| +0x3A | 4 | primo settore della partizione | |
| +0x3E | 2 | cilindro di parcheggio | |
| +0x40 | 2 × gruppi | mappa | Una parola per gruppo: il gruppo successivo nella catena; 0 — fine. |

Il gruppo 0 — intestazione e mappa (una catena di tanti gruppi quanti ne servono alla mappa). I gruppi liberi sono collegati in una catena, l'inizio — `+0x32`. Il file (e la directory) — una catena di gruppi a partire dal primo, che è scritto nella parola «numero del file» (`+0x3A`) della voce di directory. I primi 64 byte del file — slot di intestazione, poi i dati.

**Directory.** Voci QDOS da 64 byte come nel dischetto (lunghezza con l'intestazione, accesso, tipo, area dati, extra, nome 2 + 36, date, versione, primo gruppo); lunghezza 0 — voce eliminata. Una voce di tipo 255 — sottodirectory. Le voci della sottodirectory portano il nome per intero (nome della directory e `_` davanti, `dd_file`).

**Disco vuoto**

| Parametro | Valore |
|---|---|
| Settori per gruppo | 4 |
| Gruppi | `settori / 4` |
| Mappa | Occupa `⌈(0x40 + 2 × gruppi) / 512⌉` settori |
| Radice | Il gruppo che segue la mappa |
| Gruppi liberi | In catena dopo la radice |
| Interleave, geometria, cilindro di parcheggio | 0 |
| Numero di mappe | 1 |
| Directory radice | Soli 64 byte |

---

# Programmi

## NEX

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum Next |
| Macchine e DOS | ZX Spectrum Next (NextZXOS) |
| Utility | sjasmplus (`SAVENEX`), caricatori NEX |
| Fonti | wiki.specnext.dev «NEX file format» (V1.2, intestazione descritta fino a `+140`) e «Alternative NEX file formats» (V1.3 — estensione di Ped, campi da `+142`); `sjasm/io_nex.cpp` di sjasmplus (scrive V1.3 con `SAVENEX CFG3`) |

Programma ZX Spectrum Next, versioni V1.0–V1.3. Il file inizia con `Next`, poi la versione `V1.x`; l'intestazione occupa 512 byte.

**Intestazione (512 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | versione | `V1.0`…`V1.3`. |
| +8 | 1 | RAM richiesta | 0 — 768 KB, 1 — 1792 KB. |
| +9 | 1 | numero di banchi | Uguale al numero di byte non nulli della tabella dei banchi. |
| +10 | 1 | schermate | Flag delle schermate di caricamento (sotto). |
| +11 | 1 | colore del bordo | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0 — solo caricamento. |
| +16 | 2 | — | |
| +18 | 112 | tabella dei banchi | Un byte per banco 0–111: non 0 — il banco è nel file. |
| +130 | 1 | barra di caricamento | |
| +131 | 1 | colore della barra | |
| +132 | 1 | ritardo dopo il banco | |
| +133 | 1 | ritardo prima dell'avvio | |
| +134 | 1 | conservare i registri | |
| +135 | 3 | versione del kernel | Va bene qualsiasi kernel se 0.0.0. |
| +138 | 1 | colore HiRes (porta 255); scostamento della palette Layer 2 per 320/640 | |
| +139 | 1 | banco di ingresso | Pagina a `#C000`. |
| +140 | 2 | descrittore di file | |
| +142 | 1 | V1.3: disattivazione del bus di espansione | |
| +143 | 1 | V1.3: c'è il CRC | |
| +144 | 4 | V1.3: offset dei banchi | |
| +148 | 2 | V1.3: indirizzo del buffer della riga di comando | |
| +150 | 2 | V1.3: dimensione del buffer | |
| +152 | 1 | V1.3: tipo della seconda schermata | Con il flag `0x40`: 1 — Layer 2 320×256, 2 — 640×256, 3 — mappa di tile (nel banco 5, non c'è un blocco a parte). |
| +153 | 1 | V1.3: c'è il Copper | |
| +154 | 4 | V1.3: registri dei tile | |
| +158 | 1 | V1.3: Y della barra di caricamento | |
| +159 | 349 | — | Non usato (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Flag delle schermate (`+10`)**

| Bit | Schermata |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 byte) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: tipo della seconda schermata in `+152` |
| `0x80` | niente palette |

**Ordine dei blocchi dopo l'intestazione**

| N. | Blocco | Dimensione e condizione |
|---|---|---|
| 1 | Palette | 512 byte, se non c'è il flag `0x80` e la schermata è Layer 2, LoRes, oppure V1.3 seconda schermata 1–3 |
| 2 | Schermate di caricamento | Nell'ordine: Layer 2, ULA, LoRes, HiRes, HiCol, poi V1.3 Layer 2 320×256 o 640×256 (da 81 920 byte) |
| 3 | Codice Copper | 2048 byte (V1.3, il byte `+153` non è 0) |
| 4 | Banchi | Da 16 384 byte nell'ordine `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, solo quelli segnati nella tabella. In V1.3 il campo `offset dei banchi` indica l'inizio del primo banco |
| 5 | Resto | Tutto ciò che segue l'ultimo banco |

**CRC (V1.3)**

| Parametro | Valore |
|---|---|
| Condizione | Versione V1.3 e il byte `+143` non è 0 |
| Algoritmo | CRC-32C (polinomio di Castagnoli `0x82F63B78`, riflesso, XOR iniziale e finale `0xFFFFFFFF`) |
| Dati | Tutti i byte dopo l'intestazione, poi i primi 508 byte dell'intestazione |
| Confrontato con | Il campo `+508` |

## SPG

| Dove si usa | |
|---|---|
| Computer | TS-Config (ZX-Evolution) |
| Macchine e DOS | TS-Config (TS-Labs): programma `SpectrumProg` |
| Caricatori | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Fonti | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

Programma TS-Config (`SpectrumProg`). La firma — la stringa `SpectrumProg` (12 byte) all'offset `+0x20`. La versione in `+0x2C`: `0x10`, `0x11` — 1.x; 0, 1, 2 — 0.x (plugin Wild Commander).

### Versione 1.x (intestazione di 1024 byte)

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 32 | nome | Testo fino allo zero. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | versione | Il nibble alto — major, il basso — minor. |
| +0x2D | 1 | giorno | |
| +0x2E | 1 | mese | |
| +0x2F | 1 | anno − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | pagina a `#C000` | |
| +0x35 | 1 | flag | Bit 0–1 — frequenza: 0 — 3,5 MHz, 1 — 7, 2 — 14, 3 — «14+»; bit 2 — interrupt abilitati. |
| +0x36 | 2 | indirizzo del gestore delle pagine | 0 — non c'è (a questo indirizzo 32 byte). |
| +0x38 | 2 | indirizzo del residente | 16 byte. |
| +0x3A | 2 | numero di blocchi | Non più di 256. |
| +0x3C | 1 | secondi | |
| +0x3D | 1 | minuti | |
| +0x3E | 1 | ore | |
| +0x3F | 9 | V1.1: campi dell'immagine | Byte 0: bit 0 — l'immagine c'è; bit 1–2 — compressione; bit 3 — attende un tasto; bit 4–5 — modo grafico. Byte 1 — pagina video, byte 2 — dimensione `(valore + 1) × 512`. |
| +0x50 | 32 | creatore | Testo. |
| +0x100 | 3 × 256 | descrittori dei blocchi | Vedi sotto. |

**Descrittore di blocco (3 byte)**

| Byte | Bit | Significato |
|---|---|---|
| 0 | 0–4 | Indirizzo all'interno della pagina, diviso per 512. |
| 0 | 7 | Ultimo blocco. |
| 1 | 0–4 | Dimensione meno 1, divisa per 512 (dimensione = `(valore + 1) × 512`). |
| 1 | 6–7 | Compressione: 0 — nessuna, 1 — MegaLZ, 2 — Hrust 1, 3 — sconosciuta. |
| 2 | | Pagina di RAM. |

I blocchi seguono subito l'intestazione, ciascuno occupa nel file quanto dice il descrittore (quello compresso viene riempito fino a tale lunghezza). Il blocco è caricato in una pagina; indirizzo in memoria: pagina 5 — `#4000 + offset`, 2 — `#8000 + …`, le altre — `#C000 + …`. La decompressione è limitata dal resto della pagina.

### Versione 0.x (intestazione di 512 byte)

| Offset | Dimensione | Campo |
|---|---|---|
| +0x00 | 32 | nome |
| +0x2C | 1 | versione (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | CRC invertito |
| +0x31 | 2 | indirizzo della porta XI |
| +0x33 | 1 | valore della porta |
| +0x40 | 2 | PC |
| +0x42 | 1 | pagina a `#C000` (con maschera 7, in 0.2 — 15) |
| +0x43 | 1 | flag |
| +0x44 | 2 | indirizzo del gestore delle pagine |
| +0x46 | 1 | giorno |
| +0x47 | 1 | mese |
| +0x48 | 1 | anno − 2000 |
| +0x49 | 1 | numero di build |
| +0x4A | 2 | SP |
| +0x4C | 2 | indirizzo delle variabili |
| +0x4E | 2 | lunghezza delle variabili (non più di 320) |
| +0x80 | 4 × fino a 15 | descrittori di blocco (vedi sotto) |
| +0xC0 | fino a 320 | variabili: caricate nella pagina 5 all'indirizzo `+0x4C` (0 — `#5B00`) |
| +0x200 | | blocchi in sequenza |

**Descrittore di blocco (4 byte)**

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 2 | indirizzo |
| +2 | 1 | dimensione in 2 KB |
| +3 | 1 | pagina |

I descrittori si prendono a coppie con un passo: in 0.0 e 0.1 uno sì e uno no (a distanza di 8 byte), in 0.2 — ciascuno (a distanza di 4 byte); l'elenco termina con un indirizzo inferiore a `#9A00`. Dimensione del blocco `dimensione × 2048`, per il primo blocco più 1536. I blocchi 0.x non sono compressi. La pagina — `byte & maschera`.

### Decompressori MegaLZ e Hrust

Fonti: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), decompressori `mhmt` per Z80.

**MegaLZ** (`mhmt -mlz`). Il primo byte è un letterale. Poi un flusso di bit (il byte è letto quando servono i suoi bit; prima il bit più significativo), alternato a byte:

| Codice | Azione |
|---|---|
| `1` + byte | letterale |
| `0 00` + 3 bit abc | 1 byte dalla distanza `8 − abc` |
| `0 01` + byte b | 2 byte dalla distanza `256 − b` |
| `0 10` + `<disp>` | 3 byte |
| `0 11` + contatore unario | il contatore `n` parte da 1 e cresce a ogni bit nullo fino al primo uno; `n = 9` — fine, `n = 8` — errore; lunghezza = `2 + 2^n + n bit`; poi `<disp>` |

`<disp>`: bit 0 e byte b — distanza `256 − b`; bit 1, quattro bit abcd e byte b — distanza `0x1100 − abcd × 256 − b`.

**Hrust 1 senza intestazione `HR`** (`mhmt -hst`). Flusso di parole a 16 bit little-endian, bit dal più significativo; la parola successiva viene letta non appena è stato usato l'ultimo bit della precedente. Prima una parola di bit, poi un byte letterale, poi i codici fino al marcatore di fine (`011 00 00 0001111`). Prima di ogni codice, tranne il letterale, c'è un bit 0; nella tabella è omesso, e nel marcatore di fine è il primo.

| Codice | Azione |
|---|---|
| `1` + byte | letterale (di seguito, finché si legge 1) |
| `00` + 3 bit abc | 1 byte dalla distanza `8 − abc` |
| `01 00` + byte b | 2 byte, distanza `768 − b` |
| `01 01` + byte b | 2 byte, distanza `512 − b` |
| `01 10` + byte b | `b < 0xE0` — 2 byte, distanza `256 − b`; `b = 0xFE` — ampliare la finestra delle distanze lunghe (contatore 2…8, poi 1); altrimenti «inserzione»: un byte dalla distanza `256 − ((rol(b) xor 2) − 15)`, poi un letterale, poi un byte dalla stessa distanza |
| `01 11` + 5 bit | 2 byte, distanza `32 − valore` |
| `10` | lunghezza 3 |
| `11 00 1` + 4 bit | «inserzione» dalla distanza `16 − valore` |
| `11 00 01` + 4 bit | `(valore + 6) × 2` byte letterali |
| `11 00 00` + 7 bit | valore 15 — fine; minore di 15 — lunghezza `(valore << 8) \| byte`; maggiore — lunghezza = valore |
| `11 01` | lunghezza 4 |
| `11 10` | lunghezza 5 |
| `11 11` | lunghezza 6 più gruppi di 2 bit, finché il gruppo è uguale a 3 e la somma è minore di 15 |

Dopo la lunghezza (tranne le inserzioni e il marcatore) c'è la distanza: `00` + byte b — `512 − b`; `01` + byte b — con `b < 0xE0` distanza `256 − b`, altrimenti inserzione (ammessa solo con lunghezza 3); `10` + 5 bit — `32 − valore`; `11` — «finestra larga»: `hi = 2^wide − bit(wide)`, distanza `(hi << 8) − byte`.

## ZX81 .p/.z81

| Dove si usa | |
|---|---|
| Computer | Sinclair ZX81, Timex Sinclair 1000 |
| Emulatori | EightyOne (`.z81` — snapshot di EightyOne) e altri emulatori ZX81 |

Programmi ZX81 (`.p`, `.81`, `.z81`). Non ci sono checksum.

**Formato `.p`.** Il file è la memoria dello ZX81 da VERSN (`#4009`) a E_LINE − 1: variabili di sistema (116 byte, fino a `#407D`), programma da `#407D` a D_FILE, schermo (display file) da D_FILE a VARS e variabili da VARS a E_LINE (terminano con `0x80`).

Variabili di sistema dello ZX81 (indirizzo = `#4009 + offset`):

| Offset | Dimensione | Nome | Scopo |
|---|---|---|---|
| +0 | 1 | VERSN | I giochi lo cambiano |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | Fine del programma, inizio dello schermo |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Inizio delle variabili |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | Fine di ciò che è salvato |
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
| +32 | 2 | NXTLIN | Riga successiva dopo LOAD (autoavvio) |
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

Condizioni di un `.p` corretto:

| Condizione | Valore |
|---|---|
| Lunghezza del file | Maggiore di 116 byte (`#407D − #4009`) |
| Limiti | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ lunghezza del file` (dopo E_LINE il file può contenere altro) |
| VERSN e il byte a D_FILE | I giochi li cambiano, i valori non sono fissi |

**Autoavvio.** NXTLIN punta all'inizio di una riga del programma — il programma parte al caricamento da questa riga.

**`.p` non standard.** I giochi da 1 KB conservano il codice nelle variabili, e le variabili di sistema sono insolite. Indizi di un tale file:

| Condizione | Valore |
|---|---|
| E_LINE (offset 11) | Punta esattamente alla fine del file (`lunghezza = E_LINE − #4009`) |
| Lunghezza | Maggiore di 116 |
| E_LINE | Non inferiore a `#407D` |

**Snapshot `.z81` (EightyOne).** File di testo che inizia con `[`.

| Elemento | Valore |
|---|---|
| Sezione | `[MEMORY]` |
| Riga `MEMRANGE inizio fine` | Esadecimale; segue la riga dei byte in esadecimale separati da spazi |
| `*NNNN VV` | NNNN (esadecimale) copie del byte VV |
| Composizione | La memoria copre `#4009` fino a E_LINE; da essa si estrae l'immagine `.p` |

## ZX80 .o

| Dove si usa | |
|---|---|
| Computer | Sinclair ZX80 |
| Emulatori | EightyOne e altri emulatori ZX80 |

Programmi ZX80 (`.o`, `.80`). Non ci sono checksum.

Il file è la memoria dello ZX80 da `#4000` (ERR_NR) a E_LINE − 1: 40 byte di variabili di sistema, programma da `#4028` a VARS, variabili (terminano con `0x80`) da VARS a E_LINE. Lo schermo dopo E_LINE non viene salvato.

| Condizione | Valore |
|---|---|
| Lunghezza | Non inferiore a 40 |
| Limiti | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ lunghezza del file` |
| VARS | Parola all'offset 8 |
| E_LINE | Parola all'offset 10 |

Variabili di sistema dello ZX80 (indirizzo = `#4000 + offset`):

| Offset | Dimensione | Nome |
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

# Cartucce

## IF2 ROM

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con Interface 2 |
| Emulatori | Emulatori ZX Spectrum con supporto di Interface 2 |

Immagine della ROM della cartuccia: estensione `rom`, dimensione esattamente 16 384 byte. La cartuccia viene collegata al posto della ROM all'indirizzo 0.

## Timex DCK

| Dove si usa | |
|---|---|
| Computer | Timex TC2068 / TS2068 |
| Fonti | Warajevo; libspectrum `dck.c` |

Estensione `dck`. L'intero file è fatto di blocchi interi, almeno uno; l'ultimo blocco termina sull'ultimo byte del file.

**Blocco**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | banco | 0 — DOCK, 254 — EXROM, 255 — HOME. |
| +1 | 8 | tipi dei pezzi da 8 kilobyte | Un pezzo per `#0000`, `#2000`, … `#E000`: 0 — nessuno; 1 — RAM senza dati; 2 — ROM con dati; 3 — RAM con dati. |
| +9 | 8192 × numero di pezzi di tipo 2 e 3 | dati | Nell'ordine dei pezzi. |

---

# Snapshot di memoria

Snapshot della memoria e dei registri. SNA, Z80, SLT e SP non hanno firma, il formato si determina dall'estensione (`sna`, `snx`, `z80`, `slt`, `sp`); SZX inizia con `ZXST`. Non ci sono checksum in nessun formato, tranne Adler-32 nelle pagine zlib del formato SZX.

## SNA, SNX

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 48K e 128K |
| Emulatori | Molti emulatori ZX Spectrum |
| Estensioni | `.sna`, `.snx` (SNX — lo stesso formato) |

**Intestazione (27 byte)**

| Offset | Dimensione | Campo |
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
| +19 | 1 | interrupt: bit 2 (IFF1 e IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bit 0–1) |
| +26 | 1 | bordo (bit 0–2) |

**Dimensioni e disposizione**

| Dimensione del file | Contenuto |
|---|---|
| 49 179 | 48K: intestazione e 49 152 byte di RAM da `#4000`. Il PC si trova nello stack all'indirizzo `SP`. |
| 131 103 | 128K: struttura sotto, le altre cinque pagine. |
| 147 487 | 128K, quando a `#C000` c'è la pagina 5 o 2: dopo di essa seguono tutte le altre sei pagine. |

**Struttura 128K**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x0000 | 27 | intestazione | Come per 48K. |
| +0x001B | 49 152 | RAM | Pagine 5, 2 e la pagina a `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | porta `7FFD` |  |
| +0xC01E | 1 | flag TR-DOS | Non 0 — la ROM TR-DOS è collegata. |
| +0xC01F | 5 × 16 384 o 6 × 16 384 | altre pagine | Sei quando a `#C000` c'è la pagina 5 o 2. |

Le altre pagine sono nell'ordine dei numeri 0, 1, 3, 4, 6, 7 (senza quella a `#C000`; le pagine 5 e 2 nell'elenco non si ripetono).

Schermo — 6912 byte del banco 5, oppure del banco 7 se la porta `7FFD` indica lo schermo ombra (bit 3) nel 128K.

## Z80

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex e altri (secondo la tabella dei modi hardware) |
| Emulatori | Quasi tutti gli emulatori ZX Spectrum |
| Versioni | 1, 2, 3 (World of Spectrum) |

La versione si determina dal contenuto dell'intestazione: PC ≠ 0 — versione 1; altrimenti dalla lunghezza dell'intestazione aggiuntiva (23 — versione 2; 54 o 55 — versione 3).

**Intestazione (30 byte)**

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0 — versione 2 o 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (7 bit bassi) |
| +12 | 1 | flag: bit 0 — bit alto di R; bit 1–3 — bordo; bit 5 — memoria compressa (solo v1). Il valore 255 si legge come 1. |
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
| +29 | 1 | IM (bit 0–1); gli altri bit — joystick e altro |

**Versione 1**

| Parametro | Valore |
|---|---|
| Condizione | PC ≠ 0 |
| Macchina | 48K: 49 152 byte subito dopo l'intestazione |
| Compressione | Bit 5 di `+12`; il flusso termina con il marcatore `00 ED ED 00` |
| Pagine | 5, 2, 0 |

**Compressione RLE**

| Sequenza | Significato |
|---|---|
| `ED ED n b` | `n` copie del byte `b` |
| Il resto | Byte così come sono |

**Versioni 2 e 3**

| Offset | Dimensione | Campo |
|---|---|---|
| +30 | 2 | lunghezza dell'intestazione aggiuntiva: 23 — versione 2; 54 o 55 — versione 3 |
| +32 | 2 | PC |
| +34 | 1 | modo hardware (tabella sotto) |
| +35 | 1 | porta `7FFD` |
| +36 | 1 | `0xFF` — la ROM di Interface 1 è inserita |
| +37 | 1 | bit 7 — hardware «modificato» (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, stati T e altro |
| +86 | 1 | porta `1FFD` (con lunghezza 55, per +3 e +2A) |

Le pagine iniziano dopo l'intestazione (`32 + lunghezza`).

| Campo della pagina | Dimensione | Descrizione |
|---|---|---|
| lunghezza dei dati | 2 | `0xFFFF` — pagina senza compressione, 16 384 byte |
| numero della pagina | 1 | |
| dati | | RLE senza marcatore di fine |

Dopo la decompressione la pagina occupa 16 384 byte.

| Macchina | Corrispondenza tra pagine e banchi |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K e superiori | `3…10 → 0…7` |
| Altre pagine (ROM) | Non appartengono alla RAM |

**Modi hardware**

| Codice | Versione 2 | Versione 3 |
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

Le macchine 128K e superiori usano le pagine 0–7.

## SLT

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 48K e 128K |
| Macchine e programmi | Super Level Loader (giochi a più livelli); x128 / Z80 (Lunter) |
| Base | Z80 versione 2 o 3 con una tabella dei livelli aggiunta |

Estensione `slt`. È uno Z80 versione 2 o 3, in cui dopo l'ultima pagina c'è il marcatore `00 00 00 53 4C 54` (`\0\0\0SLT`). Per la struttura dello Z80 e il RLE vedi [Z80](#z80).

**Tabella delle voci (da 8 byte)**

| Elemento | Dimensione | Descrizione |
|---|---|---|
| tipo | 2 | Fine della tabella — una voce di tipo 0 |
| livello | 2 | |
| lunghezza | 4 | |

Non più di 1024 voci. Poi i dati delle voci in sequenza.

| Tipo | Nome | Dati |
|---|---|---|
| 1 | level | livello, compresso con il RLE dello Z80 |
| 2 | slt instructions | senza compressione |
| 3 | slt screen | 6912 byte senza compressione oppure RLE; dopo la decompressione 6912 |
| 4 | slt picture | senza compressione |
| 5 | slt pokes | senza compressione |

## SP

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K e 48K |
| Emulatori | VGASpec (emulatore spagnolo) |
| Fonte | libspectrum `sp.c` |

Estensione `sp`; il file inizia con `SP`.

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | lunghezza del dump |
| +4 | 2 | indirizzo iniziale del dump |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F, poi A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F, poi A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | non usato |
| +34 | 1 | bordo (bit 0–2) |
| +35 | 1 | non usato |
| +36 | 2 | flag: bit 0 — IFF1, bit 2 — IFF2, modo degli interrupt: bit 3 → IM 0, altrimenti bit 1 → IM 2, altrimenti IM 1 |
| +38 | lunghezza | RAM dall'indirizzo iniziale |

| Condizione | Valore |
|---|---|
| Limiti | `inizio + lunghezza ≤ #10000` |
| Byte sotto `#4000` | Appartengono alla ROM |
| Il dump termina a `#8000` o prima | Macchina 16K |
| Altrimenti | 48K |

## SZX

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE e altri (secondo i codici delle macchine) |
| Emulatori | Spectaculator (ZX-State), Fuse |
| Fonti | Specifica spectaculator.com «ZX-State», libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). Il file inizia con `ZXST`.

| Offset | Dimensione | Campo |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | codice della macchina |
| +7 | 1 | flag |
| +8 | | blocchi: identificatore (4), dimensione (4), dati |

Blocchi principali:

| Blocco | Minimo | Contenuto |
|---|---|---|
| `Z80R` | 29 | Registri dello Z80, vedi sotto. Il blocco completo è di 37 byte; Fuse non accetta altre lunghezze. |
| `SPCR` | 3 | Porte dello Spectrum, vedi sotto. Il blocco completo è di 8 byte. |
| `RAMP` | 3 | Pagina di memoria, vedi sotto. |
| `CRTR` | — | Creatore, vedi sotto. |

**Blocco `Z80R`**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | AF | In AF il byte basso è F. |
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
| +29 | 4 | cicli | Dall'inizio del frame. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | flag |  |
| +35 | 2 | MEMPTR |  |

**Blocco `SPCR`**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | bordo | Bit 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` per +2A, +3, +3e e Scorpion, `EFF7` per Pentagon 1024 (così leggono Fuse e Xpeccy+). |
| +3 | 1 | `FE` | Ultima scrittura sulla porta `FE` (dalla versione 1.1). |
| +4 | 4 | riservato |  |

**Blocco `RAMP`**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | flag | Bit 0 — compresso con zlib. |
| +2 | 1 | numero della pagina | Fuse accetta fino a 63. |
| +3 | … | dati | 16 384 byte o un flusso zlib. |

**Blocco `CRTR`**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 32 | nome |  |
| +32 | 2 | versione major |  |
| +34 | 2 | versione minor |  |
| +36 | … | dati | Dati propri del creatore. |

**Vecchi file di libspectrum.** libspectrum fino alla 0.5.0 inclusa scriveva in `Z80R` A prima di F (in AF e AF'). Tali file si riconoscono dalla firma `libspectrum: x.y.z` nei dati di `CRTR` (versione `0.y.z` con `y < 5` oppure `0.5.0`; il quarto numero, come in Fuse, non conta); in essi A e F sono scambiati.

Pagina zlib: intestazione (metodo 8, la checksum dell'intestazione è divisibile per 31), deflate, checksum Adler-32.

**Codici delle macchine**

| Codice | Macchina | Codice | Macchina |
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

La disposizione 128K (pagine 0–7) ce l'hanno tutte le macchine tranne 0, 1, 8, 9, 12, 15. Il byte 2 del blocco `SPCR` — `1FFD` per i codici 4, 5, 6 e 10 (Scorpion) e `EFF7` per il codice 14 (Pentagon 1024). I codici delle macchine coincidono con libspectrum.

---

# Supporti

## SD image

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum Next, ZX Spectrum con divMMC, ZX-Uno |
| Macchine e DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emulatori | Emulatori con supporto di DivMMC e Next |

Dump settore per settore della scheda (`.img`, `.mmc`, `.sd`; anche `.hdf` con volume FAT) con una partizione FAT12, FAT16 o FAT32. Settori da 512 byte.

**Dove si trova il volume**

| Caso | Regola |
|---|---|
| Il file è [HDF](#hdf) (`RS-IDE`) | La base degli offset — «offset dei dati» dell'intestazione. Un HDF con il flag «mezzi settori» (8 bit) non ha un volume FAT |
| Settore 0 (dalla base), `+0x1FE…+0x1FF` = `55 AA` | Tabella delle partizioni MBR: 4 voci da 16 byte, a partire da `+0x1BE`. Si usa la prima partizione con un tipo tra `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, varianti LBA), con `LBA ≠ 0`, numero di settori ≠ 0, inizio dentro il file e settore di avvio FAT valido |
| Altrimenti | Il volume inizia dal settore 0 («superfloppy») |

**Voce di partizione MBR (16 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 1 | flag di avvio | |
| +1 | 3 | CHS di inizio | Tipicamente `01 01 00`. |
| +4 | 1 | tipo | Vedi sopra. |
| +5 | 3 | CHS di fine | Tipicamente `FE FF FF`. |
| +8 | 4 | LBA di inizio | In settori da 512 byte. |
| +12 | 4 | numero di settori | |

**Settore di avvio FAT**

| Offset | Dimensione | Campo | Valori ammessi |
|---|---|---|---|
| +0x0B | 2 | byte per settore | potenza di due, 512…4096 |
| +0x0D | 1 | settori per cluster | potenza di due, 1…128 |
| +0x0E | 2 | settori riservati | non 0 |
| +0x10 | 1 | numero di FAT | 1…4 |
| +0x11 | 2 | voci della radice | FAT12/16 — non 0; FAT32 — 0 |
| +0x13 | 2 | settori in totale (16 bit) | esattamente uno dei due campi (16 bit o 32 bit) non è 0 |
| +0x16 | 2 | settori per FAT (FAT12/16) | 0 — è FAT32 |
| +0x20 | 4 | settori in totale (32 bit) | |
| +0x24 | 4 | settori per FAT (FAT32) | non 0; `settori × byte × 8` non superiore a `2^32` |
| +0x2A | 2 | versione (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, copia di riserva del settore di avvio (FAT32) | minore dei riservati |
| +0x1FE | 2 | `55 AA` | obbligatorio |

Inizio dei dati: `riservati + FAT × settori per FAT + radice (32 × voci / byte per settore)`. Il tipo di FAT si determina dal numero di cluster. I nomi brevi 8.3 sono memorizzati in CP866 (vedi [TRD](#nomi-e-codifica-cp866)).

**Disposizione tipica della scheda per Next**

| Cosa | Valore |
|---|---|
| MBR | Una voce di partizione: inizio LBA 63, fino alla fine della scheda. Tipo `0x0C` (FAT32 LBA) da 512 MB, `0x0E` (FAT16 LBA) sotto. CHS di inizio `01 01 00`, di fine `FE FF FF`. Firma `55 AA`. |
| Partizione | FAT32 da 512 MB, altrimenti FAT16, etichetta `ZXNEXT`. |
| Campi «geometria» del settore di avvio | `+0x18` = 63 settori per traccia, `+0x1A` = 255 testine, `+0x1C` (4 byte) = 63 settori nascosti (offset della partizione); in FAT32 lo stesso nel settore di avvio di riserva (settore 6 della partizione). |

## HDF

| Dove si usa | |
|---|---|
| Computer | ZX Spectrum con divIDE, ZXATASP; +3e con IDE |
| Macchine e DOS | Dischi IDE: divIDE, ZXATASP, +3e (IDEDOS); volume FAT (esxDOS, DivIDE, DivMMC) |
| Emulatori e utility | RAMsoft HDF per IDE negli emulatori (Fuse, ZEsarUX, EightyOne), hdfmonkey |

Immagine di disco rigido IDE della famiglia RS-IDE (Ramsoft RealSpectrum; la scrivono Fuse, ZEsarUX, EightyOne, hdfmonkey): intestazione e settori del disco IDE in sequenza.

**Intestazione (`0x80` byte; numeri little-endian)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 7 | firma | `RS-IDE` e `0x1A`. |
| +0x07 | 1 | revisione | BCD: `0x10` (1.0) o `0x11` (1.1). |
| +0x08 | 1 | flag | Bit 0: è salvato solo il byte basso di ogni parola da 16 bit (settori «a metà», interfacce a 8 bit). |
| +0x09 | 2 | offset dei dati | Di solito `0x80`; da `0x80` alla dimensione del file. |
| +0x0B | 11 | riservato | |
| +0x16 | 106 (`0x6A`) | inizio della risposta ATA `IDENTIFY DEVICE` | Parole 0…52. |

**Parole di IDENTIFY**

| Parole | Cosa |
|---|---|
| 1 | Cilindri |
| 3 | Testine |
| 6 | Settori per traccia |
| 10–19 | Numero di serie |
| 27–46 | Modello (stringhe ATA: nella parola i caratteri sono scambiati, riempite con spazi) |

**Contenuto.** I dati del disco da `offset dei dati`: volume FAT (esxDOS, DivIDE, DivMMC; MBR con partizione FAT oppure FAT senza MBR, vedi [SD image](#sd-image)) o disco +3e IDEDOS.

**Intestazione tipica di una nuova immagine**

| Campo | Valore |
|---|---|
| revisione | `0x11` |
| flag | 0 |
| offset dei dati | `0x80` |
| IDENTIFY parola 0 | `0x0040` |
| parola 1 (cilindri) | `settori / (16 × 63)`, da 1 a 16 383 |
| parola 3 (testine) | 16 |
| parola 6 (settori per traccia) | 63 |
| parola 47 | 1 |
| parola 49 | `0x0200` |

### +3e IDEDOS

Tabella delle partizioni del +3e (ResiDOS, `idedos.h`, idedosfs).

**Dove si trova la tabella**

| Parametro | Valore |
|---|---|
| Ricerca | Tra i primi 64 settori del disco una voce il cui nome è `PLUSIDEDOS` (16 caratteri, riempito con spazi) e di tipo 1 |
| Inizio del sistema | Cilindro 0, testina 0, settore 1 oppure testina 1 (nel settore zero dell'MBR, «extended IDEDOS») |
| Dimensione del settore | 512 byte |
| Dimensione del settore 256 | Nei dischi «a metà» (flag dell'intestazione) e nei dischi in cui dopo ogni byte c'è uno zero («interleaved», interfaccia a 8 bit senza flag) |

**Voce della tabella (64 byte)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x00 | 16 | nome | |
| +0x10 | 1 | tipo | 0 — voce libera. |
| +0x11 | 2 | cilindro iniziale | |
| +0x13 | 1 | testina iniziale | |
| +0x14 | 2 | cilindro finale | |
| +0x16 | 1 | testina finale | |
| +0x17 | 4 | settore logico massimo | Per la partizione di sistema — dimensione della tabella in settori meno 1. |
| +0x20 | 32 | dati secondo il tipo | Vedi sotto. |

**Dati della partizione di sistema (da `+0x20` della voce)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0x20 | 2 | cilindri | |
| +0x22 | 1 | testine | Non 0 |
| +0x23 | 1 | settori per traccia | Non 0 |
| +0x24 | 2 | settori per cilindro | |
| +0x26 | 2 | numero massimo di partizione | |

Numero di voci: `min(numero massimo + 1, dimensione della tabella / 64, 4096)`. La partizione inizia dal settore `(cilindro × testine + testina) × settori per traccia`; la lunghezza — fino alla (cilindro, testina) finale inclusa.

**Tipi di partizione**

| Tipo | Nome | Tipo | Nome |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | altro | Other |

I tipi `0xFE` e superiori sono riservati.

**Blocco dei parametri +3DOS (XDPB, da `+0x20` della voce)**

| Offset | Dimensione | Campo | Descrizione |
|---|---|---|---|
| +0 | 2 | SPT | Record da 128 byte per traccia. |
| +2 | 1 | BSH | Scorrimento del blocco: dimensione del blocco `128 << BSH`; ammesso 3…7. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Maschera dell'extent. |
| +5 | 2 | DSM | Numero massimo di blocco; blocchi `DSM + 1`. |
| +7 | 2 | DRM | Numero massimo di voce di directory. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Blocchi della directory = numero di uno iniziali della parola `AL0·256 + AL1`; non 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Tracce riservate. |
| in seguito | | PSH, PHM | |

**Condizioni del blocco dei parametri**

| Condizione | Valore |
|---|---|
| `SPT` | Non 0 |
| `DRM + 1` | Non superiore a `blocchi della directory × dimensione del blocco / 32` |
| `DSM` | Non inferiore ai blocchi della directory |
| Tracce e blocchi riservati | `OFF × SPT × 128 + blocchi × dimensione del blocco` stanno nella partizione e nel disco |

**Directory.** Voci da 32 byte — come CP/M (vedi [DSK](#dsk)): utente (oltre 15 — non è un file), nome, estensione, extent, S1, S2, RC, blocchi (byte, e con 256 blocchi o più — parole, 8 per voce). I file hanno intestazioni PLUS3DOS e AMSDOS, come su [DSK](#dsk).

---

# Indice di checksum e codifiche

| Tema | Dove è descritto |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, blocco della ROM | [TAP](#tap) |
| UDI: CRC-32, tre varianti | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| BS-DOS FAT | [MBD, MBH](#mbd-mbh) |
| Intestazioni +3DOS e AMSDOS | [DSK](#dsk) |
| File IS-DOS | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| MDOS FAT (nessuna checksum) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 e ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| Codifica CP866 | [TRD](#nomi-e-codifica-cp866) |
