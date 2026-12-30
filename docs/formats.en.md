# Formats supported by Spectrum Navigator

For each format: what it is, how the image is organized and what SN can do with it.

- **Read**: the image opens like a folder (Enter), files can be viewed (F3) and copied out (F5).
- **Write**: files can be copied into the image, deleted, renamed, and their parameters (F4) and label (Alt+L) changed.
- **Create**: an empty image is made with F2.

The image type is determined by its content; the extension is only a hint.

The byte-level layout of every format (headers, directories, checksums) is in [formats-spec.en.md](formats-spec.en.md).

## Summary table

| Format | System | Read | Write | Create |
|---|---|:-:|:-:|:-:|
| [TRD](#trd) | TR-DOS | ✅ | ✅ | ✅ |
| [SCL](#scl) | TR-DOS | ✅ | ✅ | ✅ |
| [Hobeta](#hobeta) | TR-DOS, single file | ✅ | — | — |
| [FDI](#fdi) | TR-DOS, IS-DOS | ✅ | ✅ TR-DOS | — |
| [FDD](#fdd) | TR-DOS (Scorpion) | ✅ | ✅ | — |
| [UDI](#udi) | TR-DOS, IS-DOS | ✅ | — | — |
| [TD0](#td0) | TR-DOS, IS-DOS | ✅ | — | — |
| [TAP](#tap) | tape | ✅ | ✅ | ✅ |
| [TZX](#tzx) | tape | ✅ | ✅ | ✅ |
| [PZX](#pzx) | tape (Perfect ZX Tape) | ✅ | ✅ | ✅ |
| [CSW](#csw) | tape (Compressed Square Wave) | ✅ | — | — |
| [WAV](#wav) | tape (sound recording) | ✅ | — | — |
| [MDR](#mdr) | ZX Microdrive | ✅ | ✅ | ✅ |
| [DSK](#dsk) | +3DOS, CPC | ✅ | ✅ | ✅ |
| [D80, D40](#d80-d40) | Didaktik MDOS | ✅ | ✅ | ✅ |
| [MBD, MBH](#mbd-mbh) | MB-02 BS-DOS | ✅ | ✅ | ✅ |
| [MGT](#mgt) | +D / DISCiPLE | ✅ | ✅ | ✅ |
| [SAD, DSK, MGT (SAM)](#sam-coupé) | SAM Coupé | ✅ | ✅ | ✅ |
| [IMG (QL)](#ql-floppy-disks) | Sinclair QL | ✅ | ✅ | ✅ |
| [MDV](#mdv) | QL Microdrive | ✅ | ✅ | ✅ |
| [WIN](#qxlwin) | QL, hard disk | ✅ | ✅ | ✅ |
| [IS-DOS](#is-dos) | IS-DOS | ✅ | — | — |
| [OPD](#opd) | Opus Discovery | ✅ | ✅ | ✅ |
| [KDI](#kdi) | Kempston Disk Interface | ✅ | ✅ | ✅ |
| [NEX](#nex) | ZX Spectrum Next | ✅ | — | — |
| [SPG](#spg) | TS-Config | ✅ | — | — |
| [Z80, SLT, SNA, SNX, SP, SZX](#snapshots) | memory snapshots | ✅ | — | — |
| [P, Z81, O](#zx81-and-zx80) | ZX81, ZX80 | ✅ | — | — |
| [ROM, DCK](#cartridges) | Interface 2, Timex | ✅ | — | — |
| [IMG, MMC, SD](#sd-card-images) | SD card, FAT | ✅ | ✅ | ✅ |
| [HDF](#hdf) | IDE hard disk: FAT, +3e IDEDOS | ✅ | ✅ FAT | ✅ FAT |
| [ZIP](#zip) | archive | ✅ | ✅ images inside | — |
| [TAR](#tar) | archive | ✅ | — | — |
| [7Z](#7z) | archive | ✅ | — | — |
| [RAR](#rar) | archive | ✅ | — | — |

---

## TR-DOS

Common to all TR-DOS images:
- Columns: name (8 characters), type, start, length, sectors.
- F4 changes the name, type and parameters, F9 — the name and type, Alt+L — the label (11 characters, TR-DOS shows 8).
- On the PC, files are copied as Hobeta (`name.$c`), with Alt+F5 — as raw data.
- From the PC: Hobeta by its own header, other files in chunks of up to 255 sectors.

### TRD

A byte-by-byte dump of a Beta Disk disk without any service markup.
- Sectors of 256 bytes, 16 per track, sides alternate: track 0 side 0, track 0 side 1, and so on. A full 80×2 disk takes 655,360 bytes, the file may be shorter.
- The directory occupies track 0, sectors 1–8: 128 entries of 16 bytes (name, type, start, length, sectors, first sector and track).
- System sector 9: first free sector, disk type, number of files, free sectors, label.

SN can: read, write, create (80 or 40 tracks). Alt+C zeroes unused sectors, Alt+P compacts the disk and trims the file (both commands are also in the Files menu). F7 moves files together with no gaps.

### SCL

An archive of TR-DOS files without empty space.
- Signature `SINCLAIR`, number of files, headers of 14 bytes each (like a TRD directory entry without sector and track).
- Then the file data in whole sectors and 4 bytes of the sum of all preceding bytes.

SN can: read, write, create an empty archive. A damaged SCL opens read-only.

### Hobeta

A single TR-DOS file with a 17-byte header: name, type, start, length, length in sectors and checksum. The file type goes into the extension (`.$c`, `.$b`).

SN copies Hobeta into and out of images; Alt+R on a PC file turns Hobeta into a raw file and back.

### FDI

An image from the UKV Spectrum Debugger emulator.
- Header `FDI`, number of cylinders and sides, offsets of the text and data.
- For each track — a list of sectors: C, H, R, N, CRC flags and data offset. That is why FDI stores non-standard sector numbers and sizes.

SN can: read and write a TR-DOS disk. If sector 9 has a TR-DOS label but the disk data is corrupted (boot disks with their own format), the image opens read-only. An IS-DOS disk in FDI opens as [IS-DOS](#is-dos).

### FDD

A Scorpion/MOA image with the signature `SPM DISK`. The header holds the number of tracks, followed by a track table and sector headers with the addresses of their data.

SN can: read and write.

### UDI

Ultra Disk Image from the Unreal Speccy emulator.
- Signature `UDI!`, file size, number of cylinders and sides.
- Tracks are stored as a raw MFM byte stream, as the VG93 controller sees them, with a sync-byte map. CRC32 at the end.

SN finds sectors by their address marks and reads the disk as TR-DOS or IS-DOS. Read-only. For a sector of any size the first 256 bytes are taken, as TR-DOS does. Protected disks, CP/M disks and PC disks without a directory do not open. The compressed variant `udi!` is not supported (there are none among the samples).
The checksum is verified: standard CRC32 or the Unreal Speccy variant (initial value 0). A mismatch does not prevent opening the image, but "CRC error" appears in the summary and in Ctrl+L. Many samples from the net store a CRC that matches neither variant, so the mark does not always mean data corruption. An IS-DOS disk in UDI is called "IS-DOS disk (UDI)".

### TD0

An image of the Teledisk program (Sydex).
- `TD` — uncompressed, `td` — compressed with LZHUF after a 12-byte header.
- It may contain a comment. Sector data is stored as is, as a repeat of a 2-byte pattern, or RLE-compressed.

SN reads both kinds and shows the disk as TR-DOS or IS-DOS (for IS-DOS the summary says "TD0"). Read-only. If the image is truncated, the surviving tracks are read. The CRCs of the header, comment, tracks and sectors are checked; a mismatch does not prevent opening the image, but gives "CRC error" in the summary and in Ctrl+L. The "More Mandy" disk (boot sector `18 05`, sectors of 512 bytes) is not IS-DOS but its own format, and it does not open.

---

## Tapes

### TAP

A chain of blocks: 2 bytes of length, a flag (`#00` header, `#FF` data), the data and an XOR checksum. The ROM header is 17 bytes: type, name (10), length, parameters 1 and 2.

SN shows the blocks with their headers: name, type, start, length. Read, write, create an empty tape.

### TZX

An exact copy of a cassette: signature `ZXTape!` + `#1A`, version, then blocks with a one-byte identifier.
- Standard blocks (`#10`) work as in TAP.
- A file in turbo blocks (`#11`: a ROM header and data of the length it gives) is shown as an ordinary file, its data as a `Turbo data` row: F3, F5 and renaming work as in TAP.
- The others (turbo, pause, text, etc.) are copied only into another TZX, on the PC — as a TZX of a single block.
- Control blocks (group, jump, loop, call, select) are not copied.

Read, write, create an empty tape.

### PZX

The Perfect ZX Tape (Patrik Rak, version 1.0): blocks of a four-letter tag, a 32-bit size and data. `PZXT` is the header with the title and information, `PULS` pulses, `DATA` bits as pulse sequences, `PAUS` a pause, `BRWS` a browse point, `STOP` a stop of the tape.
- A file at ROM speed (a pilot `PULS`, a `DATA` with the ROM pulses 855 and 1710, a `PAUS`) is shown as a row, like a TAP block: a header with name, type, start and length, then the data. F3, F5, F6 (rename a header), F8 work as in TAP.
- Any other block (`PULS`, a `DATA` with other pulses, `PAUS`, `BRWS`, `STOP`, an unknown one) is a row of its own. It is copied only into another PZX, to the PC as a PZX of a single block. The first row (`PZXT`) cannot be deleted.
- A PZX file from the PC is copied into a PZX block by block; files of TAP and other images go in as files: a header and a data block with a pilot of 8063 and 3223 pulses, a tail of 945 T and a one-second pause.

Read, write, create an empty tape (F2).

### CSW

A tape recorded as pulse lengths (Compressed Square Wave, Ramsoft, versions 1 and 2; RLE and Z-RLE compression).
- SN finds the blocks saved by the ROM in the pulses and shows them as rows, as in TZX: a header with name, type, start and length, then the data. The speed of the cassette player may differ from the normal one. F3 and F5 work as in TAP.
- A turbo loader's block with the ROM's pilot and a right checksum becomes a TZX turbo block (`#11`). The rest of the signal (other loaders, protections, damaged places) is a `CSW` row. It is copied only into a TZX, as a `#18` block with the same pulses, to the PC as a TZX of a single block.
- Silence between blocks is not shown as a row: it becomes the pause of the block before.
- A CSW file from the PC is copied into a TZX block by block, into other images as files.

Read-only.

### WAV

A sound recording of a tape: PCM of 8, 16, 24 and 32 bits or 32-bit float, from 8000 Hz, up to 128 MB.
- SN turns the sound into pulses and looks for blocks in them as in CSW: the rows, F3, F5 and copying are the same. Hum, a shifted zero, a quiet recording and an inexact speed do no harm; strong distortion and dropouts give a block with a wrong checksum.
- Of a stereo recording the channel that reads better is taken.
- A WAV with no tape block in it stays an ordinary file. Tapes of the ZX81 and other computers are not recognized.

Read-only.

---

## MDR

A ZX Microdrive cartridge (Interface 1; FUSE, Spectaculator, ZXSpin).
- 254 sectors of 543 bytes and a write-protect byte, 137,923 bytes in total. Shorter files and files without this byte also open.
- Sector: a header with the number and name of the cartridge, a record descriptor, 512 bytes of data, checksums.

SN shows files as on tape: name (10), type P N C B, `#` — a PRINT file (OPEN #), `?` — a damaged file. The cartridge name is the label.
- Write: copying, F4, F9, delete (like ERASE), Alt+L. Checksums are recalculated.
- F2 creates an empty cartridge the way FORMAT does.
- Read-only if there is a damaged file, write protection is set, or the cartridge was never formatted.

---

## DSK

An image of a ZX Spectrum +3 (and Amstrad CPC) disk: CPCEMU (`MV - CPCEMU`) or Extended (`EXTENDED CPC DSK`).
- A disk information block, then before each track a `Track-Info` with a list of sectors: C, H, R, N, ST1, ST2, in Extended — the actual length.
- A standard +3 disk: 40 tracks × 9 sectors × 512 bytes, the +3DOS file system (like CP/M). Files have a 128-byte `PLUS3DOS` header.

SN shows `NAME.EXT`, type, start, length, user. F4 edits the +3DOS header. On the PC — Hobeta (up to 65,280 bytes) or, with Alt+F5, a file with a PLUS3DOS header. CPC files with an AMSDOS header are shown with type A.
- Read-only: a disk with a non-standard track layout, a directory with copy-protection traps, a corrupted disk parameter record.
- F2 creates an empty +3 disk (173 KB).

---

## D80, D40

Didaktik 80/40 disks with the MDOS system.
- Raw dump: sectors of 512 bytes, 9 per track, 2 sides, sides alternate. D40 is 360 KB, D80 is 720 KB.
- Boot sector: format, label, `SDOS`. Then a 12-bit FAT (one entry per logical sector), a directory of 128 entries, data from sector 14.

SN shows name (10), type, start, length, autostart line. F4 changes the type and parameters, F9 — the name and type. Read, write, create (the label is the image name). A disk truncated shorter than its layout opens read-only.

---

## MBD, MBH

The BS-DOS system of the MB-02 (and MB-03) controller.
- Sectors of 1024 bytes, numbered from 0 in image order.
- `.mbd` is a floppy. `.mbh` is a hard disk: a row of 2 MB slots, each a `.mbd` disk padded with `#FF`.

SN shows folders inside the image (Enter, `<<` up), on a hard disk — its disks first.
- Write: F4 type and parameters, F9 (folder name up to 26 characters), F7 new folder, F8 deletes a folder with all its contents.
- Folders are copied in both directions (PC, SD, another MBD).
- An `.mbh` larger than 32 MB is read and written in place, one 2 MB disk at a time.
- F2 creates an empty MBD floppy (1.8 MB) or an MBH hard disk of 1, 2, 4, 8, 10 or 16 such disks (default 10, that is 20 MB, like `formatted_hdd.mbh` from Unreal Speccy). All disks get the file name as label, each has its own identifier.

---

## MGT

+D and DISCiPLE disks (G+DOS).
- 819,200 bytes: 80 tracks × 2 sides × 10 sectors × 512 bytes, sides alternate.
- The directory is on tracks 0–3 of side 0: 80 entries of 256 bytes.
- Each file sector holds 510 bytes of data and a link to the next sector. There is no allocation table: occupancy is taken from the 195-byte sector maps in the directory entries.

SN shows name (10), type (P N C B S, Z — snapshot, `*` — other), start, length, line. F4, F9, copying as on tape. SCREEN$ becomes Code. Snapshots and other types are copied as is only to the PC and to other MGT. Create: an empty 800 KB disk without a label.

---

## SAM Coupé

SAM Coupé disks (SAMDOS, MasterDOS): layout as in MGT.
- `.mgt` and `.dsk` of 800 KB — a raw dump.
- `.sad` — a SimCoupé image: signature `Aley's disk backup`, geometry, then sectors.
- Extended DSK. All variants may be gzip-compressed.

SAM files (SAM BAS, SAM CODE, SAM SCR$, etc.) are copied to the PC without the 9-byte header (`name.samcode`), into MGT disks — as is, into other images they are not copied. The image is saved in its own format, and gzip is removed in the process. An Extended DSK with strange or missing tracks opens read-only. Create: SAD and a simple DSK of 800 KB.

---

## Sinclair QL

### QL floppy disks

An `.img` file with the signature `QL5A` (DD, 720 KB = 80 × 2 × 9 × 512) or `QL5B` (HD, 1440 KB).
- Sector 0: label, number of free and total sectors, geometry and the allocation table of logical sectors by track (as in qltools).

SN shows name (36), type (DAT, EXE, REL, DIR), length, data space.
- F4 type and data space, F9, Alt+L.
- On the PC, EXE and REL files go with a Q-emuLator header. From the PC, the type is restored from this header or from the XTcc tail.
- Spectrum files are put on a QL disk as data (`game.$c` → `game_c`).
- A disk with a second-level directory opens read-only.
- Create: a 720 KB floppy.

### MDV

A QL Microdrive cartridge in the QLay format (also MAME, sQLux, Q-emuLator): 255 records of 686 bytes, one per sector. A record holds a sector header with the cartridge name, a block header, 512 bytes of data and checksums.

Works like a QL floppy. Checksums are preserved. Create: an empty cartridge.

### QXL.WIN

A QL hard disk with the QLWA file system (QXL, QPC2, QL-SD, Q68, SMSQmulator, sQLux).
- Groups of 512-byte sectors.
- Sector 0: `QLWA`, volume name (20), geometry, number of groups, free groups, root directory. Then the group link table.

SN shows folders (second-level directories) and writes the same way as SMSQ/E: copying with folders, F7, F9 (renames a folder together with its contents), F8, F4, Alt+L.
- A disk up to 32 MB is held in memory, a larger one is read and written in place.
- A damaged disk (a group in two chains, a corrupted free chain, folders nested too deeply) opens read-only.
- Create: size 1–64 MB (in an SD image up to 32 MB).

---

## IS-DOS

Iskra Soft DOS (ZX Spectrum and ATM).
- In FDI: sectors of 1024 bytes, 5 per track, the boot sector starts with `18 5E`.
- In IMG: blocks one after another (sv_image.com, a hard disk partition).
- Also in UDI and TD0.
- File system: a free block map, directories with folders, entries have a date, attributes and a checksum.

SN shows folders, deleted files (as deleted), free space from the map. Columns: `Name.Ext`, T (C — code with a load address), start, length, date. Ctrl+L on a file: date, attributes, checksum verification. Read-only.
- On the PC and in SD, files and folders are copied as raw bytes with cp866 names.
- Into other Spectrum images only code with a load address gets in (as CODE).

---

## OPD

Opus Discovery disks (Opus Supplies, 1984), also `.opu`.
- Raw sectors of 256 bytes, 18 per track, no header. Variants: 40 × 1 (184,320 bytes), 80 × 1 (368,640), 80 × 2 (737,280).
- Sector 0 is the boot sector: `18 05`, number of tracks, sectors, flags (bit 4 — two sides).
- Logical sectors follow the boot sector across all tracks of side 0, then side 1. In the image file, the sides of each track lie side by side.
- The directory starts at logical sector 0: entries of 16 bytes (bytes in the last sector − 1, first and last sector, name 10). Entry 0 is the disk itself and its label.
- A file occupies a contiguous area, there is no bitmap. Files from BASIC begin with a 7-byte header (type, length, parameters 1 and 2).

- The directory is stored densely and in sector order: disk, files, an end marker (last sector `#FFFF`, the first-sector field holds the number of sectors of the disk). Free space is the gaps between files.

SN shows name, type (P N C B, D — data without a header), start, length, autostart line. Ctrl+L — the file's sectors. Copying out is as for tape files, data without a header — as raw bytes (`name.$d!`).
- Write, as in the Opus ROM: a new file goes to the start of the largest free gap; if it does not fit — "disk full". Delete (F8) removes the entry and compacts the directory. F6 renames, F4 changes type and parameters, Alt+L — the label, F7 moves files together with no gaps. Names on the disk are not repeated.
- A disk that has garbage in the directory after the files opens read-only.
- If the first directory sector (the disk entry and up to 15 files) is overwritten by a copy of the boot sector (Scene+ 056), the disk opens read-only: the directory is read from the second sector, the label is taken from the end marker, and the loss is mentioned in the summary.
- Files without a header (Tasword text, PRINT#, settings, BASIC listings) have type D — this is not an error: there is no other header variant in the samples.
- Create: 40 × 1, 80 × 1 or 80 × 2 tracks, the label is the file name. The boot sector is taken from real disks.

---

## KDI

Kempston Disk Interface disks (also known as Sandy DISCO / FDD; the DOS is called KDOS; Watford SP-DOS disks are laid out the same way). No format description could be found: the rules were reconstructed from four samples (KDOS game disks, the Sandy DISCO manual, an SP-DOS disk) and agree on all of them.
- Container — Extended DSK (made by SAMdisk, HxCFloppyEmu): 80 tracks, 2 sides, 10 sectors of 512 bytes, sector numbers R = 0…9 (zero-based), C — track, H — side. Extra tracks may follow the 80 (83 in one sample).
- Block — 1024 bytes, two sectors. Blocks are numbered by track sides: track t, side s carry blocks (2t + s) × 5 … +4, block 5i + k — sectors 2k and 2k + 1 of that track side. 800 blocks in total.
- Directory — track 20, side 0 (blocks 200…204). Sector 0 is the disk record: label from byte 3, geometry from 0x1B (`A5 32 50 09 01 …`) and the block bitmap from 0x60 (100 bytes, bit 0 of the first byte — block 0, one means used; the bits past block 800 are set). On all samples the map equals the file blocks plus the directory blocks (on the SP-DOS disk also blocks 0…9 — the system area).
- Sectors 1…9 — entries of 32 bytes (16 per sector, 144 in total). Format fills the directory with byte `A5`; an unused entry is all `A5`. File entry: `00 00`, type (0 program, 1 numeric array, 2 character array, 3 code), name 10 bytes, length (word), parameter 1 (program autostart line or code address), parameter 2 (program length without variables), 3 zeros, number of blocks (byte), first block (word).
- File — consecutive blocks (all 131 files of the samples; there is no entry for a block list), no header; data — the first `length` bytes, the rest of the last block is zero. A new KDOS file takes the **first fitting** free run of the map: on K48 and SA_IN files go in directory and block order, on K128 the one-block loaders lie in the gap before the directory (blocks 189, 197…199) that the large file did not fit into (it went past the directory) — that is the "first fitting". SP-DOS files are not in directory order.
- Free blocks and the unused directory are filled with `A5`; in the EDSK track header the filler byte is `E5`, GAP `0x52` (SAMdisk; `0x4E` for HxCFloppyEmu). Disk record: `00 00 00`, label, `00 00 00 80` from 0x10, zeros, `A5 32 50 09 01 00 00 20 03` from 0x1B, `A5` up to 0x60, the map, `FF` up to 0x100, from 0x100 — 144 bytes, one per directory position: the name hash, 0 — the position is free. The hash is from the K-DOS 2.1 ROM (`$14D6`): `C = RLCA(byte XOR C)` over the 10 name bytes, 0 replaced by 1; for `AUTO` it is `93`. It is described in the ZX-M8XXX loader (`disk-kdos.js`) and matches at all positions of the five samples.
- Not figured out: what the remaining constant bytes of the disk record and file entry mean, and how arrays are stored (there are none in the samples).

SN shows name, type (P N C B), start, length, autostart line. Ctrl+L — the label, free blocks, file blocks. Copying out and to other images — as tape files (a program with an autostart line, code with an address). F5 on a `.kdi` unpacks its files to another image. The image is recognized by content in `.dsk` too; an Extended DSK with other content opens as before.
- Write and create are made by these rules, **but not verified on real KDOS or in emulators** — there is nothing here to check it with. A new file goes to the first free run of the map that holds it (does not fit — "disk full"; a file is at most 65535 bytes, that is 64 blocks), the entry — to the first directory position with a zero byte in the table, the name hash is written there too (all 144 taken — "directory full"); names are not repeated. Delete (F8), as in K-DOS, frees the blocks, fills the entry with `A5` and zeroes its byte in the table; other entries do not move. F6 renames (the hash is recomputed), F4 changes type and parameters, Alt+L — the label, F7 moves files together (in block order, the directory is unchanged).
- Create (F2): 80 × 2 disk, Extended DSK with creator `SN`; track headers and the disk record match the empty samples (label — the file name, blocks 200…204 are used in the map, everything else `A5`).

---

## Programs and snapshots

### NEX

A ZX Spectrum Next program (versions 1.0–1.3).
- A 512-byte header: `Next`, version, RAM, number of banks, screens, SP, PC, bank table.
- Then the palette, loading screens (Layer 2, ULA, LoRes, HiRes, HiCol), Copper code and 16 KB banks.

SN shows the header (F3) and rows: header, screens, banks. F5 copies the rows to the PC (`.bin`) or into images as CODE. Read-only.

### SPG

A TS-Config program (`SpectrumProg`).
- Version 1.x: a 1024-byte header (name, version, date, PC, SP, page, CPU frequency, up to 256 block descriptions), then blocks compressed with MegaLZ or Hrust, or uncompressed.
- Version 0.x (Wild Commander plugins): a 512-byte header.

SN shows the header and blocks (page, address, length, compression) and unpacks them on viewing and copying. Read-only.

### Snapshots

Snapshots of memory and registers:
- **SNA**: 27 bytes of header and 49,152 bytes, PC lies on the stack. The 128K variant adds PC, port `7FFD`, the TR-DOS flag and the remaining banks. **SNX** opens as SNA.
- **Z80**: versions 1 (30-byte header, RLE compression `ED ED n b`), 2 and 3 (an additional header of 23, 54 or 55 bytes, pages in blocks).
- **SZX** (ZX-State, Spectaculator): blocks with tags, zlib-compressed.
- **SP** (VGASpec, a Spanish emulator): a 38-byte header (`SP`, the length and address of the dump, registers, border, flags) and 48 KB of RAM from `#4000`.
- **SLT** (Super Level Loader): a Z80 version 2 or 3 whose last block is `00 00 00 SLT`, then a table of entries (type, level, length) and their data. Levels and the loading screen are shown as rows `level N`, `slt screen` (the Z80 RLE is unpacked).

SN shows rows: registers (text, SP from the header), screen (bank 5 or 7 by port `7FFD`), RAM pages. F5: on the PC `registers.txt`, `screen.scr`, `page5_4000.bin`, into images — CODE at the page address. Read-only.

### ZX81 and ZX80

ZX81 programs `.p` (and `.z81`) and ZX80 `.o`: system variables, BASIC, for ZX81 also the screen, then variables.

SN shows the system variable table, the BASIC listing and the screen text. F5 copies them to the PC (`sysvars.bin`, `program.bin`, etc.), into Spectrum images — as CODE from address 16393 (ZX81) or 16384 (ZX80). Read-only.

In the ZX80 listing, the codes `#40`–`#7F` and `#C0`–`#D2` (for which the ROM has no characters or words: this is machine code after REM and control keys) are shown with a dot `·` rather than `?`, because `?` is a real character with code `#0F`.

### Cartridges

- **ROM**: an Interface 2 cartridge, 16,384 bytes, connected in place of the ROM at address 0.
- **DCK**: a Timex TC/TS 2068 cartridge (Warajevo). Blocks: a 9-byte header (DOCK bank, EXROM or HOME and the type of each 8 KB chunk), then the chunk data.

SN shows ROM as a single row, DCK — by chunks with data. F3 — information and a bank map, F5 — to the PC or into images as CODE. Read-only.

---

## Media and archives

### SD card images

A sector-by-sector dump of a card (`.img`, `.mmc`, `.sd`) with a FAT12, FAT16 or FAT32 partition. Used with DivMMC (esxDOS) and ZX Spectrum Next.

SN opens the first FAT partition as a folder and writes directly into the image: F5, F6, F7, F8, F9, with a prompt about replacing files with matching names. The image must be closed in the emulator before writing. An SD image or a zip inside an SD image opens read-only from a copy. Create: a card from 512 MB to 32 GB.

### HDF

An IDE hard disk image (RS-IDE; written by Fuse, ZEsarUX, EightyOne, hdfmonkey). A 128-byte header: `RS-IDE` and `#1A`, the version (1.0 or 1.1), flags, the data offset (normally `#80`), the start of the ATA IDENTIFY answer (geometry, model). The sectors of the disk follow.
- **FAT** (esxDOS, DivIDE, DivMMC): an MBR with a FAT partition, or FAT without an MBR. The image opens like an [SD card image](#sd-card-images): read, write, F7, F8, F9. Create (F2): from 32 MB to 2 GB, an MBR and one FAT16 partition (FAT32 from 512 MB).
- **+3e IDEDOS** (a `PLUSIDEDOS` partition table at the start of the disk or after an MBR): partitions are shown as folders; a +3DOS partition (type 3) opens and shows its files as [DSK](#dsk) does: name, type, start, length, user. F3 and F5 (to the PC and into other images) work. Read-only: SN writes nothing into an IDEDOS disk. Partitions of other types (swap, FAT16, TR-DOS, etc.) are listed but not opened.
- 8-bit disks (the header flag — "halved" sectors, or every byte followed by a zero byte) are read as IDEDOS; SN looks for no FAT in them and writes nothing to them.
- A disk over 32 MB is read where it lies, without loading it into memory. Any other content SN does not open, and the message gives the geometry from the header.

### ZIP

An archive opens as a read-only folder. An image inside an archive opens for everything, as usual, and changes are saved back into the archive, the other files are not touched. In the catalog panels (zxart.ee, vtrd.in, zxaaa.net, ZXDB, TOSEC), archives and images open read-only. Names in an archive without the UTF-8 flag are read as CP866. A file the archive holds with an error (wrong size or CRC) is kept when copied from a catalog, as 7-Zip does, and named in the report.

### TAR

A tar archive (ustar, GNU, PAX) opens as a folder, like [ZIP](#zip), but read-only throughout: images inside it open read-only too, SN does not write tar. A compressed tar (`.tar.gz`, `.tgz`) is not opened. On zxart.ee a release in a tar shows as a folder of its files.

### 7Z

A 7z archive (LZMA, LZMA2, PPMd, BZip2, Deflate) opens as a folder, like [TAR](#tar), read-only throughout; a file is unpacked when it is read. An archive with a password is not read. On zxart.ee a release in a 7z shows as a folder of its files.

### RAR

A RAR archive (versions 1.5 to 5) opens the same way as [7Z](#7z), read-only throughout; the built-in UnRAR library unpacks it. An archive with a password is not read.
