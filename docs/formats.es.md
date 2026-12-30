# Formatos compatibles con Spectrum Navigator

Para cada formato: qué es, cómo está organizada la imagen y qué puede hacer SN con ella.

- **Lectura**: la imagen se abre como una carpeta (Enter), los archivos se pueden ver (F3) y copiar al exterior (F5).
- **Escritura**: se pueden copiar archivos a la imagen, eliminarlos, renombrarlos y cambiar los parámetros (F4) y la etiqueta (Alt+L).
- **Creación**: una imagen vacía se crea con F2.

El tipo de imagen se determina por su contenido; la extensión es solo una pista.

La estructura byte a byte de cada formato (cabeceras, directorios, sumas de comprobación) está en [formats-spec.es.md](formats-spec.es.md).

## Tabla resumen

| Formato | Sistema | Lectura | Escritura | Creación |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, un solo archivo | ✅ | — | — |
| [FDI](#fdi) | TR-DOS, IS-DOS | ✅ | ✅ TR-DOS | — |
| [FDD](#fdd) | TR-DOS (Scorpion) | ✅ | ✅ | — |
| [UDI](#udi) | TR-DOS, IS-DOS | ✅ | — | — |
| [TD0](#td0) | TR-DOS, IS-DOS | ✅ | — | — |
| [TAP](#tap) | cinta | ✅ | ✅ | ✅ |
| [TZX](#tzx) | cinta | ✅ | ✅ | ✅ |
| [PZX](#pzx) | cinta (Perfect ZX Tape) | ✅ | ✅ | ✅ |
| [CSW](#csw) | cinta (Compressed Square Wave) | ✅ | — | — |
| [WAV](#wav) | cinta (grabación de sonido) | ✅ | — | — |
| [MDR](#mdr) | ZX Microdrive | ✅ | ✅ | ✅ |
| [DSK](#dsk) | +3DOS, CPC | ✅ | ✅ | ✅ |
| [D80, D40](#d80-d40) | Didaktik MDOS | ✅ | ✅ | ✅ |
| [MBD, MBH](#mbd-mbh) | MB-02 BS-DOS | ✅ | ✅ | ✅ |
| [MGT](#mgt) | +D / DISCiPLE | ✅ | ✅ | ✅ |
| [SAD, DSK, MGT (SAM)](#sam-coupé) | SAM Coupé | ✅ | ✅ | ✅ |
| [IMG (QL)](#disquetes-ql) | Sinclair QL | ✅ | ✅ | ✅ |
| [MDV](#mdv) | QL Microdrive | ✅ | ✅ | ✅ |
| [WIN](#qxlwin) | QL, disco duro | ✅ | ✅ | ✅ |
| [IS-DOS](#is-dos) | IS-DOS | ✅ | — | — |
| [OPD](#opd) | Opus Discovery | ✅ | ✅ | ✅ |
| [KDI](#kdi) | Kempston Disk Interface | ✅ | ✅ | ✅ |
| [NEX](#nex) | ZX Spectrum Next | ✅ | — | — |
| [SPG](#spg) | TS-Config | ✅ | — | — |
| [Z80, SLT, SNA, SNX, SP, SZX](#snapshots) | snapshots de memoria | ✅ | — | — |
| [P, Z81, O](#zx81-y-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#cartuchos) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#imágenes-de-tarjetas-sd) | tarjeta SD, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | disco duro IDE: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archivo comprimido | ✅ | ✅ imágenes dentro | — |
| [TAR](#tar) | archivo comprimido | ✅ | — | — |
| [7Z](#7z) | archivo comprimido | ✅ | — | — |
| [RAR](#rar) | archivo comprimido | ✅ | — | — |

---

## TR-DOS

Común a todas las imágenes TR-DOS:
- Columnas: nombre (8 caracteres), tipo, inicio, longitud, sectores.
- F4 cambia el nombre, el tipo y los parámetros, F9 — el nombre y el tipo, Alt+L — la etiqueta (11 caracteres, TR-DOS muestra 8).
- En el PC los archivos se copian como Hobeta (`name.$c`), con Alt+F5 — como datos en bruto.
- Desde el PC: Hobeta según su propia cabecera, los demás archivos en trozos de hasta 255 sectores.

### TRD

Volcado byte a byte de un disco Beta Disk sin ningún marcado de servicio.
- Sectores de 256 bytes, 16 por pista, las caras se alternan: pista 0 cara 0, pista 0 cara 1, etc. Un disco completo de 80×2 ocupa 655 360 bytes; el archivo puede ser más corto.
- El directorio ocupa la pista 0, sectores 1–8: 128 entradas de 16 bytes (nombre, tipo, inicio, longitud, sectores, primer sector y pista).
- Sector de sistema 9: primer sector libre, tipo de disco, número de archivos, sectores libres, etiqueta.

SN puede: leer, escribir, crear (80 o 40 pistas). Alt+C pone a cero los sectores no usados, Alt+P compacta el disco y recorta el archivo (ambos comandos también están en el menú Files). F7 compacta los archivos sin huecos.

### SCL

Archivo comprimido de archivos TR-DOS sin espacio vacío.
- Firma `SINCLAIR`, número de archivos, cabeceras de 14 bytes (como una entrada del directorio TRD sin sector ni pista).
- Después, los datos de los archivos en sectores completos y 4 bytes con la suma de todos los bytes anteriores.

SN puede: leer, escribir, crear un archivo vacío. Un SCL dañado se abre solo en lectura.

### Hobeta

Un único archivo TR-DOS con una cabecera de 17 bytes: nombre, tipo, inicio, longitud, longitud en sectores y suma de comprobación. El tipo de archivo pasa a la extensión (`.$c`, `.$b`).

SN copia Hobeta hacia las imágenes y desde ellas; Alt+R sobre un archivo del PC convierte Hobeta en archivo en bruto y viceversa.

### FDI

Imagen del emulador UKV Spectrum Debugger.
- Cabecera `FDI`, número de cilindros y caras, desplazamientos del texto y de los datos.
- Para cada pista, una lista de sectores: C, H, R, N, indicadores CRC y desplazamiento de los datos. Por eso FDI almacena números y tamaños de sector no estándar.

SN puede: leer y escribir un disco TR-DOS. Si en el sector 9 hay una etiqueta TR-DOS pero los datos del disco están corrompidos (discos de arranque con formato propio), la imagen se abre solo en lectura. Un disco IS-DOS en FDI se abre como [IS-DOS](#is-dos).

### FDD

Imagen Scorpion/MOA con la firma `SPM DISK`. La cabecera contiene el número de pistas, seguido de una tabla de pistas y de cabeceras de sector con las direcciones de sus datos.

SN puede: leer y escribir.

### UDI

Ultra Disk Image del emulador Unreal Speccy.
- Firma `UDI!`, tamaño del archivo, número de cilindros y caras.
- Las pistas se almacenan como un flujo MFM de bytes en bruto, tal como lo ve el controlador VG93, con un mapa de bytes de sincronización. Al final, CRC32.

SN encuentra los sectores por sus marcas de dirección y lee el disco como TR-DOS o IS-DOS. Solo lectura. De un sector de cualquier tamaño se toman los primeros 256 bytes, como hace TR-DOS. Los discos protegidos, los discos CP/M y los de PC sin directorio no se abren. La variante comprimida `udi!` no se admite (no hay ninguna entre las muestras).
La suma de comprobación se verifica: CRC32 estándar o la variante de Unreal Speccy (valor inicial 0). Una discrepancia no impide abrir la imagen, pero en el resumen y en Ctrl+L aparece «CRC error». Muchas muestras de la red almacenan un CRC que no coincide con ninguna de las variantes, por lo que la marca no siempre significa corrupción de datos. Un disco IS-DOS en UDI se denomina «IS-DOS disk (UDI)».

### TD0

Imagen del programa Teledisk (Sydex).
- `TD` — sin compresión, `td` — comprimido con LZHUF tras una cabecera de 12 bytes.
- Puede haber un comentario. Los datos de los sectores se almacenan tal cual, como repetición de un patrón de 2 bytes o comprimidos con RLE.

SN lee ambos tipos y muestra el disco como TR-DOS o IS-DOS (para IS-DOS el resumen dice «TD0»). Solo lectura. Si la imagen está truncada, se leen las pistas que se conservan. Se comprueban los CRC de la cabecera, del comentario, de las pistas y de los sectores; una discrepancia no impide abrir la imagen, pero produce «CRC error» en el resumen y en Ctrl+L. El disco «More Mandy» (sector de arranque `18 05`, sectores de 512 bytes) no es IS-DOS sino un formato propio, y no se abre.

---

## Cintas

### TAP

Cadena de bloques: 2 bytes de longitud, un indicador (`#00` cabecera, `#FF` datos), los datos y una suma de comprobación XOR. La cabecera de la ROM ocupa 17 bytes: tipo, nombre (10), longitud, parámetros 1 y 2.

SN muestra los bloques con sus cabeceras: nombre, tipo, inicio, longitud. Lectura, escritura, creación de una cinta vacía.

### TZX

Copia exacta de un casete: firma `ZXTape!` + `#1A`, versión y después bloques con un identificador de un byte.
- Los bloques estándar (`#10`) funcionan como en TAP.
- Un archivo en bloques turbo (`#11`: una cabecera de la ROM y datos de la longitud que indica) se muestra como un archivo normal, sus datos como una fila `Turbo data`: F3, F5 y el cambio de nombre funcionan como en TAP.
- Los demás (turbo, pausa, texto, etc.) se copian solo a otro TZX; en el PC, como un TZX de un solo bloque.
- Los bloques de control (grupo, salto, bucle, llamada, selección) no se copian.

Lectura, escritura, creación de una cinta vacía.

### PZX

La cinta Perfect ZX Tape (Patrik Rak, versión 1.0): bloques de una etiqueta de cuatro letras, un tamaño de 32 bits y datos. `PZXT` es la cabecera con el título y la información, `PULS` pulsos, `DATA` bits como secuencias de pulsos, `PAUS` una pausa, `BRWS` un punto de exploración, `STOP` una parada de la cinta.
- Un archivo a la velocidad de la ROM (un `PULS` de piloto, un `DATA` con los pulsos de la ROM 855 y 1710, un `PAUS`) se muestra como una fila, igual que un bloque TAP: una cabecera con nombre, tipo, inicio y longitud, y luego los datos. F3, F5, F6 (renombrar una cabecera), F8 funcionan como en TAP.
- Cualquier otro bloque (`PULS`, un `DATA` con otros pulsos, `PAUS`, `BRWS`, `STOP`, uno desconocido) es una fila propia. Se copia solo a otro PZX, y al PC como un PZX de un solo bloque. La primera fila (`PZXT`) no se puede borrar.
- Un archivo PZX del PC se copia a un PZX bloque a bloque; los archivos de TAP y de otras imágenes entran como archivos: una cabecera y un bloque de datos con un piloto de 8063 y 3223 pulsos, una cola de 945 T y una pausa de un segundo.

Lectura, escritura, creación de una cinta vacía (F2).

### CSW

Una cinta grabada como longitudes de pulsos (Compressed Square Wave, Ramsoft, versiones 1 y 2; compresión RLE y Z-RLE).
- SN encuentra en los pulsos los bloques grabados por la ROM y los muestra como filas, igual que en TZX: una cabecera con nombre, tipo, inicio y longitud, y después los datos. La velocidad del casete puede diferir de la normal. F3 y F5 funcionan como en TAP.
- El bloque de un cargador turbo con el tono guía de la ROM y la suma de comprobación correcta pasa a ser un bloque turbo de TZX (`#11`). El resto de la señal (otros cargadores, protecciones, zonas dañadas) es una fila `CSW`. Solo se copia a un TZX, como bloque `#18` con los mismos pulsos, y al PC como un TZX de un solo bloque.
- El silencio entre bloques no se muestra como fila: pasa a ser la pausa del bloque anterior.
- Un archivo CSW del PC se copia a un TZX bloque a bloque, y a otras imágenes como archivos.

Solo lectura.

### WAV

Grabación de sonido de una cinta: PCM de 8, 16, 24 y 32 bits o float de 32 bits, desde 8000 Hz, hasta 128 MB.
- SN convierte el sonido en pulsos y busca en ellos los bloques como en CSW: las filas, F3, F5 y la copia son iguales. El zumbido, el cero desplazado, una grabación baja y una velocidad inexacta no molestan; las distorsiones fuertes y los cortes dan un bloque con la suma de comprobación incorrecta.
- De una grabación estéreo se toma el canal que se lee mejor.
- Un WAV sin ningún bloque de cinta sigue siendo un archivo normal. Las cintas de ZX81 y de otros ordenadores no se reconocen.

Solo lectura.

---

## MDR

Cartucho ZX Microdrive (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 sectores de 543 bytes y un byte de protección contra escritura, 137 923 bytes en total. También se abren archivos más cortos y archivos sin ese byte.
- Sector: cabecera con el número y el nombre del cartucho, descriptor de registro, 512 bytes de datos, sumas de comprobación.

SN muestra los archivos como en una cinta: nombre (10), tipo P N C B, `#` — archivo PRINT (OPEN #), `?` — archivo dañado. El nombre del cartucho es la etiqueta.
- Escritura: copia, F4, F9, eliminación (como ERASE), Alt+L. Las sumas de comprobación se recalculan.
- F2 crea un cartucho vacío como lo hace FORMAT.
- Solo lectura si hay un archivo dañado, si está activada la protección contra escritura o si el cartucho nunca se formateó.

---

## DSK

Imagen de un disco de ZX Spectrum +3 (y de Amstrad CPC): CPCEMU (`MV - CPCEMU`) o Extended (`EXTENDED CPC DSK`).
- Bloque de información del disco y, antes de cada pista, un `Track-Info` con una lista de sectores: C, H, R, N, ST1, ST2, y en Extended — la longitud real.
- Disco +3 estándar: 40 pistas × 9 sectores × 512 bytes, sistema de archivos +3DOS (como CP/M). Los archivos tienen una cabecera `PLUS3DOS` de 128 bytes.

SN muestra `NOMBRE.EXT`, tipo, inicio, longitud, usuario. F4 edita la cabecera +3DOS. En el PC — Hobeta (hasta 65 280 bytes) o, con Alt+F5, un archivo con cabecera PLUS3DOS. Los archivos CPC con cabecera AMSDOS se muestran con el tipo A.
- Solo lectura: un disco con una disposición de pistas no estándar, un directorio con trampas de protección contra copia, un registro de parámetros del disco corrupto.
- F2 crea un disco +3 vacío (173 KB).

---

## D80, D40

Discos Didaktik 80/40 con el sistema MDOS.
- Volcado en bruto: sectores de 512 bytes, 9 por pista, 2 caras, las caras se alternan. D40 son 360 KB, D80 son 720 KB.
- Sector de arranque: formato, etiqueta, `SDOS`. Después, una FAT de 12 bits (una entrada por sector lógico), un directorio de 128 entradas y los datos a partir del sector 14.

SN muestra nombre (10), tipo, inicio, longitud, línea de autoejecución. F4 cambia el tipo y los parámetros, F9 — el nombre y el tipo. Lectura, escritura, creación (la etiqueta es el nombre de la imagen). Un disco truncado a un tamaño menor que su disposición se abre solo en lectura.

---

## MBD, MBH

Sistema BS-DOS del controlador MB-02 (y MB-03).
- Sectores de 1024 bytes, numerados desde 0 en el orden de la imagen.
- `.mbd` es un disquete. `.mbh` es un disco duro: una fila de ranuras de 2 MB, cada una un disco `.mbd` rellenado con `#FF`.

SN muestra las carpetas dentro de la imagen (Enter, `<<` hacia arriba); en un disco duro, primero sus discos.
- Escritura: F4 tipo y parámetros, F9 (nombre de carpeta de hasta 26 caracteres), F7 nueva carpeta, F8 elimina una carpeta con todo su contenido.
- Las carpetas se copian en ambas direcciones (PC, SD, otro MBD).
- Un `.mbh` de más de 32 MB se lee y se escribe en el sitio, de un disco de 2 MB en un disco de 2 MB.
- F2 crea un disquete MBD vacío (1,8 MB) o un disco duro MBH de 1, 2, 4, 8, 10 o 16 de esos discos (por defecto 10, es decir, 20 MB, como `formatted_hdd.mbh` de Unreal Speccy). Todos los discos reciben como etiqueta el nombre del archivo y cada uno tiene su propio identificador.

---

## MGT

Discos +D y DISCiPLE (G+DOS).
- 819 200 bytes: 80 pistas × 2 caras × 10 sectores × 512 bytes, las caras se alternan.
- El directorio está en las pistas 0–3 de la cara 0: 80 entradas de 256 bytes.
- Cada sector de archivo contiene 510 bytes de datos y un enlace al sector siguiente. No hay tabla de asignación: la ocupación se obtiene de los mapas de sectores de 195 bytes de las entradas del directorio.

SN muestra nombre (10), tipo (P N C B S, Z — snapshot, `*` — otros), inicio, longitud, línea. F4, F9, copia como en una cinta. SCREEN$ pasa a ser Code. Los snapshots y otros tipos se copian tal cual solo al PC y a otros MGT. Creación: un disco vacío de 800 KB sin etiqueta.

---

## SAM Coupé

Discos SAM Coupé (SAMDOS, MasterDOS): disposición como en MGT.
- `.mgt` y `.dsk` de 800 KB — volcado en bruto.
- `.sad` — imagen de SimCoupé: firma `Aley's disk backup`, geometría y después los sectores.
- DSK Extended. Todas las variantes pueden estar comprimidas con gzip.

Los archivos SAM (SAM BAS, SAM CODE, SAM SCR$, etc.) se copian al PC sin la cabecera de 9 bytes (`name.samcode`), a discos MGT — tal cual, a las demás imágenes no se copian. La imagen se guarda en su propio formato y en el proceso se quita el gzip. Un DSK Extended con pistas extrañas o ausentes se abre solo en lectura. Creación: SAD y DSK simple de 800 KB.

---

## Sinclair QL

### Disquetes QL

Archivo `.img` con la firma `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) o `QL5B` (HD, 1440 KB).
- Sector 0: etiqueta, número de sectores libres y totales, geometría y tabla de asignación de sectores lógicos por pistas (como en qltools).

SN muestra nombre (36), tipo (DAT, EXE, REL, DIR), longitud, área de datos.
- F4 tipo y área de datos, F9, Alt+L.
- En el PC, los archivos EXE y REL van con una cabecera Q-emuLator. Desde el PC, el tipo se restablece por esa cabecera o por la cola XTcc.
- Los archivos de Spectrum se colocan en un disco QL como datos (`game.$c` → `game_c`).
- Un disco con un directorio de segundo nivel se abre solo en lectura.
- Creación: un disquete de 720 KB.

### MDV

Cartucho QL Microdrive en el formato QLay (también MAME, sQLux, Q-emuLator): 255 registros de 686 bytes, uno por sector. El registro contiene una cabecera de sector con el nombre del cartucho, una cabecera de bloque, 512 bytes de datos y sumas de comprobación.

Funciona como un disquete QL. Las sumas de comprobación se conservan. Creación: un cartucho vacío.

### QXL.WIN

Disco duro QL con el sistema de archivos QLWA (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Grupos de sectores de 512 bytes.
- Sector 0: `QLWA`, nombre del volumen (20), geometría, número de grupos, grupos libres, directorio raíz. Después, la tabla de enlaces de grupos.

SN muestra carpetas (directorios de segundo nivel) y escribe igual que SMSQ/E: copia con carpetas, F7, F9 (renombra una carpeta junto con su contenido), F8, F4, Alt+L.
- Un disco de hasta 32 MB se mantiene en memoria; uno mayor se lee y se escribe en el sitio.
- Un disco dañado (un grupo en dos cadenas, una cadena de libres corrupta, carpetas demasiado anidadas) se abre solo en lectura.
- Creación: tamaño de 1 a 64 MB (en una imagen SD, hasta 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum y ATM).
- En FDI: sectores de 1024 bytes, 5 por pista, el sector de arranque empieza con `18 5E`.
- En IMG: bloques consecutivos (sv_image.com, partición de disco duro).
- También en UDI y TD0.
- Sistema de archivos: mapa de bloques libres, directorios con carpetas, las entradas tienen fecha, atributos y suma de comprobación.

SN muestra carpetas, archivos eliminados (como eliminados), espacio libre según el mapa. Columnas: `Nombre.Ext`, T (C — código con dirección de carga), inicio, longitud, fecha. Ctrl+L sobre un archivo: fecha, atributos, verificación de la suma de comprobación. Solo lectura.
- En el PC y en SD, los archivos y carpetas se copian como bytes en bruto con nombres en cp866.
- A otras imágenes de Spectrum solo pasa el código con dirección de carga (como CODE).

---

## OPD

Discos Opus Discovery (Opus Supplies, 1984), también `.opu`.
- Sectores en bruto de 256 bytes, 18 por pista, sin cabecera. Variantes: 40 × 1 (184 320 bytes), 80 × 1 (368 640), 80 × 2 (737 280).
- El sector 0 es el de arranque: `18 05`, número de pistas, sectores, indicadores (bit 4 — dos caras).
- Los sectores lógicos van después del de arranque por todas las pistas de la cara 0 y luego de la cara 1. En el archivo de imagen, las caras de cada pista están juntas.
- El directorio empieza en el sector lógico 0: entradas de 16 bytes (bytes en el último sector − 1, primer y último sector, nombre 10). La entrada 0 es el propio disco y su etiqueta.
- Un archivo ocupa una zona contigua, no hay mapa de bits. Los archivos de BASIC empiezan con una cabecera de 7 bytes (tipo, longitud, parámetros 1 y 2).

- El directorio se almacena de forma compacta y en el orden de los sectores: disco, archivos, marcador de fin (último sector `#FFFF`, en el campo del primer sector — el número de sectores del disco). El espacio libre son los huecos entre archivos.

SN muestra nombre, tipo (P N C B, D — datos sin cabecera), inicio, longitud, línea de autoejecución. Ctrl+L — los sectores del archivo. La copia al exterior es como la de los archivos de cinta; los datos sin cabecera — como bytes en bruto (`name.$d!`).
- Escritura, como en la ROM de Opus: un archivo nuevo se coloca al principio del hueco libre más grande; si no cabe — «disco lleno». La eliminación (F8) quita la entrada y compacta el directorio. F6 renombra, F4 cambia el tipo y los parámetros, Alt+L — la etiqueta, F7 compacta los archivos sin huecos. Los nombres en el disco no se repiten.
- Un disco que tiene basura en el directorio después de los archivos se abre solo en lectura.
- Si el primer sector del directorio (la entrada del disco y hasta 15 archivos) está sobrescrito por una copia del sector de arranque (Scene+ 056), el disco se abre solo en lectura: el directorio se lee desde el segundo sector, la etiqueta se toma del marcador de fin y la pérdida se indica en el resumen.
- Los archivos sin cabecera (texto de Tasword, PRINT#, ajustes, listados BASIC) tienen el tipo D — no es un error: en las muestras no hay otra variante de cabecera.
- Creación: 40 × 1, 80 × 1 u 80 × 2 pistas, la etiqueta es el nombre del archivo. El sector de arranque está tomado de discos reales.

---

## KDI

Discos Kempston Disk Interface (también conocido como Sandy DISCO / FDD; el DOS se llama KDOS; los discos Watford SP-DOS están organizados igual). No se encontró ninguna descripción del formato: las reglas se reconstruyeron a partir de cuatro muestras (discos de juegos KDOS, el manual de Sandy DISCO, un disco SP-DOS) y coinciden en todas.
- Contenedor — Extended DSK (creado por SAMdisk, HxCFloppyEmu): 80 pistas, 2 caras, 10 sectores de 512 bytes, números de sector R = 0…9 (desde cero), C — pista, H — cara. Después de las 80 pistas puede haber pistas adicionales (83 en una muestra).
- Bloque — 1024 bytes, dos sectores. Los bloques se numeran por caras de pista: la pista t, cara s contiene los bloques (2t + s) × 5 … +4, el bloque 5i + k — los sectores 2k y 2k + 1 de esa cara de la pista. 800 bloques en total.
- Directorio — pista 20, cara 0 (bloques 200…204). El sector 0 es el registro del disco: etiqueta desde el byte 3, geometría desde 0x1B (`A5 32 50 09 01 …`) y mapa de bits de bloques desde 0x60 (100 bytes, el bit 0 del primer byte — bloque 0, uno significa ocupado; los bits después del bloque 800 están puestos). En todas las muestras el mapa coincide con los bloques de los archivos más los bloques del directorio (en el disco SP-DOS también los bloques 0…9 — área del sistema).
- Sectores 1…9 — entradas de 32 bytes (16 por sector, 144 en total). El formateo rellena el directorio con el byte `A5`; una entrada sin usar es toda `A5`. Entrada de archivo: `00 00`, tipo (0 programa, 1 matriz numérica, 2 matriz de caracteres, 3 código), nombre 10 bytes, longitud (palabra), parámetro 1 (línea de autoarranque del programa o dirección del código), parámetro 2 (longitud del programa sin variables), 3 ceros, número de bloques (byte), primer bloque (palabra).
- Archivo — bloques consecutivos (todos los 131 archivos de las muestras; no hay entrada para una lista de bloques), sin cabecera; datos — los primeros `longitud` bytes, el resto del último bloque es cero. Un archivo nuevo de KDOS ocupa el **primer tramo adecuado** libre del mapa: en K48 y SA_IN los archivos van en el orden del directorio y de los bloques, en K128 los cargadores de un bloque están en el hueco antes del directorio (bloques 189, 197…199), donde no cupo el archivo grande (fue más allá del directorio) — eso es el «primer tramo adecuado». Los archivos de SP-DOS no están en el orden del directorio.
- Los bloques libres y el directorio sin usar se rellenan con `A5`; en la cabecera de pista EDSK el byte de relleno es `E5`, GAP `0x52` (SAMdisk; `0x4E` en HxCFloppyEmu). Registro del disco: `00 00 00`, etiqueta, `00 00 00 80` desde 0x10, ceros, `A5 32 50 09 01 00 00 20 03` desde 0x1B, `A5` hasta 0x60, el mapa, `FF` hasta 0x100, desde 0x100 — 144 bytes, uno por posición del directorio: el hash del nombre, 0 — la posición está libre. El hash es de la ROM K-DOS 2.1 (`$14D6`): `C = RLCA(byte XOR C)` sobre los 10 bytes del nombre, 0 se sustituye por 1; para `AUTO` es `93`. Está descrito en el cargador de ZX-M8XXX (`disk-kdos.js`) y coincide en todas las posiciones de las cinco muestras.
- Sin aclarar: qué significan los demás bytes constantes del registro del disco y de la entrada de archivo, y cómo se almacenan las matrices (no hay en las muestras).

SN muestra nombre, tipo (P N C B), inicio, longitud, línea de autoarranque. Ctrl+L — la etiqueta, bloques libres, bloques del archivo. La copia hacia fuera y a otras imágenes — como archivos de cinta (programa con línea de autoarranque, código con dirección). F5 sobre un `.kdi` extrae sus archivos a otra imagen. La imagen se reconoce por el contenido también en `.dsk`; un Extended DSK con otro contenido se abre como antes.
- La escritura y la creación se hicieron según estas reglas, **pero no se han comprobado en un KDOS real ni en emuladores** — aquí no hay con qué comprobarlo. Un archivo nuevo va al primer tramo libre del mapa que lo contenga (no cabe — «disco lleno»; un archivo no supera 65535 bytes, es decir 64 bloques), la entrada — a la primera posición del directorio con byte cero en la tabla, allí también se escribe el hash del nombre (las 144 ocupadas — «directorio lleno»); los nombres no se repiten. La eliminación (F8), como en K-DOS, libera los bloques, rellena la entrada con `A5` y pone a cero su byte en la tabla; las demás entradas no se desplazan. F6 renombra (el hash se recalcula), F4 cambia el tipo y los parámetros, Alt+L — la etiqueta, F7 compacta los archivos (en el orden de los bloques, el directorio no cambia).
- Creación (F2): disco 80 × 2, Extended DSK con creador `SN`; las cabeceras de pista y el registro del disco coinciden con las muestras vacías (etiqueta — el nombre del archivo, en el mapa están ocupados los bloques 200…204, todo lo demás `A5`).

---

## Programas y snapshots

### NEX

Programa de ZX Spectrum Next (versiones 1.0–1.3).
- Cabecera de 512 bytes: `Next`, versión, RAM, número de bancos, pantallas, SP, PC, tabla de bancos.
- Después, la paleta, las pantallas de carga (Layer 2, ULA, LoRes, HiRes, HiCol), el código Copper y los bancos de 16 KB.

SN muestra la cabecera (F3) y filas: cabecera, pantallas, bancos. F5 copia las filas al PC (`.bin`) o a las imágenes como CODE. Solo lectura.

### SPG

Programa de TS-Config (`SpectrumProg`).
- Versión 1.x: cabecera de 1024 bytes (nombre, versión, fecha, PC, SP, página, frecuencia del procesador, hasta 256 descripciones de bloques), después bloques comprimidos con MegaLZ o Hrust, o sin comprimir.
- Versión 0.x (plugins de Wild Commander): cabecera de 512 bytes.

SN muestra la cabecera y los bloques (página, dirección, longitud, compresión) y los descomprime al ver y al copiar. Solo lectura.

### Snapshots

Instantáneas de memoria y registros:
- **SNA**: 27 bytes de cabecera y 49 152 bytes, PC está en la pila. La variante 128K añade PC, el puerto `7FFD`, el indicador TR-DOS y los demás bancos. **SNX** se abre como SNA.
- **Z80**: versiones 1 (cabecera de 30 bytes, compresión RLE `ED ED n b`), 2 y 3 (cabecera adicional de 23, 54 o 55 bytes, páginas en bloques).
- **SZX** (ZX-State, Spectaculator): bloques con etiquetas, comprimidos con zlib.
- **SP** (VGASpec, un emulador español): una cabecera de 38 bytes (`SP`, longitud y dirección del volcado, registros, borde, indicadores) y 48 KB de RAM desde `#4000`.
- **SLT** (Super Level Loader): un Z80 versión 2 o 3 cuyo último bloque es `00 00 00 SLT`, luego una tabla de entradas (tipo, nivel, longitud) y sus datos. Los niveles y la pantalla de carga se muestran como filas `level N`, `slt screen` (se deshace el RLE de Z80).

SN muestra filas: registros (texto, SP de la cabecera), pantalla (banco 5 o 7 según el puerto `7FFD`), páginas de RAM. F5: en el PC `registers.txt`, `screen.scr`, `page5_4000.bin`, en las imágenes — CODE en la dirección de la página. Solo lectura.

### ZX81 y ZX80

Programas de ZX81 `.p` (y `.z81`) y de ZX80 `.o`: variables del sistema, BASIC, en ZX81 además la pantalla, y después las variables.

SN muestra la tabla de variables del sistema, el listado BASIC y el texto de la pantalla. F5 los copia al PC (`sysvars.bin`, `program.bin`, etc.), a las imágenes de Spectrum — como CODE desde la dirección 16393 (ZX81) o 16384 (ZX80). Solo lectura.

En el listado de ZX80, los códigos `#40`–`#7F` y `#C0`–`#D2` (para los que la ROM no tiene caracteres ni palabras: es código máquina tras REM y teclas de control) se muestran con un punto `·` y no con `?`, porque `?` es un carácter real con el código `#0F`.

### Cartuchos

- **ROM**: cartucho de Interface 2, 16 384 bytes, se conecta en lugar de la ROM en la dirección 0.
- **DCK**: cartucho de Timex TC/TS 2068 (Warajevo). Bloques: una cabecera de 9 bytes (banco DOCK, EXROM o HOME y el tipo de cada fragmento de 8 KB), después los datos de los fragmentos.

SN muestra ROM como una sola fila, DCK — por fragmentos con datos. F3 — información y mapa de bancos, F5 — al PC o a las imágenes como CODE. Solo lectura.

---

## Soportes y archivos comprimidos

### Imágenes de tarjetas SD

Volcado sector a sector de una tarjeta (`.img`, `.mmc`, `.sd`) con una partición FAT12, FAT16 o FAT32. Se usa con DivMMC (esxDOS) y ZX Spectrum Next.

SN abre la primera partición FAT como una carpeta y escribe directamente en la imagen: F5, F6, F7, F8, F9, con una pregunta sobre reemplazar archivos con nombres coincidentes. Antes de escribir, la imagen debe cerrarse en el emulador. Una imagen SD o un zip dentro de una imagen SD se abre solo en lectura desde una copia. Creación: una tarjeta de 512 MB a 32 GB.

### HDF

Imagen de un disco duro IDE (RS-IDE; la escriben Fuse, ZEsarUX, EightyOne, hdfmonkey). Cabecera de 128 bytes: `RS-IDE` y `#1A`, la versión (1.0 o 1.1), indicadores, el desplazamiento de los datos (normalmente `#80`), el comienzo de la respuesta ATA IDENTIFY (geometría, modelo). Después van los sectores del disco.
- **FAT** (esxDOS, DivIDE, DivMMC): un MBR con una partición FAT, o FAT sin MBR. La imagen se abre como una [imagen de tarjeta SD](#imágenes-de-tarjetas-sd): lectura, escritura, F7, F8, F9. Creación (F2): de 32 MB a 2 GB, un MBR y una partición FAT16 (FAT32 desde 512 MB).
- **+3e IDEDOS** (una tabla de particiones `PLUSIDEDOS` al principio del disco o tras un MBR): las particiones se muestran como carpetas; una partición +3DOS (tipo 3) se abre y muestra sus archivos como [DSK](#dsk): nombre, tipo, inicio, longitud, usuario. F3 y F5 (al PC y a otras imágenes) funcionan. Solo lectura: SN no escribe nada en un disco IDEDOS. Las particiones de otros tipos (swap, FAT16, TR-DOS, etc.) aparecen en la lista pero no se abren.
- Los discos de 8 bits (el indicador de la cabecera — sectores «reducidos a la mitad», o cada byte seguido de un byte cero) se leen como IDEDOS; SN no busca FAT en ellos ni escribe nada.
- Un disco de más de 32 MB se lee donde está, sin cargarlo en memoria. Cualquier otro contenido SN no lo abre y el mensaje indica la geometría de la cabecera.

### ZIP

El archivo comprimido se abre como una carpeta de solo lectura. Una imagen dentro del archivo se abre para todo, como de costumbre, y los cambios se guardan de nuevo en el archivo; los demás archivos no se tocan. En los paneles de los catálogos (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC), los archivos comprimidos y las imágenes se abren solo en lectura. Los nombres de un archivo sin la marca UTF-8 se leen como CP866. Un fichero que el archivo guarda con un error (tamaño o CRC incorrectos) se conserva al copiar desde un catálogo, como hace 7-Zip, y se nombra en el informe.

### TAR

Un archivo tar (ustar, GNU, PAX) se abre como una carpeta, como [ZIP](#zip), pero todo en solo lectura: las imágenes de dentro también se abren en solo lectura, SN no escribe en tar. Un tar comprimido (`.tar.gz`, `.tgz`) no se abre. En zxart.ee una versión en tar aparece como una carpeta con sus archivos.

### 7Z

Un archivo 7z (LZMA, LZMA2, PPMd, BZip2, Deflate) se abre como una carpeta, como [TAR](#tar), todo en solo lectura; un archivo se descomprime cuando se lee. Un archivo con contraseña no se lee. En zxart.ee una versión en 7z aparece como una carpeta con sus archivos.

### RAR

Un archivo RAR (versiones 1.5 a 5) se abre igual que [7Z](#7z), todo en solo lectura; lo descomprime la biblioteca UnRAR integrada. Un archivo con contraseña no se lee.
