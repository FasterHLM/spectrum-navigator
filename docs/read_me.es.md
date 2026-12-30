# Spectrum Navigator — guía rápida

Spectrum Navigator (`sn`) es un gestor de archivos de dos paneles al estilo FAR para imágenes
de Sinclair y ordenadores compatibles: TRD, SCL, TAP, TZX, DSK, MGT, QL y otros. Funciona
en Windows y Linux, en su propia ventana.

Copyright © 2026 Faster.
Basado en ZX Spectrum Navigator (zxsn.ru) © RomanRom2 1997-2003.

## Instalación

- **Windows.** Antes de descomprimir, quite del `.zip` la marca «descargado de Internet»:
  «Propiedades» → «Desbloquear» (o `Unblock-File` en PowerShell). Descomprímalo en cualquier
  carpeta y ejecute `sn.exe`. No requiere instalación.
- **Linux.** Paquete `.deb`: `sudo apt install ./spectrum-navigator_*.deb`, y luego
  «Spectrum Navigator» en el menú o el comando `sn`. O el archivo `.tar.gz`: descomprímalo y
  ejecute `./sn`.
- **macOS** (Apple Silicon, macOS 11 o posterior). Abra el `.dmg` y arrastre «Spectrum Navigator»
  a Aplicaciones. El programa está firmado sin certificado de Apple, así que macOS solo deja
  pasar la imagen descargada por Gatekeeper a mano: al primer inicio pulse «OK» y luego
  Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente». Si no aparece ese botón,
  en Terminal: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Primeros pasos

1. Inicie el programa: a izquierda y derecha se muestran carpetas del ordenador.
2. Con las flechas elija una imagen (por ejemplo, `game.trd`) y pulse `Enter`: la imagen se abre
   como una carpeta. `Enter` sobre `..` (o `Ctrl+PgUp`) vuelve atrás.
3. `Tab` cambia de panel. Marque archivos (`Ins` o espacio) y pulse `F5`: se
   copian al otro panel (en el PC, como archivos Hobeta; `Alt+F5`, tal cual).
4. `F3` muestra un archivo (texto, hex, listado BASIC), `F1` es la ayuda, `F10` es el menú.

## Teclas principales

| Tecla | Acción |
|---|---|
| `F1` | ayuda (índice, enlaces, `Backspace` — atrás) |
| `F2` | nueva imagen (TRD, SCL, TAP, TZX, DSK, MGT, tarjeta SD, etc.) |
| `F3` / `Alt+F3` | ver / como texto |
| `F4` | parámetros del archivo |
| `F5` / `Alt+F5` | copiar / sin cabecera Hobeta |
| `F6` | mover al otro panel |
| `F7` | nueva carpeta (en una imagen, compactar los archivos sin huecos) |
| `F8` | eliminar |
| `F9` | renombrar |
| `F10` | menú (en él *Commands* → *About*: acerca del programa) |
| `Ctrl+X` | salir |
| `Alt+F1` / `Alt+F2` | elegir unidad para el panel izquierdo / derecho |
| `Alt+F7` | buscar archivos, también dentro de imágenes de disco y de cinta (casilla `Inside images`) |
| `Ctrl+Q` / `Ctrl+L` | vista rápida / información en el otro panel |
| `Shift+Enter` | ejecutar un archivo (en una imagen, la propia imagen) en un emulador, véase «Configuración» |
| `Ins`, espacio / `*` / `Ctrl+A` | marcar un archivo / invertir la marca / marcar todos los archivos |
| `Shift+↑` / `Shift+↓` | marcar al desplazarse por la lista |
| `+` / `-` | marcar / desmarcar por máscara |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | ordenar: nombre / extensión / tamaño / fecha / sin ordenar; al pulsar de nuevo, orden inverso (una letra en la esquina del panel: `n` `x` `s` `d` `u`, en mayúscula, inverso) |
| `Ctrl+U` | intercambiar los paneles |
| `Alt+F11` | comparar paneles: marcar los archivos que faltan en el otro panel o tienen distinto tamaño |
| `Alt+F12` | historial de carpetas e imágenes |
| `Alt+C` / `Alt+P` | TRD: poner a cero los sectores no usados / compactar y recortar la imagen |

En el visor (`F3`): `F4` — modo (texto, hex, BASIC), `F7` — buscar texto o bytes
(`F3 00 C9`), `Shift+F7` — siguiente coincidencia, `F8` — codificación.

Si las teclas F o Alt no llegan (escritorio remoto): `Esc` y después un dígito
(`1`…`0` = `F1`…`F10`) o una letra (= `Alt`+letra).

## Elección de unidad

`Alt+F1` / `Alt+F2` abren el menú «Drive», como en FAR:

- en Windows, letras de unidad con tipo, tamaño y espacio libre; en Linux, `/`, la carpeta personal y los
  puntos de montaje;
- debajo, las carpetas favoritas del archivo de configuración (en el orden en que están escritas), con las
  teclas `1`…`9`, `0`;
- al final, los catálogos *zxart.ee*, *vtrd.in*, *zxaaa.net*, *ZXDB*, *TOSEC* y *sinclairql.net*.

Teclas:

- `Enter`, un clic, una letra de unidad o un dígito — ir allí; `Esc` — cerrar;
- elegir un sitio (zxart.ee, vtrd.in, zxaaa.net) y `Ctrl+R` en él releen solo las listas de ese sitio; las
  demás siguen en memoria.

Si el escritorio intercepta `Alt+F1`/`Alt+F2` (GNOME, KDE, Xfce), el mismo menú
se abre con `F10` → *Left* o *Right* → *Change drive*.

## Catálogo zxart.ee

El primero de los catálogos al final del menú de unidades (`Alt+F1`/`Alt+F2`) es *zxart.ee*: el catálogo
de programas del sitio en el panel, solo lectura.

**Estructura**

- La raíz contiene las carpetas de plataformas: ZX Spectrum, ZX Spectrum Next, SAM Coupé, Sinclair QL,
  ZX80, ZX81, TS-Config, ATM, eLeMeNt ZX, GMX, ZX-Uno, Sprinter.
- Plataforma → categorías superiores que contienen sus programas (en la columna Info, el número de
  programas).
- Categoría → carpetas por letra: `#`, `0-9`, `A`…`Z` (en una categoría pequeña, solo las no vacías).
- Letra → programas `Título (año)(autores)`: `19xx` — año desconocido, `-` — sin autores.
- Programa → archivos de todas las versiones, extraídos de los archivos comprimidos, con los nombres de la
  exportación: `versión(idioma)(hardware)(Tape 1 of 2, Side A)[indicador año editor].extensión`, donde
  `[a …]` es una reedición o repetición, `[h …]` es un hack/adaptación, `[tr RU …]` es una traducción.
- Los textos y las imágenes, como en la exportación, no se muestran.
- Una versión que, además de imágenes, tiene cargadores, datos, archivos Hobeta o carpetas es una carpeta
  con ese nombre y los nombres originales de los archivos (los archivos se encuentran entre sí por el
  nombre); un zip dentro de un archivo comprimido es una carpeta.
- Los programas para los que el sitio no indica el hardware no entran en ninguna plataforma: `Alt+F7` en
  la raíz los encuentra.

**Teclas**

- `Enter` — abrir, `..` — subir (desde el nivel superior, volver a la carpeta del PC).
- `Enter` sobre una imagen, zip o imagen SD (`.img`, `.mmc`, `.sd`) — abrir su copia desde la caché, solo
  lectura (`<<` o `..` vuelve atrás; para modificar, cópiela al PC con `F5`). Del mismo modo se abren una
  imagen SD y un zip que estén dentro de una imagen SD.
- `F3` — mostrar.
- `F5` — copiar un archivo, carpeta, versión o un programa entero (como carpeta con su nombre) al otro
  panel.
- `Alt+F7` — buscar por título (en una plataforma, solo entre sus programas).
- `Ctrl+L` — año, autores, categoría, descripción.
- `Ctrl+R` — consultar de nuevo al sitio (igual que elegir el catálogo en el menú de unidades).
- La ordenación es como en las carpetas del PC (`Ctrl+F3`…`Ctrl+F6`, `Ctrl+F8`); sin ordenar, el orden del
  sitio.

**Copia de secciones enteras**

- `F5` sobre una carpeta de plataforma, categoría o letra (y sobre varias marcadas) copia todos sus
  programas a una carpeta del PC o a una imagen SD igual que en la exportación:
  `Plataforma/Categoría/Letra/Título (año)(autores)/archivos` (a partir del nivel seleccionado).
  En las imágenes de Spectrum no se copian carpetas.
- Primero se cuentan los programas y se hace la pregunta «Copy N programs from zxart.ee (one download per
  release)?»; más de 1000, con la advertencia de que llevará mucho tiempo.
- La ventana muestra «Programs i of N», los bytes recibidos, la velocidad y el tiempo restante.
- `Esc` detiene entre archivos: lo copiado se conserva. Un nuevo `F5` omite los programas cuyos archivos
  ya están todos en su sitio (en el PC, con el mismo tamaño) y continúa.
- Los de pago («paid») y las versiones sin archivo no se descargan y se enumeran al final.
- Una carpeta o un programa que el sitio no entrega (HTTP 500) se nombra al final por su número en la
  lista y sus vecinos («program 3 of 54 (between "A" and "B")»); el resto se copia.

**Descarga y caché**

- Una versión se descarga una vez y se guarda en una caché: hasta 256 MB, en la carpeta temporal; en
  Linux, `~/.cache/spectrum-navigator/zxart`.
- La carga se ejecuta como una operación larga, `Esc` cancela. Una lista larga se lee por páginas
  (`Pages 3 of 8` y una barra por páginas), la descarga, por bytes.
- Una lista recortada por el límite se señala en la línea de estado: `Showing N of M`.
- El proxy se toma de las variables `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` (`NO_PROXY` — excepciones);
  en Windows, sin ellas, el proxy del sistema.

## Catálogo vtrd.in

La línea siguiente del menú de unidades es *vtrd.in* (Virtual TR-DOS), también de solo lectura.

**Secciones**

- *System* — programas de sistema por categorías.
- *Demoz* — demos: Russian, Other y por años → fiestas.
- *Games* — Russian games, Demo versions, Translations, Remixes, `0-9`, `A`…`Z`.
- *Press* — letra → revista → número.
- *GS* — programas para General Sound.

**Teclas**

- `Enter` sobre un programa — descargar su zip a la caché y abrirlo en solo lectura.
- `F3` — mostrar.
- `F5` — copiar un archivo o carpeta a una carpeta del PC, una imagen SD u otra imagen.
- `Alt+F7` — buscar por título.
- `Ctrl+L` — autor, versión, descripción.
- `Ctrl+R` — consultar de nuevo al sitio (igual que elegir el catálogo en el menú de unidades).

## Catálogo zxaaa.net

La línea siguiente del menú de unidades es *zxaaa.net*, de solo lectura.

**Secciones**

- *Demos*, *Gifts*, *Cracktros* — carpetas por letra `#`, `0-9`, `A`…`Z`; la columna Info muestra el año.
- *Groups* — las páginas de los grupos.
- *Intros* — intros por grupo.
- *Discs* — colecciones de discos.

**Cómo se lee**

- Un grupo cuya página está dividida por años o partes es una carpeta con subcarpetas `1998`, `1999`…
- Una lista se lee al abrir su carpeta y se conserva hasta `Ctrl+R` o
  hasta volver a elegir el catálogo en el menú de unidades.
- Los enlaces de la base están firmados y caducan: entonces la página de la lista se vuelve a leer sola.

**Teclas**

- `Enter` en un archivo — descargarlo a la caché y abrirlo en solo lectura.
- `F3` — mostrar.
- `F5` — un archivo, grupo, letra o sección a una carpeta del PC, SD o imagen.
- `Alt+F7` — buscar en las páginas ya leídas.
- `Ctrl+L` — título, año, autor, party, ciudad, dirección.

## Catálogo ZXDB

La línea siguiente del menú de unidades es *ZXDB* (la base de datos abierta de Spectrum Computing), de solo
lectura.

**Base de datos**

- Las listas salen de un índice local. La primera apertura pregunta «descargar la base (27 MB) de
  github.com» (un volcado MySQL, ~1,5 s de lectura, un índice de ~1,5 MB en la caché); después no hace
  falta red.
- `Ctrl+R` en la raíz actualiza la base; `F5` la actualiza solo antes de copiar si GitHub tiene una más
  nueva.
- `Ctrl+L` en la raíz — la fecha de la base y el número de programas.

**Estructura**

- La raíz contiene máquinas: 48K, 128K, Pentagon/Scorpion, Next/ZX-UNO, Timex, ZX80/ZX81, otras.
- Máquina → letras (`#`, `0-9`, `A`…`Z`) → programas «Título (año)(editor)» → los archivos de sus
  lanzamientos (cintas, discos, instantáneas, archivos).
- Los programas con distribución denegada y los nunca lanzados no tienen archivos (la línea de estado dice
  por qué).

**Teclas**

- `Enter` en un archivo — descargarlo a la caché (carpeta `zxdb`; zxinfo.dk/media,
  spectrumcomputing.co.uk, worldofspectrum.org) y abrirlo en solo lectura.
- `F3` — mostrar.
- `F5` — un archivo, programa, letra, máquina o el catálogo entero a una carpeta del PC, SD o imagen.
- `Alt+F7` — buscar títulos.

## Catálogo TOSEC

La línea siguiente del menú de unidades es *TOSEC* (el conjunto TOSEC de software de ZX Spectrum, espejo de
septiembre de 2023 en archive.org), de solo lectura.

**Estructura**

- La raíz contiene la carpeta Sinclair → las máquinas QL, ZX Spectrum, ZX81 (como en el árbol TOSEC; QL y
  ZX81 son los conjuntos abiertos de 2012, ZX80 no tiene conjunto abierto).
- Máquina → categorías (Games, Demos, Music…) → letras → carpetas de títulos → archivos (con nombres
  según la convención TOSEC).
- La lista de una categoría se lee al abrirla por primera vez (Games tarda unos treinta segundos) y se
  guarda en la caché.

**Teclas**

- `Enter` en una imagen — descargarla a la caché y abrirla en solo lectura.
- `F3` — mostrar.
- `F5` — un archivo, título, letra, categoría o todo el catálogo a una carpeta del PC, SD o imagen.
- `Alt+F7` — buscar títulos en la categoría.
- `Ctrl+R` en la raíz relee las categorías, dentro de una categoría, su lista.

## Catálogo sinclairql.net

La última línea del menú de unidades es *sinclairql.net*, de solo lectura: los programas de Sinclair QL del conjunto THE DISTRIBUTION.
- Games contiene los juegos, un archivo comprimido cada uno; Programs, los programas por secciones del conjunto (CLUBQL, GRAPHICS, PSION, UTILS…).
- El sitio lo guarda todo en un solo archivo de 3 GB. SN lee solo su lista de archivos (2 MB, una vez) y los archivos que usted abre o copia.
- `Enter` abre un archivo comprimido, `F3` muestra un archivo, `F5` copia archivos y carpetas: lo que ya existe se omite.
- `Alt+F7` busca nombres en la carpeta actual y por debajo, `Ctrl+R` vuelve a leer la lista.
- Los documentos, revistas e imágenes de disco del conjunto no se muestran.

## Copiar desde los catálogos

`F5` funciona igual desde cualquier catálogo:

- Sobre la barra, una línea «Copied N, there N, failed N» cuenta lo copiado, lo que ya estaba y los
  fallos; para zxart.ee, también «not offered N»: versiones sin archivo.
- Un archivo que ya está en su sitio no se descarga si está entero: del tamaño que da la lista del sitio
  o, sin tamaño, un zip que se abre.
- Lo descargado se escribe en un `.sn-part` temporal y se renombra, así que una parada no deja archivos a
  medias y un nuevo `F5` sigue donde se quedó.
- TOSEC y ZXDB buscan primero lo que ya hay (la línea «Checking»): «Files» y el tiempo restante cuentan
  solo lo que hay que descargar.
- El tiempo restante va por el tamaño medio de los archivos descargados y la velocidad.
- Las respuestas 5xx y 429 y las conexiones cortadas se repiten tras 2, 4 y 8 s (o tras Retry-After).
- Un servidor que no responde se omite hasta el final de la copia si el archivo tiene otro.
- Lo que falla se enumera al final; el resto se copia.

## Formatos (resumen)

- TR-DOS: TRD, SCL, FDI, FDD, archivos Hobeta; UDI y TD0 (solo lectura); cintas TAP, TZX y PZX, CSW y WAV (solo lectura); cartuchos ZX Microdrive MDR (F2 crea uno vacío);
- +3DOS DSK, Didaktik D80/D40, MB-02 MBD/MBH (F2 crea también un disco duro MBH), +D/DISCiPLE MGT, Opus Discovery OPD (F2 crea), Kempston Disk Interface KDI (F2 crea), discos SAM Coupé;
- Sinclair QL: disquetes IMG, cartuchos MDV, discos duros QXL.WIN (con carpetas; F2 crea uno vacío);
- discos IS-DOS (FDI, IMG, UDI, TD0), ZX Next NEX, TS-Config SPG, snapshots Z80/SLT/SNA/SNX/SP/SZX, cartuchos IF2 ROM y Timex DCK (solo lectura);
- programas ZX81 (`.p`, `.z81`) y ZX80 (`.o`): filas (variables del sistema, BASIC, pantalla, variables) y listado BASIC con `F3` (solo lectura);
- imágenes de tarjetas SD (FAT12/16/32), discos duros HDF (FAT — con escritura y F2; +3e IDEDOS — solo lectura) y archivos ZIP, TAR, 7Z y RAR, como carpetas.

Los detalles de cada formato están en la ayuda (`F1` → *Image formats*) y en
[formats.es.md](formats.es.md).

## Configuración

La configuración se guarda en el archivo `sn.toml` (antes, `config.cfg`, que todavía se lee):

- junto al programa (`sn.exe`, `sn`), si el archivo está allí: copia portátil (zip para Windows,
  `.tar.gz` para Linux);
- Windows, carpeta del programa sin permiso de escritura: `%APPDATA%\Spectrum Navigator\sn.toml`;
- Linux (paquete `.deb`): `~/.config/spectrum-navigator/sn.toml`;
- macOS: `~/Library/Application Support/Spectrum Navigator/sn.toml`.

El programa guarda allí por sí mismo las carpetas y modos de los paneles, la ventana y los colores, al salir y con
`Shift+F9`; no toca sus propias líneas (`[keys]`, `[favorites]`, comentarios). Colores:
`F10` → *Options* → *Colors*. Ejemplo de líneas propias:

```toml
[keys]                      # teclas propias además de las estándar
"alt+q" = "Quit"

[favorites]                 # carpetas favoritas del menú de unidades (Alt+F1/Alt+F2);
                            # las rutas siguientes son un ejemplo, sustitúyalas por las suyas
"Images" = 'D:\ZX\images'
"Games" = "~/zx/games"

[emulator]                  # Shift+Enter ejecuta un archivo en el emulador;
                            # la ruta es un ejemplo, indique su propio emulador
command = 'C:\Emul\Unreal\unreal.exe'
args = ["%f"]               # %f — ruta completa del archivo

[emulator.ext]              # emulador propio para una extensión
nex = 'C:\Emul\CSpect\CSpect.exe'
```

En una cadena entre comillas dobles `\` se escribe como `\\`; entre comillas simples, tal cual. `~` es la carpeta
personal. Los errores del archivo se muestran en la línea inferior y el programa toma los valores predeterminados.
