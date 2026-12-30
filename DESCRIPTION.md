# Spectrum Navigator

Двухпанельный файловый менеджер для образов Sinclair и совместимых компьютеров. Развитие проекта
[zxsn](https://zxsn.ru) автора RomanRom2, переписан на Rust. Windows, Linux.

## Форматы

TRD, SCL, FDI, FDD, UDI, TD0, Hobeta, TAP, TZX, PZX, CSW, WAV (записи лент), картриджи ZX Microdrive (MDR), DSK, D80/D40 (MDOS), MBD/MBH (BS-DOS, MB-02), MGT (+D/DISCiPLE), Opus Discovery (OPD), Kempston Disk Interface (KDI), диски IS-DOS, диски SAM Coupé (MGT, DSK, SAD), дискеты Sinclair QL (QDOS), картриджи QL Microdrive (MDV), жёсткие диски QL QXL.WIN, снимки Z80/SLT/SNA/SNX/SP/SZX, программы ZX81/ZX80 (.p, .z81, .o), программы ZX Spectrum Next (.nex), TS-Config (.spg), картриджи IF2 и Timex, образы SD-карт (FAT), диски IDE HDF (FAT, +3e IDEDOS), ZIP, TAR, 7Z, RAR. Подробно — в [docs/formats.ru.md](docs/formats.ru.md), побайтово — в [docs/formats-spec.ru.md](docs/formats-spec.ru.md).

## Возможности

- Образ и архив открываются как папка.
- Просмотр: текст, hex, листинг BASIC, каталог образа, поиск; кодировки CP866, CP1251, KOI8-R, UTF-8, ZX.
- Копирование и перенос между ПК, образами и SD в обе стороны.
- Переименование, удаление, параметры файла, метка диска.
- Создание пустых образов большинства форматов (`F2`).
- Поиск файлов, в том числе внутри образов.
- Каталоги программ в панели: zxart.ee, vtrd.in, zxaaa.net, ZXDB (открытая база Spectrum Computing), TOSEC и sinclairql.net (Sinclair QL); копирование целых разделов с продолжением после остановки.
- Запуск файла или образа в эмуляторе.
- Интерфейс как в FAR, мышь.

## Запуск

`sn [папка [папка]]` — программа в собственном окне. Подробности — в [README.ru.md](README.ru.md).
