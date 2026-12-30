# Formatos de archivo de ZX Spectrum y Sinclair

## Contenido

- [Convenciones](#convenciones)
- [TR-DOS](#tr-dos)
  - [TRD](#trd)
  - [SCL](#scl)
  - [Hobeta](#hobeta)
  - [FDI](#fdi)
  - [FDD](#fdd)
  - [UDI](#udi)
  - [TD0](#td0)
- [Cintas](#cintas)
  - [TAP](#tap)
  - [TZX](#tzx)
  - [PZX](#pzx)
  - [CSW](#csw)
  - [WAV](#wav)
- [Discos de otros sistemas](#discos-de-otros-sistemas)
  - [DSK](#dsk)
  - [D80, D40](#d80-d40)
  - [MBD, MBH](#mbd-mbh)
  - [MGT](#mgt)
  - [SAM Coupé](#sam-coupé)
  - [OPD](#opd)
  - [KDI](#kdi)
  - [IS-DOS](#is-dos)
- [Microdrive y Sinclair QL](#microdrive-y-sinclair-ql)
  - [MDR](#mdr)
  - [QL IMG](#ql-img)
  - [MDV](#mdv)
  - [QXL.WIN](#qxlwin)
- [Programas](#programas)
  - [NEX](#nex)
  - [SPG](#spg)
  - [ZX81 .p/.z81](#zx81-pz81)
  - [ZX80 .o](#zx80-o)
- [Cartuchos](#cartuchos)
  - [IF2 ROM](#if2-rom)
  - [Timex DCK](#timex-dck)
- [Instantáneas de memoria](#instantáneas-de-memoria)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Soportes](#soportes)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Índice de sumas de comprobación y codificaciones](#índice-de-sumas-de-comprobación-y-codificaciones)

---

# Convenciones

| Notación | Significado |
|---|---|
| Orden de bytes | little-endian (primero el byte menos significativo), salvo que la sección indique otra cosa |
| big-endian | solo donde lo indica la sección (campos del QL y algunos otros formatos) |
| `+0x0E` | desplazamiento desde el inicio de la estructura, en hexadecimal |
| Tamaño | decimal, en bytes |
| `#FF`, `0xFF` | números hexadecimales |

# TR-DOS

Disco Beta Disk / TR-DOS y sus contenedores. Las estructuras comunes (direccionamiento, directorio, tipos de archivo, sector del sistema) se describen una sola vez, en la sección [TRD](#trd); los demás formatos de esta familia remiten a ella.

## TRD

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Máquinas y DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM y otros clones del ZX Spectrum con controlador Beta Disk |
| Emuladores | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 y otros |

Imagen en bruto de un disco Beta Disk: sectores consecutivos. TR-DOS (Technology Research DOS) es el sistema de archivos principal de los clones del Spectrum con Beta Disk. El mismo directorio y el mismo sector del sistema se usan en los contenedores [FDI](#fdi), [FDD](#fdd), [UDI](#udi) y [TD0](#td0); los contenedores se diferencian solo en cómo localizan un sector por su número. También hay directorio en [SCL](#scl).

**Firma de TRD**

| Indicio | Valor |
|---|---|
| Longitud | no menos de `0x900` bytes |
| Sector del sistema | un sector del sistema válido en el sector 8 de la pista 0 (`+0x800`) |
| Extensión | no se usa |

**Disposición**

| Parámetro | Valor |
|---|---|
| Desplazamiento del sector | `pista_lineal × 4096 + sector × 256` |
| Alternancia de caras | pista 0 cara 0, pista 0 cara 1, pista 1 cara 0 y así sucesivamente |
| Disco completo | 80 cilindros × 2 caras = 160 pistas lineales = 655 360 bytes |
| Imagen truncada | puede faltar el final de la imagen; los sectores que faltan se consideran nulos |
| Número de pistas | el mayor entre «longitud del archivo dividida por 4096 redondeada hacia arriba» y el valor según el tipo de disco (`0x16` → 160, `0x17` y `0x18` → 80, `0x19` → 40) |

**Geometría**

| Qué | Valor |
|---|---|
| Sector | 256 bytes, 16 por pista |
| Pistas | 160 lineales (80 cilindros, 2 caras) u 80 (40 cilindros) |
| Tamaño de la imagen completa | 655 360 (80×2) o 327 680 (40×2) bytes |
| Entrelazado | no, los sectores van en orden numérico 0…15 |

**Disco vacío formateado**

| Qué | Valor |
|---|---|
| Contenido | ceros y después el sector del sistema |
| Cilindros | 40 u 80 |
| Primer sector libre | 0 |
| Primera pista libre | 1 |
| Tipo de disco | `0x16` para 80 cilindros, `0x17` para 40 |
| Número de archivos | 0 |
| Sectores libres | `(cilindros × 2 − 1) × 16` (2544 o 1264) |
| Marca de TR-DOS | `0x10` |
| Etiqueta (11 bytes) | se rellena con espacios |

### Direccionamiento de TR-DOS

| Parámetro | Valor |
|---|---|
| Pista lineal | `cilindro × 2 + cara` |
| Sector | 256 bytes, 16 por pista |
| Número de sector en el controlador | R = 1…16 |
| Número de sector en las tablas | 0…15 (R − 1); el número entre paréntesis es R |

### Directorio de TR-DOS

El directorio ocupa 8 sectores (pista 0, sectores 0–7), con 16 entradas de 16 bytes cada uno. Máximo, 128 entradas.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | nombre | Nombre del archivo, relleno con espacios. Primer byte 0: fin del directorio; 1: archivo borrado. |
| +0x08 | 1 | tipo | Letra del tipo (véase la tabla siguiente). |
| +0x09 | 2 | start | Dirección de inicio; en BASIC, longitud total de los datos (programa y variables). |
| +0x0B | 2 | length | Longitud en bytes; en BASIC, longitud del programa solo, sin variables. |
| +0x0D | 1 | sectors | Longitud del archivo en sectores. |
| +0x0E | 1 | sector | Número del primer sector (0–15). |
| +0x0F | 1 | pista | Número de la primera pista lineal. |

El archivo ocupa `sectors` sectores consecutivos, contados por posiciones lineales `pista × 16 + sector`, es decir, cruzando el límite de pista.

### Tipos de archivo de TR-DOS

| Tipo | Significado | Campos |
|---|---|---|
| `B` | BASIC | `start`: longitud total (programa + variables), `length`: programa. Tras los datos va la cola de autoarranque `80 AA lo hi` (número de línea). |
| `C` | código | `start`: dirección, `length`: longitud. |
| `D` | datos (matriz) | `start`: parámetro de la matriz, `length`: longitud. La marca de la matriz está en el byte `+0x09`, es decir, en el byte bajo de `start`: bit 6 = 1, matriz numérica; 0, matriz de caracteres; el byte `+0x0A` no se usa. |
| `#` | flujo (archivo PRINT) | como datos. |
| cualquier otro | — | el campo de tipo admite cualquier byte; las demás letras se tratan como código. |

En las primeras implementaciones los campos de BASIC se escribían al revés (`start`: programa, `length`: todo junto, la cola después de `length`). Un archivo así se reconoce por estos indicios: `length > start`, la cola `80 AA` está en `length` y en `start` no está.

### Sector del sistema de TR-DOS

Pista 0, sector 8 («sector 9»); `+0x800` en TRD.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 225 | — | No se usa (`+0x00…+0xE0`). |
| +0xE1 | 1 | primer sector libre | Número de sector (0–15) en la pista del campo siguiente. |
| +0xE2 | 1 | primera pista libre | Pista lineal. |
| +0xE3 | 1 | tipo de disco | Véase la tabla «Tipos de disco» más abajo. |
| +0xE4 | 1 | número de archivos | Entradas del directorio (incluidas las borradas). |
| +0xE5 | 2 | sectores libres | |
| +0xE7 | 1 | marca de TR-DOS | Siempre `0x10`. |
| +0xE8 | 12 | — | No se usa (`+0xE8…+0xF3`). |
| +0xF4 | 1 | archivos borrados | |
| +0xF5 | 11 | etiqueta | TR-DOS muestra los 8 primeros bytes; los tres últimos son ASCII imprimible (`0x20–0x7E`). |

**Tipos de disco (`+0xE3`)**

| Valor | Significado |
|---|---|
| `0x16` | 80 pistas, dos caras |
| `0x17` | 40 pistas, dos caras |
| `0x18` | 80 pistas, una cara |
| `0x19` | 40 pistas, una cara |

**Criterio de disco TR-DOS**

| Campo | Condición |
|---|---|
| `+0xE3` | en el intervalo `0x16–0x19` |
| `+0xE4` | no mayor que 142 |
| `+0xE7` | `0x10` |

Un disco correcto contiene no más de 128 archivos. En algunos discos de arranque no estándar el sector 9 puede estar a cero con `+0xE7 = 0x10`; entonces el directorio termina en la primera entrada cuyo primer byte es 0 o cuyo nombre contiene un código de control (salvo el primer byte 1).

### Escritura en TR-DOS

- Un archivo nuevo se coloca en el primer sector libre (`+0xE1/+0xE2`), la entrada se añade al final del directorio y el contador de sectores libres disminuye.
- El borrado pone `1` en el primer byte del nombre y aumenta el contador de borrados.
- La compactación desplaza los archivos hasta dejarlos contiguos y elimina las entradas borradas.
- La etiqueta, el nombre, el tipo y los parámetros se guardan en las entradas del directorio y en el sector del sistema.
- Una imagen compactada se puede truncar antes del primer sector libre (pero no por debajo de `0x900`).

### Nombres y codificación CP866

- Los nombres en TR-DOS, en PC y en FAT (nombres cortos), en [IS-DOS](#is-dos) se guardan en CP866.
- Los nombres del Spectrum son ASCII y el juego ZX (`£` en `0x60`, `©` en `0x7F`).

| Códigos | Significado |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Pseudográficos |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` y espacio de no separación |
| `0x00–0x1F`, `0x7F` | Códigos de control |

## SCL

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Máquinas y DOS | Archivos de TR-DOS (Beta Disk) en un solo archivo sin espacio vacío |
| Emuladores | UnrealSpeccy, Xpeccy, Fuse y otros |

Archivo de ficheros de TR-DOS sin espacio vacío: cabecera, entradas de directorio, datos de los archivos en sectores enteros y suma de comprobación. Para los tipos de archivo y los campos de la entrada, véase [TRD](#trd).

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | firma | `SINCLAIR`. |
| +0x08 | 1 | número de archivos | 0–255. |
| +0x09 | 14 × N | entradas | Entradas de archivo, véase más abajo. |
| tras las entradas | suma de `sectors × 256` | datos | Datos de los archivos uno tras otro; cada uno ocupa un número entero de sectores. |
| al final | 4 | suma de comprobación | Véase más abajo. |

**Entrada de archivo (14 bytes)** — entrada de directorio de TRD sin los dos últimos bytes (sector y pista)

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | nombre | Nombre TR-DOS, rellenado con espacios. |
| +0x08 | 1 | tipo | Letra de tipo. |
| +0x09 | 2 | start | Como en el directorio de TR-DOS. |
| +0x0B | 2 | length | Como en el directorio de TR-DOS. |
| +0x0D | 1 | sectors | Longitud del archivo en sectores. |

La longitud mínima del archivo es de `9 + 4` bytes.

**Suma de comprobación.** Suma de todos los bytes anteriores del archivo (desde el principio hasta el final de los datos), número de 32 bits little-endian. En una parte de las imágenes la suma está escrita 65 536 unidades por debajo (un error de programas antiguos en Pascal que comparaban números de 32 bits con signo).

**Limitaciones**

- Hasta 255 archivos (en TRD, FDI y otras imágenes de TR-DOS, hasta 128).
- Un archivo nuevo se añade al final; al borrar, el archivo se elimina físicamente.

## Hobeta

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Máquinas y DOS | Archivos sueltos de TR-DOS en PC |
| Extensiones | `.$b`, `.$c`, `.$d`, `.$#` (letra del tipo de TR-DOS) |

Un archivo de TR-DOS con una cabecera de 17 bytes. Extensión: `.$` y la letra del tipo; a un archivo sin cabecera se le añade `!` al nombre. Para los tipos y los campos, véase [TRD](#trd).

Criterio del formato: longitud no menor de 17 bytes y suma de comprobación de la cabecera correcta.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | nombre | Nombre de TR-DOS. |
| +0x08 | 1 | tipo | Letra del tipo. |
| +0x09 | 2 | start | Como en el directorio de TR-DOS. |
| +0x0B | 2 | length | Como en el directorio de TR-DOS. |
| +0x0D | 1 | — | Siempre 0: byte bajo de la palabra «bytes ocupados» (`sectors × 256`) en `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Longitud en sectores (byte alto de la misma palabra). |
| +0x0F | 2 | suma de comprobación | Véase más abajo. |
| +0x11 | … | datos | Cuerpo del archivo, rellenado con ceros hasta `sectors × 256`. |

**Suma de comprobación**: sobre los 15 primeros bytes de la cabecera (`h[0]…h[14]`) se suma `257 × h[i] + i`, y el resultado módulo 65 536. Forma equivalente: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Variantes de análisis**

| Programa | Particularidades |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | Al leer no comprueba la suma; toma los sectores de `+0x0D` si no es 0 y, si lo es, de `+0x0E`; rellena con ceros el final que falte del cuerpo |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Lee `+0x0D…+0x0E` como palabra y exige que sea igual a `length` redondeada hacia arriba a 256 |

---

## FDI

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Máquinas y DOS | Discos TR-DOS (Beta Disk) y también IS-DOS |
| Programas | UKV Spectrum Debugger, Spectaculator |
| Particularidad | Guarda números y tamaños de sector no estándar |

Imagen de UKV Spectrum Debugger / Spectaculator: cabecera, listas de sectores por pista y datos. Para el directorio, el sector del sistema y los tipos de archivo de TR-DOS, véase [TRD](#trd).

**Cabecera**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 3 | firma | `FDI`. |
| +0x03 | 1 | protección contra escritura | Distinto de 0: imagen protegida contra escritura. |
| +0x04 | 2 | cilindros | `cilindros × caras ≤ 256`. |
| +0x06 | 2 | caras | 2. |
| +0x08 | 2 | desplazamiento del texto | |
| +0x0A | 2 | desplazamiento de los datos | Base de todos los desplazamientos de datos de sector. |
| +0x0C | 2 | longitud de la cabecera adicional | A continuación empiezan las cabeceras de pista. |
| +0x0E | `+0x0C` | cabecera adicional | |

Justo después van las cabeceras de pista (en el orden `cilindro × 2 + cara`).

**Cabecera de pista (7 bytes) y lista de sectores**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 4 | desplazamiento de la pista | Relativo al «desplazamiento de los datos». |
| +4 | 2 | reservado | |
| +6 | 1 | número de sectores `n` | |
| +7 | 7 × n | sectores | Véase más abajo. |

Entrada de sector (7 bytes):

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | C | Número de cilindro. |
| +1 | 1 | H | Número de cara. |
| +2 | 1 | R | Número de sector. |
| +3 | 1 | N | Código de tamaño: el tamaño es `128 << N`. |
| +4 | 1 | indicadores | Indicadores de CRC y de datos borrados. |
| +5 | 2 | desplazamiento de los datos | Relativo al inicio de los datos de la pista. |

Desplazamiento de los datos del sector en el archivo = `desplazamiento de los datos + desplazamiento de la pista + desplazamiento del sector`.

**Particularidades**

- Los sectores de TR-DOS tienen N = 1 (256 bytes); el sector se busca por `R == número + 1`.
- Disco IS-DOS en FDI: 5 sectores de 1024 bytes por pista (numeración 1–4 y 9; un sector sobrante como el 105 va el último). El primer sector de la pista 0, de 1024 bytes, empieza por `18 5E`.

## FDD

| Dónde se usa | |
|---|---|
| Ordenadores | Scorpion ZS-256 y otros clones con Beta Disk |
| Emuladores | Emulador de Scorpion (MOA) |
| Máquinas y DOS | Discos TR-DOS |

Imagen del emulador de Scorpion (MOA). Para el directorio, el sector del sistema y los tipos de archivo de TR-DOS, véase [TRD](#trd).

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | firma | `SPM DISK`. |
| +0x08 | 22 | — | Continuación de la cadena: `SPM DISK (c) 1996 MOA v0.1` y espacios hasta 30 bytes. |
| +0x1E | 1 | cilindros | Número de pistas = `cilindros × 2`. |
| +0x1F | 1 | caras | 2. |
| +0x20 | 4 | — | Ceros. |
| +0x24 | 4 × número de pistas | tabla de pistas | Desplazamientos de las cabeceras de pista en el archivo, de 4 bytes cada uno (primero el menos significativo), en el orden «cilindro y después cara». Normalmente hay 170 entradas (85 cilindros × 2); las sobrantes son ceros, de modo que la primera pista empieza en `0x2CC`. |

**Cabecera de pista**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | número de sectores | 16. |
| +2 | 30 × 8 | entradas de sector | 30 entradas; las 16 primeras están rellenas y las demás son ceros. |
| +242 | 16 × 256 | datos | La pista entera ocupa 4338 bytes. Los datos del sector están en el desplazamiento que indica su entrada. |

**Entrada de sector (8 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C`: cilindro, `H`: 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | desplazamiento de los datos | Desplazamiento de los datos de este sector en el archivo. |

El sector se determina por su posición en la tabla: la entrada `s` es el sector `s` (R = `s + 1`). El tamaño del sector es de 256 bytes. El sector 9 de la pista 0 es el sector del sistema de TR-DOS.

## UDI

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emuladores | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Particularidad | Pistas MFM en bruto: sirve también para discos protegidos |

Ultra Disk Image del emulador Unreal Speccy: pistas MFM en bruto. Para el directorio, el sector del sistema y los tipos de archivo de TR-DOS, véase [TRD](#trd).

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 4 | firma | `UDI!`; `udi!` es la variante comprimida. |
| +0x04 | 4 | tamaño | Tamaño del archivo sin el CRC32 final. |
| +0x08 | 1 | versión | |
| +0x09 | 1 | cilindro máx. | Cilindros = valor + 1. |
| +0x0A | 1 | cara máx. | Caras = valor + 1 (no más de 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | cabecera adicional | Longitud; las pistas empiezan en `+0x10 + cabecera adicional`. |

La longitud mínima del archivo es de 16 bytes. Las pistas van en el orden «cilindro y después caras». Para cada una:

| Tamaño | Campo | Descripción |
|---|---|---|
| 1 | tipo | 0: MFM. |
| 2 | longitud `len` | Bytes del flujo de la pista. |
| `len` | flujo | Bytes MFM en bruto. |
| `⌈len/8⌉` | mapa | Mapa de bytes de sincronización. |

Los sectores se localizan en el flujo por sus marcas.

| Elemento | Valor |
|---|---|
| Cabecera del sector | `A1 FE C H R N crc crc` |
| Marca de datos | `A1 FB` (o `F8`–`FA`) dentro de los 80 bytes siguientes a la cabecera |
| Datos | `128 << N` bytes |

**CRC32** al final del archivo. Hay tres variantes:

| Variante | Descripción |
|---|---|
| CRC erróneo de Unreal Speccy | El registro se invierte alrededor de cada byte y se desplaza aritméticamente |
| CRC-32 estándar | Polinomio `0xEDB88320`, valor inicial `0xFFFFFFFF` |
| Estándar, inicio 0 | Igual, con valor inicial 0 |

## TD0

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 128 y clones con Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programas | Teledisk (Sydex), PC |
| Particularidad | Imágenes de discos de distintos sistemas, también comprimidas (LZHUF) |
| Fuentes | MAME (`td0_dsk.cpp`), fluxfox, a2kit según las notas de Dunfield |

Imagen del programa Teledisk (Sydex), incluida la variante comprimida.

**Cabecera (12 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 2 | firma | `TD`: sin compresión; `td`: el resto está comprimido con LZHUF. |
| +0x02 | 1 | número de volumen | |
| +0x03 | 1 | campo de control | |
| +0x04 | 1 | versión | 10…21. |
| +0x05 | 1 | velocidad | Bits 0–6 (no más de 2); el bit 7 es un indicador aparte. |
| +0x06 | 1 | tipo de unidad | |
| +0x07 | 1 | paso | Bit 7: hay comentario. |
| +0x08 | 1 | indicador DOS | |
| +0x09 | 1 | caras | No más de 2. |
| +0x0A | 2 | CRC de la cabecera | CRC-16 de los bytes `+0x00…+0x09`. |

**Compresión (`td`)**

| Parámetro | Valor |
|---|---|
| Qué se comprime | Todo lo que sigue a los 12 bytes de la cabecera |
| Algoritmo | LZHUF (Okumura y Yoshizaki): codificación de Huffman adaptativa sobre LZSS |
| Ventana | 4096 bytes, rellenada de antemano con espacios |
| Orden de los bits | Se leen empezando por el más significativo |

**Contenido tras la cabecera**

| N.º | Elemento | Contenido |
|---|---|---|
| 1 | Comentario (si el bit 7 de `+0x07`) | Bloque de comentario |
| 2 | Pistas hasta la cabecera con número de sectores `0xFF` | Cabecera de pista, después, para cada sector, una cabecera de sector y un bloque de datos |

**Bloque de comentario**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | CRC-16 | Se calcula sobre la longitud, la fecha y el texto. |
| +2 | 2 | `len` | Longitud del texto. |
| +4 | 1 | año |  |
| +5 | 1 | mes |  |
| +6 | 1 | día |  |
| +7 | 1 | hora |  |
| +8 | 1 | minuto |  |
| +9 | 1 | segundo |  |
| +10 | `len` | texto |  |

**Cabecera de pista (4 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | número de sectores | `0xFF`: fin de las pistas. |
| +1 | 1 | cilindro |  |
| +2 | 1 | cara | Bit 0. |
| +3 | 1 | CRC | Byte bajo del CRC-16 de los tres primeros bytes. |

**Cabecera de sector (6 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | indicadores | Véase más abajo. |
| +5 | 1 | CRC | Byte bajo del CRC-16 de los datos del sector. |

**Bloque de datos del sector**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | longitud | Longitud del bloque, incluido el byte de método. |
| +2 | 1 | método | Véase más abajo. |
| +3 | longitud − 1 | datos |  |

**Métodos de almacenamiento de los datos del sector (primer byte del bloque)**

| Método | Qué se guarda |
|---|---|
| 0 | Datos tal cual. |
| 1 | Repetición: contador (2 bytes) y patrón de dos bytes. |
| 2 | Secuencia de pares: `k, n`; con `k = 0`, `n` bytes tal cual; si no, el patrón de `2 × k` bytes se repite `n` veces. La repetición que excede el tamaño del sector se trunca. |

Tamaño del sector `128 << N` (N no mayor que 6).

**Indicadores del sector**

| Indicador | Significado |
|---|---|
| `0x02` | Error de CRC |
| `0x04` | Datos borrados |
| `0x10` | Sector no asignado por el DOS |
| `0x20` | Sin campo de datos |

Un sector con `flags & 0x30 ≠ 0` no contiene datos.

**CRC-16 de Teledisk**: polinomio `0xA097`, valor inicial 0, bit más significativo primero.

El disco «More Mandy» (sector de arranque `18 05`, sectores de 512 bytes) tiene un formato propio, no es IS-DOS. Para IS-DOS hace falta un sector de arranque `18 5E` entre los sectores de 1024 bytes de la pista 0.

---

# Cintas

## TAP

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K/48K/128K/+2/+3, modelos Timex y clones |
| Emuladores | Casi todos los emuladores del ZX Spectrum |

El formato de cinta más simple: una cadena de bloques tal como los escribe la ROM del Spectrum. No hay firma, la extensión es `.tap`; el archivo se descompone entero en bloques.

**Bloque**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | longitud `w` | Número de bytes siguientes (indicador + datos + byte de control), `w ≥ 2`. |
| +2 | 1 | indicador | `0x00`: cabecera, `0xFF`: datos; son posibles otros valores. |
| +3 | `w − 2` | datos | |
| +2+w−1 | 1 | byte de control | XOR del indicador y de todos los bytes de datos. |

Un bloque es una cabecera si el indicador es 0 y hay exactamente 17 bytes de datos.

**Cabecera de la ROM (17 bytes de datos)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | tipo | 0: Program, 1: Number array, 2: Character array, 3: Bytes. |
| +1 | 10 | nombre | Relleno con espacios. |
| +11 | 2 | longitud de los datos | Del bloque siguiente. |
| +13 | 2 | parámetro 1 | Program: número de línea de autoarranque (mayor que 9999: sin autoarranque); Bytes: dirección de inicio; matriz: nombre de la variable en el byte alto. |
| +15 | 2 | parámetro 2 | Program: longitud del programa sin variables; Bytes: en los programas de cinta suele ser 32768. |

## TZX

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K/48K/128K/+2/+3, modelos Timex y clones |
| Emuladores | Spectaculator, Fuse y otros |
| Particularidad | Grabación exacta de la cinta, incluidos los cargadores no estándar |
| Fuentes | Especificación TZX 1.20 (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

Grabación exacta de la cinta: bloques con distintos modos de codificar los pulsos.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 8 | firma | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Versión (1). |
| +0x09 | 1 | minor | Versión (20 para TZX 1.20). |
| +0x0A | … | bloques | Byte ID y cuerpo; la longitud del cuerpo la determina el ID. |

La longitud mínima del archivo es de 10 bytes. Un bloque con un ID desconocido tiene longitud `4 + u32` (como los bloques de extensión).

**Bloques (ID, etiqueta, longitud del cuerpo tras el ID)**

| ID | Etiqueta | Longitud del cuerpo |
|---|---|---|
| `#10` | Standard | `4 + u16 en el desplazamiento 2` (pausa 2, longitud 2, datos) |
| `#11` | Turbo | `0x12 + u24 en 0x0F` |
| `#12` | Pure tone | 4 |
| `#13` | Pulses | `1 + 2·n` (n es el byte 0) |
| `#14` | Pure data | `0x0A + u24 en 7` |
| `#15` | Direct rec | `8 + u24 en 5` |
| `#16` | C64 ROM | `4 + u32` |
| `#17` | C64 turbo | `4 + u32` |
| `#18` | CSW | `4 + u32` |
| `#19` | Generalized | `4 + u32` |
| `#20` | Pause | 2 |
| `#21` | Group start | `1 + n` (n es el byte 0) |
| `#22` | Group end | 0 |
| `#23` | Jump | 2 (i16 relativo al bloque) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n es u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (el campo de longitud = 0; en algunas cintas contiene 4) |
| `#2B` | Signal | 5 (el campo de longitud = 1, nivel) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + byte 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 en 0x10` |
| `#40` | Snapshot | `4 + u24 en 1` |
| `#5A` | Glue | 9 |
| otro | Unknown | `4 + u32` |

Los bloques `#21`–`#28` controlan el orden de reproducción. Las referencias relativas `i16` de los bloques Jump, Call seq y Select se cuentan en bloques.

Xpeccy+ (`tzxBodySize`) usa las mismas longitudes y la misma regla de extensión para un ID desconocido. Fuse (libspectrum) no conoce los bloques `#16`–`#19`, `#26`, `#27`, `#34` ni `#40`.

**Bloque estándar `#10`**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 2 | pausa tras el bloque, ms |
| +2 | 2 | longitud de los datos `L` |
| +4 | `L` | bloque como en TAP: indicador, datos, XOR |

La cabecera y los datos dentro de `#10` están organizados igual que en [TAP](#tap). El registro habitual de un archivo son dos bloques `#10` (cabecera y datos) con una pausa de 1000 ms.

## PZX

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K/48K/128K/+2/+3, modelos Timex y clones |
| Emuladores | Fuse y otros |
| Autor del formato | Patrik Rak, versión 1.0 |
| Particularidad | Los bloques describen, en esencia, pulsos |

Cinta Perfect ZX Tape: los bloques describen, en esencia, pulsos. El archivo empieza por un bloque `PZXT`, con major de la versión 1.

**Bloque**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 4 | etiqueta | Cuatro letras. |
| +4 | 4 | tamaño `S` | Número de bytes siguientes. |
| +8 | `S` | cuerpo | |

**Etiquetas**

| Etiqueta | Nombre | Cuerpo |
|---|---|---|
| `PZXT` | Header | major (1), minor (1) y después cadenas ASCII, cada una terminada en cero: título y luego pares «clave, valor». |
| `PULS` | Pulses | Secuencia de pulsos: una palabra; si el bit 15 está activo, es un contador de repeticiones (bits 0–14) y a continuación la duración. |
| `DATA` | Data | `u32`: bit 31, nivel inicial; bits 0–30, número de bits; cola `u16` (tail, en ciclos); `u8` p0 y `u8` p1, número de pulsos en las secuencias del cero y del uno; p0 × `u16` duraciones para el cero; p1 × `u16` para el uno; datos de `⌈bits / 8⌉` bytes. |
| `PAUS` | Pause | `u32`: bit 31, nivel; bits 0–30, duración en ciclos (3,5 MHz). |
| `BRWS` | Browse | Texto del punto de rebobinado. |
| `STOP` | Stop | Parada de la cinta. |

**Registro estándar de un bloque TAP**

| Bloque | Contenido |
|---|---|
| `PULS` | piloto: contador `0x8000 \| n`, 2168, 667, 735; `n` = 8063 para la cabecera (indicador < 128) y 3223 para los datos |
| `DATA` | número de bits = `longitud × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, ceros `855, 855`, unos `1710, 1710`, datos del bloque TAP |
| `PAUS` | 3 500 000 ciclos (1 segundo) |

## CSW

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum y otros ordenadores con cinta |
| Autor del formato | Ramsoft, versiones 1.01 y 2.0 |
| Particularidad | Solo longitudes de pulsos, sin división en bloques |

La onda cuadrada de una cinta: longitudes de pulsos en muestras. Firma `Compressed Square Wave` + `0x1A`; la versión está en los bytes `+0x17` (major) y `+0x18` (minor).

**Versión 1**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x19 | 2 | frecuencia | Muestras por segundo. |
| +0x1B | 1 | compresión | 1 — RLE. |
| +0x1C | 1 | indicadores | Bit 0 — nivel inicial. |
| +0x1D | 3 | reservado | Ceros. |
| +0x20 | … | datos | RLE |

**Versión 2**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x19 | 4 | frecuencia | Muestras por segundo. |
| +0x1D | 4 | pulsos | Número de pulsos. |
| +0x21 | 1 | compresión | 1 — RLE, 2 — Z-RLE (RLE comprimido con zlib). |
| +0x22 | 1 | indicadores | Bit 0 — nivel inicial. |
| +0x23 | 1 | extensión `H` | Longitud de la extensión de la cabecera. |
| +0x24 | 16 | programa | Nombre del programa, ASCII. |
| +0x34 | `H` | extensión | Se omite. |
| +0x34 + `H` | … | datos | RLE / Z-RLE |

**RLE.** Un byte es la longitud de un pulso en muestras. Byte 0: la longitud no cabe en un byte y está en los cuatro bytes siguientes (`u32`).

**Búsqueda de los bloques de la ROM.** Longitud en T = muestras × 3 500 000 / frecuencia. Los pulsos se toman por pares y se comparan con el tono guía del mismo bloque: guía 2168 (al menos 256 pulsos, velocidad 80–125 %), sincronismo 667 + 735, bit 0: 855 + 855, bit 1: 1710 + 1710.

**Bloques turbo.** Si después del tono guía y el sincronismo de la ROM los bits tienen otra longitud, los pares de pulsos se dividen en dos grupos. El bloque se acepta solo si el XOR de todos sus bytes es 0, y se guarda como `#11` con las longitudes medidas.

## WAV

Grabación de sonido: `RIFF`, longitud, `WAVE` y después fragmentos de 4 letras, longitud `u32` y datos (una longitud impar se completa con un byte).

`fmt `: `+0` tipo (1 PCM, 3 float, `$FFFE`: el tipo está en los dos primeros bytes del GUID en `+24`), `+2` canales, `+4` frecuencia (`u32`), `+14` bits por muestra. `data`: las muestras; las de 8 bits sin signo (centro 128), las demás con signo. Una longitud 0 o mayor que el archivo significa datos hasta el final del archivo.

**Pulsos.** El centro y la amplitud de la señal se toman en ±1,5 ms. Un cambio de nivel cuenta cuando la señal pasa del centro en una parte de la amplitud; su momento es el cruce del centro, con precisión de una parte de muestra. Después los bloques se buscan como en [CSW](#csw).

---

# Discos de otros sistemas

## DSK

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum +3 y +2A; Amstrad CPC; Amstrad PCW (formato 3) |
| Emuladores y utilidades | CPCEMU, emuladores de CPC y +3; SAMdisk y HxCFloppyEmu crean Extended DSK |

Imagen de disco de Amstrad CPC / ZX Spectrum +3 en formato CPCEMU (`MV - CPCEMU`) o Extended (`EXTENDED CPC DSK`). Es un contenedor: dentro hay el sistema de archivos +3DOS (una variante de CP/M 2.2) u otra disposición (SAM Coupé, KDI).

Firma: comienza por `MV - CPC` (primeros 8 bytes) o por `EXTENDED CPC DSK` (primeros 16).

### Contenedor

**Bloque Disk-Info (256 bytes, `+0x00`)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 34 | firma | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` o `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | creador | Nombre del programa. |
| +0x30 | 1 | cilindros | |
| +0x31 | 1 | caras | |
| +0x32 | 2 | tamaño de pista | Solo CPCEMU: tamaño total de la pista con el bloque Track-Info (igual para todas). |
| +0x34 | cilindros × caras | tamaños de pista | Solo Extended: byte alto del tamaño (tamaño = valor × 256, 0: pista sin formatear). No más de 204 entradas. |

Las pistas van en el orden «cilindro, cara».

**Bloque Track-Info (256 bytes antes de los datos de la pista)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 12 | firma | `Track-Info\r\n`. |
| +0x10 | 1 | pista | Número de cilindro. |
| +0x11 | 1 | cara | |
| +0x12 | 2 | — | En Extended, velocidad y modo de grabación. |
| +0x14 | 1 | código de tamaño | N para el formateo. |
| +0x15 | 1 | número de sectores | No más de 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | byte de relleno | |
| +0x18 | 8 × n | lista de sectores | Véase más abajo. |

**Entrada de sector (8 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | longitud de los datos | Longitud real de los datos (solo en Extended) |

| Parámetro | Valor |
|---|---|
| Tamaño del sector | CPCEMU: `128 << N` (N ≤ 8); Extended: el campo de longitud |
| Orden de los datos | Los datos de los sectores van seguidos tras Track-Info, en el orden de la lista |

**Disco +3 vacío (40 × 1)**

| Parámetro | Valor |
|---|---|
| Pistas × caras | 40 × 1 |
| Sectores | 9, R = 1…9 de 512 bytes (N = 2) |
| GAP#3 | `0x2A` |
| Relleno | `0xE5` |
| Tamaño de pista | `0x1300` (256 + 9 × 512) |
| Tamaño del archivo | 194 816 bytes |
| Registro de formato en el sector de arranque | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, una cara, 40 pistas, 9 sectores, N = 2, 1 pista reservada, bloque de 1 KB, 2 bloques de directorio, GAP `2A`/`52`) |
| Libre | 173 KB |

El byte 15 del registro de formato es el «checksum fiddle byte»: si la suma de los 512 bytes del sector es igual a 3 módulo 256, el disco +3 se considera de arranque (DOS BOOT lee el sector en `FE00h` y entra en `FE10h`; manual del +3, cap. 8, parte 27; seasip.info «Amstrad CP/M disc formats»).

### Sistema de archivos +3DOS

**El registro del formato de disco** (especificación, 10 bytes) está en el sector de menor número (min R) de la pista 0, cara 0. Si su primer byte es `0xE5`, rige el registro estándar del +3.

| Desplazamiento | Campo | Valores admitidos |
|---|---|---|
| +0 | tipo de formato | 0 (+3, Amstrad) o 3 (PCW, dos caras). |
| +1 | caras (bits 0–1) | 0: una cara; 1: dos, alternadas; 2: dos, consecutivas (PCW: cara 0 hacia fuera, cara 1 de vuelta). El bit 7 es doble densidad de pistas (double track). |
| +2 | pistas por cara | 1…83 |
| +3 | sectores por pista | 1…18 |
| +4 | código de tamaño del sector | 2 (512 bytes) |
| +5 | pistas reservadas | |
| +6 | desplazamiento de bloque (BSH) | 1…4: bloque de `128 << valor` bytes |
| +7 | bloques para el directorio | no 0 y menor que el total de bloques |
| +8, +9 | GAP de lectura/escritura y de formateo | |

El formato del disco se determina por el menor R de la pista 0, cara 0.

| R mínimo | Formato |
|---|---|
| `0xC1` | CPC Data (sin pistas reservadas) |
| `0x41` | CPC System (2 pistas reservadas) |
| en otro caso | Según el registro de formato |

Formato CPC: hasta 40 pistas, 9 sectores de 512 bytes, bloque de 1024 bytes, directorio de 2 bloques. Si el primer byte del registro es `EB`/`E9` (salto de PC/MSX) o hay `SDOS` en el desplazamiento 204 (MDOS), el disco no es +3.

Magnitudes derivadas:

| Magnitud | Cálculo |
|---|---|
| Bloques | `(pistas × número de caras − reservadas) × sectores × 512 / tamaño del bloque`. |
| Punteros de bloque | Si hay más de 255 bloques, 8 punteros de 2 bytes en la entrada; si no, 16 de 1 byte. |
| Entradas de directorio | `bloques de directorio × tamaño del bloque / 32`. |
| EXM | `(punteros × tamaño del bloque / 16384) − 1`; la cobertura de una entrada no es menor de 16 KB. |

**Entrada de directorio (32 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | usuario | 0…15: archivo; `0xE5`: borrado; el resto: no es un archivo. |
| +1 | 8 | nombre | 7 bits; el bit 7 son atributos. |
| +9 | 3 | extensión | 7 bits; el bit 7 son atributos (R/O, SYS, archivo). |
| +12 | 1 | EX | Los 5 bits bajos son el número de extent lógico. |
| +13 | 1 | S1 | No se usa. |
| +14 | 1 | S2 | Los 6 bits bajos son la parte alta del número de extensión: extensión = `S2 × 32 + EX`. |
| +15 | 1 | RC | Número de registros de 128 bytes en la última extensión (no más de 0x80). |
| +16 | 16 | bloques | Números de bloque (bytes o palabras); los nulos se omiten. |

Un archivo son las entradas del mismo usuario, nombre y extensión, ordenadas por extent. Una entrada física cubre `EXM + 1` extents lógicos. Tamaño del archivo: `(extent de la última entrada × 128 + RC) × 128`, pero no mayor que el de los bloques que hay.

**Cabecera PLUS3DOS (128 bytes) al principio del archivo**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 8 | firma | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | edición | 1. |
| +10 | 1 | versión | 0. |
| +11 | 4 | tamaño del archivo | Con la cabecera. No menor que 128. |
| +15 | 1 | tipo | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | longitud | De los datos. |
| +18 | 2 | parámetro 1 | Línea de autoarranque (Program) / dirección de inicio (Code) / nombre de la matriz. |
| +20 | 2 | parámetro 2 | Program: longitud sin variables; Code: en los programas de cinta, 32768. |
| +22 | 105 | — | No se usa, ceros. |
| +127 | 1 | suma de comprobación | Suma de los bytes `+0…+126` módulo 256. |

**Cabecera AMSDOS (Amstrad CPC), 128 bytes.** Un archivo sin cabecera PLUS3DOS puede tener una cabecera AMSDOS.

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 1 | usuario (0…15) |
| +1 | 8 | nombre |
| +9 | 3 | extensión (bytes 1–11: ASCII imprimible, el bit 7 se ignora) |
| +18 | 1 | tipo: bits 1–3: 0 BASIC, 1 binario, 2 pantalla, 3 ASCII; bit 0: protección |
| +21 | 2 | dirección de carga |
| +24 | 2 | longitud lógica |
| +26 | 2 | punto de entrada |
| +64 | 3 | longitud del archivo (24 bits) |
| +67 | 2 | suma de comprobación: suma de los bytes `+0…+66` (16 bits); una cabecera nula no cuenta |

**Escritura de un archivo.** Datos: cabecera PLUS3DOS (si la hay) + datos, completados hasta un registro de 128 bytes con el byte `0x1A`; el resto del bloque se rellena con `0xE5`. EX y S2 guardan la extensión lógica más alta que alcanza la entrada; RC, el número de registros en ella. El borrado pone `0xE5` en el byte de usuario de todas las entradas del archivo.

**Protección contra copia.** Un trazado irregular de las pistas, punteros fuera del disco, un mismo bloque en dos archivos o una misma extensión dos veces son indicios de protección; esos discos no tienen un directorio normal.

## D80, D40

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con Didaktik 40/80, Didaktik Gama y Didaktik M |
| Máquinas y DOS | Didaktik 80 y Didaktik 40 con el sistema MDOS (Chequia, Eslovaquia) |
| Fuente | Libro «Rutiny ROM D40» (George K., Proxima, 1993) |

Discos Didaktik 80 y Didaktik 40 con el sistema MDOS.

| Parámetro | Valor |
|---|---|
| Firma | `SDOS` en el desplazamiento 204 del sector de arranque |
| Número de sectores | de 15 a 1705 |
| Tamaño de la imagen | `sectores × 512` (368 640 para 40 × 2 × 9, 737 280 para 80 × 2 × 9) |
| Extensiones | `d80`, `d40`; la imagen puede estar truncada a un número entero de sectores de 14 a 1705 |

**Disposición.** Sector de 512 bytes. El sector lógico `n` está en el archivo en el desplazamiento `n × 512`; las caras se alternan por cilindros.

| Sectores lógicos | Función |
|---|---|
| 0 | Sector de arranque. |
| 1–5 | FAT (5 sectores). |
| 6–13 | Directorio: 128 entradas de 32 bytes. |
| 14… | Datos de los archivos. |

**Sector de arranque**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x80 | 8 | registro de la unidad A | Véase «Registro de unidad» más abajo. |
| +0x8C | 8 | registro de la unidad B | lo mismo para la otra unidad. |
| +0xB0 | 8 | registro de formato | Como la unidad A: marca. |
| +0xB1 (177) | 1 | indicadores de formato | Bit 4: dos caras; bit 3: formateado en Didaktik 40; bit 2 en los de 80 pistas. |
| +0xB2 (178) | 1 | pistas por cara | |
| +0xB3 (179) | 1 | sectores por pista | |
| +0xB4 (180) | 1 | | 0. Copia del formato en `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | etiqueta | Nombre del disco. |
| +0xCA (202) | 2 | identificador aleatorio | Distingue discos con el mismo nombre. |
| +0xCC (204) | 4 | `SDOS` | Firma. |

**Registro de unidad (8 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | marca | `0x81`: unidad que formateó el disco. |
| +1 | 1 | indicadores |  |
| +2 | 1 | pistas |  |
| +3 | 1 | sectores | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | indicadores |  |
| +6 | 1 | pistas |  |
| +7 | 1 | sectores |  |

Total de sectores: `pistas × caras × sectores`; no más de 1705 (5 × 341 entradas de FAT) y más de 14.

**FAT (12 bits, una entrada por sector lógico).** Cada sector de FAT contiene 341 entradas. Un par de entradas contiguas A, B ocupa 3 bytes: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. La última entrada (la 341) del sector ocupa los dos últimos bytes; el nibble bajo del byte 511 no se usa (en discos reales, `0xD`). La entrada `n` está en el sector `1 + n / 341`.

| Valor | Significado |
|---|---|
| `0x000` | Sector libre. |
| `0x002`…`0xBFF` | Siguiente sector de la cadena. |
| `0xC00` | Único sector de un archivo vacío (de longitud cero). |
| `0xDDD` | Reservado: arranque, FAT, directorio y sectores más allá del final del disco. |
| `0xDFF` | Sector marcado como defectuoso al formatear. |
| `0xE00`–`0xFFF` | Último sector del archivo: `0xE00 + (longitud % 512)`. |

**Entrada de directorio (32 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 1 | tipo | `P` programa, `B` bytes, `N` matriz numérica, `C` matriz de caracteres, `S` instantánea, `Q` secuencia; `0xE5`: borrado. Se admite cualquier ASCII imprimible (`0x21–0x7E`). |
| +0x01 | 10 | nombre | Relleno con ceros. |
| +0x0B | 2 | longitud (16 bits bajos) | |
| +0x0D | 2 | parámetro 1 | Inicio; en `P`, línea de autoarranque. |
| +0x0F | 2 | parámetro 2 | En `P`, longitud sin variables. |
| +0x11 | 2 | primer sector | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | atributos | Bits HSPARWED (bit 7: H … bit 0: D). En los archivos nuevos, `0x0F` (R, W, E, D). |
| +0x15 | 1 | longitud (byte alto) | 24 bits en total. |
| +0x16 | 10 | — | No se usa (`0xE5`). |

Una entrada formada solo por `0xE5` o solo por ceros no está usada.

**Escritura de un archivo.** Un archivo nuevo ocupa los sectores libres de menor número (`FRBLOCK` en MDOS). El último sector recibe el valor `0xE00 + (longitud % 512)`; un archivo vacío, un sector con el valor `0xC00`. Los datos del último sector se completan con ceros. El borrado pone `0xE5` en el tipo.

**Disco vacío**

| Parámetro | Valor |
|---|---|
| Tipos | D40 (40 pistas, 360 KB) o D80 (80 pistas, 720 KB) |
| Caras, sectores por pista | Dos caras, 9 sectores |
| Sector de arranque | Registro de la unidad A con la marca `0x81`, el de la unidad B con otro tipo; etiqueta; dos bytes aleatorios; `SDOS` |
| Sectores 0–5 | Nulos |
| FAT | El nibble bajo del último byte de cada sector es `0xD`; entradas `0xDDD` para los sectores 0–13 y para todos los que quedan más allá del final del disco |
| Último byte del sector de FAT | `0x0D` si la última entrada del sector está libre y `0xDD` si es `0xDDD`: así resulta en el último sector de FAT en D80 y en los tres últimos en D40 |
| Directorio y datos | Rellenos con `0xE5` |

En el FAT de MDOS no hay suma de comprobación.

## MBD, MBH

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con MB-02 y MB-02+ |
| Máquinas y DOS | Controlador MB-02 (y MB-03), sistema BS-DOS |

Sistema BS-DOS del controlador MB-02 (y MB-03).

| Extensión | Qué es |
|---|---|
| `.mbd` | Imagen de disquete: sectores de 1024 bytes, numerados desde 0 en el orden en que están en el archivo. El tamaño del archivo es `pistas × caras × sectores × 1024` |
| `.mbh` | Imagen de disco duro: una serie de ranuras de 2 MiB (2 097 152 bytes), cada una un disco `.mbd` completado con el byte `0xFF`. El tamaño es múltiplo de 2 MiB |

**Sector de arranque (ranura 0; los valores son palabras little-endian, salvo donde se indique)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 2 | salto (JR) | Al código de arranque; en los discos nuevos, `18 7E`. |
| +0x02 | 2 | firma | `80 02`. |
| +0x04 | 2 | pistas | No 0. |
| +0x06 | 2 | sectores por pista | No 0. |
| +0x08 | 2 | caras | 1 o 2. |
| +0x0A | 2 | sectores por clúster | 1. |
| +0x0C | 2 | primer sector de la lista de directorios | |
| +0x0E | 2 | sectores de FAT (una copia) | 1…4. |
| +0x10 | 2 | longitud de la FAT en bytes | `⌈longitud / 1024⌉` es igual al campo anterior; no menor que `2 × número de sectores`. |
| +0x12 | 2 | primer sector de FAT, copia 1 | |
| +0x14 | 2 | primer sector de FAT, copia 2 | |
| +0x16 | 4 | constantes | Se desconoce su función; normalmente `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | sectores 2–4 de FAT, copia 1 | Números de sector (en bytes); en un disco nuevo, `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | sectores 2–4 de FAT, copia 2 | En un disco nuevo, `07`, `08`, `09`. |
| +0x20 | 6 | constantes | Se desconoce su función; normalmente `00 01 01 00 00 00`. |
| +0x26 | 26 | etiqueta del disco | |
| +0x40 | 32 | bytes aleatorios | Identificador del disco. |

Los sectores de FAT y de la lista de directorios están dentro del disco (desde el sector 2); el número total de sectores no excede la ranura (2 MiB).

**FAT.** Una palabra por sector lógico (el número de palabras es igual al de sectores). Para los sectores 0 y 1 no hay entradas: la palabra 0 lleva el byte de control, la palabra 1, `0xFF00`.

- El byte de control es el byte alto de la palabra 0 (byte 1 de la tabla): la suma de los bytes de la tabla desde el desplazamiento 2 hasta la longitud de la FAT, módulo 256. Hay dos copias de la FAT.
- Valor de la palabra de FAT:

| Palabra | Significado |
|---|---|
| `0x0000` | Libre |
| `0xFFFF` | Más allá del final del disco |
| Bit 15 | Ocupado |
| Bit 15 y bit 14 activos | Los bits 0–13 dan el siguiente sector de la cadena |
| Bit 14 a cero | Último sector: los bits 0–13 dan el número de bytes ocupados en él (1…1024) |

**Lista de directorios.** Cadena de sectores desde `+0x0C`; 4 bytes por cada número de directorio.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | indicadores | Bit 7: el directorio existe |
| +1 | 1 | — | Se desconoce su función (en la raíz de un disco nuevo, `0x06`) |
| +2 | 2 | primer sector | Los bits 0–13 son el primer sector del directorio |

Números 0…255; 0 es la raíz.

**Directorio.** Cadena de sectores con 32 entradas de 32 bytes. La ranura 0 es la cabecera del propio directorio.

| Desplazamiento | Tamaño | Campo (ranura 0) |
|---|---|---|
| +0 | 1 | indicadores `0x80` |
| +1 | 2 | hora (palabra de MS-DOS) |
| +3 | 2 | fecha (palabra de MS-DOS) |
| +5 | 1 | número del directorio padre (un directorio igual a sí mismo es el de nivel superior) |
| +6 | 26 | nombre del directorio |

Entradas de archivo (ranuras 1…):

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | indicadores | Bit 7: entrada ocupada; bit 5: la cabecera de cinta es válida; bit 4: hay cuerpo. Bit 7 a cero: borrada. |
| +1 | 2 | hora | Palabra de MS-DOS. |
| +3 | 2 | fecha | Palabra de MS-DOS. |
| +5 | 17 | cabecera de cinta | Véase más abajo. |
| +22 | 2 | dirección | Desde donde se guardó el cuerpo (para programas `PROG`, `0x5CCB`). |
| +24 | 4 | longitud del cuerpo | 32 bits. |
| +28 | 1 | indicador de bloque del cuerpo | `0xFF`. |
| +29 | 1 | atributos | En los discos conocidos, 0. |
| +30 | 2 | primer sector | |

**Cabecera de cinta en el registro (17 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +5 | 1 | tipo | 0–3. |
| +6 | 10 | nombre |  |
| +16 | 2 | longitud |  |
| +18 | 2 | parámetro 1 |  |
| +20 | 2 | parámetro 2 |  |

Una entrada de solo ceros es una ranura vacía. El archivo se lee siguiendo la cadena de la FAT; la suma «(sectores − 1) × 1024 + bytes del último» es igual a la longitud del directorio. El nombre del archivo tiene hasta 10 bytes y el del directorio, hasta 26.

**Disquete vacío**

| Parámetro | Valor |
|---|---|
| Tamaño | 82 pistas × 2 caras × 11 sectores = 1804 sectores (1 847 296 bytes) |
| Sector de arranque | `18 7E 80 02`, geometría, constantes, etiqueta, 32 bytes aleatorios |
| FAT | Sectores 2–5 (copia 1) y 6–9 (copia 2), 4 sectores cada una, longitud `0x1000` |
| Lista de directorios | Sector 10 |
| Directorio raíz | Sector 11, nombre `..noname..` |
| Sectores más allá del final del disco en la FAT | `0xFFFF` |
| Resto de la imagen | Ceros |

## MGT

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con +D o DISCiPLE; SAM Coupé |
| Máquinas y DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); la misma disposición en SAM Coupé (SAMDOS, MasterDOS); véase [SAM Coupé](#sam-coupé) |
| Emuladores | Fuse (+D, DISCiPLE), SimCoupé |

Discos +D (MGT) y DISCiPLE (G+DOS). El tamaño de la imagen es de 819 200 bytes (80 pistas × 2 caras × 10 sectores × 512), extensión `mgt`.

**Disposición**

| Qué | Valor |
|---|---|
| Archivo | Pista 0 cara 0, pista 0 cara 1, pista 1 cara 0 y así sucesivamente. |
| Dirección del sector | Byte de pista: los 7 bits bajos son el cilindro 0–79, el bit 7 es la cara 1; sector 1–10. |
| Desplazamiento en la imagen | `((cilindro × 2 + cara) × 10 + sector − 1) × 512`. |
| Directorio | Cara 0, pistas 0–3: 40 sectores, 80 entradas de 256 bytes, dos por sector. |
| Datos | Cara 0 pistas 4–79 (760 sectores), después toda la cara 1 (800): 1560 sectores. |
| Sector de datos | 510 bytes del archivo y dos bytes de enlace: pista siguiente, sector siguiente (0, 0: fin de la cadena). |

No hay tabla de asignación: la ocupación es la unión de los mapas de sectores de 195 bytes de todas las entradas del directorio. El número de sectores de un archivo va de 1 a 1560.

**Entrada de directorio (256 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | tipo | Bits 0–4: tipo; bit 6: protección; bit 7: oculto; 0: entrada libre. |
| +1 | 10 | nombre | Relleno con espacios. |
| +11 | 2 | número de sectores | big-endian. |
| +13 | 1 | primera pista | |
| +14 | 1 | primer sector | |
| +15 | 195 | mapa de sectores | El bit 0 del byte 15 es la pista 4 sector 1 de la cara 0; orden de los bits: el menos significativo primero; después los sectores en el orden del área de datos. |
| +210 | 46 | según el tipo | Véase más abajo. |

Para los tipos con cabecera (1 BASIC, 2 y 3 matrices, 4 CODE, 7 SCREEN$), los bytes `+211…+219` duplican la cabecera de 9 bytes que está al principio del primer sector del archivo:

| Desplazamiento de la entrada | Tamaño | Campo | BASIC | matriz | CODE |
|---|---|---|---|---|---|
| +211 | 1 | tipo de la cabecera de cinta | | | |
| +212 | 2 | longitud | sí | sí | sí |
| +214 | 2 | inicio | 23755 | | sí (`param1`) |
| +216 | 2 | | longitud sin variables (`param2`) | nombre de la matriz (`param1`) | no se usa (`0xFFFF`, como en G+DOS) |
| +218 | 2 | | autoarranque (`param1`) | no se usa | dirección de autoarranque |

Los registros de las instantáneas se guardan en `+220…+241`. Longitud de la instantánea: 49 152 (48K) o 131 073 (128K) bytes.

**Tipos de archivo**

| Código | Nombre |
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

Los tipos 14 y 15 no están definidos. SCREEN$ ocupa 6912 bytes en la dirección 16384.

**Cabecera SAM (9 bytes al principio del primer sector del archivo)**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 1 | tipo |
| +1 | 2 | longitud módulo 16384 |
| +3 | 2 | desplazamiento de inicio |
| +5 | 2 | `FF FF` |
| +7 | 1 | longitud en páginas |
| +8 | 1 | página de inicio |

| Qué | Valor |
|---|---|
| Longitud de un archivo SAM según la entrada de directorio | `byte +239 × 16384 + (palabra +240 & 0x3FFF)` |
| Línea de autoarranque de SAM BASIC | Palabra en el desplazamiento de la entrada `+243`, si el byte `+242` no es `0xFF` y la propia palabra no es `0xFFFF` |

Para los tipos 1, 2, 3, 4, 7 y los tipos SAM, los 9 primeros bytes de los datos del archivo son la cabecera. Para los demás tipos, el archivo es toda la cadena de sectores.

**Particularidades**

- En +D la entrada 0 es un archivo normal; en MasterDOS, sus bytes 210–219 guardan el nombre del disco.
- Si el byte 255 de la entrada 0 no es 0, el directorio es más largo que 4 pistas (MasterDOS, Betados): las pistas adicionales están en el mismo lugar que los mapas de sectores.

## SAM Coupé

| Dónde se usa | |
|---|---|
| Ordenadores | SAM Coupé |
| Máquinas y DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emuladores | SimCoupé (contenedor SAD) |
| Utilidades | SAMdisk y HxCFloppyEmu crean Extended DSK |

Los discos del SAM Coupé (SAMDOS, MasterDOS) están organizados como [MGT](#mgt): 80 pistas × 2 caras × 10 sectores × 512, directorio de SAMDOS. Los contenedores pueden estar empaquetados con gzip.

| Contenedor | Criterio | Disposición |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 bytes, directorio SAM/+D | Pistas con caras, como en MGT. |
| `.sad` (SimCoupé) | Comienza por `Aley's disk backup` | Cabecera de 22 bytes, 819 200 bytes de sectores: cara 0 (pistas 0–79), después cara 1. |
| Extended DSK (CPCEMU) | Firma DSK, disposición SAM | Los sectores se toman del DSK. |

**SAD**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | caras (2) |
| +0x13 | 1 | pistas (80) |
| +0x14 | 1 | sectores por pista (10) |
| +0x15 | 1 | tamaño del sector / 64 (8 = 512 bytes) |
| +0x16 | 819 200 | sectores: desplazamiento de la pista `(cara × 80 + cilindro) × 5120`, sectores en orden |

El tamaño del archivo es `22 + 819 200`.

**Disposición SAM en DSK**

| Condición | Valor |
|---|---|
| Caras | Una o dos |
| Pistas 0–3 de la cara 0 | Al menos en una de ellas hay sectores con R = 1…10 de 512 bytes |
| Adicionalmente (una de las dos) | El número de cilindros no es menor que 70; o bien el primer sector del directorio parece un directorio SAM: cada una de las dos primeras entradas está libre o tiene un tipo conocido 1–31 y un nombre imprimible de 10 caracteres, y al menos una está ocupada |
| Resto de pistas | Pueden ser cualesquiera (protección contra copia, pistas sin formatear) |

La condición sobre el número de cilindros distingue un disco SAM de un disco +3 protegido con la misma disposición (por ejemplo, Final Fight: 45 pistas). Si en un Extended DSK faltan pistas o sectores, los sectores que faltan se consideran nulos.

Un archivo SAM (SAM BAS, SAM CODE, SAM SCR$, etc.) se guarda con una cabecera de 9 bytes (véase [MGT](#mgt)).

## OPD

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con Opus Discovery |
| Máquinas y DOS | Opus Discovery (Opus Supplies, 1984) |
| Emuladores | Fuse |
| Extensiones | `.opd`, `.opu` |
| Fuentes | `opus.rs` de dskmanager-rust (fórmula del desplazamiento del sector, entradas de directorio, marca de fin) |

Discos Opus Discovery (Opus Supplies, 1984).

| Parámetro | Valor |
|---|---|
| Tamaño | Un número entero de pistas de 18 sectores de 256 bytes (no más de 4096 pistas) |
| Registro del disco | Al principio del directorio, en el desplazamiento `+0x100`, hay un registro `FF 00 00 00 nn 00 …`, donde `nn` es el último sector del directorio, 1…15 |

**Tamaños**

| Pistas × caras | Tamaño, bytes |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Sector de arranque (sector 0 de la imagen, 256 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | `18 05` | JR al código de arranque. |
| +2 | 1 | pistas por cara | |
| +3 | 1 | sectores por pista | 18. |
| +4 | 1 | indicadores | `0x40`: sectores de 256 bytes; `0x10`: dos caras. |
| +5 | 2 | identificador del disco | Dos bytes. |
| +7 | 24 | cargador de la geometría | Constante. |
| a continuación | | `FF` | Hasta el final del sector. |

La geometría se toma de `+2` y del bit `0x10` de los indicadores; es correcta si `pistas × caras × 4608` es igual al tamaño del archivo.

**Sectores lógicos.** El directorio y los archivos se direccionan por sectores lógicos `n`; el físico es `s = n + 1` (tras el sector de arranque). Recorren todas las pistas de la cara 0 y después la cara 1, mientras que en el archivo de la imagen las caras de cada pista están juntas. Desplazamiento en el archivo:

`((pista × caras + cara) × 18 + sector_en_pista) × 256`, donde `cara = s / (pistas × 18)`, `pista = (s / 18) mod pistas`, `sector_en_pista = s mod 18`.

En una sola cara es simplemente `s × 256`.

**Directorio.** Desde el sector lógico 0: entradas de 16 bytes.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | bytes en el último sector − 1 | Solo el byte bajo, el alto es 0. |
| +2 | 2 | primer sector | |
| +4 | 2 | último sector | |
| +6 | 10 | nombre | |

- La entrada 0 es el propio disco: el nombre es la etiqueta, palabras `00FF`, `0000` (primer sector) y el último sector del directorio (6 en un disco lleno: 7 sectores, 111 archivos; 3 o 1 en los pequeños).
- Un nombre que empieza por `E5` (o una entrada formada por un único byte repetido) es una entrada libre.
- Una entrada con último sector `FFFF` es una marca de fin: tras los archivos, el directorio contiene `FF 00 nn nn FF FF` y la etiqueta (el número de sectores del disco en el campo del primer sector; puede haber varias marcas).
- Las entradas de archivo van compactas, en el orden de los primeros sectores; el espacio libre son los huecos entre archivos. El archivo es continuo; tamaño con la cabecera: `(último − primero) × 256 + palabra0 + 1`.
- Una entrada pertenece al disco si `palabra0 < 256`, el primer sector no es menor que el número de sectores del directorio, el primero no es mayor que el último y el último está dentro del disco.
- No hay tabla de asignación.
- En algunos discos (Scene+ 056) el primer sector del directorio está pisado por una copia del sector de arranque: los 2 primeros bytes son `18 05`, el sector 0 es igual al sector 1; entonces el directorio se lee desde el segundo sector y la etiqueta se toma de la marca de fin.

**Cabecera del archivo (7 bytes).** Los archivos de BASIC empiezan por una cabecera de cinta:

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 1 | tipo: 0 programa, 1 matriz numérica, 2 matriz de caracteres, 3 código |
| +1 | 2 | longitud de los datos |
| +3 | 2 | parámetro 1: línea de autoarranque (programa) o dirección (código) |
| +5 | 2 | parámetro 2: longitud del programa sin variables |

La cabecera es válida si el tipo es 0–3 y la longitud es igual a la cantidad de datos (o menor en 1). Si no, el archivo no tiene cabecera (texto de Tasword, PRINT#, ajustes, listados de BASIC). Un programa sin autoarranque lleva la línea `0x8000` o mayor.

## KDI

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con Kempston Disk Interface |
| Máquinas y DOS | Kempston Disk Interface (también Sandy DISCO / FDD), sistema KDOS; los discos Watford SP-DOS están organizados igual |
| Fuente | `disk-kdos.js` del emulador ZX-M8XXX |

Discos Kempston Disk Interface (KDOS).

**Contenedor**

| Parámetro | Valor |
|---|---|
| Formato | Extended DSK (creadores SAMdisk, HxCFloppyEmu), véase [DSK](#dsk) |
| Pistas × caras | 80 × 2 |
| Sectores | 10 de 512 bytes, números de sector R = 0…9 (desde cero), C es la pista, H es la cara |
| Pistas sobrantes | Después de las 80 pistas puede haber sobrantes (en una muestra, 83) |
| Número de bloques | `min(cilindros, 80) × 10` |

**Criterios de KDI**

| Criterio | Valor |
|---|---|
| Pista 20 de la cara 0 | Contiene los sectores R = 0…9 de 512 bytes |
| Sector 0 de la pista | Registro del disco (condiciones más abajo) |

| Registro del disco (sector 0) | Condición |
|---|---|
| Tres primeros bytes | Ceros |
| Mapa de bits de bloques | Están ocupados los bloques 200–204 y el byte inmediatamente posterior al mapa (`+0xC4`, «bloques» 800…807) es `FF` |
| Primer sector del directorio (R = 1) | Consta de entradas: enteras `A5`, o enteras ceros, o `00 00` y un tipo no mayor que 3 en el byte 2; la primera entrada es entera `A5` o de tipo no mayor que 3 |

**Bloques**

| Parámetro | Valor |
|---|---|
| Tamaño del bloque | 1024 bytes, dos sectores |
| Numeración | Por caras de la pista: la pista `t`, cara `s` llevan los bloques `(2t + s) × 5 … +4`, el bloque `5i + k` son los sectores `2k` y `2k + 1` de esa cara de la pista |
| Total | 800 bloques |

**Directorio.** Pista 20, cara 0 (bloques 200…204).

El sector 0 es el registro del disco:

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | etiqueta | |
| +0x0D | 4 | `00 00 00 80` | El valor `0x80` en el desplazamiento `+0x10`, el resto ceros. |
| +0x11 | 10 | ceros | |
| +0x1B | 9 | geometría | `A5 32 50 09 01 00 00 20 03`: 0x50 son las pistas (80), 9 es el último sector. |
| +0x24 | | `A5` | Hasta `+0x60`. |
| +0x60 | 100 | mapa de bits de bloques | Bloques 0…799. El bit 0 del primer byte es el bloque 0; bit a 1: bloque ocupado. |
| +0xC4 | | `FF` | Hasta `+0x100`. |
| +0x100 | 144 | tabla de hashes | Un byte por posición del directorio: hash del nombre, 0: posición libre. |

El mapa coincide con los bloques de los archivos más los bloques del directorio (en un disco SP-DOS, además, los bloques 0…9, área del sistema).

**Hash del nombre** (ROM K-DOS 2.1, `$14D6`): para cada uno de los 10 bytes del nombre, `C = RLCA(byte XOR C)`, empezando por `C = 0`; un resultado 0 se sustituye por 1. Para el nombre `AUTO` es `93`.

Los sectores 1…9 son entradas de 32 bytes (16 por sector, 144 en el directorio). El formateo llena el directorio con el byte `A5`; una entrada no ocupada es entera `A5` (o ceros).

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | tipo | 0 programa, 1 matriz numérica, 2 matriz de caracteres, 3 código. |
| +3 | 10 | nombre | |
| +13 | 2 | longitud | |
| +15 | 2 | parámetro 1 | Autoarranque (programa) o dirección (código); en una matriz, el byte del nombre. |
| +17 | 2 | parámetro 2 | Longitud del programa sin variables. |
| +19 | 3 | ceros | |
| +22 | 1 | bloques | |
| +23 | 2 | primer bloque | |
| +25 | 7 | ceros | |

Una entrada pertenece al disco si `primero + bloques ≤ bloques del disco` y `bloques × 1024 ≥ longitud`. Un programa sin autoarranque tiene el parámetro 1 `0x8000`.

**Archivo.** Bloques consecutivos (no hay lista de bloques), sin cabecera; los datos son los primeros `longitud` bytes, el resto del último bloque es nulo. Un archivo nuevo de KDOS ocupa el primer tramo libre adecuado del mapa. Los archivos de SP-DOS no están en el orden del directorio. El tamaño del archivo no excede de 64 bloques (65 535 bytes).

**Relleno**

| Qué | Valor |
|---|---|
| Bloques libres y directorio sin usar | Llenos de `A5` |
| Cabecera de pista EDSK | Byte de relleno `E5`, GAP `0x52` (SAMdisk; en HxCFloppyEmu `0x4E`) |

Se desconoce la función de los demás bytes constantes del registro del disco y del registro de archivo, así como el almacenamiento de las matrices.

## IS-DOS

| Dónde se usa | |
|---|---|
| Ordenadores | Clones del Spectrum con IS-DOS: Pentagon, ATM, Scorpion |
| Máquinas y DOS | Iskra Soft DOS en ZX Spectrum y ATM |
| Fuentes | Complemento xISD para Far (`iSDOS.hpp`); artículo en Info Guide #07 |

Iskra Soft DOS (ZX Spectrum y ATM).

**Contenedores**

| Contenedor | Disposición |
|---|---|
| [FDI](#fdi) | 5 sectores de 1024 bytes por pista, numeración 1–4 y 9, el sector de arranque empieza por `18 5E` |
| [UDI](#udi) | Con la misma disposición |
| [TD0](#td0) | Con la misma disposición |
| IMG en bruto | Bloques consecutivos (`sv_image.com`, partición de disco duro) |

**Bloques.** El disco se direcciona por bloques de 256 bytes.

| Contenedor | Bloque `c` |
|---|---|
| FDI, UDI, TD0 | Cuarto `c mod 4` del sector número `(c mod 20) / 4` de la pista lineal `c / 20` (los sectores en el orden de los números R; xISD toma el orden de la tabla de sectores en `+0x40` del bloque de arranque y admite sectores de 256 y 512 bytes) |
| IMG | Bytes `c × 256 …` |

**Criterios**

| Contenedor | Criterio |
|---|---|
| FDI, UDI, TD0 | Sector de arranque `18 5E` en el primer sector de 1024 bytes de la pista 0 |
| IMG en bruto | Longitud no menor de 768 y múltiplo de 256; marca `DSK` en el desplazamiento 10 o 13; los dos primeros bytes `00 00` o `18 5E`; el directorio raíz (palabra en `+0x14`) está dentro de la imagen |

**Bloque de arranque (bloque 0)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (en una imagen en bruto se admite `00 00`). |
| +2 | 8 u 11 | nombre del volumen | 8 caracteres antes de la marca `DSK` en `+10`, o bien 11 caracteres antes de la marca `DSK` en `+13` (desde el 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | bloques en el disco | 0: según el tamaño de la imagen. Si es mayor que los que hay en la imagen, la imagen está truncada. |
| +0x14 | 2 | bloque del directorio raíz | 3 o 4. No 0. |

**Mapa de bloques libres.** A partir del bloque 1, un bit por bloque, el bit más significativo primero; un bloque de 256 bytes = 2048 bits; el número de bloques del mapa es `⌈bloques del disco / 2048⌉`. Bit activo: bloque ocupado.

**Directorio.** El directorio es un archivo de entradas de 32 bytes. La primera entrada es la cabecera del propio directorio (la entrada que guarda el directorio padre, pero con el tamaño verdadero). Una entrada con el primer byte del nombre 0 está libre (xISD, en cambio, mira el bit `0x01` de los atributos). Si en la cabecera el tamaño es menor que en el directorio padre, rige el menor (el directorio se ha reducido).

**Entrada (32 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 8 | nombre | cp866, relleno con espacios. |
| +8 | 3 | extensión | cp866. |
| +11 | 1 | atributos | Véase más abajo. |
| +12 | 2 | dirección de carga | Para un archivo de código; 0: datos. |
| +14 | 3 | longitud | 24 bits; en una carpeta solo 16 bits (`+14…+15`). |
| +17 | 2 | primer bloque | En un archivo fragmentado, el bloque de la tabla de extents. |
| +19 | 1 | | En xISD, `systemFlag`. |
| +20 | 6 | | En xISD, reservado. |
| +26 | 2 | suma de comprobación del archivo | |
| +30 | 2 | fecha de creación | Palabra de MS-DOS: `aaaaaaam mmmddddd`, año a partir de 1980. |

**Atributos (`+11`)**

| Bit / valor | Significado |
|---|---|
| `0x01` | La entrada existe; a cero: archivo borrado. |
| `0x20` | Carpeta. |
| `0x40` | El archivo es continuo desde el primer bloque; si no, tabla de extents. |
| `0xFF` | Archivos del sistema `device.sys` y `boot.sys`; no borrado y no carpeta. |

Los bloques de archivos borrados pueden estar ocupados por otros archivos.

**Tabla de extents** (un bloque): un byte con el número de extents (no más de 85) y después, de 3 bytes cada uno: primer bloque (16 bits) y número de bloques (8 bits). Los bloques del archivo son extents consecutivos, exactamente las que hacen falta para la longitud.

**Suma de comprobación del archivo.** La suma de todos los bytes del archivo (16 bits, módulo 65 536) más el valor guardado en la entrada debe dar 0 (`ch+2.com` en IS-DOS). El valor 0 en la entrada significa «sin suma».

---

# Microdrive y Sinclair QL

## MDR

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con Interface 1 |
| Máquinas y DOS | ZX Interface 1 y ZX Microdrive (ZX Spectrum) |
| Emuladores | Fuse, Spectaculator, ZXSpin |

Cartucho ZX Microdrive (Interface 1) en forma de archivo FUSE, Spectaculator, ZXSpin. Tamaño del archivo: de 10 a 254 sectores enteros de 543 bytes, más, opcionalmente, un byte de protección contra escritura (`n × 543` o `n × 543 + 1`; último byte ≠ 0: protección activada).

**Sector (543 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | HDFLAG | El bit 0 está activo en un sector formateado. |
| +1 | 1 | HDNUMB | Número de sector (tras FORMAT va de 254 a 1). |
| +2 | 2 | — | No se usa. |
| +4 | 10 | HDNAME | Nombre del cartucho (etiqueta). |
| +14 | 1 | HDCHK | Suma de comprobación de los bytes `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 a cero; bit 1: último registro del archivo (EOF); bit 2 a cero en un archivo PRINT. |
| +16 | 1 | RECNUM | Número de registro en el archivo. |
| +17 | 2 | RECLEN | Bytes de datos ocupados (hasta 512). |
| +19 | 10 | RECNAM | Nombre del archivo. |
| +29 | 1 | DESCHK | Suma de comprobación de los bytes `+15…+28`. |
| +30 | 512 | datos | |
| +542 | 1 | DCHK | Suma de comprobación de los 512 bytes de datos (si RECLEN ≠ 0). |

**Suma de comprobación**: suma de los bytes módulo 255 (como el bucle de la ROM con `ADD A,(HL)` y `ADC A,1`).

**Tipos de sector**

| Tipo | Criterio |
|---|---|
| Gap | HDFLAG con el bit 0 a cero, o los primeros 15 bytes `FF` (sin formatear). |
| Damaged | no coincide la suma de comprobación de la cabecera o del descriptor. |
| Bad | RECFLG bit 1 (EOF) y RECLEN 0: sector marcado por FORMAT como defectuoso, o el último registro vacío que escribe CLOSE. |
| Free | el bit 1 de RECFLG y el bit 1 del byte alto de RECLEN están ambos a cero. |
| Used | todos los demás; los datos se comprueban con DCHK (RECLEN 0: sin comprobación). |

**Archivo.** Un archivo son registros numerados 0…EOF con el mismo RECNAM. Todos los registros menos el último contienen 512 bytes. Un archivo guardado con `SAVE *` (no PRINT) lleva al principio del primer registro una cabecera de 9 bytes.

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 1 | tipo (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | longitud |
| +3 | 2 | inicio |
| +5 | 2 | longitud del programa sin variables |
| +7 | 2 | línea de autoarranque (`0xFFFF`: ninguna) |

El borrado (como ERASE) pone a cero RECFLG y RECLEN de todos los registros con ese nombre; los demás campos se conservan.

**Cartucho tras FORMAT**

| Parámetro | Valor |
|---|---|
| Sectores | 254, numeración 254…1 |
| HDFLAG | 1 en cada uno |
| Nombre del cartucho | Hasta 10 caracteres, espacios |
| Registros | Todos libres (RECFLG y RECLEN = 0) |
| Datos | Rellenos con `0xFC` |
| Último byte (protección) | 0 |
| Tamaño | 137 923 bytes |

## QL IMG

| Dónde se usa | |
|---|---|
| Ordenadores | Sinclair QL; QPC2 y otros emuladores de QL |
| Máquinas y DOS | Sinclair QL (QDOS, SMSQ/E), disquetes |
| Emuladores | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Extensión | `.img` |

Disquetes del Sinclair QL en un archivo `.img`: sectores en bruto, pista 0 cara 0, pista 0 cara 1, pista 1 cara 0 y así sucesivamente. Tamaño: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) o 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) bytes.

**Sector 0 (todas las palabras big-endian)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 4 | firma | `QL5A` o `QL5B`. |
| +0x04 | 10 | etiqueta | Rellena con espacios. |
| +0x0E | 2 | palabra aleatoria | |
| +0x10 | 4 | contador de actualizaciones | |
| +0x14 | 2 | sectores libres | (en un disco nuevo, 1434) |
| +0x16 | 2 | sectores correctos | |
| +0x18 | 2 | total de sectores | Es igual a `pistas × sectores por cilindro`. |
| +0x1A | 2 | sectores por pista (`spt`) | 1…18. |
| +0x1C | 2 | sectores por cilindro (`spc`) | `2 × spt`. |
| +0x1E | 2 | pistas (cilindros) | `pistas × spc × 512` = tamaño del archivo. |
| +0x20 | 2 | sectores por clúster (`allc`) | 1…64, divide el número de sectores. |
| +0x22 | 2 | fin del directorio: sector | |
| +0x24 | 2 | fin del directorio: byte | |
| +0x26 | 2 | desfase (`soff`) | Sesgo de sectores de una pista a otra. |
| +0x28 | `spc` | tabla «lógico → físico» | Byte: bit 7 es la cara, los 7 bits bajos son el sector en la pista. |
| +0x3A | | tabla «físico → lógico» | |
| +0x4C | | reserva | |
| +0x60 | 3 × clústeres | mapa | Véase más abajo. |

**Sectores lógicos.** El sector lógico `ls` está en la pista `ls / spc`; el byte `tabla[ls mod spc]` da la cara (bit 7) y el sector, y el sector se desplaza `pista × soff` módulo `spt`. Desplazamiento en el archivo: `((pista × 2 + cara) × spt + sector) × 512`. La tabla es una permutación, la entrada cero es igual a 0.

**Mapa.** Tres bytes por clúster: 12 bits con el número del archivo propietario y 12 bits con el bloque (número del clúster dentro del archivo).

| Campo | Cálculo |
|---|---|
| propietario | `(b0 << 4) \| (b1 >> 4)` |
| bloque | `((b1 & 0x0F) << 8) \| b2` |

| Propietario | Significado |
|---|---|
| `0x000` | Directorio. |
| `0xF80` | El propio mapa. |
| `0xFDx` | Clúster libre (x es el nibble bajo del archivo borrado). |
| `0xFEF` | Defectuoso. |
| `0xFFF` | No pertenece a nadie. |

No hay cadenas: un archivo son los clústeres de los que es propietario, según el número de bloque. Los primeros `ceil((0x60 + 3 × clústeres) / 512)` sectores (redondeado al clúster) los ocupa el mapa.

**Directorio**: archivo número 0. Entradas de 64 bytes, la entrada `n` es el archivo `n` (la entrada 0 es la ranura de la cabecera del propio directorio). El archivo empieza por una copia de su entrada (64 bytes) y después van los datos.

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 4 | longitud | Incluida la cabecera de archivo de 64 bytes. |
| +0x04 | 1 | acceso | |
| +0x05 | 1 | tipo | 0 datos, 1 ejecutable, 2 reubicable, 255 directorio de segundo nivel. |
| +0x06 | 4 | área de datos | Para los ejecutables. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | longitud del nombre | No mayor que 36. |
| +0x10 | 36 | nombre | |
| +0x34 | 4 | fecha de actualización | En segundos de QL (desde el 1 de enero de 1961). |
| +0x38 | 2 | versión | |
| +0x3A | 2 | número de archivo | |
| +0x3C | 4 | fecha de la copia de seguridad | |

Una entrada con longitud 0 y longitud del nombre 0 está libre. Los subdirectorios (tipo 255) llevan el nombre completo: nombre del directorio, `_`, nombre del archivo (`dd_file`).

**Archivos de QL en PC**

| Formato | Criterio |
|---|---|
| Q-emuLator (también QPC2 v5, SMSQmulator) | Cabecera de 30 bytes (véase más abajo), después los datos |
| XTcc (compilador XTC68, qltools `-x`) | Datos, después `XTcc` y el área de datos (big-endian, 4 bytes); tipo 1 |
| En otro caso | Datos de tipo 0 |

**Cabecera de Q-emuLator (30 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 18 | firma | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | longitud de la cabecera | En palabras de 16 bits: 15 → 30 bytes. |
| +20 | 1 | acceso | Byte `+4` de la cabecera QDOS. |
| +21 | 1 | tipo | Byte `+5` de la cabecera QDOS. |
| +22 | 4 | área de datos | Big-endian; bytes `+6…+9` de la cabecera QDOS. |
| +26 | 4 | extra | Bytes `+10…+13` de la cabecera QDOS. |

**Disco DD vacío (720 KB)**

| Parámetro | Valor |
|---|---|
| Sectores libres | 1434 de 1440 |
| Sectores por pista | 9 |
| Sectores por cilindro | 18 |
| Pistas | 80 |
| Sectores por clúster | 3 |
| Clústeres | 480 |
| Desfase | 5 |
| Tabla «lógico → físico» | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Tabla inversa | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Reserva | `FF` |
| Mapa | El clúster 0 es el mapa (`0xF80`), el clúster 1 es el directorio, los demás 2…479 están libres (`0xFDF`, bloque `0xFFF`) |
| Fin del directorio (`+0x22`, `+0x24`) | (0, 64): el directorio es una sola ranura de cabecera |

## MDV

| Dónde se usa | |
|---|---|
| Ordenadores | Sinclair QL; emuladores de QL |
| Máquinas y DOS | Sinclair QL, cartuchos Microdrive |
| Emuladores | QLay, MAME, sQLux, Q-emuLator |

Cartucho QL Microdrive en el formato de QLay (también MAME, sQLux, Q-emuLator). Tamaño del archivo: 174 930 bytes (255 registros de 686 bytes).

**Registro (686 bytes), uno por sector**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 10 | preámbulo del sector | Ceros. |
| +10 | 2 | `FF FF` | Si no hay `FF FF`, el registro no está formateado. |
| +12 | 1 | indicador de cabecera | `FF`. |
| +13 | 1 | número de sector | 0…254; una repetición es un error. |
| +14 | 10 | nombre del cartucho | Relleno con espacios. |
| +24 | 2 | palabra aleatoria | |
| +26 | 2 | suma de comprobación de la cabecera | `0x0F0F` más la suma de los bytes `+12…+25`, little-endian. |
| +28 | 10 | preámbulo del bloque | Ceros. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | número de archivo | |
| +41 | 1 | número de bloque | |
| +42 | 2 | suma de comprobación de la cabecera del bloque | Sobre los bytes `+40…+41`. |
| +44 | 6 | preámbulo de los datos | Ceros. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | datos | |
| +564 | 2 | suma de comprobación de los datos | Sobre los 512 bytes de datos. |
| +566 | 120 | relleno | `0x5A`. |

**Suma de comprobación**: `0x0F0F` más la suma de los bytes módulo 65 536, little-endian. En algunas muestras la suma de la cabecera corresponde a otro número de sector.

**El sector 0 es el mapa** (en la cabecera del bloque, número de archivo `0x80`, bloque 0; en el propio mapa, `0xF8`): dos bytes por sector, archivo y bloque.

| Valor | Significado |
|---|---|
| `0xF8` | El propio mapa |
| `0xFD` | Sector libre |
| `0xFE` / `0xFF` | Defectuoso o ausente |

El último par (255) guarda en el byte bajo el último sector asignado. Para el sector 0 el mapa contiene `(0xF8, 0)`. Bloque libre: `FD 00`, datos a cero.

**Directorio**: archivo 0 (bloques en orden): cabecera de 64 bytes cuya primera palabra larga es la longitud del directorio; después, entradas de 64 bytes, como en el disquete de QL (véase [QL IMG](#ql-img)). La longitud es múltiplo de 64 y cabe en los bloques; no hay más de `0xF80` entradas. Un archivo son sus bloques por orden de número; sus primeros 64 bytes son la cabecera. El sector 1 de un cartucho vacío es un directorio de una sola cabecera (longitud 64).

QDOS borra un archivo poniendo a cero la longitud y la longitud del nombre en la entrada y liberando el mapa; las cabeceras de bloque de los sectores liberados conservan los números de archivo antiguos, por eso la pertenencia de un bloque la determina el mapa.

## QXL.WIN

| Dónde se usa | |
|---|---|
| Ordenadores | Sinclair QL; tarjeta QXL para PC, QPC2 |
| Máquinas y DOS | Sinclair QL: archivo `QXL.WIN` con el sistema de archivos QLWA («QL WinAccess») |
| Programas | Tarjeta QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Fuentes | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

Disco duro de QL con el sistema de archivos QLWA («QL WinAccess»): archivo `QXL.WIN` de los programas QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. El archivo empieza por `QLWA`, no menos de 64 bytes.

**Disposición**

| Parámetro | Valor |
|---|---|
| Grupos | De `spg` sectores de 512 bytes; el grupo `g` está en el desplazamiento `g × spg × 512` |

**Cabecera (sector 0, big-endian)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 4 | firma | `QLWA`. |
| +0x04 | 2 | longitud del nombre | |
| +0x06 | 20 | nombre del volumen | Relleno con espacios. |
| +0x1A | 2 | reserva | |
| +0x1C | 2 | palabra aleatoria del formato | |
| +0x1E | 2 | contador de actualizaciones | |
| +0x20 | 2 | entrelazado | |
| +0x22 | 2 | sectores por grupo (`spg`) | No 0. |
| +0x24 | 2 | sectores por pista | |
| +0x26 | 2 | pistas por cilindro | |
| +0x28 | 2 | cilindros | |
| +0x2A | 2 | grupos | No menos de 2; `0x40 + 2 × grupos` cabe en el archivo. |
| +0x2C | 2 | grupos libres | |
| +0x2E | 2 | sectores por mapa | 0: no indicado; si no, `0x40 + 2 × grupos ≤ sectores × 512`. |
| +0x30 | 2 | número de mapas | |
| +0x32 | 2 | primer grupo libre | |
| +0x34 | 2 | directorio raíz (grupo) | No 0 y menor que el número de grupos. |
| +0x36 | 4 | longitud del directorio raíz | Con la ranura de cabecera de 64 bytes; de 64 a 16 MiB. |
| +0x3A | 4 | primer sector de la partición | |
| +0x3E | 2 | cilindro de estacionamiento | |
| +0x40 | 2 × grupos | mapa | Una palabra por grupo: siguiente grupo de la cadena; 0: fin. |

El grupo 0 es la cabecera y el mapa (una cadena de tantos grupos como necesite el mapa). Los grupos libres están encadenados, el principio está en `+0x32`. Un archivo (y un directorio) es una cadena de grupos desde el primero, que está escrito en la palabra «número de archivo» (`+0x3A`) de la entrada del directorio. Los primeros 64 bytes del archivo son la ranura de cabecera, después van los datos.

**Directorio.** Entradas QDOS de 64 bytes como en el disquete (longitud con la cabecera, acceso, tipo, área de datos, extra, nombre 2 + 36, fechas, versión, primer grupo); longitud 0: entrada borrada. Una entrada de tipo 255 es un subdirectorio. Las entradas de un subdirectorio llevan el nombre completo (nombre del directorio y `_` delante, `dd_file`).

**Disco vacío**

| Parámetro | Valor |
|---|---|
| Sectores por grupo | 4 |
| Grupos | `sectores / 4` |
| Mapa | Ocupa `⌈(0x40 + 2 × grupos) / 512⌉` sectores |
| Raíz | El grupo que sigue al mapa |
| Grupos libres | En cadena tras la raíz |
| Entrelazado, geometría, cilindro de estacionamiento | 0 |
| Número de mapas | 1 |
| Directorio raíz | Solo 64 bytes |

---

# Programas

## NEX

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum Next |
| Máquinas y DOS | ZX Spectrum Next (NextZXOS) |
| Utilidades | sjasmplus (`SAVENEX`), cargadores de NEX |
| Fuentes | wiki.specnext.dev «NEX file format» (V1.2, cabecera descrita hasta `+140`) y «Alternative NEX file formats» (V1.3, extensión de Ped; campos desde `+142`); `sjasm/io_nex.cpp` de sjasmplus (escribe V1.3 con `SAVENEX CFG3`) |

Programa de ZX Spectrum Next, versiones V1.0–V1.3. El archivo empieza por `Next`, después la versión `V1.x`; la cabecera ocupa 512 bytes.

**Cabecera (512 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | versión | `V1.0`…`V1.3`. |
| +8 | 1 | RAM necesaria | 0: 768 KB, 1: 1792 KB. |
| +9 | 1 | número de bancos | Es igual al número de bytes no nulos de la tabla de bancos. |
| +10 | 1 | pantallas | Indicadores de las pantallas de carga (más abajo). |
| +11 | 1 | color del borde | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0: solo carga. |
| +16 | 2 | — | |
| +18 | 112 | tabla de bancos | Un byte por banco 0–111: distinto de 0, el banco está en el archivo. |
| +130 | 1 | barra de carga | |
| +131 | 1 | color de la barra | |
| +132 | 1 | retardo tras el banco | |
| +133 | 1 | retardo antes del inicio | |
| +134 | 1 | conservar registros | |
| +135 | 3 | versión del núcleo | Vale cualquier núcleo si es 0.0.0. |
| +138 | 1 | color HiRes (puerto 255); desplazamiento de la paleta de Layer 2 para 320/640 | |
| +139 | 1 | banco de entrada | Página en `#C000`. |
| +140 | 2 | descriptor de archivo | |
| +142 | 1 | V1.3: desactivación del bus de expansión | |
| +143 | 1 | V1.3: hay CRC | |
| +144 | 4 | V1.3: desplazamiento de los bancos | |
| +148 | 2 | V1.3: dirección del búfer de la línea de órdenes | |
| +150 | 2 | V1.3: tamaño del búfer | |
| +152 | 1 | V1.3: tipo de la segunda pantalla | Con el indicador `0x40`: 1, Layer 2 320×256; 2, 640×256; 3, mapa de tiles (en el banco 5, no hay bloque aparte). |
| +153 | 1 | V1.3: hay Copper | |
| +154 | 4 | V1.3: registros de tiles | |
| +158 | 1 | V1.3: Y de la barra de carga | |
| +159 | 349 | — | No se usa (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Indicadores de pantalla (`+10`)**

| Bit | Pantalla |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 bytes) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: tipo de la segunda pantalla en `+152` |
| `0x80` | sin paleta |

**Orden de los bloques tras la cabecera**

| N.º | Bloque | Tamaño y condición |
|---|---|---|
| 1 | Paleta | 512 bytes, si no está el indicador `0x80` y la pantalla es Layer 2 o LoRes, o bien en V1.3 la segunda pantalla 1–3 |
| 2 | Pantallas de carga | En el orden: Layer 2, ULA, LoRes, HiRes, HiCol, y después, en V1.3, Layer 2 320×256 o 640×256 (de 81 920 bytes cada una) |
| 3 | Código de Copper | 2048 bytes (V1.3, el byte `+153` no es 0) |
| 4 | Bancos | De 16 384 bytes cada uno en el orden `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, solo los que están marcados en la tabla. En V1.3 el campo `desplazamiento de los bancos` indica el inicio del primer banco |
| 5 | Resto | Todo lo que hay tras el último banco |

**CRC (V1.3)**

| Parámetro | Valor |
|---|---|
| Condición | Versión V1.3 y el byte `+143` no es 0 |
| Algoritmo | CRC-32C (polinomio de Castagnoli `0x82F63B78`, reflejado, XOR inicial y final `0xFFFFFFFF`) |
| Datos | Todos los bytes tras la cabecera y después los primeros 508 bytes de la cabecera |
| Se compara con | El campo `+508` |

## SPG

| Dónde se usa | |
|---|---|
| Ordenadores | TS-Config (ZX-Evolution) |
| Máquinas y DOS | TS-Config (TS-Labs): programa `SpectrumProg` |
| Cargadores | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Fuentes | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

Programa de TS-Config (`SpectrumProg`). La firma es la cadena `SpectrumProg` (12 bytes) en el desplazamiento `+0x20`. La versión está en `+0x2C`: `0x10`, `0x11`, 1.x; 0, 1, 2, 0.x (complementos de Wild Commander).

### Versión 1.x (cabecera de 1024 bytes)

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 32 | nombre | Texto hasta el cero. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | versión | Nibble alto: major; bajo: minor. |
| +0x2D | 1 | día | |
| +0x2E | 1 | mes | |
| +0x2F | 1 | año − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | página en `#C000` | |
| +0x35 | 1 | indicadores | Bits 0–1: frecuencia: 0, 3,5 MHz; 1, 7; 2, 14; 3, «14+»; bit 2: interrupciones activadas. |
| +0x36 | 2 | dirección del gestor de páginas | 0: no hay (en esa dirección hay 32 bytes). |
| +0x38 | 2 | dirección del residente | 16 bytes. |
| +0x3A | 2 | número de bloques | No más de 256. |
| +0x3C | 1 | segundos | |
| +0x3D | 1 | minutos | |
| +0x3E | 1 | horas | |
| +0x3F | 9 | V1.1: campos de la imagen | Byte 0: bit 0, hay imagen; bits 1–2, empaquetado; bit 3, espera una tecla; bits 4–5, modo gráfico. Byte 1, página de vídeo; byte 2, tamaño `(valor + 1) × 512`. |
| +0x50 | 32 | creador | Texto. |
| +0x100 | 3 × 256 | descriptores de bloque | Véase más abajo. |

**Descriptor de bloque (3 bytes)**

| Byte | Bits | Significado |
|---|---|---|
| 0 | 0–4 | Dirección dentro de la página, dividida entre 512. |
| 0 | 7 | Último bloque. |
| 1 | 0–4 | Tamaño menos 1, dividido entre 512 (tamaño = `(valor + 1) × 512`). |
| 1 | 6–7 | Empaquetado: 0, ninguno; 1, MegaLZ; 2, Hrust 1; 3, desconocido. |
| 2 | | Página de RAM. |

Los bloques van justo tras la cabecera; cada uno ocupa en el archivo lo que dice el descriptor (el empaquetado se completa). El bloque se carga en una página; dirección en memoria: página 5, `#4000 + desplazamiento`; 2, `#8000 + …`; las demás, `#C000 + …`. La descompresión está limitada por el resto de la página.

### Versión 0.x (cabecera de 512 bytes)

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0x00 | 32 | nombre |
| +0x2C | 1 | versión (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | CRC invertido |
| +0x31 | 2 | dirección del puerto XI |
| +0x33 | 1 | valor del puerto |
| +0x40 | 2 | PC |
| +0x42 | 1 | página en `#C000` (con máscara 7; en 0.2, 15) |
| +0x43 | 1 | indicador |
| +0x44 | 2 | dirección del gestor de páginas |
| +0x46 | 1 | día |
| +0x47 | 1 | mes |
| +0x48 | 1 | año − 2000 |
| +0x49 | 1 | número de compilación |
| +0x4A | 2 | SP |
| +0x4C | 2 | dirección de las variables |
| +0x4E | 2 | longitud de las variables (no más de 320) |
| +0x80 | 4 × hasta 15 | descriptores de bloque (véase más abajo) |
| +0xC0 | hasta 320 | variables: se cargan en la página 5 en la dirección `+0x4C` (0: `#5B00`) |
| +0x200 | | bloques consecutivos |

**Descriptor de bloque (4 bytes)**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 2 | dirección |
| +2 | 1 | tamaño en 2 KB |
| +3 | 1 | página |

Los descriptores se toman por pares con un salto: en 0.0 y 0.1, uno de cada dos (a 8 bytes de distancia); en 0.2, todos (a 4 bytes); la lista termina con una dirección inferior a `#9A00`. Tamaño del bloque: `tamaño × 2048`, y en el primer bloque más 1536. Los bloques 0.x no están empaquetados. La página es `byte & máscara`.

### Descompresores MegaLZ y Hrust

Fuentes: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), descompresores `mhmt` para Z80.

**MegaLZ** (`mhmt -mlz`). El primer byte es un literal. Después, un flujo de bits (se lee un byte cuando hacen falta sus bits; el bit más significativo primero) intercalado con bytes:

| Código | Acción |
|---|---|
| `1` + byte | literal |
| `0 00` + 3 bits abc | 1 byte desde la distancia `8 − abc` |
| `0 01` + byte b | 2 bytes desde la distancia `256 − b` |
| `0 10` + `<disp>` | 3 bytes |
| `0 11` + contador unario | el contador `n` empieza en 1 y crece con cada bit cero hasta el primer uno; `n = 9`, fin; `n = 8`, error; longitud = `2 + 2^n + n bits`; después `<disp>` |

`<disp>`: bit 0 y byte b, distancia `256 − b`; bit 1, cuatro bits abcd y byte b, distancia `0x1100 − abcd × 256 − b`.

**Hrust 1 sin cabecera `HR`** (`mhmt -hst`). Flujo de palabras de 16 bits little-endian, bits desde el más significativo; la palabra siguiente se lee en cuanto se ha usado el último bit de la anterior. Primero una palabra de bits, después un byte literal y a continuación los códigos hasta la marca de fin (`011 00 00 0001111`). Antes de cada código, salvo el literal, hay un bit 0; en la tabla se omite y en la marca de fin es el primero.

| Código | Acción |
|---|---|
| `1` + byte | literal (seguidos, mientras se lea 1) |
| `00` + 3 bits abc | 1 byte desde la distancia `8 − abc` |
| `01 00` + byte b | 2 bytes, distancia `768 − b` |
| `01 01` + byte b | 2 bytes, distancia `512 − b` |
| `01 10` + byte b | `b < 0xE0`: 2 bytes, distancia `256 − b`; `b = 0xFE`: ampliar la ventana de desplazamientos largos (contador 2…8, después 1); en otro caso «inserción»: un byte desde la distancia `256 − ((rol(b) xor 2) − 15)`, después un literal, después un byte desde la misma distancia |
| `01 11` + 5 bits | 2 bytes, distancia `32 − valor` |
| `10` | longitud 3 |
| `11 00 1` + 4 bits | «inserción» desde la distancia `16 − valor` |
| `11 00 01` + 4 bits | `(valor + 6) × 2` bytes literales |
| `11 00 00` + 7 bits | valor 15: fin; menor que 15: longitud `(valor << 8) \| byte`; mayor: longitud = valor |
| `11 01` | longitud 4 |
| `11 10` | longitud 5 |
| `11 11` | longitud 6 más grupos de 2 bits mientras el grupo sea 3 y la suma sea menor que 15 |

Tras la longitud (salvo inserciones y la marca) va la distancia: `00` + byte b, `512 − b`; `01` + byte b, si `b < 0xE0` distancia `256 − b`, si no, inserción (solo admisible con longitud 3); `10` + 5 bits, `32 − valor`; `11`, «ventana ancha»: `hi = 2^wide − bits(wide)`, distancia `(hi << 8) − byte`.

## ZX81 .p/.z81

| Dónde se usa | |
|---|---|
| Ordenadores | Sinclair ZX81, Timex Sinclair 1000 |
| Emuladores | EightyOne (`.z81` es la instantánea de EightyOne) y otros emuladores del ZX81 |

Programas del ZX81 (`.p`, `.81`, `.z81`). No hay sumas de comprobación.

**Formato `.p`.** El archivo es la memoria del ZX81 desde VERSN (`#4009`) hasta E_LINE − 1: variables del sistema (116 bytes, hasta `#407D`), programa desde `#407D` hasta D_FILE, pantalla (display file) desde D_FILE hasta VARS y variables desde VARS hasta E_LINE (terminan en `0x80`).

Variables del sistema del ZX81 (dirección = `#4009 + desplazamiento`):

| Desplazamiento | Tamaño | Nombre | Función |
|---|---|---|---|
| +0 | 1 | VERSN | Los juegos lo modifican |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | Fin del programa, inicio de la pantalla |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Inicio de las variables |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | Fin de lo guardado |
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
| +32 | 2 | NXTLIN | Línea siguiente tras LOAD (autoarranque) |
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

Condiciones de un `.p` correcto:

| Condición | Valor |
|---|---|
| Longitud del archivo | Mayor de 116 bytes (`#407D − #4009`) |
| Límites | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ longitud del archivo` (tras E_LINE el archivo puede contener sobrantes) |
| VERSN y el byte en D_FILE | Los juegos los modifican, los valores no son fijos |

**Autoarranque.** NXTLIN apunta al inicio de una línea del programa: el programa se ejecuta al cargar desde esa línea.

**`.p` no estándar.** Los juegos de 1 KB guardan el código en las variables y las variables del sistema son inusuales. Indicios de un archivo así:

| Condición | Valor |
|---|---|
| E_LINE (desplazamiento 11) | Apunta exactamente al final del archivo (`longitud = E_LINE − #4009`) |
| Longitud | Mayor de 116 |
| E_LINE | No menor de `#407D` |

**Instantánea `.z81` (EightyOne).** Archivo de texto que empieza por `[`.

| Elemento | Valor |
|---|---|
| Sección | `[MEMORY]` |
| Línea `MEMRANGE inicio fin` | Hex; a continuación, los bytes en hex separados por espacios |
| `*NNNN VV` | NNNN (hex) copias del byte VV |
| Contenido | La memoria abarca desde `#4009` hasta E_LINE; de ella se extrae la imagen `.p` |

## ZX80 .o

| Dónde se usa | |
|---|---|
| Ordenadores | Sinclair ZX80 |
| Emuladores | EightyOne y otros emuladores del ZX80 |

Programas del ZX80 (`.o`, `.80`). No hay sumas de comprobación.

El archivo es la memoria del ZX80 desde `#4000` (ERR_NR) hasta E_LINE − 1: 40 bytes de variables del sistema, programa desde `#4028` hasta VARS y variables (terminan en `0x80`) desde VARS hasta E_LINE. La pantalla situada tras E_LINE no se guarda.

| Condición | Valor |
|---|---|
| Longitud | No menor de 40 |
| Límites | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ longitud del archivo` |
| VARS | Palabra en el desplazamiento 8 |
| E_LINE | Palabra en el desplazamiento 10 |

Variables del sistema del ZX80 (dirección = `#4000 + desplazamiento`):

| Desplazamiento | Tamaño | Nombre |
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

# Cartuchos

## IF2 ROM

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con Interface 2 |
| Emuladores | Emuladores del ZX Spectrum con soporte de Interface 2 |

Imagen de la ROM de un cartucho: extensión `rom`, tamaño exacto de 16 384 bytes. El cartucho se conecta en lugar de la ROM en la dirección 0.

## Timex DCK

| Dónde se usa | |
|---|---|
| Ordenadores | Timex TC2068 / TS2068 |
| Fuentes | Warajevo; libspectrum `dck.c` |

Extensión `dck`. Todo el archivo son bloques enteros, al menos uno; el último bloque termina en el último byte del archivo.

**Bloque**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | banco | 0: DOCK, 254: EXROM, 255: HOME. |
| +1 | 8 | tipos de los trozos de 8 kilobytes | Un trozo en `#0000`, `#2000`, … `#E000`: 0, no hay; 1, RAM sin datos; 2, ROM con datos; 3, RAM con datos. |
| +9 | 8192 × número de trozos de tipo 2 y 3 | datos | En el orden de los trozos. |

---

# Instantáneas de memoria

Instantáneas de la memoria y de los registros. SNA, Z80, SLT y SP no tienen firma; el formato se determina por la extensión (`sna`, `snx`, `z80`, `slt`, `sp`); SZX empieza por `ZXST`. Ningún formato tiene sumas de comprobación, salvo Adler-32 en las páginas zlib del formato SZX.

## SNA, SNX

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 48K y 128K |
| Emuladores | Muchos emuladores del ZX Spectrum |
| Extensiones | `.sna`, `.snx` (SNX es el mismo formato) |

**Cabecera (27 bytes)**

| Desplazamiento | Tamaño | Campo |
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
| +19 | 1 | interrupciones: bit 2 (IFF1 e IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bits 0–1) |
| +26 | 1 | borde (bits 0–2) |

**Tamaños y disposición**

| Tamaño del archivo | Contenido |
|---|---|
| 49 179 | 48K: cabecera y 49 152 bytes de RAM desde `#4000`. PC está en la pila, en la dirección `SP`. |
| 131 103 | 128K: disposición abajo, las otras cinco páginas. |
| 147 487 | 128K, cuando en `#C000` está la página 5 o la 2: después van las otras seis páginas. |

**Disposición 128K**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x0000 | 27 | cabecera | Como en 48K. |
| +0x001B | 49 152 | RAM | Páginas 5, 2 y la página en `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | puerto `7FFD` |  |
| +0xC01E | 1 | indicador de TR-DOS | Distinto de 0: ROM de TR-DOS conectada. |
| +0xC01F | 5 × 16 384 o 6 × 16 384 | otras páginas | Seis cuando en `#C000` está la página 5 o 2. |

Las demás páginas van en el orden 0, 1, 3, 4, 6, 7 (sin la que está en `#C000`; las páginas 5 y 2 no se repiten en la lista).

La pantalla son 6912 bytes del banco 5, o del banco 7 si el puerto `7FFD` muestra la pantalla oculta (bit 3) en 128K.

## Z80

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex y otros (según la tabla de modos de hardware) |
| Emuladores | Casi todos los emuladores del ZX Spectrum |
| Versiones | 1, 2, 3 (World of Spectrum) |

La versión se determina por el contenido de la cabecera: PC ≠ 0, versión 1; si no, por la longitud de la cabecera adicional (23, versión 2; 54 o 55, versión 3).

**Cabecera (30 bytes)**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0: versión 2 o 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (7 bits bajos) |
| +12 | 1 | indicadores: bit 0, bit alto de R; bits 1–3, borde; bit 5, memoria comprimida (solo v1). El valor 255 se lee como 1. |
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
| +29 | 1 | IM (bits 0–1); los demás bits son del joystick y otros |

**Versión 1**

| Parámetro | Valor |
|---|---|
| Condición | PC ≠ 0 |
| Máquina | 48K: 49 152 bytes justo tras la cabecera |
| Compresión | Bit 5 de `+12`; el flujo termina con el marcador `00 ED ED 00` |
| Páginas | 5, 2, 0 |

**Compresión RLE**

| Secuencia | Significado |
|---|---|
| `ED ED n b` | `n` copias del byte `b` |
| Lo demás | Bytes tal cual |

**Versiones 2 y 3**

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +30 | 2 | longitud de la cabecera adicional: 23, versión 2; 54 o 55, versión 3 |
| +32 | 2 | PC |
| +34 | 1 | modo de hardware (tabla más abajo) |
| +35 | 1 | puerto `7FFD` |
| +36 | 1 | `0xFF`: ROM de Interface 1 activada |
| +37 | 1 | bit 7: hardware «modificado» (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, T-estados y otros |
| +86 | 1 | puerto `1FFD` (con longitud 55, para +3 y +2A) |

Las páginas empiezan tras la cabecera (`32 + longitud`).

| Campo de la página | Tamaño | Descripción |
|---|---|---|
| longitud de los datos | 2 | `0xFFFF`: página sin comprimir, 16 384 bytes |
| número de página | 1 | |
| datos | | RLE sin marcador de fin |

Una vez descomprimida, la página ocupa 16 384 bytes.

| Máquina | Correspondencia entre páginas y bancos |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K y superiores | `3…10 → 0…7` |
| Otras páginas (ROM) | No pertenecen a la RAM |

**Modos de hardware**

| Código | Versión 2 | Versión 3 |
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

Las máquinas de 128K y superiores usan las páginas 0–7.

## SLT

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 48K y 128K |
| Máquinas y programas | Super Level Loader (juegos de varios niveles); x128 / Z80 (Lunter) |
| Base | Z80 de versión 2 o 3 con una tabla de niveles añadida |

Extensión `slt`. Es un Z80 de versión 2 o 3 en el que, tras la última página, va la marca `00 00 00 53 4C 54` (`\0\0\0SLT`). Para la estructura de Z80 y el RLE, véase [Z80](#z80).

**Tabla de entradas (de 8 bytes cada una)**

| Elemento | Tamaño | Descripción |
|---|---|---|
| tipo | 2 | El final de la tabla es una entrada de tipo 0 |
| nivel | 2 | |
| longitud | 4 | |

No más de 1024 entradas. Después, los datos de las entradas consecutivos.

| Tipo | Nombre | Datos |
|---|---|---|
| 1 | level | nivel, comprimido con RLE de Z80 |
| 2 | slt instructions | sin comprimir |
| 3 | slt screen | 6912 bytes sin comprimir o RLE; tras descomprimir, 6912 |
| 4 | slt picture | sin comprimir |
| 5 | slt pokes | sin comprimir |

## SP

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K y 48K |
| Emuladores | VGASpec (emulador español) |
| Fuente | libspectrum `sp.c` |

Extensión `sp`; el archivo empieza por `SP`.

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | longitud del volcado |
| +4 | 2 | dirección inicial del volcado |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F y después A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F y después A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | no se usa |
| +34 | 1 | borde (bits 0–2) |
| +35 | 1 | no se usa |
| +36 | 2 | indicadores: bit 0, IFF1; bit 2, IFF2; modo de interrupciones: bit 3 → IM 0, si no, bit 1 → IM 2, si no, IM 1 |
| +38 | longitud | RAM desde la dirección inicial |

| Condición | Valor |
|---|---|
| Límites | `inicio + longitud ≤ #10000` |
| Bytes por debajo de `#4000` | Pertenecen a la ROM |
| El volcado termina en `#8000` o antes | Máquina de 16K |
| En otro caso | 48K |

## SZX

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE y otros (según los códigos de máquina) |
| Emuladores | Spectaculator (ZX-State), Fuse |
| Fuentes | Especificación de spectaculator.com «ZX-State», libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). El archivo empieza por `ZXST`.

| Desplazamiento | Tamaño | Campo |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | código de máquina |
| +7 | 1 | indicadores |
| +8 | | bloques: identificador (4), tamaño (4), datos |

Bloques principales:

| Bloque | Mínimo | Contenido |
|---|---|---|
| `Z80R` | 29 | Registros del Z80, véase más abajo. El bloque completo ocupa 37 bytes; Fuse no acepta otra longitud. |
| `SPCR` | 3 | Puertos del Spectrum, véase más abajo. El bloque completo ocupa 8 bytes. |
| `RAMP` | 3 | Página de memoria, véase más abajo. |
| `CRTR` | — | Creador, véase más abajo. |

**Bloque `Z80R`**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | AF | En AF el byte bajo es F. |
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
| +29 | 4 | ciclos | Desde el inicio del fotograma. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | indicadores |  |
| +35 | 2 | MEMPTR |  |

**Bloque `SPCR`**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | borde | Bits 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` en +2A, +3, +3e y Scorpion, `EFF7` en Pentagon 1024 (así lo leen Fuse y Xpeccy+). |
| +3 | 1 | `FE` | Última salida al puerto `FE` (desde la versión 1.1). |
| +4 | 4 | reservado |  |

**Bloque `RAMP`**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | indicadores | El bit 0 significa comprimido con zlib. |
| +2 | 1 | número de página | Fuse acepta hasta 63. |
| +3 | … | datos | 16 384 bytes o un flujo zlib. |

**Bloque `CRTR`**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 32 | nombre |  |
| +32 | 2 | versión major |  |
| +34 | 2 | versión minor |  |
| +36 | … | datos | Datos propios del creador. |

**Archivos antiguos de libspectrum.** libspectrum hasta la 0.5.0 inclusive escribía en `Z80R` A antes que F (en AF y AF'). Esos archivos se reconocen por la cadena `libspectrum: x.y.z` en los datos de `CRTR` (versión `0.y.z` con `y < 5` o `0.5.0`; el cuarto número, como hace Fuse, no se tiene en cuenta); en ellos A y F están intercambiados.

Página zlib: cabecera (método 8, la suma de comprobación de la cabecera es divisible por 31), deflate, suma de comprobación Adler-32.

**Códigos de máquina**

| Código | Máquina | Código | Máquina |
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

Todas las máquinas salvo 0, 1, 8, 9, 12 y 15 tienen la disposición de 128K (páginas 0–7). El byte 2 del bloque `SPCR` es `1FFD` para los códigos 4, 5, 6 y 10 (Scorpion) y `EFF7` para el código 14 (Pentagon 1024). Los códigos de máquina coinciden con libspectrum.

---

# Soportes

## SD image

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum Next, ZX Spectrum con divMMC, ZX-Uno |
| Máquinas y DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emuladores | Emuladores con soporte de DivMMC y Next |

Volcado sector a sector de una tarjeta (`.img`, `.mmc`, `.sd`; también `.hdf` con un volumen FAT) con una partición FAT12, FAT16 o FAT32. Sectores de 512 bytes.

**Dónde está el volumen**

| Caso | Regla |
|---|---|
| El archivo es [HDF](#hdf) (`RS-IDE`) | La base de los desplazamientos es el «desplazamiento de los datos» de la cabecera. Un HDF con el indicador de «sectores de medio tamaño» (8 bits) no tiene volumen FAT |
| Sector 0 (desde la base), `+0x1FE…+0x1FF` = `55 AA` | Tabla de particiones MBR: 4 entradas de 16 bytes a partir de `+0x1BE`. Se usa la primera partición con un tipo de `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, variantes LBA), con `LBA ≠ 0`, número de sectores ≠ 0, inicio dentro del archivo y un sector de arranque FAT válido |
| En otro caso | El volumen empieza en el sector 0 («superdisquete») |

**Entrada de partición MBR (16 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 1 | indicador de arranque | |
| +1 | 3 | CHS del inicio | Típicamente `01 01 00`. |
| +4 | 1 | tipo | Véase más arriba. |
| +5 | 3 | CHS del final | Típicamente `FE FF FF`. |
| +8 | 4 | LBA del inicio | En sectores de 512 bytes. |
| +12 | 4 | número de sectores | |

**Sector de arranque FAT**

| Desplazamiento | Tamaño | Campo | Valores admitidos |
|---|---|---|---|
| +0x0B | 2 | bytes por sector | potencia de dos, 512…4096 |
| +0x0D | 1 | sectores por clúster | potencia de dos, 1…128 |
| +0x0E | 2 | sectores reservados | no 0 |
| +0x10 | 1 | número de FAT | 1…4 |
| +0x11 | 2 | entradas de la raíz | FAT12/16, no 0; FAT32, 0 |
| +0x13 | 2 | total de sectores (16 bits) | exactamente uno de los dos campos (16 o 32 bits) no es 0 |
| +0x16 | 2 | sectores por FAT (FAT12/16) | 0: es FAT32 |
| +0x20 | 4 | total de sectores (32 bits) | |
| +0x24 | 4 | sectores por FAT (FAT32) | no 0; `sectores × bytes × 8` no mayor que `2^32` |
| +0x2A | 2 | versión (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, copia de seguridad del sector de arranque (FAT32) | menor que el número de reservados |
| +0x1FE | 2 | `55 AA` | obligatorio |

Inicio de los datos: `reservados + FAT × sectores por FAT + raíz (32 × entradas / bytes por sector)`. El tipo de FAT se determina por el número de clústeres. Los nombres cortos 8.3 se guardan en CP866 (véase [TRD](#nombres-y-codificación-cp866)).

**Disposición típica de la tarjeta para Next**

| Qué | Valor |
|---|---|
| MBR | Una entrada de partición: inicio LBA 63, hasta el final de la tarjeta. Tipo `0x0C` (FAT32 LBA) a partir de 512 MB, `0x0E` (FAT16 LBA) por debajo. CHS del inicio `01 01 00`, del final `FE FF FF`. Firma `55 AA`. |
| Partición | FAT32 a partir de 512 MB, si no FAT16, etiqueta `ZXNEXT`. |
| Campos de «geometría» del sector de arranque | `+0x18` = 63 sectores por pista, `+0x1A` = 255 cabezas, `+0x1C` (4 bytes) = 63 sectores ocultos (desplazamiento de la partición); en FAT32 lo mismo en el sector de arranque de reserva (sector 6 de la partición). |

## HDF

| Dónde se usa | |
|---|---|
| Ordenadores | ZX Spectrum con divIDE, ZXATASP; +3e con IDE |
| Máquinas y DOS | Discos IDE: divIDE, ZXATASP, +3e (IDEDOS); volumen FAT (esxDOS, DivIDE, DivMMC) |
| Emuladores y utilidades | RAMsoft HDF para IDE en emuladores (Fuse, ZEsarUX, EightyOne), hdfmonkey |

Imagen de disco duro IDE de la familia RS-IDE (Ramsoft RealSpectrum; la escriben Fuse, ZEsarUX, EightyOne, hdfmonkey): cabecera y sectores del disco IDE consecutivos.

**Cabecera (`0x80` bytes; números little-endian)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 7 | firma | `RS-IDE` y `0x1A`. |
| +0x07 | 1 | revisión | BCD: `0x10` (1.0) o `0x11` (1.1). |
| +0x08 | 1 | indicadores | Bit 0: solo se guarda el byte bajo de cada palabra de 16 bits (sectores «de medio tamaño», interfaces de 8 bits). |
| +0x09 | 2 | desplazamiento de los datos | Normalmente `0x80`; de `0x80` al tamaño del archivo. |
| +0x0B | 11 | reservado | |
| +0x16 | 106 (`0x6A`) | comienzo de la respuesta ATA `IDENTIFY DEVICE` | Palabras 0…52. |

**Palabras de IDENTIFY**

| Palabras | Qué |
|---|---|
| 1 | Cilindros |
| 3 | Cabezas |
| 6 | Sectores por pista |
| 10–19 | Número de serie |
| 27–46 | Modelo (cadenas ATA: los caracteres de la palabra están permutados, relleno con espacios) |

**Contenido.** Datos del disco desde el `desplazamiento de los datos`: un volumen FAT (esxDOS, DivIDE, DivMMC; MBR con una partición FAT o FAT sin MBR, véase [SD image](#sd-image)) o un disco +3e IDEDOS.

**Cabecera típica de una imagen nueva**

| Campo | Valor |
|---|---|
| revisión | `0x11` |
| indicadores | 0 |
| desplazamiento de los datos | `0x80` |
| palabra 0 de IDENTIFY | `0x0040` |
| palabra 1 (cilindros) | `sectores / (16 × 63)`, de 1 a 16 383 |
| palabra 3 (cabezas) | 16 |
| palabra 6 (sectores por pista) | 63 |
| palabra 47 | 1 |
| palabra 49 | `0x0200` |

### +3e IDEDOS

Tabla de particiones de +3e (ResiDOS, `idedos.h`, idedosfs).

**Dónde está la tabla**

| Parámetro | Valor |
|---|---|
| Búsqueda | Entre los 64 primeros sectores del disco, una entrada cuyo nombre sea `PLUSIDEDOS` (16 caracteres, relleno con espacios) y de tipo 1 |
| Inicio del sistema | Cilindro 0, cabeza 0, sector 1 o cabeza 1 (en el sector cero del MBR, «extended IDEDOS») |
| Tamaño del sector | 512 bytes |
| Tamaño del sector 256 | En los discos «de medio tamaño» (indicador de la cabecera) y en los discos en que tras cada byte hay uno nulo («interleaved», interfaz de 8 bits sin indicador) |

**Entrada de la tabla (64 bytes)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x00 | 16 | nombre | |
| +0x10 | 1 | tipo | 0: entrada libre. |
| +0x11 | 2 | cilindro inicial | |
| +0x13 | 1 | cabeza inicial | |
| +0x14 | 2 | cilindro final | |
| +0x16 | 1 | cabeza final | |
| +0x17 | 4 | mayor sector lógico | En la partición del sistema, el tamaño de la tabla en sectores menos 1. |
| +0x20 | 32 | datos según el tipo | Véase más abajo. |

**Datos de la partición del sistema (desde `+0x20` de la entrada)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0x20 | 2 | cilindros | |
| +0x22 | 1 | cabezas | No 0 |
| +0x23 | 1 | sectores por pista | No 0 |
| +0x24 | 2 | sectores por cilindro | |
| +0x26 | 2 | mayor número de partición | |

Número de entradas: `min(mayor número + 1, tamaño de la tabla / 64, 4096)`. La partición empieza en el sector `(cilindro × cabezas + cabeza) × sectores por pista`; la longitud llega hasta el (cilindro, cabeza) final inclusive.

**Tipos de partición**

| Tipo | Nombre | Tipo | Nombre |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | otro | Other |

Los tipos `0xFE` y superiores están reservados.

**Bloque de parámetros de +3DOS (XDPB, desde `+0x20` de la entrada)**

| Desplazamiento | Tamaño | Campo | Descripción |
|---|---|---|---|
| +0 | 2 | SPT | Registros de 128 bytes por pista. |
| +2 | 1 | BSH | Desplazamiento de bloque: tamaño del bloque `128 << BSH`; se admite 3…7. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Máscara de extensión. |
| +5 | 2 | DSM | Mayor número de bloque; bloques `DSM + 1`. |
| +7 | 2 | DRM | Mayor número de entrada de directorio. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Bloques del directorio = número de unos iniciales de la palabra `AL0·256 + AL1`; no 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Pistas reservadas. |
| a continuación | | PSH, PHM | |

**Condiciones del bloque de parámetros**

| Condición | Valor |
|---|---|
| `SPT` | No 0 |
| `DRM + 1` | No mayor que `bloques de directorio × tamaño del bloque / 32` |
| `DSM` | No menor que los bloques de directorio |
| Pistas y bloques reservados | `OFF × SPT × 128 + bloques × tamaño del bloque` caben en la partición y en el disco |

**Directorio.** Entradas de 32 bytes, como CP/M (véase [DSK](#dsk)): usuario (mayor que 15, no es un archivo), nombre, extensión, extent, S1, S2, RC, bloques (bytes y, con 256 bloques o más, palabras, 8 de ellas). Los archivos tienen cabeceras PLUS3DOS y AMSDOS, como en [DSK](#dsk).

---

# Índice de sumas de comprobación y codificaciones

| Tema | Dónde se describe |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, bloque de la ROM | [TAP](#tap) |
| UDI: CRC-32, tres variantes | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| FAT de BS-DOS | [MBD, MBH](#mbd-mbh) |
| Cabeceras +3DOS y AMSDOS | [DSK](#dsk) |
| Archivo IS-DOS | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| FAT de MDOS (no hay suma de comprobación) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 y ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| Codificación CP866 | [TRD](#nombres-y-codificación-cp866) |
