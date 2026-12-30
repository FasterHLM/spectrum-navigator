# ZX Spectrum and Sinclair File Formats

## Contents

- [Conventions](#conventions)
- [TR-DOS](#tr-dos)
  - [TRD](#trd)
  - [SCL](#scl)
  - [Hobeta](#hobeta)
  - [FDI](#fdi)
  - [FDD](#fdd)
  - [UDI](#udi)
  - [TD0](#td0)
- [Tapes](#tapes)
  - [TAP](#tap)
  - [TZX](#tzx)
  - [PZX](#pzx)
  - [CSW](#csw)
  - [WAV](#wav)
- [Disks of other systems](#disks-of-other-systems)
  - [DSK](#dsk)
  - [D80, D40](#d80-d40)
  - [MBD, MBH](#mbd-mbh)
  - [MGT](#mgt)
  - [SAM Coupé](#sam-coupé)
  - [OPD](#opd)
  - [KDI](#kdi)
  - [IS-DOS](#is-dos)
- [Microdrive and Sinclair QL](#microdrive-and-sinclair-ql)
  - [MDR](#mdr)
  - [QL IMG](#ql-img)
  - [MDV](#mdv)
  - [QXL.WIN](#qxlwin)
- [Programs](#programs)
  - [NEX](#nex)
  - [SPG](#spg)
  - [ZX81 .p/.z81](#zx81-pz81)
  - [ZX80 .o](#zx80-o)
- [Cartridges](#cartridges)
  - [IF2 ROM](#if2-rom)
  - [Timex DCK](#timex-dck)
- [Memory snapshots](#memory-snapshots)
  - [SNA, SNX](#sna-snx)
  - [Z80](#z80)
  - [SLT](#slt)
  - [SP](#sp)
  - [SZX](#szx)
- [Media](#media)
  - [SD image](#sd-image)
  - [HDF](#hdf)
- [Index of checksums and encodings](#index-of-checksums-and-encodings)

---

# Conventions

| Notation | Meaning |
|---|---|
| Byte order | little-endian (low byte first) unless the section says otherwise |
| big-endian | only where the section says so (QL fields and some other formats) |
| `+0x0E` | offset from the start of the structure, hexadecimal |
| Size | decimal, in bytes |
| `#FF`, `0xFF` | hexadecimal numbers |

# TR-DOS

The Beta Disk / TR-DOS disk and its containers. The common structures (addressing, directory, file types, system sector) are described once, in the section [TRD](#trd); the other formats of this family refer to it.

## TRD

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Machines and DOS | Beta Disk / TR-DOS: Pentagon, Scorpion, ATM and other ZX Spectrum clones with a Beta Disk controller |
| Emulators | UnrealSpeccy, Xpeccy, Fuse, ZXMAK2 and others |

A raw Beta Disk image: sectors one after another. TR-DOS (Technology Research DOS) is the main file system of Spectrum clones with Beta Disk. The same directory and system sector are used in the containers [FDI](#fdi), [FDD](#fdd), [UDI](#udi) and [TD0](#td0); the containers differ only in how a sector is found by its number. A directory is also present in [SCL](#scl).

**TRD signature**

| Check | Value |
|---|---|
| Length | at least `0x900` bytes |
| System sector | a valid system sector in sector 8 of track 0 (`+0x800`) |
| Extension | not used |

**Layout**

| Parameter | Value |
|---|---|
| Sector offset | `linear_track × 4096 + sector × 256` |
| Side interleave | track 0 side 0, track 0 side 1, track 1 side 0 and so on |
| Full disk | 80 cylinders × 2 sides = 160 linear tracks = 655 360 bytes |
| Truncated image | the tail of the image may be missing; missing sectors are treated as zero |
| Track count | the greater of "file length divided by 4096, rounded up" and the value for the disk type (`0x16` → 160, `0x17` and `0x18` → 80, `0x19` → 40) |

**Geometry**

| Item | Value |
|---|---|
| Sector | 256 bytes, 16 per track |
| Tracks | 160 linear (80 cylinders, 2 sides) or 80 (40 cylinders) |
| Full image size | 655 360 (80×2) or 327 680 (40×2) bytes |
| Interleave | none, sectors go in the order 0…15 |

**Empty formatted disk**

| Item | Value |
|---|---|
| Contents | zeros, then the system sector |
| Cylinders | 40 or 80 |
| First free sector | 0 |
| First free track | 1 |
| Disk type | `0x16` for 80 cylinders, `0x17` for 40 |
| File count | 0 |
| Free sectors | `(cylinders × 2 − 1) × 16` (2544 or 1264) |
| TR-DOS ID | `0x10` |
| Label (11 bytes) | padded with spaces |

### TR-DOS addressing

| Parameter | Value |
|---|---|
| Linear track | `cylinder × 2 + side` |
| Sector | 256 bytes, 16 per track |
| Sector number in the controller | R = 1…16 |
| Sector number in the tables | 0…15 (R − 1); a number in parentheses is R |

### TR-DOS directory

The directory occupies 8 sectors (track 0, sectors 0–7), 16 entries of 16 bytes each. Maximum 128 entries.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | name | File name, padded with spaces. First byte 0 means end of directory, 1 means file deleted. |
| +0x08 | 1 | type | Type letter (see the table below). |
| +0x09 | 2 | start | Start address; for BASIC, the full data length (program and variables). |
| +0x0B | 2 | length | Length in bytes; for BASIC, the length of the program itself without variables. |
| +0x0D | 1 | sectors | File length in sectors. |
| +0x0E | 1 | sector | Number of the first sector (0–15). |
| +0x0F | 1 | track | Number of the first linear track. |

A file occupies `sectors` consecutive sectors, counted in linear positions `track × 16 + sector`, that is, crossing track boundaries.

### TR-DOS file types

| Type | Meaning | Fields |
|---|---|---|
| `B` | BASIC | `start` is the full length (program + variables), `length` is the program. The data is followed by the autostart tail `80 AA lo hi` (line number). |
| `C` | code | `start` is the address, `length` is the length. |
| `D` | data (array) | `start` is the array parameter, `length` is the length. The array flag is in byte `+0x09`, that is, in the low byte of `start`: bit 6 = 1 means a numeric array, 0 means a character array; byte `+0x0A` is not used. |
| `#` | stream (PRINT file) | as data. |
| any other | — | the type field may hold any byte; other letters are treated as code. |

In early implementations the BASIC fields were written the other way round (`start` is the program, `length` is the total, the tail comes after `length`). Such a file is recognized by these signs: `length > start`, the tail `80 AA` is at `length`, and it is absent at `start`.

### TR-DOS system sector

Track 0, sector 8 ("sector 9"); `+0x800` in TRD.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 225 | — | Not used (`+0x00…+0xE0`). |
| +0xE1 | 1 | first free sector | Sector number (0–15) on the track given in the next field. |
| +0xE2 | 1 | first free track | Linear track. |
| +0xE3 | 1 | disk type | See the table "Disk types" below. |
| +0xE4 | 1 | file count | Entries in the directory (including deleted ones). |
| +0xE5 | 2 | free sectors | |
| +0xE7 | 1 | TR-DOS ID | Always `0x10`. |
| +0xE8 | 12 | — | Not used (`+0xE8…+0xF3`). |
| +0xF4 | 1 | deleted files | |
| +0xF5 | 11 | label | TR-DOS shows the first 8 bytes; the last three are printable ASCII (`0x20–0x7E`). |

**Disk types (`+0xE3`)**

| Value | Meaning |
|---|---|
| `0x16` | 80 tracks, two sides |
| `0x17` | 40 tracks, two sides |
| `0x18` | 80 tracks, one side |
| `0x19` | 40 tracks, one side |

**TR-DOS disk signature**

| Field | Condition |
|---|---|
| `+0xE3` | in the range `0x16–0x19` |
| `+0xE4` | not greater than 142 |
| `+0xE7` | `0x10` |

A correct disk holds at most 128 files. On non-standard boot disks sector 9 may be zeroed while `+0xE7 = 0x10`; the directory then ends at the first entry whose first byte is 0 or whose name contains a control code (except 1 as the first byte).

### Writing in TR-DOS

- A new file goes into the first free sector (`+0xE1/+0xE2`), the entry is appended to the end of the directory, and the free sector count decreases.
- Deleting puts `1` in the first byte of the name and increases the deleted count.
- Compaction moves the files together and removes the deleted entries.
- The label, name, type and parameters are stored in the directory entries and the system sector.
- A compacted image can be truncated before the first free sector (but not shorter than `0x900`).

### Names and the CP866 encoding

- Names in TR-DOS, on the PC and in FAT (short names), in [IS-DOS](#is-dos) are stored in CP866.
- Spectrum names are ASCII and the ZX set (`£` at `0x60`, `©` at `0x7F`).

| Codes | Meaning |
|---|---|
| `0x80–0xAF` | `А…п` (U+0410…) |
| `0xB0–0xDF` | Box-drawing characters |
| `0xE0–0xEF` | `р…я` (U+0440…) |
| `0xF0–0xFF` | `Ёё Єє Її Ўў ° ∙ · √ № ¤ ■` and the no-break space |
| `0x00–0x1F`, `0x7F` | Control codes |

## SCL

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Machines and DOS | TR-DOS (Beta Disk) files in one archive with no empty space |
| Emulators | UnrealSpeccy, Xpeccy, Fuse and others |

An archive of TR-DOS files with no empty space: a header, directory entries, file data in whole sectors, a checksum. For file types and entry fields see [TRD](#trd).

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | signature | `SINCLAIR`. |
| +0x08 | 1 | file count | 0–255. |
| +0x09 | 14 × N | entries | File entries, see below. |
| after the entries | sum of `sectors × 256` | data | File data one after another, each taking a whole number of sectors. |
| at the end | 4 | checksum | See below. |

**File entry (14 bytes)** — a TRD directory entry without the last two bytes (sector and track)

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | name | TR-DOS name, padded with spaces. |
| +0x08 | 1 | type | Type letter. |
| +0x09 | 2 | start | As in the TR-DOS directory. |
| +0x0B | 2 | length | As in the TR-DOS directory. |
| +0x0D | 1 | sectors | File length in sectors. |

The minimum file length is `9 + 4` bytes.

**Checksum.** The sum of all preceding bytes of the file (from the start to the end of the data), a 32-bit little-endian number. In some images the sum is written 65 536 less (a bug of old Pascal programs that compared signed 32-bit numbers).

**Limits**

- Up to 255 files (in TRD, FDI and other TR-DOS images, up to 128).
- A new file is appended at the end; when a file is deleted it is removed physically.

## Hobeta

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Machines and DOS | Single TR-DOS files on the PC |
| Extensions | `.$b`, `.$c`, `.$d`, `.$#` (the TR-DOS type letter) |

A single TR-DOS file with a 17-byte header. Extension: `.$` and the type letter; for a file without a header, `!` is appended to the name. For types and fields see [TRD](#trd).

Format signature: the length is at least 17 bytes and the header checksum matches.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | name | TR-DOS name. |
| +0x08 | 1 | type | Type letter. |
| +0x09 | 2 | start | As in the TR-DOS directory. |
| +0x0B | 2 | length | As in the TR-DOS directory. |
| +0x0D | 1 | — | Always 0: the low byte of the "bytes used" word (`sectors × 256`) at `+0x0D…+0x0E`. |
| +0x0E | 1 | sectors | Length in sectors (the high byte of the same word). |
| +0x0F | 2 | checksum | See below. |
| +0x11 | … | data | File body, padded with zeros to `sectors × 256`. |

**Checksum**: over the first 15 header bytes (`h[0]…h[14]`) add up `257 × h[i] + i`, the result modulo 65 536. An equivalent form: `105 + 257 × Σh[0…14]` (`0 + 1 + … + 14 = 105`).

**Parsing variants**

| Program | Notes |
|---|---|
| Xpeccy+ (`filetypes/hobeta.c`) | Does not check the sum when reading; takes sectors from `+0x0D` if it is not 0, otherwise from `+0x0E`; fills the missing tail of the body with zeros |
| zxtune (`formats/packed/zx/hobeta.cpp`) | Reads `+0x0D…+0x0E` as a word and requires it to equal `length` rounded up to 256 |

---

## FDI

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Machines and DOS | TR-DOS (Beta Disk) disks, and IS-DOS |
| Programs | UKV Spectrum Debugger, Spectaculator |
| Feature | Stores non-standard sector numbers and sizes |

An image of UKV Spectrum Debugger / Spectaculator: a header, per-track sector lists, data. For the TR-DOS directory, system sector and file types see [TRD](#trd).

**Header**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 3 | signature | `FDI`. |
| +0x03 | 1 | write protect | Non-zero means the image is write-protected. |
| +0x04 | 2 | cylinders | `cylinders × sides ≤ 256`. |
| +0x06 | 2 | sides | 2. |
| +0x08 | 2 | text offset | |
| +0x0A | 2 | data offset | Base of all sector data offsets. |
| +0x0C | 2 | extra header length | The track headers start after it. |
| +0x0E | `+0x0C` | extra header | |

The track headers follow immediately (in the order `cylinder × 2 + side`).

**Track header (7 bytes) and sector list**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 4 | track offset | Relative to the "data offset". |
| +4 | 2 | reserved | |
| +6 | 1 | sector count `n` | |
| +7 | 7 × n | sectors | See below. |

Sector entry (7 bytes):

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | C | Cylinder number. |
| +1 | 1 | H | Side number. |
| +2 | 1 | R | Sector number. |
| +3 | 1 | N | Size code: the size is `128 << N`. |
| +4 | 1 | flags | CRC and deleted-data flags. |
| +5 | 2 | data offset | Relative to the start of the track data. |

Sector data offset in the file = `data offset + track offset + sector offset`.

**Notes**

- TR-DOS sectors have N = 1 (256 bytes); a sector is looked up by `R == number + 1`.
- An IS-DOS disk in FDI: 5 sectors of 1024 bytes per track (numbered 1–4 and 9, an extra sector such as 105 goes last). The first 1024-byte sector of track 0 starts with `18 5E`.

## FDD

| Where used | |
|---|---|
| Computers | Scorpion ZS-256 and other clones with Beta Disk |
| Emulators | The Scorpion emulator (MOA) |
| Machines and DOS | TR-DOS disks |

An image of the Scorpion emulator (MOA). For the TR-DOS directory, system sector and file types see [TRD](#trd).

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | signature | `SPM DISK`. |
| +0x08 | 22 | — | Continuation of the string: `SPM DISK (c) 1996 MOA v0.1` and spaces up to 30 bytes. |
| +0x1E | 1 | cylinders | Track count = `cylinders × 2`. |
| +0x1F | 1 | sides | 2. |
| +0x20 | 4 | — | Zeros. |
| +0x24 | 4 × track count | track table | Offsets of the track headers in the file, 4 bytes each (low byte first), in the order "cylinder, then side". Usually 170 entries are written (85 cylinders × 2), the extra ones are zero, so the first track starts at `0x2CC`. |

**Track header**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | — | 0. |
| +1 | 1 | sector count | 16. |
| +2 | 30 × 8 | sector entries | 30 entries, the first 16 are filled, the rest are zero. |
| +242 | 16 × 256 | data | The whole track is 4338 bytes. Sector data is found at the offset given in its entry. |

**Sector entry (8 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 4 | `C H R N` | `C` is the cylinder, `H` is 0, `R` = 1…16, `N` = 1. |
| +4 | 4 | data offset | Offset of this sector's data in the file. |

A sector is identified by its position in the table: entry `s` is sector `s` (R = `s + 1`). The sector size is 256 bytes. Sector 9 of track 0 is the TR-DOS system sector.

## UDI

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Emulators | UnrealSpeccy (Ultra Disk Image), Xpeccy |
| Feature | Raw MFM tracks: suits protected disks too |

The Ultra Disk Image of the Unreal Speccy emulator: raw MFM tracks. For the TR-DOS directory, system sector and file types see [TRD](#trd).

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 4 | signature | `UDI!`; `udi!` is the compressed variant. |
| +0x04 | 4 | size | File size without the trailing CRC32. |
| +0x08 | 1 | version | |
| +0x09 | 1 | max cylinder | Cylinders = value + 1. |
| +0x0A | 1 | max side | Sides = value + 1 (at most 2). |
| +0x0B | 1 | — | |
| +0x0C | 4 | extra header | Length; the tracks start at `+0x10 + extra header`. |

The minimum file length is 16 bytes. The tracks go in the order "cylinder, then sides". For each:

| Size | Field | Description |
|---|---|---|
| 1 | type | 0 means MFM. |
| 2 | length `len` | Bytes of the track stream. |
| `len` | stream | Raw MFM bytes. |
| `⌈len/8⌉` | map | Map of sync bytes. |

Sectors are found in the stream by their marks.

| Element | Value |
|---|---|
| Sector header | `A1 FE C H R N crc crc` |
| Data mark | `A1 FB` (or `F8`–`FA`) within 80 bytes after the header |
| Data | `128 << N` bytes |

**CRC32** at the end of the file. Three variants occur:

| Variant | Description |
|---|---|
| Erroneous Unreal Speccy CRC | The register is inverted around each byte and shifted arithmetically |
| Standard CRC-32 | Polynomial `0xEDB88320`, initial value `0xFFFFFFFF` |
| Standard, start 0 | The same, initial value 0 |

## TD0

| Where used | |
|---|---|
| Computers | ZX Spectrum 128 and clones with Beta Disk: Pentagon, Scorpion ZS-256, ATM Turbo, Profi, Kay |
| Programs | Teledisk (Sydex), PC |
| Feature | Disk images of different systems, including compressed ones (LZHUF) |
| Sources | MAME (`td0_dsk.cpp`), fluxfox, a2kit after Dunfield's notes |

An image of the Teledisk program (Sydex), including the compressed variant.

**Header (12 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 2 | signature | `TD` means no compression, `td` means the rest is compressed with LZHUF. |
| +0x02 | 1 | volume number | |
| +0x03 | 1 | check field | |
| +0x04 | 1 | version | 10…21. |
| +0x05 | 1 | rate | Bits 0–6 (at most 2); bit 7 is a separate flag. |
| +0x06 | 1 | drive type | |
| +0x07 | 1 | step | Bit 7 means a comment is present. |
| +0x08 | 1 | DOS flag | |
| +0x09 | 1 | sides | At most 2. |
| +0x0A | 2 | header CRC | CRC-16 over bytes `+0x00…+0x09`. |

**Compression (`td`)**

| Parameter | Value |
|---|---|
| What is compressed | Everything after the 12-byte header |
| Algorithm | LZHUF (Okumura and Yoshizaki): adaptive Huffman coding on top of LZSS |
| Window | 4096 bytes, pre-filled with spaces |
| Bit order | Read from the most significant bit |

**Contents after the header**

| No. | Element | Contents |
|---|---|---|
| 1 | Comment (if bit 7 of `+0x07` is set) | Comment block |
| 2 | Tracks, up to a header with sector count `0xFF` | Track header, then for each sector a sector header and a data block |

**Comment block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | CRC-16 | Computed over the length, date and text. |
| +2 | 2 | `len` | Text length. |
| +4 | 1 | year |  |
| +5 | 1 | month |  |
| +6 | 1 | day |  |
| +7 | 1 | hour |  |
| +8 | 1 | minute |  |
| +9 | 1 | second |  |
| +10 | `len` | text |  |

**Track header (4 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | sector count | `0xFF` marks the end of the tracks. |
| +1 | 1 | cylinder |  |
| +2 | 1 | side | Bit 0. |
| +3 | 1 | CRC | Low byte of the CRC-16 of the first three bytes. |

**Sector header (6 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | C |  |
| +1 | 1 | H |  |
| +2 | 1 | R |  |
| +3 | 1 | N |  |
| +4 | 1 | flags | See below. |
| +5 | 1 | CRC | Low byte of the CRC-16 of the sector data. |

**Sector data block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | length | Block length including the method byte. |
| +2 | 1 | method | See below. |
| +3 | length − 1 | data |  |

**Sector data storage methods (first byte of the block)**

| Method | What is stored |
|---|---|
| 0 | Data as is. |
| 1 | Repeat: a count (2 bytes) and a two-byte pattern. |
| 2 | A sequence of pairs: `k, n`; for `k = 0`, `n` bytes as is, otherwise a pattern of `2 × k` bytes is repeated `n` times. A repeat that goes past the sector size is cut off. |

The sector size is `128 << N` (N at most 6).

**Sector flags**

| Flag | Meaning |
|---|---|
| `0x02` | CRC error |
| `0x04` | Deleted data |
| `0x10` | Sector not allocated by DOS |
| `0x20` | No data field |

A sector with `flags & 0x30 ≠ 0` contains no data.

**Teledisk CRC-16**: polynomial `0xA097`, initial value 0, most significant bit first.

The "More Mandy" disk (boot sector `18 05`, 512-byte sectors) has its own format, not IS-DOS. IS-DOS needs a boot sector `18 5E` among the 1024-byte sectors of track 0.

---

# Tapes

## TAP

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K/48K/128K/+2/+3, Timex models and clones |
| Emulators | Almost all ZX Spectrum emulators |

The simplest tape format: a chain of blocks in the form in which the Spectrum ROM writes them. There is no signature, the extension is `.tap`; the whole file is parsed into blocks.

**Block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | length `w` | Number of bytes that follow (flag + data + check byte), `w ≥ 2`. |
| +2 | 1 | flag | `0x00` is a header, `0xFF` is data; other values are possible. |
| +3 | `w − 2` | data | |
| +2+w−1 | 1 | check byte | XOR of the flag and all data bytes. |

A block is a header if the flag is 0 and there are exactly 17 data bytes.

**ROM header (17 data bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | type | 0 is Program, 1 is Number array, 2 is Character array, 3 is Bytes. |
| +1 | 10 | name | Padded with spaces. |
| +11 | 2 | data length | Of the next block. |
| +13 | 2 | parameter 1 | Program: autostart line number (above 9999 means no autostart); Bytes: start address; array: the variable name in the high byte. |
| +15 | 2 | parameter 2 | Program: program length without variables; Bytes: usually 32768 for tape programs. |

## TZX

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K/48K/128K/+2/+3, Timex models and clones |
| Emulators | Spectaculator, Fuse and others |
| Feature | Exact recording of a cassette, including non-standard loaders |
| Sources | TZX 1.20 specification (worldofspectrum.net), libspectrum `tzx_read.c` (Fuse), Xpeccy+ `filetypes/tzx.c` |

An exact recording of a cassette: blocks with different pulse encodings.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 8 | signature | `ZXTape!` + `0x1A`. |
| +0x08 | 1 | major | Version (1). |
| +0x09 | 1 | minor | Version (20 for TZX 1.20). |
| +0x0A | … | blocks | An ID byte and a body; the body length is determined by the ID. |

The minimum file length is 10 bytes. A block with an unknown ID has length `4 + u32` (like the extension blocks).

**Blocks (ID, label, body length after the ID)**

| ID | Label | Body length |
|---|---|---|
| `#10` | Standard | `4 + u16 at offset 2` (pause 2, length 2, data) |
| `#11` | Turbo | `0x12 + u24 at 0x0F` |
| `#12` | Pure tone | 4 |
| `#13` | Pulses | `1 + 2·n` (n is byte 0) |
| `#14` | Pure data | `0x0A + u24 at 7` |
| `#15` | Direct rec | `8 + u24 at 5` |
| `#16` | C64 ROM | `4 + u32` |
| `#17` | C64 turbo | `4 + u32` |
| `#18` | CSW | `4 + u32` |
| `#19` | Generalized | `4 + u32` |
| `#20` | Pause | 2 |
| `#21` | Group start | `1 + n` (n is byte 0) |
| `#22` | Group end | 0 |
| `#23` | Jump | 2 (i16 relative to the block) |
| `#24` | Loop start | 2 |
| `#25` | Loop end | 0 |
| `#26` | Call seq | `2 + 2·n` (n is u16) |
| `#27` | Return | 0 |
| `#28` | Select | `2 + u16` |
| `#2A` | Stop 48K | 4 (the length field = 0; on some tapes it holds 4) |
| `#2B` | Signal | 5 (the length field = 1, level) |
| `#30` | Text | `1 + n` |
| `#31` | Message | `2 + byte 1` |
| `#32` | Archive | `2 + u16` |
| `#33` | Hardware | `1 + 3·n` |
| `#34` | Emulation | 8 |
| `#35` | Custom | `0x14 + u32 at 0x10` |
| `#40` | Snapshot | `4 + u24 at 1` |
| `#5A` | Glue | 9 |
| other | Unknown | `4 + u32` |

Blocks `#21`–`#28` control the playback order. The relative `i16` references in the Jump, Call seq and Select blocks are counted in blocks.

Xpeccy+ (`tzxBodySize`) uses the same lengths and the same extension rule for an unknown ID. Fuse (libspectrum) does not know the blocks `#16`–`#19`, `#26`, `#27`, `#34` and `#40`.

**Standard block `#10`**

| Offset | Size | Field |
|---|---|---|
| +0 | 2 | pause after the block, ms |
| +2 | 2 | data length `L` |
| +4 | `L` | a block as in TAP: flag, data, XOR |

The header and data inside `#10` are laid out as in [TAP](#tap). The usual way to record a file is two `#10` blocks (header and data) with a 1000 ms pause.

## PZX

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K/48K/128K/+2/+3, Timex models and clones |
| Emulators | Fuse and others |
| Format author | Patrik Rak, version 1.0 |
| Feature | The blocks essentially describe pulses |

A Perfect ZX Tape: the blocks essentially describe pulses. The file starts with a `PZXT` block, major version 1.

**Block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 4 | tag | Four letters. |
| +4 | 4 | size `S` | Number of bytes that follow. |
| +8 | `S` | body | |

**Tags**

| Tag | Label | Body |
|---|---|---|
| `PZXT` | Header | major (1), minor (1), then ASCII strings, each ending in zero: the title, then "key, value" pairs. |
| `PULS` | Pulses | A sequence of pulses: a word; if bit 15 is set, it is a repeat count (bits 0–14), followed by the duration. |
| `DATA` | Data | `u32`: bit 31 is the initial level, bits 0–30 are the bit count; `u16` tail (in T-states); `u8` p0 and `u8` p1, the number of pulses in the zero and one sequences; p0 × `u16` durations for zero; p1 × `u16` for one; data of `⌈bits / 8⌉` bytes. |
| `PAUS` | Pause | `u32`: bit 31 is the level, bits 0–30 are the duration in T-states (3.5 MHz). |
| `BRWS` | Browse | Text of a browse point. |
| `STOP` | Stop | Tape stop. |

**Standard encoding of a TAP block**

| Block | Contents |
|---|---|
| `PULS` | pilot: count `0x8000 \| n`, 2168, 667, 735; `n` = 8063 for a header (flag < 128) and 3223 for data |
| `DATA` | bit count = `length × 8` (bit 31 = 1), tail = 945, p0 = p1 = 2, zeros `855, 855`, ones `1710, 1710`, the TAP block data |
| `PAUS` | 3 500 000 T-states (1 second) |

## CSW

| Where used | |
|---|---|
| Computers | ZX Spectrum and other computers with tape |
| Format author | Ramsoft, versions 1.01 and 2.0 |
| Feature | Only pulse lengths, not divided into blocks |

The square wave of a tape: pulse lengths in samples. Signature `Compressed Square Wave` + `0x1A`; the version is in bytes `+0x17` (major) and `+0x18` (minor).

**Version 1**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x19 | 2 | rate | Samples per second. |
| +0x1B | 1 | compression | 1 — RLE. |
| +0x1C | 1 | flags | Bit 0 — the initial level. |
| +0x1D | 3 | reserved | Zeros. |
| +0x20 | … | data | RLE |

**Version 2**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x19 | 4 | rate | Samples per second. |
| +0x1D | 4 | pulses | Number of pulses. |
| +0x21 | 1 | compression | 1 — RLE, 2 — Z-RLE (RLE packed with zlib). |
| +0x22 | 1 | flags | Bit 0 — the initial level. |
| +0x23 | 1 | extension `H` | Length of the header extension. |
| +0x24 | 16 | program | Name of the program, ASCII. |
| +0x34 | `H` | extension | Skipped. |
| +0x34 + `H` | … | data | RLE / Z-RLE |

**RLE.** A byte is the length of a pulse in samples. Byte 0: the length did not fit in a byte, it is in the next four bytes (`u32`).

**Finding the ROM blocks.** Length in T = samples × 3,500,000 / rate. Pulses are taken in pairs and compared with the pilot of the same block: pilot 2168 (at least 256 pulses, speed 80–125 %), sync 667 + 735, bit 0 is 855 + 855, bit 1 is 1710 + 1710.

**Turbo blocks.** When the bits after the ROM's pilot and sync have other lengths, the pulse pairs are split into two groups. The block is taken only if the XOR of all its bytes is 0, and is written as `#11` with the lengths measured.

## WAV

A sound recording: `RIFF`, length, `WAVE`, then chunks of 4 letters, a `u32` length and data (an odd length is padded with a byte).

`fmt `: `+0` kind (1 PCM, 3 float, `$FFFE`: the kind is in the first two bytes of the GUID at `+24`), `+2` channels, `+4` rate (`u32`), `+14` bits per sample. `data`: the samples; 8 bits are unsigned (middle 128), the others signed. A length of 0 or past the file means data to the end of the file.

**Pulses.** The middle and the swing of the signal are taken within ±1.5 ms. A change of level counts when the signal goes past the middle by a part of the swing; its moment is where the middle was crossed, to a part of a sample. The blocks are then found as in [CSW](#csw).

---

# Disks of other systems

## DSK

| Where used | |
|---|---|
| Computers | ZX Spectrum +3 and +2A; Amstrad CPC; Amstrad PCW (format 3) |
| Emulators and utilities | CPCEMU, CPC and +3 emulators; SAMdisk and HxCFloppyEmu create Extended DSK |

An image of an Amstrad CPC / ZX Spectrum +3 disk in the CPCEMU format (`MV - CPCEMU`) or Extended (`EXTENDED CPC DSK`). It is a container: inside is the +3DOS file system (a CP/M 2.2 variant) or another layout (SAM Coupé, KDI).

Signature: the start `MV - CPC` (first 8 bytes) or `EXTENDED CPC DSK` (first 16).

### Container

**Disk-Info block (256 bytes, `+0x00`)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 34 | signature | `MV - CPCEMU Disk-File\r\nDisk-Info\r\n` or `EXTENDED CPC DSK File\r\nDisk-Info\r\n`. |
| +0x22 | 14 | creator | Program name. |
| +0x30 | 1 | cylinders | |
| +0x31 | 1 | sides | |
| +0x32 | 2 | track size | CPCEMU only: the total track size with the Track-Info block (the same for all). |
| +0x34 | cylinders × sides | track sizes | Extended only: the high byte of the size (size = value × 256, 0 means the track is not formatted). At most 204 entries. |

The tracks go in the order "cylinder, side".

**Track-Info block (256 bytes before the track data)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 12 | signature | `Track-Info\r\n`. |
| +0x10 | 1 | track | Cylinder number. |
| +0x11 | 1 | side | |
| +0x12 | 2 | — | In Extended, the data rate and recording mode. |
| +0x14 | 1 | size code | N for formatting. |
| +0x15 | 1 | sector count | At most 29. |
| +0x16 | 1 | GAP#3 | |
| +0x17 | 1 | filler byte | |
| +0x18 | 8 × n | sector list | See below. |

**Sector entry (8 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | C | |
| +1 | 1 | H | |
| +2 | 1 | R | |
| +3 | 1 | N | |
| +4 | 1 | ST1 | |
| +5 | 1 | ST2 | |
| +6 | 2 | data length | Actual data length (Extended only) |

| Parameter | Value |
|---|---|
| Sector size | CPCEMU: `128 << N` (N ≤ 8); Extended: the length field |
| Data order | Sector data follows the Track-Info one after another in list order |

**Empty +3 disk (40 × 1)**

| Parameter | Value |
|---|---|
| Tracks × sides | 40 × 1 |
| Sectors | 9, R = 1…9, 512 bytes each (N = 2) |
| GAP#3 | `0x2A` |
| Filler | `0xE5` |
| Track size | `0x1300` (256 + 9 × 512) |
| File size | 194 816 bytes |
| Format record in the boot sector | `00 00 28 09 02 01 03 02 2A 52 00 00 00 00 00 00` (+3, one side, 40 tracks, 9 sectors, N = 2, 1 reserved track, 1 KB block, 2 directory blocks, GAP `2A`/`52`) |
| Free space | 173 KB |

Byte 15 of the format record is the "checksum fiddle byte": if the sum of all 512 bytes of the sector equals 3 modulo 256, the +3 disk is considered bootable (DOS BOOT reads the sector to `FE00h` and enters at `FE10h`; +3 manual, ch. 8, pt. 27; seasip.info "Amstrad CP/M disc formats").

### The +3DOS file system

**Disk format record** (specification, 10 bytes) lies in the first sector by number (min R) of track 0, side 0. If its first byte is `0xE5`, the standard +3 record applies.

| Offset | Field | Allowed values |
|---|---|---|
| +0 | format type | 0 (+3, Amstrad) or 3 (PCW, two sides). |
| +1 | sides (bits 0–1) | 0 is one side; 1 is two, interleaved; 2 is two, sequential (PCW: side 0 outward, side 1 back). Bit 7 is double track density. |
| +2 | tracks per side | 1…83 |
| +3 | sectors per track | 1…18 |
| +4 | sector size code | 2 (512 bytes) |
| +5 | reserved tracks | |
| +6 | block shift (BSH) | 1…4: the block is `128 << value` bytes |
| +7 | directory blocks | not 0 and fewer than all blocks |
| +8, +9 | read/write GAP and format GAP | |

The disk format is determined by the smallest R on track 0, side 0.

| Minimum R | Format |
|---|---|
| `0xC1` | CPC Data (no reserved tracks) |
| `0x41` | CPC System (2 reserved tracks) |
| otherwise | By the format record |

The CPC format: up to 40 tracks, 9 sectors of 512 bytes, 1024-byte block, 2 directory blocks. If the first byte of the record is `EB`/`E9` (a PC/MSX jump) or `SDOS` is at offset 204 (MDOS), the disk is not +3.

Derived values:

| Value | Calculation |
|---|---|
| Blocks | `(tracks × number of sides − reserved) × sectors × 512 / block size`. |
| Block pointers | If there are more than 255 blocks, 8 pointers of 2 bytes in the entry, otherwise 16 of 1 byte. |
| Directory entries | `directory blocks × block size / 32`. |
| EXM | `(pointers × block size / 16384) − 1`; an entry covers at least 16 KB. |

**Directory entry (32 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | user | 0…15 is a file; `0xE5` is deleted; anything else is not a file. |
| +1 | 8 | name | 7 bits; bit 7 holds attributes. |
| +9 | 3 | extension | 7 bits; bit 7 holds attributes (R/O, SYS, archive). |
| +12 | 1 | EX | The low 5 bits are the logical extent number. |
| +13 | 1 | S1 | Not used. |
| +14 | 1 | S2 | The low 6 bits are the high part of the extent number: extent = `S2 × 32 + EX`. |
| +15 | 1 | RC | Number of 128-byte records in the last extent (at most 0x80). |
| +16 | 16 | blocks | Block numbers (bytes or words); zeros are skipped. |

A file is the entries of one user, name and extension, ordered by extent. A physical entry covers `EXM + 1` logical extents. File size: `(extent of the last entry × 128 + RC) × 128`, but not more than the blocks present.

**PLUS3DOS header (128 bytes) at the start of a file**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 8 | signature | `PLUS3DOS`. |
| +8 | 1 | | `0x1A`. |
| +9 | 1 | issue | 1. |
| +10 | 1 | version | 0. |
| +11 | 4 | file size | Including the header. At least 128. |
| +15 | 1 | type | 0 Program, 1 Numbers, 2 Chars, 3 Code. |
| +16 | 2 | length | Of the data. |
| +18 | 2 | parameter 1 | Autostart line (Program) / start address (Code) / array name. |
| +20 | 2 | parameter 2 | Program: length without variables; Code: 32768 for tape programs. |
| +22 | 105 | — | Not used, zeros. |
| +127 | 1 | checksum | Sum of bytes `+0…+126` modulo 256. |

**AMSDOS header (Amstrad CPC), 128 bytes.** A file without a PLUS3DOS header may have an AMSDOS header.

| Offset | Size | Field |
|---|---|---|
| +0 | 1 | user (0…15) |
| +1 | 8 | name |
| +9 | 3 | extension (bytes 1–11 are printable ASCII, bit 7 is ignored) |
| +18 | 1 | type: bits 1–3 are 0 BASIC, 1 binary, 2 screen, 3 ASCII; bit 0 is protection |
| +21 | 2 | load address |
| +24 | 2 | logical length |
| +26 | 2 | entry point |
| +64 | 3 | file length (24 bits) |
| +67 | 2 | checksum: the sum of bytes `+0…+66` (16 bits); a zero header does not count |

**Writing a file.** Data: the PLUS3DOS header (if any) + the data, padded to a 128-byte record with byte `0x1A`; the rest of the block is filled with `0xE5`. EX and S2 hold the highest logical extent that the entry reaches; RC is the number of records in it. Deleting puts `0xE5` in the user byte of all entries of the file.

**Copy protection.** Irregular track layout, pointers outside the disk, one block in two files, one extent twice: these are signs of protection; such disks have no ordinary directory.

## D80, D40

| Where used | |
|---|---|
| Computers | ZX Spectrum with Didaktik 40/80, Didaktik Gama and Didaktik M |
| Machines and DOS | Didaktik 80 and Didaktik 40 with the MDOS system (Czechia, Slovakia) |
| Source | The book "Rutiny ROM D40" (George K., Proxima, 1993) |

Didaktik 80 and Didaktik 40 disks with the MDOS system.

| Parameter | Value |
|---|---|
| Signature | `SDOS` at offset 204 of the boot sector |
| Sector count | from 15 to 1705 |
| Image size | `sectors × 512` (368 640 for 40 × 2 × 9, 737 280 for 80 × 2 × 9) |
| Extensions | `d80`, `d40`; the image may be truncated to a whole number of sectors from 14 to 1705 |

**Layout.** A sector is 512 bytes. Logical sector `n` lies in the file at offset `n × 512`; sides alternate by cylinder.

| Logical sectors | Purpose |
|---|---|
| 0 | Boot sector. |
| 1–5 | FAT (5 sectors). |
| 6–13 | Directory: 128 entries of 32 bytes. |
| 14… | File data. |

**Boot sector**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x80 | 8 | drive A record | See "Drive record" below. |
| +0x8C | 8 | drive B record | the same for the other drive. |
| +0xB0 | 8 | format record | Like drive A: the marker. |
| +0xB1 (177) | 1 | format flags | Bit 4 is two sides; bit 3 is formatted on a Didaktik 40; bit 2 on 80-track disks. |
| +0xB2 (178) | 1 | tracks per side | |
| +0xB3 (179) | 1 | sectors per track | |
| +0xB4 (180) | 1 | | 0. A copy of the format at `+0xB5…+0xB7` (181–183). |
| +0xC0 (192) | 10 | label | Disk name. |
| +0xCA (202) | 2 | random ID | Tells apart disks with the same name. |
| +0xCC (204) | 4 | `SDOS` | Signature. |

**Drive record (8 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | marker | `0x81` is the drive that formatted the disk. |
| +1 | 1 | flags |  |
| +2 | 1 | tracks |  |
| +3 | 1 | sectors | 9. |
| +4 | 1 |  | 0. |
| +5 | 1 | flags |  |
| +6 | 1 | tracks |  |
| +7 | 1 | sectors |  |

Total sectors: `tracks × sides × sectors`; not more than 1705 (5 × 341 FAT entries) and more than 14.

**FAT (12-bit, one entry per logical sector).** Each FAT sector holds 341 entries. A pair of adjacent entries A, B takes 3 bytes: `A_lo`, `(A_hi << 4) | B_hi`, `B_lo`. The last (341st) entry of a sector takes the last two bytes; the low nibble of byte 511 is not used (on real disks `0xD`). Entry `n` lies in sector `1 + n / 341`.

| Value | Meaning |
|---|---|
| `0x000` | Free sector. |
| `0x002`…`0xBFF` | Next sector of the chain. |
| `0xC00` | The only sector of an empty (zero-length) file. |
| `0xDDD` | Reserved: boot, FAT, directory and sectors past the end of the disk. |
| `0xDFF` | A sector marked bad at formatting. |
| `0xE00`–`0xFFF` | The last sector of a file: `0xE00 + (length % 512)`. |

**Directory entry (32 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 1 | type | `P` program, `B` bytes, `N` numeric array, `C` character array, `S` snapshot, `Q` sequence; `0xE5` is deleted. Any printable ASCII (`0x21–0x7E`) is allowed. |
| +0x01 | 10 | name | Padded with zeros. |
| +0x0B | 2 | length (low 16 bits) | |
| +0x0D | 2 | parameter 1 | Start; for `P`, the autostart line. |
| +0x0F | 2 | parameter 2 | For `P`, the length without variables. |
| +0x11 | 2 | first sector | |
| +0x13 | 1 | | 0. |
| +0x14 | 1 | attributes | HSPARWED bits (bit 7 is H … bit 0 is D). New files have `0x0F` (R, W, E, D). |
| +0x15 | 1 | length (high byte) | 24 bits in all. |
| +0x16 | 10 | — | Not used (`0xE5`). |

An entry that is all `0xE5` or all zeros is unused.

**Writing a file.** A new file takes the lowest free sectors (`FRBLOCK` in MDOS). The last sector gets the value `0xE00 + (length % 512)`, an empty file gets one sector with the value `0xC00`. The data of the last sector is padded with zeros. Deleting puts `0xE5` in the type.

**Empty disk**

| Parameter | Value |
|---|---|
| Types | D40 (40 tracks, 360 KB) or D80 (80 tracks, 720 KB) |
| Sides, sectors per track | Two sides, 9 sectors |
| Boot sector | Drive A record with marker `0x81`, drive B with another type; label; two random bytes; `SDOS` |
| Sectors 0–5 | Zero |
| FAT | The low nibble of the last byte of each sector is `0xD`; entries `0xDDD` for sectors 0–13 and for all those past the end of the disk |
| Last byte of a FAT sector | `0x0D` if the last entry of the sector is free, and `0xDD` if it is `0xDDD`: this is how it comes out in the last FAT sector of D80 and in the last three of D40 |
| Directory and data | Filled with `0xE5` |

MDOS has no FAT checksum.

## MBD, MBH

| Where used | |
|---|---|
| Computers | ZX Spectrum with MB-02 and MB-02+ |
| Machines and DOS | The MB-02 (and MB-03) controller, the BS-DOS system |

The BS-DOS system of the MB-02 (and MB-03) controller.

| Extension | What |
|---|---|
| `.mbd` | A floppy image: 1024-byte sectors, numbered from 0 in the order they lie in the file. The file size is `tracks × sides × sectors × 1024` |
| `.mbh` | A hard disk image: a row of 2 MiB slots (2 097 152 bytes), each a `.mbd` disk padded with byte `0xFF`. The size is a multiple of 2 MiB |

**Boot sector (slot 0; values are little-endian words except where noted)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 2 | jump (JR) | To the boot code; on new disks `18 7E`. |
| +0x02 | 2 | signature | `80 02`. |
| +0x04 | 2 | tracks | Not 0. |
| +0x06 | 2 | sectors per track | Not 0. |
| +0x08 | 2 | sides | 1 or 2. |
| +0x0A | 2 | sectors per cluster | 1. |
| +0x0C | 2 | first sector of the directory list | |
| +0x0E | 2 | FAT sectors (one copy) | 1…4. |
| +0x10 | 2 | FAT length in bytes | `⌈length / 1024⌉` equals the previous field; at least `2 × sector count`. |
| +0x12 | 2 | first FAT sector, copy 1 | |
| +0x14 | 2 | first FAT sector, copy 2 | |
| +0x16 | 4 | constants | Purpose unknown; usually `00 FF 1E 00`. |
| +0x1A, +0x1C, +0x1E | 1 | FAT sectors 2–4, copy 1 | Sector numbers (as bytes); on a new disk `03`, `04`, `05`. |
| +0x1B, +0x1D, +0x1F | 1 | FAT sectors 2–4, copy 2 | On a new disk `07`, `08`, `09`. |
| +0x20 | 6 | constants | Purpose unknown; usually `00 01 01 00 00 00`. |
| +0x26 | 26 | disk label | |
| +0x40 | 32 | random bytes | Disk identifier. |

The FAT sectors and the directory list lie on the disk (from sector 2); the total sector count is not more than a slot (2 MiB).

**FAT.** One word per logical sector (the number of words equals the number of sectors). Sectors 0 and 1 have no entries: word 0 carries the check byte, word 1 holds `0xFF00`.

- The check byte, the high byte of word 0 (byte 1 of the table), is the sum of the table bytes from offset 2 to the FAT length, modulo 256. There are two FAT copies.
- FAT word value:

| Word | Meaning |
|---|---|
| `0x0000` | Free |
| `0xFFFF` | Past the end of the disk |
| Bit 15 | Used |
| Bits 15 and 14 set | Bits 0–13 give the next sector of the chain |
| Bit 14 clear | Last sector: bits 0–13 give the number of bytes used in it (1…1024) |

**Directory list.** A chain of sectors from `+0x0C`; 4 bytes for each directory number.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | flags | Bit 7 means the directory exists |
| +1 | 1 | — | Purpose unknown (for the root on a new disk `0x06`) |
| +2 | 2 | first sector | Bits 0–13 are the first sector of the directory |

Numbers 0…255; 0 is the root.

**Directory.** A chain of sectors of 32 entries of 32 bytes. Slot 0 is the header of the directory itself.

| Offset | Size | Field (slot 0) |
|---|---|---|
| +0 | 1 | flags `0x80` |
| +1 | 2 | time (MS-DOS word) |
| +3 | 2 | date (MS-DOS word) |
| +5 | 1 | number of the parent directory (a directory equal to itself is the top one) |
| +6 | 26 | directory name |

File entries (slots 1…):

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | flags | Bit 7: entry in use; bit 5: tape header valid; bit 4: body present. Bit 7 clear means deleted. |
| +1 | 2 | time | MS-DOS word. |
| +3 | 2 | date | MS-DOS word. |
| +5 | 17 | tape header | See below. |
| +22 | 2 | address | Where the body was saved from (for programs `PROG`, `0x5CCB`). |
| +24 | 4 | body length | 32 bits. |
| +28 | 1 | body block flag | `0xFF`. |
| +29 | 1 | attributes | 0 on known disks. |
| +30 | 2 | first sector | |

**Tape header in the record (17 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +5 | 1 | type | 0–3. |
| +6 | 10 | name |  |
| +16 | 2 | length |  |
| +18 | 2 | parameter 1 |  |
| +20 | 2 | parameter 2 |  |

An entry of all zeros is an empty slot. A file is read along the FAT chain; the sum "(sectors − 1) × 1024 + bytes in the last one" equals the length in the directory. A file name is up to 10 bytes, a directory name up to 26.

**Empty floppy**

| Parameter | Value |
|---|---|
| Size | 82 tracks × 2 sides × 11 sectors = 1804 sectors (1 847 296 bytes) |
| Boot sector | `18 7E 80 02`, geometry, constants, label, 32 random bytes |
| FAT | Sectors 2–5 (copy 1) and 6–9 (copy 2), 4 sectors each, length `0x1000` |
| Directory list | Sector 10 |
| Root directory | Sector 11, name `..noname..` |
| Sectors past the end of the disk in the FAT | `0xFFFF` |
| The rest of the image | Zeros |

## MGT

| Where used | |
|---|---|
| Computers | ZX Spectrum with +D or DISCiPLE; SAM Coupé |
| Machines and DOS | +D (Miles Gordon Technology), DISCiPLE (G+DOS); the same layout on the SAM Coupé (SAMDOS, MasterDOS), see [SAM Coupé](#sam-coupé) |
| Emulators | Fuse (+D, DISCiPLE), SimCoupé |

+D (MGT) and DISCiPLE (G+DOS) disks. The image size is 819 200 bytes (80 tracks × 2 sides × 10 sectors × 512), extension `mgt`.

**Layout**

| Item | Value |
|---|---|
| File | Track 0 side 0, track 0 side 1, track 1 side 0 and so on. |
| Sector address | Track byte: the low 7 bits are the cylinder 0–79, bit 7 is side 1; sector 1–10. |
| Offset in the image | `((cylinder × 2 + side) × 10 + sector − 1) × 512`. |
| Directory | Side 0, tracks 0–3: 40 sectors, 80 entries of 256 bytes, two per sector. |
| Data | Side 0 tracks 4–79 (760 sectors), then all of side 1 (800): 1560 sectors. |
| Data sector | 510 bytes of the file and two link bytes: next track, next sector (0, 0 is the end of the chain). |

There is no allocation table: occupancy is the union of the 195-byte sector maps of all directory entries. A file has from 1 to 1560 sectors.

**Directory entry (256 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | type | Bits 0–4 are the type; bit 6 is protection; bit 7 is hidden; 0 means the entry is free. |
| +1 | 10 | name | Padded with spaces. |
| +11 | 2 | sector count | big-endian. |
| +13 | 1 | first track | |
| +14 | 1 | first sector | |
| +15 | 195 | sector map | Bit 0 of byte 15 is track 4 sector 1 of side 0; bit order is low bit first, then sectors in the order of the data area. |
| +210 | 46 | by type | See below. |

For types with a header (1 BASIC, 2 and 3 arrays, 4 CODE, 7 SCREEN$), bytes `+211…+219` duplicate the 9-byte header that lies at the start of the first sector of the file:

| Entry offset | Size | Field | BASIC | array | CODE |
|---|---|---|---|---|---|
| +211 | 1 | tape header type | | | |
| +212 | 2 | length | yes | yes | yes |
| +214 | 2 | start | 23755 | | yes (`param1`) |
| +216 | 2 | | length without variables (`param2`) | array name (`param1`) | not used (`0xFFFF`, as in G+DOS) |
| +218 | 2 | | autostart (`param1`) | not used | autorun address |

Snapshot registers are stored at `+220…+241`. The snapshot length is 49 152 (48K) or 131 073 (128K) bytes.

**File types**

| Code | Name |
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

Types 14 and 15 are not defined. SCREEN$ is 6912 bytes at address 16384.

**SAM header (9 bytes at the start of the first sector of the file)**

| Offset | Size | Field |
|---|---|---|
| +0 | 1 | type |
| +1 | 2 | length modulo 16384 |
| +3 | 2 | start offset |
| +5 | 2 | `FF FF` |
| +7 | 1 | length in pages |
| +8 | 1 | start page |

| Item | Value |
|---|---|
| SAM file length from the directory entry | `byte +239 × 16384 + (word +240 & 0x3FFF)` |
| SAM BASIC autostart line | The word at entry offset `+243`, if byte `+242` is not `0xFF` and the word itself is not `0xFFFF` |

For types 1, 2, 3, 4, 7 and the SAM types, the first 9 bytes of the file data are a header. For the other types the file is the whole chain of sectors.

**Notes**

- On the +D, entry 0 is an ordinary file; on MasterDOS its bytes 210–219 hold the disk name.
- If byte 255 of entry 0 is not 0, the directory is longer than 4 tracks (MasterDOS, Betados): the extra tracks lie in the same place as the sector maps.

## SAM Coupé

| Where used | |
|---|---|
| Computers | SAM Coupé |
| Machines and DOS | SAM Coupé (SAMDOS, MasterDOS) |
| Emulators | SimCoupé (SAD container) |
| Utilities | SAMdisk and HxCFloppyEmu create Extended DSK |

SAM Coupé disks (SAMDOS, MasterDOS) are laid out like [MGT](#mgt): 80 tracks × 2 sides × 10 sectors × 512, a SAMDOS directory. The containers may be packed with gzip.

| Container | Signature | Layout |
|---|---|---|
| `.mgt`, `.dsk`, `.img` | 819 200 bytes, SAM/+D directory | Tracks with sides, as in MGT. |
| `.sad` (SimCoupé) | Starts with `Aley's disk backup` | A 22-byte header, 819 200 bytes of sectors: side 0 (tracks 0–79), then side 1. |
| Extended DSK (CPCEMU) | DSK signature, SAM layout | Sectors are taken from the DSK. |

**SAD**

| Offset | Size | Field |
|---|---|---|
| +0x00 | 18 | `Aley's disk backup` |
| +0x12 | 1 | sides (2) |
| +0x13 | 1 | tracks (80) |
| +0x14 | 1 | sectors per track (10) |
| +0x15 | 1 | sector size / 64 (8 = 512 bytes) |
| +0x16 | 819 200 | sectors: track offset `(side × 80 + cylinder) × 5120`, sectors in order |

The file size is `22 + 819 200`.

**SAM layout in DSK**

| Condition | Value |
|---|---|
| Sides | One or two |
| Tracks 0–3 of side 0 | At least one of them has sectors with R = 1…10 of 512 bytes |
| Additionally (one of two) | The cylinder count is at least 70; or the first directory sector looks like a SAM directory: each of the first two entries is free or has a known type 1–31 and a printable 10-character name, and at least one is in use |
| Other tracks | May be anything (copy protection, unformatted tracks) |

The cylinder-count condition tells a SAM disk from a protected +3 disk with the same layout (for example, Final Fight has 45 tracks). If an Extended DSK lacks tracks or sectors, the missing sectors are treated as zero.

A SAM file (SAM BAS, SAM CODE, SAM SCR$ and so on) is stored with a 9-byte header (see [MGT](#mgt)).

## OPD

| Where used | |
|---|---|
| Computers | ZX Spectrum with Opus Discovery |
| Machines and DOS | Opus Discovery (Opus Supplies, 1984) |
| Emulators | Fuse |
| Extensions | `.opd`, `.opu` |
| Sources | `opus.rs` from dskmanager-rust (sector offset formula, directory entries, end marker) |

Opus Discovery disks (Opus Supplies, 1984).

| Parameter | Value |
|---|---|
| Size | A whole number of tracks of 18 sectors of 256 bytes (at most 4096 tracks) |
| Disk record | At the start of the directory, at offset `+0x100`, lies the record `FF 00 00 00 nn 00 …`, where `nn` is the last directory sector, 1…15 |

**Sizes**

| Tracks × sides | Size, bytes |
|---|---|
| 40 × 1 | 184 320 |
| 80 × 1 | 368 640 |
| 80 × 2 | 737 280 |

**Boot sector (sector 0 of the image, 256 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | `18 05` | JR to the boot code. |
| +2 | 1 | tracks per side | |
| +3 | 1 | sectors per track | 18. |
| +4 | 1 | flags | `0x40`: 256-byte sectors; `0x10`: two sides. |
| +5 | 2 | disk identifier | Two bytes. |
| +7 | 24 | geometry loader | Constant. |
| after that | | `FF` | To the end of the sector. |

The geometry is taken from `+2` and bit `0x10` of the flags; it is valid if `tracks × sides × 4608` equals the file size.

**Logical sectors.** The directory and files are addressed by logical sectors `n`; the physical one is `s = n + 1` (after the boot sector). They run across all tracks of side 0, then side 1, while in the image file the sides of each track lie next to each other. Offset in the file:

`((track × sides + side) × 18 + sector_on_track) × 256`, where `side = s / (tracks × 18)`, `track = (s / 18) mod tracks`, `sector_on_track = s mod 18`.

On a single side this is simply `s × 256`.

**Directory.** From logical sector 0: entries of 16 bytes.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | bytes in the last sector − 1 | Only the low byte, the high byte is 0. |
| +2 | 2 | first sector | |
| +4 | 2 | last sector | |
| +6 | 10 | name | |

- Entry 0 is the disk itself: the name is the label, the words `00FF`, `0000` (first sector) and the last directory sector (6 on a full disk: 7 sectors, 111 files; 3 or 1 on small ones).
- A name starting with `E5` (or an entry of one repeated byte) is a free entry.
- An entry with last sector `FFFF` is the end marker: after the files the directory contains `FF 00 nn nn FF FF` and the label (the disk's sector count in the first-sector field; there may be several markers).
- File entries go densely, in the order of first sectors; free space is the gaps between files. A file is contiguous, its size with the header is `(last − first) × 256 + word0 + 1`.
- An entry belongs to the disk if `word0 < 256`, the first sector is not less than the directory sector count, the first is not greater than the last, and the last is inside the disk.
- There is no allocation table.
- On some disks (Scene+ 056) the first directory sector is overwritten with a copy of the boot sector: the first 2 bytes are `18 05`, sector 0 equals sector 1; the directory is then read from the second sector, and the label is taken from the end marker.

**File header (7 bytes).** Files from BASIC start with a tape header:

| Offset | Size | Field |
|---|---|---|
| +0 | 1 | type: 0 program, 1 numeric array, 2 character array, 3 code |
| +1 | 2 | data length |
| +3 | 2 | parameter 1: autostart line (program) or address (code) |
| +5 | 2 | parameter 2: program length without variables |

The header is valid if the type is 0–3 and the length equals the data count (or is 1 less). Otherwise the file has no header (Tasword text, PRINT#, settings, BASIC listings). A program without autostart carries the line `0x8000` and above.

## KDI

| Where used | |
|---|---|
| Computers | ZX Spectrum with Kempston Disk Interface |
| Machines and DOS | Kempston Disk Interface (also Sandy DISCO / FDD), the KDOS system; Watford SP-DOS disks are laid out the same way |
| Source | `disk-kdos.js` of the ZX-M8XXX emulator |

Kempston Disk Interface (KDOS) disks.

**Container**

| Parameter | Value |
|---|---|
| Format | Extended DSK (creators SAMdisk, HxCFloppyEmu), see [DSK](#dsk) |
| Tracks × sides | 80 × 2 |
| Sectors | 10 of 512 bytes, sector numbers R = 0…9 (from zero), C is the track, H is the side |
| Extra tracks | After the 80 tracks there may be extra ones (83 in one sample) |
| Block count | `min(cylinders, 80) × 10` |

**KDI signature**

| Check | Value |
|---|---|
| Track 20 of side 0 | Contains sectors R = 0…9 of 512 bytes |
| Sector 0 of the track | The disk record (conditions below) |

| Disk record (sector 0) | Condition |
|---|---|
| First three bytes | Zeros |
| Block bitmap | Blocks 200–204 are in use, and the byte right after the map (`+0xC4`, "blocks" 800…807) equals `FF` |
| First directory sector (R = 1) | Consists of entries that are: all `A5`, or all zeros, or `00 00` with a type not greater than 3 in byte 2; the first entry is all `A5` or has a type not greater than 3 |

**Blocks**

| Parameter | Value |
|---|---|
| Block size | 1024 bytes, two sectors |
| Numbering | By track side: track `t`, side `s` carry blocks `(2t + s) × 5 … +4`, block `5i + k` is sectors `2k` and `2k + 1` of that side of the track |
| Total | 800 blocks |

**Directory.** Track 20, side 0 (blocks 200…204).

Sector 0 is the disk record:

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 3 | `00 00 00` | |
| +0x03 | 10 | label | |
| +0x0D | 4 | `00 00 00 80` | The value `0x80` at offset `+0x10`, the rest zeros. |
| +0x11 | 10 | zeros | |
| +0x1B | 9 | geometry | `A5 32 50 09 01 00 00 20 03`: 0x50 is the tracks (80), 9 is the last sector. |
| +0x24 | | `A5` | Up to `+0x60`. |
| +0x60 | 100 | block bitmap | Blocks 0…799. Bit 0 of the first byte is block 0; bit 1 means the block is in use. |
| +0xC4 | | `FF` | Up to `+0x100`. |
| +0x100 | 144 | hash table | One byte per directory position: the hash of the name, 0 means the position is free. |

The map matches the file blocks plus the directory blocks (on an SP-DOS disk also blocks 0…9, the system area).

**Name hash** (K-DOS 2.1 ROM, `$14D6`): for each of the 10 name bytes `C = RLCA(byte XOR C)`, starting with `C = 0`; a result of 0 is replaced with 1. For the name `AUTO` it is `93`.

Sectors 1…9 are entries of 32 bytes (16 per sector, 144 in the directory). Formatting fills the directory with byte `A5`; an unused entry is all `A5` (or zeros).

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | `00 00` | |
| +2 | 1 | type | 0 program, 1 numeric array, 2 character array, 3 code. |
| +3 | 10 | name | |
| +13 | 2 | length | |
| +15 | 2 | parameter 1 | Autostart (program) or address (code); for an array, the name byte. |
| +17 | 2 | parameter 2 | Program length without variables. |
| +19 | 3 | zeros | |
| +22 | 1 | blocks | |
| +23 | 2 | first block | |
| +25 | 7 | zeros | |

An entry belongs to the disk if `first + blocks ≤ disk blocks` and `blocks × 1024 ≥ length`. A program without autostart has parameter 1 equal to `0x8000`.

**File.** Consecutive blocks (there is no block list), no header; the data is the first `length` bytes, the rest of the last block is zero. KDOS puts a new file in the first suitable free run of the map. SP-DOS files do not lie in directory order. The file size is at most 64 blocks (65 535 bytes).

**Filler**

| Item | Value |
|---|---|
| Free blocks and the unused directory | Filled with `A5` |
| EDSK track header | Filler byte `E5`, GAP `0x52` (SAMdisk; `0x4E` for HxCFloppyEmu) |

The purpose of the other constant bytes of the disk record and the file entry, and how arrays are stored, are unknown.

## IS-DOS

| Where used | |
|---|---|
| Computers | Spectrum clones with IS-DOS: Pentagon, ATM, Scorpion |
| Machines and DOS | Iskra Soft DOS on the ZX Spectrum and ATM |
| Sources | The xISD plugin for Far (`iSDOS.hpp`); an article in Info Guide #07 |

Iskra Soft DOS (ZX Spectrum and ATM).

**Containers**

| Container | Layout |
|---|---|
| [FDI](#fdi) | 5 sectors of 1024 bytes per track, numbered 1–4 and 9, the boot sector starts with `18 5E` |
| [UDI](#udi) | With the same layout |
| [TD0](#td0) | With the same layout |
| Raw IMG | Blocks one after another (`sv_image.com`, a hard disk partition) |

**Blocks.** The disk is addressed in blocks of 256 bytes.

| Container | Block `c` |
|---|---|
| FDI, UDI, TD0 | Quarter `c mod 4` of sector number `(c mod 20) / 4` of linear track `c / 20` (sectors in order of the R numbers; xISD takes the order from the sector table at `+0x40` of the boot block and handles sectors of 256 and 512 bytes) |
| IMG | Bytes `c × 256 …` |

**Signatures**

| Container | Signature |
|---|---|
| FDI, UDI, TD0 | Boot sector `18 5E` in the first 1024-byte sector of track 0 |
| Raw IMG | Length at least 768 and a multiple of 256; the label `DSK` at offset 10 or 13; the first two bytes `00 00` or `18 5E`; the root directory (the word at `+0x14`) inside the image |

**Boot block (block 0)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | `18 5E` | JR (in a raw image `00 00` is allowed). |
| +2 | 8 or 11 | volume name | 8 characters before the label `DSK` at `+10`, or 11 characters before the label `DSK` at `+13` (since 22.01.1997, zxbyte.org). |
| +10 / +13 | 3 | `DSK` | |
| +0x12 | 2 | blocks on the disk | 0 means the image size. More than the image holds means the image is truncated. |
| +0x14 | 2 | root directory block | 3 or 4. Not 0. |

**Free block map.** Starting from block 1, one bit per block, most significant bit first, 256 bytes = 2048 bits per block; the map takes `⌈disk blocks / 2048⌉` blocks. A set bit means the block is in use.

**Directory.** A directory is a file of 32-byte entries. The first entry is the header of the directory itself (the entry the parent holds, but with the real size). An entry whose first name byte is 0 is free (xISD looks at the attribute bit `0x01` instead). If the size in the header is less than the parent's, the smaller one applies (the directory has shrunk).

**Entry (32 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 8 | name | cp866, padded with spaces. |
| +8 | 3 | extension | cp866. |
| +11 | 1 | attributes | See below. |
| +12 | 2 | load address | For a code file; 0 means data. |
| +14 | 3 | length | 24 bits; for a folder only 16 bits (`+14…+15`). |
| +17 | 2 | first block | For a fragmented file, the extent table block. |
| +19 | 1 | | In xISD, `systemFlag`. |
| +20 | 6 | | In xISD, reserved. |
| +26 | 2 | file checksum | |
| +30 | 2 | creation date | MS-DOS word: `yyyyyyym mmmddddd`, year counted from 1980. |

**Attributes (`+11`)**

| Bit / value | Meaning |
|---|---|
| `0x01` | The entry exists; if clear, the file is deleted. |
| `0x20` | Folder. |
| `0x40` | The file is contiguous from the first block; otherwise there is an extent table. |
| `0xFF` | The system files `device.sys` and `boot.sys`; not deleted and not a folder. |

The blocks of deleted files may be taken by other files.

**Extent table** (one block): a byte with the number of extents (at most 85), then 3 bytes each: the first block (16 bits) and the number of blocks (8 bits). The blocks of the file are the extents one after another, exactly as many as the length needs.

**File checksum.** The sum of all bytes of the file (16 bits, modulo 65 536) plus the value stored in the entry must give 0 (`ch+2.com` in IS-DOS). A value of 0 in the entry means "no checksum".

---

# Microdrive and Sinclair QL

## MDR

| Where used | |
|---|---|
| Computers | ZX Spectrum with Interface 1 |
| Machines and DOS | ZX Interface 1 and ZX Microdrive (ZX Spectrum) |
| Emulators | Fuse, Spectaculator, ZXSpin |

A ZX Microdrive (Interface 1) cartridge as a file in the FUSE, Spectaculator, ZXSpin form. File size: from 10 to 254 whole sectors of 543 bytes, plus optionally one write-protect byte (`n × 543` or `n × 543 + 1`; a last byte ≠ 0 means protection is on).

**Sector (543 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | HDFLAG | Bit 0 is set in a formatted sector. |
| +1 | 1 | HDNUMB | Sector number (after FORMAT it runs from 254 down to 1). |
| +2 | 2 | — | Not used. |
| +4 | 10 | HDNAME | Cartridge name (label). |
| +14 | 1 | HDCHK | Checksum of bytes `+0…+13`. |
| +15 | 1 | RECFLG | Bit 0 clear; bit 1 is the last record of the file (EOF); bit 2 is clear for a PRINT file. |
| +16 | 1 | RECNUM | Record number in the file. |
| +17 | 2 | RECLEN | Data bytes used (up to 512). |
| +19 | 10 | RECNAM | File name. |
| +29 | 1 | DESCHK | Checksum of bytes `+15…+28`. |
| +30 | 512 | data | |
| +542 | 1 | DCHK | Checksum of the 512 data bytes (if RECLEN ≠ 0). |

**Checksum**: the sum of the bytes modulo 255 (like the ROM loop with `ADD A,(HL)` and `ADC A,1`).

**Sector kinds**

| Kind | Signature |
|---|---|
| Gap | HDFLAG bit 0 is clear, or the first 15 bytes are `FF` (not formatted). |
| Damaged | the header or descriptor checksum does not match. |
| Bad | RECFLG bit 1 (EOF) and RECLEN 0: a sector marked bad by FORMAT, or the empty last record that CLOSE writes. |
| Free | bit 1 of RECFLG and bit 1 of the high byte of RECLEN are both clear. |
| Used | all the others; the data is checked against DCHK (RECLEN 0 means no check). |

**File.** A file is records numbered 0…EOF with one RECNAM name. All records except the last hold 512 bytes each. A file saved with `SAVE *` (not PRINT) has a 9-byte header at the start of the first record.

| Offset | Size | Field |
|---|---|---|
| +0 | 1 | type (0 Program, 1 Number array, 2 Character array, 3 Code) |
| +1 | 2 | length |
| +3 | 2 | start |
| +5 | 2 | program length without variables |
| +7 | 2 | autostart line (`0xFFFF` means none) |

Deleting (like ERASE) zeroes RECFLG and RECLEN of all records with that name; the other fields are kept.

**Cartridge after FORMAT**

| Parameter | Value |
|---|---|
| Sectors | 254, numbered 254…1 |
| HDFLAG | 1 in each |
| Cartridge name | Up to 10 characters, spaces |
| Records | All free (RECFLG and RECLEN = 0) |
| Data | Filled with `0xFC` |
| Last byte (protection) | 0 |
| Size | 137 923 bytes |

## QL IMG

| Where used | |
|---|---|
| Computers | Sinclair QL; QPC2 and other QL emulators |
| Machines and DOS | Sinclair QL (QDOS, SMSQ/E), floppy disks |
| Emulators | QPC2, SMSQmulator, uQLx / sQLux, Q-emuLator |
| Extension | `.img` |

Sinclair QL floppy disks in a `.img` file: raw sectors, track 0 side 0, track 0 side 1, track 1 side 0 and so on. Size: 737 280 (80 × 2 × 9 × 512, `QL5A`, DD) or 1 474 560 (80 × 2 × 18 × 512, `QL5B`, HD) bytes.

**Sector 0 (all words are big-endian)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 4 | signature | `QL5A` or `QL5B`. |
| +0x04 | 10 | label | Padded with spaces. |
| +0x0E | 2 | random word | |
| +0x10 | 4 | update counter | |
| +0x14 | 2 | free sectors | (1434 on a new disk) |
| +0x16 | 2 | good sectors | |
| +0x18 | 2 | total sectors | Equals `tracks × sectors per cylinder`. |
| +0x1A | 2 | sectors per track (`spt`) | 1…18. |
| +0x1C | 2 | sectors per cylinder (`spc`) | `2 × spt`. |
| +0x1E | 2 | tracks (cylinders) | `tracks × spc × 512` = file size. |
| +0x20 | 2 | sectors per cluster (`allc`) | 1…64, divides the sector count. |
| +0x22 | 2 | directory end: sector | |
| +0x24 | 2 | directory end: byte | |
| +0x26 | 2 | offset (`soff`) | Sector skew from track to track. |
| +0x28 | `spc` | "logical → physical" table | A byte: bit 7 is the side, the low 7 bits are the sector on the track. |
| +0x3A | | "physical → logical" table | |
| +0x4C | | spare | |
| +0x60 | 3 × clusters | map | See below. |

**Logical sectors.** Logical sector `ls` lies on track `ls / spc`; the byte `table[ls mod spc]` gives the side (bit 7) and the sector, and the sector is shifted by `track × soff` modulo `spt`. Offset in the file: `((track × 2 + side) × spt + sector) × 512`. The table is a permutation, the zero entry equals 0.

**Map.** Three bytes per cluster: 12 bits for the number of the owner file and 12 bits for the block (the cluster number within the file).

| Field | Calculation |
|---|---|
| owner | `(b0 << 4) \| (b1 >> 4)` |
| block | `((b1 & 0x0F) << 8) \| b2` |

| Owner | Meaning |
|---|---|
| `0x000` | Directory. |
| `0xF80` | The map itself. |
| `0xFDx` | Free cluster (x is the low nibble of the erased file). |
| `0xFEF` | Bad. |
| `0xFFF` | Belongs to no one. |

There are no chains: a file is the clusters it owns, by block number. The first `ceil((0x60 + 3 × clusters) / 512)` sectors (rounded up to a cluster) are taken by the map.

**Directory** is file number 0. Entries of 64 bytes, entry `n` is file `n` (entry 0 is the header slot of the directory itself). A file starts with a copy of its entry (64 bytes), then the data follows.

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 4 | length | Including the 64-byte file header. |
| +0x04 | 1 | access | |
| +0x05 | 1 | type | 0 data, 1 executable, 2 relocatable, 255 second-level directory. |
| +0x06 | 4 | data space | For executables. |
| +0x0A | 4 | extra | |
| +0x0E | 2 | name length | At most 36. |
| +0x10 | 36 | name | |
| +0x34 | 4 | update date | In QL seconds (since 1 January 1961). |
| +0x38 | 2 | version | |
| +0x3A | 2 | file number | |
| +0x3C | 4 | backup date | |

An entry with length 0 and name length 0 is free. Subdirectories (type 255) carry the full name: the directory name, `_`, the file name (`dd_file`).

**QL files on the PC**

| Format | Signature |
|---|---|
| Q-emuLator (also QPC2 v5, SMSQmulator) | A 30-byte header (see below), then the data |
| XTcc (the XTC68 compiler, qltools `-x`) | Data, then `XTcc` and the data space (big-endian, 4 bytes); type 1 |
| Otherwise | Data of type 0 |

**Q-emuLator header (30 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 18 | signature | `]!QDOS File Header`. |
| +18 | 1 |  | 0. |
| +19 | 1 | header length | In 16-bit words: 15 → 30 bytes. |
| +20 | 1 | access | Byte `+4` of the QDOS header. |
| +21 | 1 | type | Byte `+5` of the QDOS header. |
| +22 | 4 | data space | Big-endian; bytes `+6…+9` of the QDOS header. |
| +26 | 4 | extra | Bytes `+10…+13` of the QDOS header. |

**Empty DD disk (720 KB)**

| Parameter | Value |
|---|---|
| Free sectors | 1434 of 1440 |
| Sectors per track | 9 |
| Sectors per cylinder | 18 |
| Tracks | 80 |
| Sectors per cluster | 3 |
| Clusters | 480 |
| Offset | 5 |
| "Logical → physical" table | `00 03 06 80 83 86 01 04 07 81 84 87 02 05 08 82 85 88` |
| Reverse table | `00 06 0C 01 07 0D 02 08 0E 03 09 0F 04 0A 10 05 0B 11` |
| Spare | `FF` |
| Map | Cluster 0 is the map (`0xF80`), cluster 1 is the directory, the rest 2…479 are free (`0xFDF`, block `0xFFF`) |
| Directory end (`+0x22`, `+0x24`) | (0, 64): the directory is one header slot |

## MDV

| Where used | |
|---|---|
| Computers | Sinclair QL; QL emulators |
| Machines and DOS | Sinclair QL, Microdrive cartridges |
| Emulators | QLay, MAME, sQLux, Q-emuLator |

A QL Microdrive cartridge in the QLay format (also MAME, sQLux, Q-emuLator). File size is 174 930 bytes (255 records of 686 bytes).

**Record (686 bytes), one per sector**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 10 | sector preamble | Zeros. |
| +10 | 2 | `FF FF` | Without `FF FF` the record is not formatted. |
| +12 | 1 | header flag | `FF`. |
| +13 | 1 | sector number | 0…254; a repeat is an error. |
| +14 | 10 | cartridge name | Padded with spaces. |
| +24 | 2 | random word | |
| +26 | 2 | header checksum | `0x0F0F` plus the sum of bytes `+12…+25`, little-endian. |
| +28 | 10 | block preamble | Zeros. |
| +38 | 2 | `FF FF` | |
| +40 | 1 | file number | |
| +41 | 1 | block number | |
| +42 | 2 | block header checksum | Over bytes `+40…+41`. |
| +44 | 6 | data preamble | Zeros. |
| +50 | 2 | `FF FF` | |
| +52 | 512 | data | |
| +564 | 2 | data checksum | Over the 512 data bytes. |
| +566 | 120 | fill | `0x5A`. |

**Checksum**: `0x0F0F` plus the sum of the bytes modulo 65 536, little-endian. In some samples the header checksum is computed for a different sector number.

**Sector 0 is the map** (in the block header the file number is `0x80`, block 0, in the map itself `0xF8`): two bytes per sector, the file and the block.

| Value | Meaning |
|---|---|
| `0xF8` | The map itself |
| `0xFD` | Free sector |
| `0xFE` / `0xFF` | Bad or missing |

The last pair (255) holds in its low byte the last allocated sector. For sector 0 the map holds `(0xF8, 0)`. A free block: `FD 00`, data zeros.

**Directory** is file 0 (blocks in order): a 64-byte header, the first long word is the directory length; then 64-byte entries, as on a QL floppy (see [QL IMG](#ql-img)). The length is a multiple of 64 and fits in the blocks, at most `0xF80` entries. A file is its blocks in block-number order; its first 64 bytes are the header. Sector 1 of an empty cartridge is a directory of one header (length 64).

QDOS deletes a file by zeroing the length and the name length in the entry and freeing the map; the block headers of freed sectors keep the old file numbers, so the map decides which file a block belongs to.

## QXL.WIN

| Where used | |
|---|---|
| Computers | Sinclair QL; the QXL card for the PC, QPC2 |
| Machines and DOS | Sinclair QL: the `QXL.WIN` file with the QLWA ("QL WinAccess") file system |
| Programs | The QXL card, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx |
| Sources | qxltool (`qxltool.h`), sQLux (`QDisk.c`) |

A QL hard disk with the QLWA ("QL WinAccess") file system: the `QXL.WIN` file of the programs QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux / uQLx. The file starts with `QLWA`, at least 64 bytes.

**Layout**

| Parameter | Value |
|---|---|
| Groups | Of `spg` sectors of 512 bytes; group `g` lies at offset `g × spg × 512` |

**Header (sector 0, big-endian)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 4 | signature | `QLWA`. |
| +0x04 | 2 | name length | |
| +0x06 | 20 | volume name | Padded with spaces. |
| +0x1A | 2 | spare | |
| +0x1C | 2 | random format word | |
| +0x1E | 2 | update counter | |
| +0x20 | 2 | interleave | |
| +0x22 | 2 | sectors per group (`spg`) | Not 0. |
| +0x24 | 2 | sectors per track | |
| +0x26 | 2 | tracks per cylinder | |
| +0x28 | 2 | cylinders | |
| +0x2A | 2 | groups | At least 2; `0x40 + 2 × groups` fits in the file. |
| +0x2C | 2 | free groups | |
| +0x2E | 2 | sectors per map | 0 means not given; otherwise `0x40 + 2 × groups ≤ sectors × 512`. |
| +0x30 | 2 | map count | |
| +0x32 | 2 | first free group | |
| +0x34 | 2 | root directory (group) | Not 0 and less than the group count. |
| +0x36 | 4 | root directory length | With the 64-byte header slot; from 64 to 16 MiB. |
| +0x3A | 4 | first sector of the partition | |
| +0x3E | 2 | parking cylinder | |
| +0x40 | 2 × groups | map | One word per group: the next group in the chain; 0 is the end. |

Group 0 is the header and the map (a chain of as many groups as the map needs). The free groups are linked in a chain, the start is at `+0x32`. A file (and a directory) is a chain of groups starting with the first one, which is written in the "file number" word (`+0x3A`) of the directory entry. The first 64 bytes of a file are the header slot, then the data.

**Directory.** 64-byte QDOS entries as on a floppy (length with the header, access, type, data space, extra, name 2 + 36, dates, version, first group); length 0 is a deleted entry. An entry of type 255 is a subdirectory. Subdirectory entries carry the full name (the directory name and `_` in front, `dd_file`).

**Empty disk**

| Parameter | Value |
|---|---|
| Sectors per group | 4 |
| Groups | `sectors / 4` |
| Map | Takes `⌈(0x40 + 2 × groups) / 512⌉` sectors |
| Root | The group after the map |
| Free groups | A chain after the root |
| Interleave, geometry, parking cylinder | 0 |
| Map count | 1 |
| Root directory | Just 64 bytes |

---

# Programs

## NEX

| Where used | |
|---|---|
| Computers | ZX Spectrum Next |
| Machines and DOS | ZX Spectrum Next (NextZXOS) |
| Utilities | sjasmplus (`SAVENEX`), NEX loaders |
| Sources | wiki.specnext.dev "NEX file format" (V1.2, header described up to `+140`) and "Alternative NEX file formats" (V1.3, Ped's extension, fields from `+142`); `sjasm/io_nex.cpp` from sjasmplus (writes V1.3 with `SAVENEX CFG3`) |

A ZX Spectrum Next program, versions V1.0–V1.3. The file starts with `Next`, then the version `V1.x`; the header takes 512 bytes.

**Header (512 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 4 | `Next` | |
| +4 | 4 | version | `V1.0`…`V1.3`. |
| +8 | 1 | RAM required | 0 is 768 KB, 1 is 1792 KB. |
| +9 | 1 | bank count | Equals the number of non-zero bytes of the bank table. |
| +10 | 1 | screens | Flags of the loading screens (below). |
| +11 | 1 | border colour | |
| +12 | 2 | SP | |
| +14 | 2 | PC | 0 means load only. |
| +16 | 2 | — | |
| +18 | 112 | bank table | A byte per bank 0–111: non-zero means the bank is in the file. |
| +130 | 1 | loading bar | |
| +131 | 1 | bar colour | |
| +132 | 1 | delay after a bank | |
| +133 | 1 | delay before start | |
| +134 | 1 | preserve registers | |
| +135 | 3 | core version | Any core if 0.0.0. |
| +138 | 1 | HiRes colour (port 255); Layer 2 palette offset for 320/640 | |
| +139 | 1 | entry bank | The page at `#C000`. |
| +140 | 2 | file handle | |
| +142 | 1 | V1.3: expansion bus disable | |
| +143 | 1 | V1.3: has CRC | |
| +144 | 4 | V1.3: bank offset | |
| +148 | 2 | V1.3: command line buffer address | |
| +150 | 2 | V1.3: buffer size | |
| +152 | 1 | V1.3: second screen type | With flag `0x40`: 1 is Layer 2 320×256, 2 is 640×256, 3 is the tile map (in bank 5, no separate block). |
| +153 | 1 | V1.3: has Copper | |
| +154 | 4 | V1.3: tile registers | |
| +158 | 1 | V1.3: loading bar Y | |
| +159 | 349 | — | Not used (`+159…+507`). |
| +508 | 4 | V1.3: CRC-32C | |

**Screen flags (`+10`)**

| Bit | Screen |
|---|---|
| `0x01` | Layer 2 256×192 (49 152 bytes) |
| `0x02` | ULA (6912) |
| `0x04` | LoRes 128×96 (12 288) |
| `0x08` | Timex HiRes 512×192 (12 288) |
| `0x10` | Timex HiColour (12 288) |
| `0x40` | V1.3: the second screen type is in `+152` |
| `0x80` | no palette |

**Order of blocks after the header**

| No. | Block | Size and condition |
|---|---|---|
| 1 | Palette | 512 bytes, if flag `0x80` is absent and the screen is Layer 2, LoRes, or a V1.3 second screen 1–3 |
| 2 | Loading screens | In the order: Layer 2, ULA, LoRes, HiRes, HiCol, then the V1.3 Layer 2 320×256 or 640×256 (81 920 bytes each) |
| 3 | Copper code | 2048 bytes (V1.3, byte `+153` is not 0) |
| 4 | Banks | 16 384 bytes each, in the order `5, 2, 0, 1, 3, 4, 6, 7, 8, 9 … 111`, only those marked in the table. In V1.3 the field `bank offset` points to the start of the first bank |
| 5 | Remainder | Everything after the last bank |

**CRC (V1.3)**

| Parameter | Value |
|---|---|
| Condition | Version V1.3 and byte `+143` is not 0 |
| Algorithm | CRC-32C (Castagnoli polynomial `0x82F63B78`, reflected, initial and final XOR `0xFFFFFFFF`) |
| Data | All bytes after the header, then the first 508 bytes of the header |
| Compared with | The field `+508` |

## SPG

| Where used | |
|---|---|
| Computers | TS-Config (ZX-Evolution) |
| Machines and DOS | TS-Config (TS-Labs): the `SpectrumProg` program |
| Loaders | Unreal Speccy, ZEsarUX, Xpeccy; SPG Builder |
| Sources | TS-Labs `SPGv1_0.txt`, `SPGv1_1.txt` |

A TS-Config program (`SpectrumProg`). The signature is the string `SpectrumProg` (12 bytes) at offset `+0x20`. The version is at `+0x2C`: `0x10`, `0x11` mean 1.x; 0, 1, 2 mean 0.x (Wild Commander plugins).

### Version 1.x (1024-byte header)

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 32 | name | Text up to a zero. |
| +0x20 | 12 | `SpectrumProg` | |
| +0x2C | 1 | version | The high nibble is major, the low nibble is minor. |
| +0x2D | 1 | day | |
| +0x2E | 1 | month | |
| +0x2F | 1 | year − 2000 | |
| +0x30 | 2 | PC | |
| +0x32 | 2 | SP | |
| +0x34 | 1 | page at `#C000` | |
| +0x35 | 1 | flags | Bits 0–1 are the clock rate: 0 is 3.5 MHz, 1 is 7, 2 is 14, 3 is "14+"; bit 2 means interrupts are enabled. |
| +0x36 | 2 | page manager address | 0 means none (32 bytes at this address). |
| +0x38 | 2 | resident address | 16 bytes. |
| +0x3A | 2 | block count | At most 256. |
| +0x3C | 1 | seconds | |
| +0x3D | 1 | minutes | |
| +0x3E | 1 | hours | |
| +0x3F | 9 | V1.1: picture fields | Byte 0: bit 0 means a picture is present; bits 1–2 are packing; bit 3 waits for a key; bits 4–5 are the graphics mode. Byte 1 is the video page, byte 2 is the size `(value + 1) × 512`. |
| +0x50 | 32 | creator | Text. |
| +0x100 | 3 × 256 | block descriptors | See below. |

**Block descriptor (3 bytes)**

| Byte | Bits | Meaning |
|---|---|---|
| 0 | 0–4 | Address within the page, divided by 512. |
| 0 | 7 | Last block. |
| 1 | 0–4 | Size minus 1, divided by 512 (size = `(value + 1) × 512`). |
| 1 | 6–7 | Packing: 0 is none, 1 is MegaLZ, 2 is Hrust 1, 3 is unknown. |
| 2 | | RAM page. |

The blocks follow the header immediately, each taking in the file as much as its descriptor says (a packed one is padded). A block is loaded into a page; the memory address: page 5 is `#4000 + offset`, 2 is `#8000 + …`, the others are `#C000 + …`. Unpacking is limited by the rest of the page.

### Version 0.x (512-byte header)

| Offset | Size | Field |
|---|---|---|
| +0x00 | 32 | name |
| +0x2C | 1 | version (0, 1, 2) |
| +0x2D | 2 | CRC |
| +0x2F | 2 | inverted CRC |
| +0x31 | 2 | XI port address |
| +0x33 | 1 | port value |
| +0x40 | 2 | PC |
| +0x42 | 1 | page at `#C000` (masked with 7, with 15 for 0.2) |
| +0x43 | 1 | flag |
| +0x44 | 2 | page manager address |
| +0x46 | 1 | day |
| +0x47 | 1 | month |
| +0x48 | 1 | year − 2000 |
| +0x49 | 1 | build number |
| +0x4A | 2 | SP |
| +0x4C | 2 | variables address |
| +0x4E | 2 | variables length (at most 320) |
| +0x80 | 4 × up to 15 | block descriptors (see below) |
| +0xC0 | up to 320 | variables: loaded into page 5 at address `+0x4C` (0 means `#5B00`) |
| +0x200 | | blocks one after another |

**Block descriptor (4 bytes)**

| Offset | Size | Field |
|---|---|---|
| +0 | 2 | address |
| +2 | 1 | size in 2 KB units |
| +3 | 1 | page |

The descriptors are taken in pairs with a stride: in 0.0 and 0.1 every second one (8 bytes apart), in 0.2 every one (4 bytes apart); the list ends with an address below `#9A00`. The block size is `size × 2048`, plus 1536 for the first block. 0.x blocks are not packed. The page is `byte & mask`.

### MegaLZ and Hrust unpackers

Sources: Unreal Speccy `depack.cpp` (`demlz`, `dehrust`), the `mhmt` unpackers for Z80.

**MegaLZ** (`mhmt -mlz`). The first byte is a literal. Then a bit stream (a byte is read when its bits are needed; most significant bit first), interleaved with bytes:

| Code | Action |
|---|---|
| `1` + byte | literal |
| `0 00` + 3 bits abc | 1 byte from distance `8 − abc` |
| `0 01` + byte b | 2 bytes from distance `256 − b` |
| `0 10` + `<disp>` | 3 bytes |
| `0 11` + unary count | the count `n` starts at 1 and grows by one for every zero bit up to the first one; `n = 9` is the end, `n = 8` is an error; length = `2 + 2^n + n bits`; then `<disp>` |

`<disp>`: bit 0 and byte b give distance `256 − b`; bit 1, four bits abcd and byte b give distance `0x1100 − abcd × 256 − b`.

**Hrust 1 without the `HR` header** (`mhmt -hst`). A stream of 16-bit little-endian words, bits from the most significant; the next word is read as soon as the last bit of the previous one is used. First a word of bits, then a literal byte, then codes up to the end mark (`011 00 00 0001111`). Before every code except a literal comes a 0 bit; it is omitted in the table, and in the end mark it is the first.

| Code | Action |
|---|---|
| `1` + byte | literal (in a row while 1 is read) |
| `00` + 3 bits abc | 1 byte from distance `8 − abc` |
| `01 00` + byte b | 2 bytes, distance `768 − b` |
| `01 01` + byte b | 2 bytes, distance `512 − b` |
| `01 10` + byte b | `b < 0xE0`: 2 bytes, distance `256 − b`; `b = 0xFE`: widen the window of long offsets (count 2…8, then 1); otherwise an "insert": a byte from distance `256 − ((rol(b) xor 2) − 15)`, then a literal, then a byte from the same distance |
| `01 11` + 5 bits | 2 bytes, distance `32 − value` |
| `10` | length 3 |
| `11 00 1` + 4 bits | an "insert" from distance `16 − value` |
| `11 00 01` + 4 bits | `(value + 6) × 2` literal bytes |
| `11 00 00` + 7 bits | value 15 is the end; below 15 the length is `(value << 8) \| byte`; above, the length is the value |
| `11 01` | length 4 |
| `11 10` | length 5 |
| `11 11` | length 6 plus groups of 2 bits while the group equals 3 and the sum is below 15 |

After the length (except inserts and the end mark) comes the distance: `00` + byte b gives `512 − b`; `01` + byte b gives distance `256 − b` if `b < 0xE0`, otherwise an insert (allowed only with length 3); `10` + 5 bits gives `32 − value`; `11` is the "wide window": `hi = 2^wide − bits(wide)`, distance `(hi << 8) − byte`.

## ZX81 .p/.z81

| Where used | |
|---|---|
| Computers | Sinclair ZX81, Timex Sinclair 1000 |
| Emulators | EightyOne (`.z81` is an EightyOne snapshot) and other ZX81 emulators |

ZX81 programs (`.p`, `.81`, `.z81`). There are no checksums.

**The `.p` format.** The file is ZX81 memory from VERSN (`#4009`) to E_LINE − 1: the system variables (116 bytes, up to `#407D`), the program from `#407D` to D_FILE, the screen (display file) from D_FILE to VARS, and the variables from VARS to E_LINE (ending with `0x80`).

ZX81 system variables (address = `#4009 + offset`):

| Offset | Size | Name | Purpose |
|---|---|---|---|
| +0 | 1 | VERSN | Games change it |
| +1 | 2 | E_PPC | |
| +3 | 2 | D_FILE | End of the program, start of the screen |
| +5 | 2 | DF_CC | |
| +7 | 2 | VARS | Start of the variables |
| +9 | 2 | DEST | |
| +11 | 2 | E_LINE | End of the saved part |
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
| +32 | 2 | NXTLIN | The next line after LOAD (autostart) |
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

Conditions for a valid `.p`:

| Condition | Value |
|---|---|
| File length | Longer than 116 bytes (`#407D − #4009`) |
| Bounds | `#407D ≤ D_FILE < VARS < E_LINE` |
| E_LINE | `E_LINE − #4009 ≤ file length` (the file may hold extra data after E_LINE) |
| VERSN and the byte at D_FILE | Games change them, the values are not fixed |

**Autostart.** NXTLIN points to the start of a program line; the program starts at this line on loading.

**Non-standard `.p`.** 1 KB games keep code in the variables, and the system variables are unusual. Signs of such a file:

| Condition | Value |
|---|---|
| E_LINE (offset 11) | Points exactly at the end of the file (`length = E_LINE − #4009`) |
| Length | More than 116 |
| E_LINE | Not less than `#407D` |

**The `.z81` snapshot (EightyOne).** A text file starting with `[`.

| Element | Value |
|---|---|
| Section | `[MEMORY]` |
| Line `MEMRANGE start end` | Hex; followed by bytes in hex separated by spaces |
| `*NNNN VV` | NNNN (hex) copies of byte VV |
| Contents | The memory covers `#4009` up to E_LINE; the `.p` image is extracted from it |

## ZX80 .o

| Where used | |
|---|---|
| Computers | Sinclair ZX80 |
| Emulators | EightyOne and other ZX80 emulators |

ZX80 programs (`.o`, `.80`). There are no checksums.

The file is ZX80 memory from `#4000` (ERR_NR) to E_LINE − 1: 40 bytes of system variables, the program from `#4028` to VARS, the variables (ending with `0x80`) from VARS to E_LINE. The screen after E_LINE is not saved.

| Condition | Value |
|---|---|
| Length | Not less than 40 |
| Bounds | `#4028 ≤ VARS < E_LINE` |
| E_LINE | `E_LINE − #4000 ≤ file length` |
| VARS | The word at offset 8 |
| E_LINE | The word at offset 10 |

ZX80 system variables (address = `#4000 + offset`):

| Offset | Size | Name |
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

# Cartridges

## IF2 ROM

| Where used | |
|---|---|
| Computers | ZX Spectrum with Interface 2 |
| Emulators | ZX Spectrum emulators with Interface 2 support |

A cartridge ROM image: extension `rom`, size exactly 16 384 bytes. The cartridge is connected in place of the ROM at address 0.

## Timex DCK

| Where used | |
|---|---|
| Computers | Timex TC2068 / TS2068 |
| Sources | Warajevo; libspectrum `dck.c` |

Extension `dck`. The whole file is whole blocks, at least one; the last block ends at the last byte of the file.

**Block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | bank | 0 is DOCK, 254 is EXROM, 255 is HOME. |
| +1 | 8 | types of the 8 KB chunks | One per chunk at `#0000`, `#2000`, … `#E000`: 0 is none; 1 is RAM without data; 2 is ROM with data; 3 is RAM with data. |
| +9 | 8192 × number of chunks of type 2 and 3 | data | In chunk order. |

---

# Memory snapshots

Snapshots of memory and registers. SNA, Z80, SLT and SP have no signature, the format is determined by the extension (`sna`, `snx`, `z80`, `slt`, `sp`); SZX starts with `ZXST`. None of the formats has checksums, except Adler-32 in the zlib pages of the SZX format.

## SNA, SNX

| Where used | |
|---|---|
| Computers | ZX Spectrum 48K and 128K |
| Emulators | Many ZX Spectrum emulators |
| Extensions | `.sna`, `.snx` (SNX is the same format) |

**Header (27 bytes)**

| Offset | Size | Field |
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
| +19 | 1 | interrupts: bit 2 (IFF1 and IFF2) |
| +20 | 1 | R |
| +21 | 2 | AF |
| +23 | 2 | SP |
| +25 | 1 | IM (bits 0–1) |
| +26 | 1 | border (bits 0–2) |

**Sizes and layout**

| File size | Contents |
|---|---|
| 49 179 | 48K: the header and 49 152 bytes of RAM from `#4000`. PC lies on the stack at address `SP`. |
| 131 103 | 128K: layout below, five remaining pages. |
| 147 487 | 128K, when page 5 or 2 is at `#C000`: after it come all six remaining pages. |

**128K layout**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x0000 | 27 | header | As for 48K. |
| +0x001B | 49 152 | RAM | Pages 5, 2 and the page at `#C000`. |
| +0xC01B | 2 | PC |  |
| +0xC01D | 1 | port `7FFD` |  |
| +0xC01E | 1 | TR-DOS flag | Non-zero means the TR-DOS ROM is paged in. |
| +0xC01F | 5 × 16 384 or 6 × 16 384 | remaining pages | Six when page 5 or 2 is at `#C000`. |

The remaining pages go in the order 0, 1, 3, 4, 6, 7 (without the one at `#C000`; pages 5 and 2 are not repeated in the list).

The screen is 6912 bytes of bank 5, or of bank 7 if port `7FFD` shows the shadow screen (bit 3) in 128K.

## Z80

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K–128K, +2, +2A, +3, Pentagon, Scorpion, Timex and others (per the hardware mode table) |
| Emulators | Almost all ZX Spectrum emulators |
| Versions | 1, 2, 3 (World of Spectrum) |

The version is determined from the header contents: PC ≠ 0 means version 1; otherwise by the length of the additional header (23 is version 2; 54 or 55 is version 3).

**Header (30 bytes)**

| Offset | Size | Field |
|---|---|---|
| +0 | 1 | A |
| +1 | 1 | F |
| +2 | 2 | BC |
| +4 | 2 | HL |
| +6 | 2 | PC (0 means version 2 or 3) |
| +8 | 2 | SP |
| +10 | 1 | I |
| +11 | 1 | R (low 7 bits) |
| +12 | 1 | flags: bit 0 is the high bit of R; bits 1–3 are the border; bit 5 means memory is compressed (v1 only). The value 255 is read as 1. |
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
| +29 | 1 | IM (bits 0–1); the other bits are joystick and so on |

**Version 1**

| Parameter | Value |
|---|---|
| Condition | PC ≠ 0 |
| Machine | 48K: 49 152 bytes right after the header |
| Compression | Bit 5 of `+12`; the stream ends with the marker `00 ED ED 00` |
| Pages | 5, 2, 0 |

**RLE compression**

| Sequence | Meaning |
|---|---|
| `ED ED n b` | `n` copies of byte `b` |
| Anything else | Bytes as is |

**Versions 2 and 3**

| Offset | Size | Field |
|---|---|---|
| +30 | 2 | additional header length: 23 is version 2; 54 or 55 is version 3 |
| +32 | 2 | PC |
| +34 | 1 | hardware mode (table below) |
| +35 | 1 | port `7FFD` |
| +36 | 1 | `0xFF` means the Interface 1 ROM is enabled |
| +37 | 1 | bit 7 means the hardware is "modified" (48K → 16K, 128K → +2, +3 → +2A) |
| +38… | | AY, T-states and so on |
| +86 | 1 | port `1FFD` (at length 55, for +3 and +2A) |

The pages start after the header (`32 + length`).

| Page field | Size | Description |
|---|---|---|
| data length | 2 | `0xFFFF` means an uncompressed page, 16 384 bytes |
| page number | 1 | |
| data | | RLE without an end marker |

After unpacking a page takes 16 384 bytes.

| Machine | Page to bank mapping |
|---|---|
| 48K | `8 → 5`, `4 → 2`, `5 → 0` |
| 128K and up | `3…10 → 0…7` |
| Other pages (ROM) | Not RAM |

**Hardware modes**

| Code | Version 2 | Version 3 |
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

128K and higher machines use pages 0–7.

## SLT

| Where used | |
|---|---|
| Computers | ZX Spectrum 48K and 128K |
| Machines and programs | Super Level Loader (multi-level games); x128 / Z80 (Lunter) |
| Basis | Z80 version 2 or 3 with an added level table |

Extension `slt`. This is a Z80 version 2 or 3 in which the mark `00 00 00 53 4C 54` (`\0\0\0SLT`) follows the last page. For the Z80 structure and RLE see [Z80](#z80).

**Entry table (8 bytes each)**

| Element | Size | Description |
|---|---|---|
| type | 2 | The end of the table is an entry with type 0 |
| level | 2 | |
| length | 4 | |

At most 1024 entries. Then the entry data one after another.

| Type | Name | Data |
|---|---|---|
| 1 | level | the level, compressed with Z80 RLE |
| 2 | slt instructions | uncompressed |
| 3 | slt screen | 6912 bytes uncompressed or RLE; 6912 after unpacking |
| 4 | slt picture | uncompressed |
| 5 | slt pokes | uncompressed |

## SP

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K and 48K |
| Emulators | VGASpec (a Spanish emulator) |
| Source | libspectrum `sp.c` |

Extension `sp`; the file starts with `SP`.

| Offset | Size | Field |
|---|---|---|
| +0 | 2 | `SP` |
| +2 | 2 | dump length |
| +4 | 2 | dump start address |
| +6 | 2 | BC |
| +8 | 2 | DE |
| +10 | 2 | HL |
| +12 | 2 | AF (F, then A) |
| +14 | 2 | IX |
| +16 | 2 | IY |
| +18 | 2 | BC' |
| +20 | 2 | DE' |
| +22 | 2 | HL' |
| +24 | 2 | AF' (F, then A) |
| +26 | 1 | R |
| +27 | 1 | I |
| +28 | 2 | SP |
| +30 | 2 | PC |
| +32 | 2 | not used |
| +34 | 1 | border (bits 0–2) |
| +35 | 1 | not used |
| +36 | 2 | flags: bit 0 is IFF1, bit 2 is IFF2, interrupt mode: bit 3 gives IM 0, otherwise bit 1 gives IM 2, otherwise IM 1 |
| +38 | length | RAM from the start address |

| Condition | Value |
|---|---|
| Bounds | `start + length ≤ #10000` |
| Bytes below `#4000` | Belong to the ROM |
| The dump ends at `#8000` or earlier | 16K machine |
| Otherwise | 48K |

## SZX

| Where used | |
|---|---|
| Computers | ZX Spectrum 16K–+3e, Timex TC2048/TC2068/TS2068, Pentagon, Scorpion, SE and others (per the machine codes) |
| Emulators | Spectaculator (ZX-State), Fuse |
| Sources | The spectaculator.com specification "ZX-State", libspectrum `szx.c` (Fuse), Xpeccy+ `filetypes/szx.c` |

SZX (ZX-State, Spectaculator). The file starts with `ZXST`.

| Offset | Size | Field |
|---|---|---|
| +0 | 4 | `ZXST` |
| +4 | 1 | major |
| +5 | 1 | minor |
| +6 | 1 | machine code |
| +7 | 1 | flags |
| +8 | | blocks: identifier (4), size (4), data |

Main blocks:

| Block | Minimum | Contents |
|---|---|---|
| `Z80R` | 29 | Z80 registers, see below. The full block is 37 bytes; Fuse does not accept any other length. |
| `SPCR` | 3 | Spectrum ports, see below. The full block is 8 bytes. |
| `RAMP` | 3 | Memory page, see below. |
| `CRTR` | — | Creator, see below. |

**`Z80R` block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | AF | In AF the low byte is F. |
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
| +29 | 4 | T-states | Since the start of the frame. |
| +33 | 1 | `chHoldIntReqCycles` |  |
| +34 | 1 | flags |  |
| +35 | 2 | MEMPTR |  |

**`SPCR` block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | border | Bits 0–2. |
| +1 | 1 | `7FFD` |  |
| +2 | 1 | `1FFD` / `EFF7` | `1FFD` for +2A, +3, +3e and Scorpion, `EFF7` for Pentagon 1024 (this is how Fuse and Xpeccy+ read it). |
| +3 | 1 | `FE` | Last output to port `FE` (since version 1.1). |
| +4 | 4 | reserved |  |

**`RAMP` block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | flags | Bit 0 means zlib-compressed. |
| +2 | 1 | page number | Fuse accepts up to 63. |
| +3 | … | data | 16 384 bytes or a zlib stream. |

**`CRTR` block**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 32 | name |  |
| +32 | 2 | version major |  |
| +34 | 2 | version minor |  |
| +36 | … | data | Creator's own data. |

**Old libspectrum files.** libspectrum up to and including 0.5.0 wrote A before F in `Z80R` (in AF and AF'). Such files are recognized by the signature `libspectrum: x.y.z` in the `CRTR` data (version `0.y.z` with `y < 5` or `0.5.0`; the fourth number, as in Fuse, is ignored); A and F in them are swapped.

A zlib page: a header (method 8, the header checksum is divisible by 31), deflate, an Adler-32 checksum.

**Machine codes**

| Code | Machine | Code | Machine |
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

All machines except 0, 1, 8, 9, 12, 15 have the 128K layout (pages 0–7). Byte 2 of the `SPCR` block is `1FFD` for codes 4, 5, 6 and 10 (Scorpion) and `EFF7` for code 14 (Pentagon 1024). The machine codes match libspectrum.

---

# Media

## SD image

| Where used | |
|---|---|
| Computers | ZX Spectrum Next, ZX Spectrum with divMMC, ZX-Uno |
| Machines and DOS | DivMMC (esxDOS), ZX Spectrum Next (`tbblue-sd.img`), ZX-Uno |
| Emulators | Emulators with DivMMC and Next support |

A sector-by-sector dump of a card (`.img`, `.mmc`, `.sd`; also `.hdf` with a FAT volume) with a FAT12, FAT16 or FAT32 partition. Sectors are 512 bytes.

**Where the volume lies**

| Case | Rule |
|---|---|
| The file is [HDF](#hdf) (`RS-IDE`) | The offset base is the "data offset" of the header. An HDF with the "half sectors" flag (8-bit) has no FAT volume |
| Sector 0 (from the base), `+0x1FE…+0x1FF` = `55 AA` | An MBR partition table: 4 entries of 16 bytes starting at `+0x1BE`. The first partition is used whose type is one of `01, 04, 06, 0B, 0C, 0E` (FAT12, FAT16, FAT32, LBA variants), with `LBA ≠ 0`, a sector count ≠ 0, a start inside the file and a valid FAT boot sector |
| Otherwise | The volume starts at sector 0 ("superfloppy") |

**MBR partition entry (16 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 1 | boot flag | |
| +1 | 3 | start CHS | Typically `01 01 00`. |
| +4 | 1 | type | See above. |
| +5 | 3 | end CHS | Typically `FE FF FF`. |
| +8 | 4 | start LBA | In sectors of 512 bytes. |
| +12 | 4 | sector count | |

**FAT boot sector**

| Offset | Size | Field | Allowed values |
|---|---|---|---|
| +0x0B | 2 | bytes per sector | a power of two, 512…4096 |
| +0x0D | 1 | sectors per cluster | a power of two, 1…128 |
| +0x0E | 2 | reserved sectors | not 0 |
| +0x10 | 1 | FAT count | 1…4 |
| +0x11 | 2 | root entries | FAT12/16: not 0; FAT32: 0 |
| +0x13 | 2 | total sectors (16-bit) | exactly one of the two fields (16-bit or 32-bit) is not 0 |
| +0x16 | 2 | sectors per FAT (FAT12/16) | 0 means this is FAT32 |
| +0x20 | 4 | total sectors (32-bit) | |
| +0x24 | 4 | sectors per FAT (FAT32) | not 0; `sectors × bytes × 8` not more than `2^32` |
| +0x2A | 2 | version (FAT32) | 0 |
| +0x30, +0x32 | 2, 2 | FSInfo, backup boot sector (FAT32) | less than the reserved count |
| +0x1FE | 2 | `55 AA` | required |

Start of data: `reserved + FATs × sectors per FAT + root (32 × entries / bytes per sector)`. The FAT type is determined by the cluster count. Short 8.3 names are stored in CP866 (see [TRD](#names-and-the-cp866-encoding)).

**Typical card layout for the Next**

| Item | Value |
|---|---|
| MBR | One partition entry: start LBA 63, to the end of the card. Type `0x0C` (FAT32 LBA) from 512 MB, `0x0E` (FAT16 LBA) below. Start CHS `01 01 00`, end `FE FF FF`. Signature `55 AA`. |
| Partition | FAT32 from 512 MB, otherwise FAT16, label `ZXNEXT`. |
| "Geometry" fields of the boot sector | `+0x18` = 63 sectors per track, `+0x1A` = 255 heads, `+0x1C` (4 bytes) = 63 hidden sectors (the partition offset); on FAT32 the same in the backup boot sector (sector 6 of the partition). |

## HDF

| Where used | |
|---|---|
| Computers | ZX Spectrum with divIDE, ZXATASP; +3e with IDE |
| Machines and DOS | IDE disks: divIDE, ZXATASP, +3e (IDEDOS); a FAT volume (esxDOS, DivIDE, DivMMC) |
| Emulators and utilities | RAMsoft HDF for IDE in emulators (Fuse, ZEsarUX, EightyOne), hdfmonkey |

An IDE hard disk image of the RS-IDE family (Ramsoft RealSpectrum; written by Fuse, ZEsarUX, EightyOne, hdfmonkey): a header and the sectors of an IDE disk one after another.

**Header (`0x80` bytes; numbers are little-endian)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 7 | signature | `RS-IDE` and `0x1A`. |
| +0x07 | 1 | revision | BCD: `0x10` (1.0) or `0x11` (1.1). |
| +0x08 | 1 | flags | Bit 0: only the low byte of each 16-bit word is saved ("half" sectors, 8-bit interfaces). |
| +0x09 | 2 | data offset | Usually `0x80`; from `0x80` to the file size. |
| +0x0B | 11 | reserved | |
| +0x16 | 106 (`0x6A`) | start of the ATA `IDENTIFY DEVICE` reply | Words 0…52. |

**IDENTIFY words**

| Words | What |
|---|---|
| 1 | Cylinders |
| 3 | Heads |
| 6 | Sectors per track |
| 10–19 | Serial number |
| 27–46 | Model (ATA strings: the characters in a word are swapped, padded with spaces) |

**Contents.** The disk data from the `data offset`: a FAT volume (esxDOS, DivIDE, DivMMC; an MBR with a FAT partition or FAT without an MBR, see [SD image](#sd-image)) or a +3e IDEDOS disk.

**Typical header of a new image**

| Field | Value |
|---|---|
| revision | `0x11` |
| flags | 0 |
| data offset | `0x80` |
| IDENTIFY word 0 | `0x0040` |
| word 1 (cylinders) | `sectors / (16 × 63)`, from 1 to 16 383 |
| word 3 (heads) | 16 |
| word 6 (sectors per track) | 63 |
| word 47 | 1 |
| word 49 | `0x0200` |

### +3e IDEDOS

The +3e partition table (ResiDOS, `idedos.h`, idedosfs).

**Where the table is**

| Parameter | Value |
|---|---|
| Search | Among the first 64 sectors of the disk, an entry whose name is `PLUSIDEDOS` (16 characters, padded with spaces) and whose type is 1 |
| Start of the system | Cylinder 0, head 0, sector 1 or head 1 (in sector 0 of the MBR, "extended IDEDOS") |
| Sector size | 512 bytes |
| Sector size 256 | On "half" disks (the header flag) and on disks where a zero byte follows each byte ("interleaved", an 8-bit interface without the flag) |

**Table entry (64 bytes)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x00 | 16 | name | |
| +0x10 | 1 | type | 0 means a free entry. |
| +0x11 | 2 | start cylinder | |
| +0x13 | 1 | start head | |
| +0x14 | 2 | end cylinder | |
| +0x16 | 1 | end head | |
| +0x17 | 4 | highest logical sector | For the system partition, the table size in sectors minus 1. |
| +0x20 | 32 | type-specific data | See below. |

**System partition data (from `+0x20` of the entry)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0x20 | 2 | cylinders | |
| +0x22 | 1 | heads | Not 0 |
| +0x23 | 1 | sectors per track | Not 0 |
| +0x24 | 2 | sectors per cylinder | |
| +0x26 | 2 | highest partition number | |

Number of entries: `min(highest number + 1, table size / 64, 4096)`. A partition starts at sector `(cylinder × heads + head) × sectors per track`; its length runs to the end (cylinder, head) inclusive.

**Partition types**

| Type | Name | Type | Name |
|---|---|---|---|
| 1 | System | `0x30` | TR-DOS |
| 2 | Swap | `0x31` | +D |
| 3 | +3DOS | `0x32` | MB-02 |
| 4 | CP/M | `0x33` | TOS A.2 |
| 5 | Boot | `0x40` | +3 disks |
| `0x0F` | Movie | `0x41` | Elwro 800 |
| `0x10` | FAT16 | `0x48` | CPC/PCW |
| `0x20` | UZIX | other | Other |

Types `0xFE` and above are reserved.

**+3DOS parameter block (XDPB, from `+0x20` of the entry)**

| Offset | Size | Field | Description |
|---|---|---|---|
| +0 | 2 | SPT | 128-byte records per track. |
| +2 | 1 | BSH | Block shift: the block size is `128 << BSH`; 3…7 is allowed. |
| +3 | 1 | BLM | |
| +4 | 1 | EXM | Extent mask. |
| +5 | 2 | DSM | Highest block number; the block count is `DSM + 1`. |
| +7 | 2 | DRM | Highest directory entry number. |
| +9 | 1 | AL0 | |
| +10 | 1 | AL1 | Directory blocks = the number of leading ones of the word `AL0·256 + AL1`; not 0. |
| +11 | 2 | CKS | |
| +13 | 2 | OFF | Reserved tracks. |
| after that | | PSH, PHM | |

**Parameter block conditions**

| Condition | Value |
|---|---|
| `SPT` | Not 0 |
| `DRM + 1` | Not more than `directory blocks × block size / 32` |
| `DSM` | Not less than the directory blocks |
| Reserved tracks and blocks | `OFF × SPT × 128 + blocks × block size` fit in the partition and in the disk |

**Directory.** Entries of 32 bytes, as in CP/M (see [DSK](#dsk)): user (above 15 is not a file), name, extension, extent, S1, S2, RC, blocks (bytes, and with 256 blocks or more, words, 8 of them). Files have PLUS3DOS and AMSDOS headers, as on [DSK](#dsk).

---

# Index of checksums and encodings

| Topic | Where described |
|---|---|
| Hobeta | [Hobeta](#hobeta) |
| SCL | [SCL](#scl) |
| TAP, ROM block | [TAP](#tap) |
| UDI: CRC-32, three variants | [UDI](#udi) |
| TD0: CRC-16 | [TD0](#td0) |
| MDR | [MDR](#mdr) |
| MDV (QL) | [MDV](#mdv) |
| BS-DOS FAT | [MBD, MBH](#mbd-mbh) |
| +3DOS and AMSDOS headers | [DSK](#dsk) |
| IS-DOS file | [IS-DOS](#is-dos) |
| NEX V1.3: CRC-32C | [NEX](#nex) |
| MDOS FAT (no checksum) | [D80, D40](#d80-d40) |
| SZX | [SZX](#szx) |
| Z80 | [Z80](#z80) |
| SNA | [SNA, SNX](#sna-snx) |
| SP | [SP](#sp) |
| ZX81 and ZX80 | [ZX81](#zx81-pz81), [ZX80](#zx80-o) |
| CP866 encoding | [TRD](#names-and-the-cp866-encoding) |
