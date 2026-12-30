# Formati supportati da Spectrum Navigator

Per ogni formato: che cos'è, com'è organizzata l'immagine e che cosa può farne SN.

- **Lettura**: l'immagine si apre come una cartella (Enter), i file si possono visualizzare (F3) e copiare all'esterno (F5).
- **Scrittura**: nell'immagine si possono copiare file, eliminarli, rinominarli, modificare i parametri (F4) e l'etichetta (Alt+L).
- **Creazione**: un'immagine vuota si crea con F2.

Il tipo di immagine viene determinato dal contenuto; l'estensione è solo un suggerimento.

La struttura byte per byte di ogni formato (intestazioni, directory, checksum) è in [formats-spec.it.md](formats-spec.it.md).

## Tabella riassuntiva

| Formato | Sistema | Lettura | Scrittura | Creazione |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, file singolo | ✅ | — | — |
| [FDI](#fdi) | TR-DOS, IS-DOS | ✅ | ✅ TR-DOS | — |
| [FDD](#fdd) | TR-DOS (Scorpion) | ✅ | ✅ | — |
| [UDI](#udi) | TR-DOS, IS-DOS | ✅ | — | — |
| [TD0](#td0) | TR-DOS, IS-DOS | ✅ | — | — |
| [TAP](#tap) | nastro | ✅ | ✅ | ✅ |
| [TZX](#tzx) | nastro | ✅ | ✅ | ✅ |
| [PZX](#pzx) | nastro (Perfect ZX Tape) | ✅ | ✅ | ✅ |
| [CSW](#csw) | nastro (Compressed Square Wave) | ✅ | — | — |
| [WAV](#wav) | nastro (registrazione sonora) | ✅ | — | — |
| [MDR](#mdr) | ZX Microdrive | ✅ | ✅ | ✅ |
| [DSK](#dsk) | +3DOS, CPC | ✅ | ✅ | ✅ |
| [D80, D40](#d80-d40) | Didaktik MDOS | ✅ | ✅ | ✅ |
| [MBD, MBH](#mbd-mbh) | MB-02 BS-DOS | ✅ | ✅ | ✅ |
| [MGT](#mgt) | +D / DISCiPLE | ✅ | ✅ | ✅ |
| [SAD, DSK, MGT (SAM)](#sam-coupé) | SAM Coupé | ✅ | ✅ | ✅ |
| [IMG (QL)](#dischetti-ql) | Sinclair QL | ✅ | ✅ | ✅ |
| [MDV](#mdv) | QL Microdrive | ✅ | ✅ | ✅ |
| [WIN](#qxlwin) | QL, disco rigido | ✅ | ✅ | ✅ |
| [IS-DOS](#is-dos) | IS-DOS | ✅ | — | — |
| [OPD](#opd) | Opus Discovery | ✅ | ✅ | ✅ |
| [KDI](#kdi) | Kempston Disk Interface | ✅ | ✅ | ✅ |
| [NEX](#nex) | ZX Spectrum Next | ✅ | — | — |
| [SPG](#spg) | TS-Config | ✅ | — | — |
| [Z80, SLT, SNA, SNX, SP, SZX](#snapshot) | snapshot della memoria | ✅ | — | — |
| [P, Z81, O](#zx81-e-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#cartucce) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#immagini-di-schede-sd) | scheda SD, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | disco rigido IDE: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archivio | ✅ | ✅ immagini all'interno | — |
| [TAR](#tar) | archivio | ✅ | — | — |
| [7Z](#7z) | archivio | ✅ | — | — |
| [RAR](#rar) | archivio | ✅ | — | — |

---

## TR-DOS

Comune a tutte le immagini TR-DOS:
- Colonne: nome (8 caratteri), tipo, inizio, lunghezza, settori.
- F4 modifica nome, tipo e parametri, F9 — nome e tipo, Alt+L — l'etichetta (11 caratteri, TR-DOS ne mostra 8).
- Sul PC i file vengono copiati come Hobeta (`name.$c`), con Alt+F5 — come dati grezzi.
- Dal PC: Hobeta secondo la propria intestazione, gli altri file a blocchi fino a 255 settori.

### TRD

Dump byte per byte di un disco Beta Disk senza alcuna struttura di servizio.
- Settori da 256 byte, 16 per traccia, i lati si alternano: traccia 0 lato 0, traccia 0 lato 1 e così via. Un disco completo 80×2 occupa 655.360 byte, il file può essere più corto.
- La directory occupa la traccia 0, settori 1–8: 128 voci da 16 byte (nome, tipo, inizio, lunghezza, settori, primo settore e traccia).
- Settore di sistema 9: primo settore libero, tipo di disco, numero di file, settori liberi, etichetta.

SN sa fare: lettura, scrittura, creazione (80 o 40 tracce). Alt+C azzera i settori inutilizzati, Alt+P compatta il disco e ritaglia il file (entrambi i comandi sono anche nel menu Files). F7 compatta i file senza spazi vuoti.

### SCL

Archivio di file TR-DOS senza spazio vuoto.
- Firma `SINCLAIR`, numero di file, intestazioni da 14 byte (come una voce della directory TRD senza settore e traccia).
- Poi i dati dei file in settori interi e 4 byte con la somma di tutti i byte precedenti.

SN sa fare: lettura, scrittura, creazione di un archivio vuoto. Un SCL danneggiato si apre solo in lettura.

### Hobeta

Un singolo file TR-DOS con un'intestazione di 17 byte: nome, tipo, inizio, lunghezza, lunghezza in settori e checksum. Il tipo di file finisce nell'estensione (`.$c`, `.$b`).

SN copia Hobeta nelle immagini e da esse; Alt+R su un file del PC trasforma Hobeta in file grezzo e viceversa.

### FDI

Immagine dell'emulatore UKV Spectrum Debugger.
- Intestazione `FDI`, numero di cilindri e lati, offset del testo e dei dati.
- Per ogni traccia — un elenco di settori: C, H, R, N, flag CRC e offset dei dati. Per questo FDI memorizza numeri e dimensioni di settore non standard.

SN sa fare: lettura e scrittura di un disco TR-DOS. Se nel settore 9 c'è un'etichetta TR-DOS ma i dati del disco sono corrotti (dischi di avvio con formato proprio), l'immagine si apre solo in lettura. Un disco IS-DOS in FDI si apre come [IS-DOS](#is-dos).

### FDD

Immagine Scorpion/MOA con la firma `SPM DISK`. Nell'intestazione c'è il numero di tracce, poi una tabella delle tracce e le intestazioni dei settori con gli indirizzi dei loro dati.

SN sa fare: lettura e scrittura.

### UDI

Ultra Disk Image dall'emulatore Unreal Speccy.
- Firma `UDI!`, dimensione del file, numero di cilindri e lati.
- Le tracce sono memorizzate come flusso grezzo di byte MFM, come le vede il controller VG93, con una mappa dei byte di sincronizzazione. In fondo CRC32.

SN trova i settori dai loro indirizzi di marcatura e legge il disco come TR-DOS o IS-DOS. Solo lettura. Di un settore di qualsiasi dimensione si prendono i primi 256 byte, come fa TR-DOS. I dischi protetti, i dischi CP/M e i dischi PC senza directory non si aprono. La variante compressa `udi!` non è supportata (tra i campioni non ce ne sono).
Il checksum viene verificato: CRC32 standard o la variante di Unreal Speccy (valore iniziale 0). Una mancata corrispondenza non impedisce di aprire l'immagine, ma nel riepilogo e in Ctrl+L compare «CRC error». Molti campioni dalla rete memorizzano un CRC che non coincide con nessuna delle due varianti, quindi la segnalazione non indica sempre un danneggiamento dei dati. Un disco IS-DOS in UDI si chiama «IS-DOS disk (UDI)».

### TD0

Immagine del programma Teledisk (Sydex).
- `TD` — senza compressione, `td` — con compressione LZHUF dopo un'intestazione di 12 byte.
- Può contenere un commento. I dati dei settori sono memorizzati così come sono, come ripetizione di un modello di 2 byte o compressi con RLE.

SN legge entrambi i tipi e mostra il disco come TR-DOS o IS-DOS (per IS-DOS il riepilogo riporta «TD0»). Solo lettura. Se l'immagine è troncata, vengono lette le tracce rimaste. Vengono controllati i CRC di intestazione, commento, tracce e settori; una mancata corrispondenza non impedisce di aprire l'immagine, ma produce «CRC error» nel riepilogo e in Ctrl+L. Il disco «More Mandy» (settore di avvio `18 05`, settori da 512 byte) non è IS-DOS ma un formato proprio, e non si apre.

---

## Nastri

### TAP

Catena di blocchi: 2 byte di lunghezza, un flag (`#00` intestazione, `#FF` dati), i dati e un checksum XOR. L'intestazione della ROM è di 17 byte: tipo, nome (10), lunghezza, parametri 1 e 2.

SN mostra i blocchi con le loro intestazioni: nome, tipo, inizio, lunghezza. Lettura, scrittura, creazione di un nastro vuoto.

### TZX

Copia esatta di una cassetta: firma `ZXTape!` + `#1A`, versione, poi blocchi con un identificatore di un byte.
- I blocchi standard (`#10`) funzionano come in TAP.
- Un file in blocchi turbo (`#11`: un'intestazione della ROM e dati della lunghezza indicata) appare come un file normale, i suoi dati come riga `Turbo data`: F3, F5 e la rinomina funzionano come in TAP.
- Gli altri (turbo, pausa, testo, ecc.) vengono copiati solo in un altro TZX, sul PC — come TZX di un solo blocco.
- I blocchi di controllo (gruppo, salto, ciclo, chiamata, selezione) non vengono copiati.

Lettura, scrittura, creazione di un nastro vuoto.

### PZX

Il nastro Perfect ZX Tape (Patrik Rak, versione 1.0): blocchi con un tag di quattro lettere, una dimensione a 32 bit e i dati. `PZXT` è l'intestazione con titolo e informazioni, `PULS` impulsi, `DATA` bit come sequenze di impulsi, `PAUS` una pausa, `BRWS` un punto di scorrimento, `STOP` un arresto del nastro.
- Un file a velocità ROM (un `PULS` pilota, un `DATA` con gli impulsi della ROM 855 e 1710, un `PAUS`) è mostrato come una riga, come un blocco TAP: un'intestazione con nome, tipo, inizio e lunghezza, poi i dati. F3, F5, F6 (rinomina di un'intestazione), F8 funzionano come in TAP.
- Ogni altro blocco (`PULS`, un `DATA` con altri impulsi, `PAUS`, `BRWS`, `STOP`, uno sconosciuto) è una riga a sé. Si copia solo in un altro PZX, sul PC come un PZX di un solo blocco. La prima riga (`PZXT`) non si può eliminare.
- Un file PZX dal PC è copiato in un PZX blocco per blocco; i file di TAP e di altre immagini entrano come file: un'intestazione e un blocco dati con un pilota di 8063 e 3223 impulsi, una coda di 945 T e una pausa di un secondo.

Lettura, scrittura, creazione di un nastro vuoto (F2).

### CSW

Un nastro registrato come lunghezze degli impulsi (Compressed Square Wave, Ramsoft, versioni 1 e 2; compressione RLE e Z-RLE).
- SN trova negli impulsi i blocchi salvati dalla ROM e li mostra come righe, come in TZX: un'intestazione con nome, tipo, inizio e lunghezza, poi i dati. La velocità del registratore può differire da quella normale. F3 e F5 funzionano come in TAP.
- Il blocco di un caricatore turbo con il tono pilota della ROM e il checksum corretto diventa un blocco turbo TZX (`#11`). Il resto del segnale (altri caricatori, protezioni, punti danneggiati) è una riga `CSW`. Si copia solo in un TZX, come blocco `#18` con gli stessi impulsi, e sul PC come TZX di un solo blocco.
- Il silenzio tra i blocchi non è mostrato come riga: diventa la pausa del blocco precedente.
- Un file CSW del PC si copia in un TZX blocco per blocco, nelle altre immagini come file.

Sola lettura.

### WAV

Registrazione sonora di un nastro: PCM a 8, 16, 24 e 32 bit o float a 32 bit, da 8000 Hz, fino a 128 MB.
- SN trasforma il suono in impulsi e vi cerca i blocchi come in CSW: righe, F3, F5 e copia sono uguali. Ronzio, zero spostato, registrazione debole e velocità imprecisa non disturbano; forti distorsioni e interruzioni danno un blocco con checksum errato.
- Di una registrazione stereo si prende il canale che si legge meglio.
- Un WAV senza alcun blocco di nastro resta un file normale. I nastri di ZX81 e di altri computer non vengono riconosciuti.

Sola lettura.

---

## MDR

Cartuccia ZX Microdrive (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 settori da 543 byte e un byte di protezione dalla scrittura, in tutto 137.923 byte. Si aprono anche file più corti e file senza questo byte.
- Settore: intestazione con il numero e il nome della cartuccia, descrittore del record, 512 byte di dati, checksum.

SN mostra i file come su nastro: nome (10), tipo P N C B, `#` — file PRINT (OPEN #), `?` — file danneggiato. Il nome della cartuccia è l'etichetta.
- Scrittura: copia, F4, F9, eliminazione (come ERASE), Alt+L. I checksum vengono ricalcolati.
- F2 crea una cartuccia vuota come fa FORMAT.
- Solo lettura se c'è un file danneggiato, è attiva la protezione dalla scrittura o la cartuccia non è mai stata formattata.

---

## DSK

Immagine di un disco ZX Spectrum +3 (e Amstrad CPC): CPCEMU (`MV - CPCEMU`) o Extended (`EXTENDED CPC DSK`).
- Un blocco di informazioni sul disco, poi prima di ogni traccia un `Track-Info` con l'elenco dei settori: C, H, R, N, ST1, ST2, in Extended — la lunghezza reale.
- Disco +3 standard: 40 tracce × 9 settori × 512 byte, file system +3DOS (come CP/M). I file hanno un'intestazione `PLUS3DOS` di 128 byte.

SN mostra `NOME.EST`, tipo, inizio, lunghezza, utente. F4 modifica l'intestazione +3DOS. Sul PC — Hobeta (fino a 65.280 byte) o, con Alt+F5, un file con intestazione PLUS3DOS. I file CPC con intestazione AMSDOS vengono mostrati con il tipo A.
- Solo lettura: un disco con una disposizione delle tracce non standard, una directory con trappole di protezione dalla copia, un record dei parametri del disco corrotto.
- F2 crea un disco +3 vuoto (173 KB).

---

## D80, D40

Dischi Didaktik 80/40 con il sistema MDOS.
- Dump grezzo: settori da 512 byte, 9 per traccia, 2 lati, i lati si alternano. D40 è da 360 KB, D80 da 720 KB.
- Settore di avvio: formato, etichetta, `SDOS`. Poi una FAT a 12 bit (una voce per settore logico), una directory di 128 voci, dati dal settore 14.

SN mostra nome (10), tipo, inizio, lunghezza, riga di avvio automatico. F4 modifica tipo e parametri, F9 — nome e tipo. Lettura, scrittura, creazione (l'etichetta è il nome dell'immagine). Un disco troncato a una dimensione inferiore alla propria disposizione si apre solo in lettura.

---

## MBD, MBH

Sistema BS-DOS del controller MB-02 (e MB-03).
- Settori da 1024 byte, numerati da 0 nell'ordine dell'immagine.
- `.mbd` è un dischetto. `.mbh` è un disco rigido: una serie di slot da 2 MB, ciascuno un disco `.mbd` completato con `#FF`.

SN mostra le cartelle all'interno dell'immagine (Enter, `<<` per salire), su un disco rigido — prima i suoi dischi.
- Scrittura: F4 tipo e parametri, F9 (nome della cartella fino a 26 caratteri), F7 nuova cartella, F8 elimina una cartella con tutto il suo contenuto.
- Le cartelle vengono copiate in entrambe le direzioni (PC, SD, un altro MBD).
- Un `.mbh` superiore a 32 MB viene letto e scritto in loco, un disco da 2 MB alla volta.
- F2 crea un dischetto MBD vuoto (1,8 MB) o un disco rigido MBH di 1, 2, 4, 8, 10 o 16 di tali dischi (predefinito 10, cioè 20 MB, come `formatted_hdd.mbh` di Unreal Speccy). Tutti i dischi hanno come etichetta il nome del file, ognuno ha un proprio identificatore.

---

## MGT

Dischi +D e DISCiPLE (G+DOS).
- 819.200 byte: 80 tracce × 2 lati × 10 settori × 512 byte, i lati si alternano.
- La directory si trova sulle tracce 0–3 del lato 0: 80 voci da 256 byte.
- Ogni settore di file contiene 510 byte di dati e un collegamento al settore successivo. Non esiste una tabella di allocazione: l'occupazione si ricava dalle mappe dei settori da 195 byte nelle voci della directory.

SN mostra nome (10), tipo (P N C B S, Z — snapshot, `*` — altro), inizio, lunghezza, riga. F4, F9, copia come su nastro. SCREEN$ diventa Code. Gli snapshot e gli altri tipi vengono copiati così come sono solo sul PC e in altri MGT. Creazione: un disco vuoto da 800 KB senza etichetta.

---

## SAM Coupé

Dischi SAM Coupé (SAMDOS, MasterDOS): disposizione come in MGT.
- `.mgt` e `.dsk` da 800 KB — dump grezzo.
- `.sad` — immagine di SimCoupé: firma `Aley's disk backup`, geometria, poi i settori.
- DSK Extended. Tutte le varianti possono essere compresse con gzip.

I file SAM (SAM BAS, SAM CODE, SAM SCR$, ecc.) vengono copiati sul PC senza l'intestazione di 9 byte (`name.samcode`), nei dischi MGT — così come sono, nelle altre immagini non vengono copiati. L'immagine viene salvata nel proprio formato e in questo processo il gzip viene rimosso. Un DSK Extended con tracce strane o mancanti si apre solo in lettura. Creazione: SAD e DSK semplice da 800 KB.

---

## Sinclair QL

### Dischetti QL

File `.img` con la firma `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) o `QL5B` (HD, 1440 KB).
- Settore 0: etichetta, numero di settori liberi e totali, geometria e tabella di allocazione dei settori logici per tracce (come in qltools).

SN mostra nome (36), tipo (DAT, EXE, REL, DIR), lunghezza, area dati.
- F4 tipo e area dati, F9, Alt+L.
- Sul PC i file EXE e REL vanno con un'intestazione Q-emuLator. Dal PC il tipo viene ripristinato da questa intestazione o dalla coda XTcc.
- I file dello Spectrum vengono messi su un disco QL come dati (`game.$c` → `game_c`).
- Un disco con una directory di secondo livello si apre solo in lettura.
- Creazione: un dischetto da 720 KB.

### MDV

Cartuccia QL Microdrive nel formato QLay (anche MAME, sQLux, Q-emuLator): 255 record da 686 byte, uno per settore. Il record contiene un'intestazione del settore con il nome della cartuccia, un'intestazione del blocco, 512 byte di dati e i checksum.

Funziona come un dischetto QL. I checksum vengono conservati. Creazione: una cartuccia vuota.

### QXL.WIN

Disco rigido QL con il file system QLWA (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Gruppi di settori da 512 byte.
- Settore 0: `QLWA`, nome del volume (20), geometria, numero di gruppi, gruppi liberi, directory radice. Poi la tabella dei collegamenti dei gruppi.

SN mostra le cartelle (directory di secondo livello) e scrive come SMSQ/E: copia con cartelle, F7, F9 (rinomina una cartella insieme al suo contenuto), F8, F4, Alt+L.
- Un disco fino a 32 MB viene tenuto in memoria, uno più grande viene letto e scritto in loco.
- Un disco danneggiato (un gruppo in due catene, una catena dei liberi corrotta, cartelle troppo annidate) si apre solo in lettura.
- Creazione: dimensione da 1 a 64 MB (in un'immagine SD fino a 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum e ATM).
- In FDI: settori da 1024 byte, 5 per traccia, il settore di avvio inizia con `18 5E`.
- In IMG: blocchi consecutivi (sv_image.com, partizione di disco rigido).
- Anche in UDI e TD0.
- File system: mappa dei blocchi liberi, directory con cartelle, le voci hanno data, attributi e checksum.

SN mostra le cartelle, i file eliminati (come eliminati), lo spazio libero secondo la mappa. Colonne: `Nome.Est`, T (C — codice con indirizzo di caricamento), inizio, lunghezza, data. Ctrl+L su un file: data, attributi, verifica del checksum. Solo lettura.
- Sul PC e in SD file e cartelle vengono copiati come byte grezzi con nomi cp866.
- Nelle altre immagini Spectrum arriva solo il codice con indirizzo di caricamento (come CODE).

---

## OPD

Dischi Opus Discovery (Opus Supplies, 1984), anche `.opu`.
- Settori grezzi da 256 byte, 18 per traccia, senza intestazione. Varianti: 40 × 1 (184.320 byte), 80 × 1 (368.640), 80 × 2 (737.280).
- Il settore 0 è quello di avvio: `18 05`, numero di tracce, settori, flag (bit 4 — due lati).
- I settori logici seguono quello di avvio lungo tutte le tracce del lato 0, poi del lato 1. Nel file immagine i lati di ogni traccia sono affiancati.
- La directory parte dal settore logico 0: voci da 16 byte (byte nell'ultimo settore − 1, primo e ultimo settore, nome 10). La voce 0 è il disco stesso e la sua etichetta.
- Un file occupa un'area contigua, non c'è alcuna bitmap. I file da BASIC iniziano con un'intestazione di 7 byte (tipo, lunghezza, parametri 1 e 2).

- La directory è memorizzata in modo compatto e nell'ordine dei settori: disco, file, marcatore di fine (ultimo settore `#FFFF`, nel campo del primo settore — il numero di settori del disco). Lo spazio libero sono gli intervalli tra i file.

SN mostra nome, tipo (P N C B, D — dati senza intestazione), inizio, lunghezza, riga di avvio automatico. Ctrl+L — i settori del file. La copia verso l'esterno è come per i file di nastro, i dati senza intestazione — come byte grezzi (`name.$d!`).
- Scrittura, come nella ROM di Opus: un nuovo file va all'inizio del più grande intervallo libero; se non ci sta — «disco pieno». L'eliminazione (F8) rimuove la voce e compatta la directory. F6 rinomina, F4 modifica tipo e parametri, Alt+L — l'etichetta, F7 compatta i file senza spazi vuoti. I nomi sul disco non si ripetono.
- Un disco che dopo i file ha nella directory dati spazzatura si apre solo in lettura.
- Se il primo settore della directory (la voce del disco e fino a 15 file) è sovrascritto da una copia del settore di avvio (Scene+ 056), il disco si apre solo in lettura: la directory viene letta dal secondo settore, l'etichetta è presa dal marcatore di fine e la perdita è segnalata nel riepilogo.
- I file senza intestazione (testo Tasword, PRINT#, impostazioni, listati BASIC) hanno tipo D — non è un errore: nei campioni non esiste un'altra variante di intestazione.
- Creazione: 40 × 1, 80 × 1 o 80 × 2 tracce, l'etichetta è il nome del file. Il settore di avvio è preso da dischi reali.

---

## KDI

Dischi Kempston Disk Interface (noti anche come Sandy DISCO / FDD; il DOS si chiama KDOS; i dischi Watford SP-DOS hanno la stessa struttura). Non è stata trovata alcuna descrizione del formato: le regole sono state ricostruite da quattro campioni (dischi di giochi KDOS, il manuale di Sandy DISCO, un disco SP-DOS) e concordano su tutti.
- Contenitore — Extended DSK (creato da SAMdisk, HxCFloppyEmu): 80 tracce, 2 lati, 10 settori da 512 byte, numeri di settore R = 0…9 (da zero), C — traccia, H — lato. Dopo le 80 tracce possono essercene di extra (83 in un campione).
- Blocco — 1024 byte, due settori. I blocchi sono numerati per lati di traccia: la traccia t, lato s contiene i blocchi (2t + s) × 5 … +4, il blocco 5i + k — i settori 2k e 2k + 1 di quel lato della traccia. 800 blocchi in tutto.
- Directory — traccia 20, lato 0 (blocchi 200…204). Il settore 0 è il record del disco: etichetta dal byte 3, geometria da 0x1B (`A5 32 50 09 01 …`) e mappa di bit dei blocchi da 0x60 (100 byte, il bit 0 del primo byte — blocco 0, uno significa occupato; i bit oltre il blocco 800 sono impostati). Su tutti i campioni la mappa coincide con i blocchi dei file più i blocchi della directory (sul disco SP-DOS anche i blocchi 0…9 — area di sistema).
- Settori 1…9 — voci da 32 byte (16 per settore, 144 in tutto). La formattazione riempie la directory con il byte `A5`; una voce inutilizzata è tutta `A5`. Voce di file: `00 00`, tipo (0 programma, 1 array numerico, 2 array di caratteri, 3 codice), nome 10 byte, lunghezza (parola), parametro 1 (riga di avvio automatico del programma o indirizzo del codice), parametro 2 (lunghezza del programma senza variabili), 3 zeri, numero di blocchi (byte), primo blocco (parola).
- File — blocchi consecutivi (tutti i 131 file dei campioni; non c'è una voce per l'elenco dei blocchi), senza intestazione; dati — i primi `lunghezza` byte, il resto dell'ultimo blocco è zero. Un nuovo file KDOS occupa il **primo tratto adatto** libero della mappa: su K48 e SA_IN i file vanno nell'ordine della directory e dei blocchi, su K128 i loader di un blocco stanno nell'intervallo prima della directory (blocchi 189, 197…199), dove il file grande non entrava (è andato oltre la directory) — questo è il «primo tratto adatto». I file di SP-DOS non sono nell'ordine della directory.
- I blocchi liberi e la directory inutilizzata sono riempiti con `A5`; nell'intestazione di traccia EDSK il byte di riempimento è `E5`, GAP `0x52` (SAMdisk; `0x4E` per HxCFloppyEmu). Record del disco: `00 00 00`, etichetta, `00 00 00 80` da 0x10, zeri, `A5 32 50 09 01 00 00 20 03` da 0x1B, `A5` fino a 0x60, la mappa, `FF` fino a 0x100, da 0x100 — 144 byte, uno per posizione della directory: l'hash del nome, 0 — la posizione è libera. L'hash è dalla ROM K-DOS 2.1 (`$14D6`): `C = RLCA(byte XOR C)` sui 10 byte del nome, 0 sostituito da 1; per `AUTO` è `93`. È descritto nel loader di ZX-M8XXX (`disk-kdos.js`) e coincide su tutte le posizioni dei cinque campioni.
- Non chiarito: cosa significhino gli altri byte costanti del record del disco e della voce di file, e come siano memorizzati gli array (nei campioni non ce ne sono).

SN mostra nome, tipo (P N C B), inizio, lunghezza, riga di avvio automatico. Ctrl+L — l'etichetta, i blocchi liberi, i blocchi del file. La copia verso l'esterno e verso altre immagini — come file di nastro (programma con riga di avvio automatico, codice con indirizzo). F5 su un `.kdi` estrae i suoi file in un'altra immagine. L'immagine è riconosciuta dal contenuto anche in `.dsk`; un Extended DSK con altro contenuto si apre come prima.
- La scrittura e la creazione sono fatte secondo queste regole, **ma non verificate su un vero KDOS né negli emulatori** — qui non c'è modo di verificarlo. Un nuovo file va nel primo tratto libero della mappa che lo contiene (non ci sta — «disco pieno»; un file è al massimo di 65535 byte, cioè 64 blocchi), la voce — nella prima posizione della directory con byte zero nella tabella, lì viene scritto anche l'hash del nome (tutte le 144 occupate — «directory piena»); i nomi non si ripetono. L'eliminazione (F8), come in K-DOS, libera i blocchi, riempie la voce con `A5` e azzera il suo byte nella tabella; le altre voci non si spostano. F6 rinomina (l'hash viene ricalcolato), F4 modifica tipo e parametri, Alt+L — l'etichetta, F7 compatta i file (nell'ordine dei blocchi, la directory non cambia).
- Creazione (F2): disco 80 × 2, Extended DSK con creatore `SN`; le intestazioni di traccia e il record del disco coincidono con i campioni vuoti (etichetta — il nome del file, nella mappa sono occupati i blocchi 200…204, tutto il resto `A5`).

---

## Programmi e snapshot

### NEX

Programma ZX Spectrum Next (versioni 1.0–1.3).
- Intestazione di 512 byte: `Next`, versione, RAM, numero di banchi, schermate, SP, PC, tabella dei banchi.
- Poi la palette, le schermate di caricamento (Layer 2, ULA, LoRes, HiRes, HiCol), il codice Copper e i banchi da 16 KB.

SN mostra l'intestazione (F3) e le righe: intestazione, schermate, banchi. F5 copia le righe sul PC (`.bin`) o nelle immagini come CODE. Solo lettura.

### SPG

Programma TS-Config (`SpectrumProg`).
- Versione 1.x: intestazione di 1024 byte (nome, versione, data, PC, SP, pagina, frequenza del processore, fino a 256 descrizioni di blocchi), poi blocchi compressi con MegaLZ o Hrust oppure non compressi.
- Versione 0.x (plugin di Wild Commander): intestazione di 512 byte.

SN mostra l'intestazione e i blocchi (pagina, indirizzo, lunghezza, compressione) e li decomprime durante la visualizzazione e la copia. Solo lettura.

### Snapshot

Istantanee della memoria e dei registri:
- **SNA**: 27 byte di intestazione e 49.152 byte, PC si trova sullo stack. La variante 128K aggiunge PC, la porta `7FFD`, il flag TR-DOS e gli altri banchi. **SNX** si apre come SNA.
- **Z80**: versioni 1 (intestazione di 30 byte, compressione RLE `ED ED n b`), 2 e 3 (intestazione aggiuntiva di 23, 54 o 55 byte, pagine a blocchi).
- **SZX** (ZX-State, Spectaculator): blocchi con tag, compressi con zlib.
- **SP** (VGASpec, un emulatore spagnolo): un'intestazione di 38 byte (`SP`, lunghezza e indirizzo del dump, registri, bordo, flag) e 48 KB di RAM da `#4000`.
- **SLT** (Super Level Loader): uno Z80 versione 2 o 3 il cui ultimo blocco è `00 00 00 SLT`, poi una tabella di voci (tipo, livello, lunghezza) e i loro dati. I livelli e la schermata di caricamento sono righe `level N`, `slt screen` (l'RLE dello Z80 viene tolto).

SN mostra le righe: registri (testo, SP dall'intestazione), schermo (banco 5 o 7 secondo la porta `7FFD`), pagine di RAM. F5: sul PC `registers.txt`, `screen.scr`, `page5_4000.bin`, nelle immagini — CODE all'indirizzo della pagina. Solo lettura.

### ZX81 e ZX80

Programmi ZX81 `.p` (e `.z81`) e ZX80 `.o`: variabili di sistema, BASIC, per ZX81 anche lo schermo, poi le variabili.

SN mostra la tabella delle variabili di sistema, il listato BASIC e il testo dello schermo. F5 li copia sul PC (`sysvars.bin`, `program.bin`, ecc.), nelle immagini Spectrum — come CODE dall'indirizzo 16393 (ZX81) o 16384 (ZX80). Solo lettura.

Nel listato ZX80 i codici `#40`–`#7F` e `#C0`–`#D2` (per i quali la ROM non ha caratteri né parole: è codice macchina dopo REM e tasti di controllo) sono mostrati con un punto `·` e non con `?`, perché `?` è un vero carattere con codice `#0F`.

### Cartucce

- **ROM**: cartuccia Interface 2, 16.384 byte, si collega al posto della ROM all'indirizzo 0.
- **DCK**: cartuccia Timex TC/TS 2068 (Warajevo). Blocchi: un'intestazione di 9 byte (banco DOCK, EXROM o HOME e il tipo di ciascun frammento da 8 KB), poi i dati dei frammenti.

SN mostra ROM come una sola riga, DCK — per frammenti con dati. F3 — informazioni e mappa dei banchi, F5 — sul PC o nelle immagini come CODE. Solo lettura.

---

## Supporti e archivi

### Immagini di schede SD

Dump settore per settore di una scheda (`.img`, `.mmc`, `.sd`) con una partizione FAT12, FAT16 o FAT32. Si usa con DivMMC (esxDOS) e ZX Spectrum Next.

SN apre la prima partizione FAT come una cartella e scrive direttamente nell'immagine: F5, F6, F7, F8, F9, con una domanda sulla sostituzione dei file con nomi coincidenti. Prima della scrittura l'immagine va chiusa nell'emulatore. Un'immagine SD o uno zip dentro un'immagine SD si apre solo in lettura da una copia. Creazione: una scheda da 512 MB a 32 GB.

### HDF

Immagine di un disco rigido IDE (RS-IDE; la scrivono Fuse, ZEsarUX, EightyOne, hdfmonkey). Intestazione di 128 byte: `RS-IDE` e `#1A`, la versione (1.0 o 1.1), i flag, l'offset dei dati (di norma `#80`), l'inizio della risposta ATA IDENTIFY (geometria, modello). Seguono i settori del disco.
- **FAT** (esxDOS, DivIDE, DivMMC): un MBR con una partizione FAT, o FAT senza MBR. L'immagine si apre come un'[immagine di scheda SD](#immagini-di-schede-sd): lettura, scrittura, F7, F8, F9. Creazione (F2): da 32 MB a 2 GB, un MBR e una partizione FAT16 (FAT32 da 512 MB).
- **+3e IDEDOS** (una tabella delle partizioni `PLUSIDEDOS` all'inizio del disco o dopo un MBR): le partizioni sono mostrate come cartelle; una partizione +3DOS (tipo 3) si apre e mostra i suoi file come [DSK](#dsk): nome, tipo, inizio, lunghezza, utente. F3 e F5 (verso il PC e verso altre immagini) funzionano. Sola lettura: SN non scrive nulla in un disco IDEDOS. Le partizioni di altri tipi (swap, FAT16, TR-DOS, ecc.) sono nell'elenco ma non si aprono.
- I dischi a 8 bit (il flag dell'intestazione — settori «dimezzati», o ogni byte seguito da un byte zero) sono letti come IDEDOS; SN non vi cerca FAT e non vi scrive nulla.
- Un disco oltre 32 MB è letto dove si trova, senza caricarlo in memoria. Ogni altro contenuto SN non lo apre e il messaggio indica la geometria dell'intestazione.

### ZIP

L'archivio si apre come una cartella di sola lettura. Un'immagine dentro l'archivio si apre per tutto, come di consueto, e le modifiche vengono salvate di nuovo nell'archivio, gli altri file non vengono toccati. Nei pannelli dei cataloghi (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC) archivi e immagini si aprono solo in lettura. I nomi in un archivio senza il flag UTF-8 vengono letti come CP866. Un file che l'archivio conserva con un errore (dimensione o CRC errati) viene mantenuto quando si copia da un catalogo, come fa 7-Zip, ed è indicato nel resoconto.

### TAR

Un archivio tar (ustar, GNU, PAX) si apre come una cartella, come [ZIP](#zip), ma tutto in sola lettura: anche le immagini al suo interno si aprono in sola lettura, SN non scrive nei tar. Un tar compresso (`.tar.gz`, `.tgz`) non si apre. Su zxart.ee una release in tar appare come una cartella con i suoi file.

### 7Z

Un archivio 7z (LZMA, LZMA2, PPMd, BZip2, Deflate) si apre come una cartella, come [TAR](#tar), tutto in sola lettura; un file viene estratto quando lo si legge. Un archivio con password non viene letto. Su zxart.ee una release in 7z appare come una cartella con i suoi file.

### RAR

Un archivio RAR (versioni da 1.5 a 5) si apre allo stesso modo di [7Z](#7z), tutto in sola lettura; lo estrae la libreria UnRAR integrata. Un archivio con password non viene letto.
