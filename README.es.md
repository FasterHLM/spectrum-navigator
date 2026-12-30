# Spectrum Navigator

**Español** · [Русский](README.ru.md) · [English](README.en.md) · [Italiano](README.it.md) · [Slovenčina](README.sk.md) · [Čeština](README.cz.md) · [Polski](README.pl.md)

Gestor de archivos de dos paneles al estilo FAR para imágenes de Sinclair y ordenadores compatibles.
Continuación de [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Guía — [read_me.es.md](docs/read_me.es.md) y `F1` en el programa; otros idiomas y la descripción de los formatos — en la sección «Formatos».

## Instalación

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, la guía `read_me`, el resumen de formatos `formats` y su
  descripción `formats-spec` en 7 idiomas (ru, en, es, it, sk, cz, pl). Antes de descomprimir: «Propiedades» del archivo → «Desbloquear»
  (de lo contrario, SmartScreen impedirá la ejecución). No requiere instalación.
- **Linux** — `.deb` (comando `sn`, entrada en el menú) o `.tar.gz` (`sn`, `sn.toml` y los mismos documentos).
  Ubuntu 22.04 / Debian 12 y posteriores, escritorio gráfico.
- **macOS** (Apple Silicon) — `.dmg`: arrastre «Spectrum Navigator» a Aplicaciones (los mismos documentos están en la imagen). El programa
  está firmado sin certificado de Apple: al primer inicio, Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente». macOS 11 o posterior.
  El `.dmg` descargado hay que dejarlo pasar por Gatekeeper a mano.
  Si no aparece el botón «Abrir igualmente», en Terminal: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Formatos

| Formato | Sistema | Escritura | Creación (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — también IS-DOS) | ✅ TR-DOS | — |
| Hobeta | archivo TR-DOS en el PC | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | cintas | ✅ | ✅ |
| CSW | cintas (pulsos) | — | — |
| WAV | grabaciones de cintas | — | — |
| MDR | cartuchos ZX Microdrive | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (disquete, disco duro) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: disquetes, cartuchos Microdrive, discos duros QXL.WIN | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | discos IS-DOS | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | snapshots de memoria | — | — |
| P, Z81, O | programas de ZX81, ZX80 | — | — |
| ROM, DCK | cartuchos Interface 2, Timex | — | — |
| IMG, MMC, SD | imágenes de tarjetas SD (FAT12/16/32) | ✅ | ✅ |
| HDF | discos duros IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Todas las imágenes se abren como carpetas (`Enter`) y se copian al exterior (`F5`). El tipo se determina por el contenido;
la extensión es solo una pista.

Documentación:

| Idioma | Guía | Formatos | Descripción |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Funciones

- **Imágenes como carpetas.** Las imágenes, los archivos zip, tar, 7z y rar, las tarjetas SD y HDF se abren como carpetas; copiar, mover, eliminar,
  renombrar entre el PC, las imágenes y la SD en ambos sentidos; `F4` — parámetros del archivo (tipo, inicio, longitud),
  `Alt+L` — etiqueta del disco. Los archivos TR-DOS en el PC son Hobeta (`Alt+F5` — sin cabecera, `Alt+R` — convertir en ambos sentidos).
- **Imágenes nuevas** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 y SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, disquetes, cartuchos y discos duros de QL, tarjetas SD (FAT32) y HDF (FAT).
- **TR-DOS:** `F7` junta los archivos sin huecos, `Alt+C` pone a cero los sectores no usados, `Alt+P` comprime y recorta la imagen.
- **Visor** (`F3`): texto, hex, listado BASIC (ZX Spectrum, SAM Coupé, ZX81, ZX80), catálogo y mapa de la imagen; búsqueda de texto y
  de bytes; codificaciones CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Búsqueda de archivos** (`Alt+F7`), también dentro de imágenes de disco y de cinta; `Alt+S` — búsqueda rápida en el panel.
- **Catálogos de programas en el panel** (menú de unidades, solo lectura):
  - [zxart.ee](https://zxart.ee) — plataformas → categorías → letras → programas → versiones;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — demos, regalos, intros de crackers, grupos, intros, recopilaciones de discos;
  - [sinclairql.net](https://sinclairql.net/repository.html) — programas de Sinclair QL de THE DISTRIBUTION: 223 juegos y más de 1200 archivos comprimidos con programas;
  - [ZXDB](https://github.com/zxdb/ZXDB) (la base de datos abierta de [Spectrum Computing](https://spectrumcomputing.co.uk)) — índice local creado a partir del volcado de GitHub (27 MB, una sola vez);
  - TOSEC de archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (septiembre de 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) y [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` abre un archivo de la caché, `F5` copia un archivo, un programa, una letra o una sección entera a una carpeta del PC, a la SD o a
  una imagen; lo ya descargado se omite, una copia interrumpida se reanuda pulsando `F5` de nuevo; `Ctrl+R` o
  elegir el catálogo en el menú de unidades vuelve a leer las listas de ese sitio.
- **Emulador:** `Shift+Enter` ejecuta un archivo (si está en una imagen, la propia imagen) con el comando de `sn.toml`.
- **Interfaz como en FAR:** menús, barra de teclas, menú de unidades con carpetas favoritas, ayuda `F1`, vista
  rápida y panel de información, modos de panel, comparación de paneles, historial de carpetas, esquemas de color,
  teclas propias; ratón; marcado por máscara, ordenación; las operaciones largas se ejecutan en segundo plano y se pueden cancelar. Si las teclas F
  no llegan (escritorio remoto): `Esc` y luego un dígito o una letra.

## Teclas

| Tecla | Acción |
|---|---|
| `Enter` / `Ctrl+PgUp` | entrar / salir |
| `F1` | ayuda |
| `F2` | nueva imagen |
| `F3` / `Alt+F3` | ver / como texto |
| `F4` | parámetros del archivo |
| `F5` / `Alt+F5` | copiar / sin cabecera Hobeta |
| `F6` / `F9` | mover / renombrar |
| `F7` / `F8` | nueva carpeta (en una imagen — juntar los archivos sin huecos) / eliminar |
| `F10` | menú |
| `Alt+F1` / `Alt+F2` | menú de unidades del panel izquierdo / derecho |
| `Alt+F7` / `Alt+S` | búsqueda de archivos / búsqueda rápida en el panel |
| `Alt+L` | etiqueta del disco |
| `Alt+C` / `Alt+P` | TRD: poner a cero los sectores no usados / comprimir y recortar la imagen |
| `Alt+R` | archivo en el PC: Hobeta ↔ archivo sin cabecera |
| `Shift+Enter` | ejecutar un archivo (si está en una imagen, la propia imagen) en el emulador de la sección `[emulator]` de `sn.toml` |
| `Ins`, espacio, `Ctrl+T` / `*` / `Ctrl+A` | marcar un archivo / invertir la marca / marcar todos los archivos |
| `+` / `-` | marcar / desmarcar por máscara |
| `Shift+↑` / `Shift+↓` | marcar al desplazarse por la lista |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | ordenar: nombre / extensión / tamaño / fecha / sin ordenar; al pulsar de nuevo, orden inverso (una letra en el marco del panel: n x s d u, en mayúscula, inverso) |
| `Ctrl+1` … `Ctrl+4` | modo del panel: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | vista rápida / información |
| `Ctrl+R` | releer el panel (en un catálogo de sitio — consultar de nuevo el sitio) |
| `Ctrl+U` | intercambiar los paneles |
| `Alt+F11` | comparar paneles: marcar los archivos que faltan en el otro panel o tienen distinto tamaño |
| `Alt+F12` | historial de carpetas e imágenes |
| `Shift+F9` | guardar la configuración |
| `Ctrl+X` | salir |

En el visor (`F3`): `F4` — modo (texto, hex, BASIC, catálogo de la imagen), `F7` / `Shift+F7` — búsqueda de texto o de bytes hex
(`F3 00 C9`) / siguiente coincidencia, `F8` — codificación.

## Configuración

El archivo `sn.toml`:

- junto al programa, si está allí;
- si no, en Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- en Linux — `~/.config/spectrum-navigator/sn.toml`;
- en macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

El programa lo guarda al salir y con `Shift+F9`.

Qué se puede configurar:

- **colores** — `F10` → Options → Colors;
- **emulador** para `Shift+Enter` — sección `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — ruta completa del archivo); `[emulator.ext]` — un comando propio para una extensión (`trd = "..."`);
- **teclas propias** — sección `[keys]`;
- **carpetas favoritas** del menú de unidades — sección `[favorites]`.

Más detalles — en la guía.

## Compilación

Se necesitan Rust 1.88+ y un compilador de C++ (para la biblioteca UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ de MinGW-w64: en `..\mingw64` o en el PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (requiere las Xcode Command Line Tools).

## Autores

FasterHLM, Claude (Anthropic). Basado en ZX Spectrum Navigator de RomanRom2.

## Licencia

MIT, véase [LICENSE](LICENSE). Las fuentes de UnRAR en `vendor/` tienen su propia licencia UnRAR.
