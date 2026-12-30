# Spectrum Navigator

**Русский** · [English](README.en.md) · [Español](README.es.md) · [Italiano](README.it.md) · [Slovenčina](README.sk.md) · [Čeština](README.cz.md) · [Polski](README.pl.md)

Двухпанельный файловый менеджер для образов Sinclair и совместимых компьютеров в стиле FAR.
Развитие [ZX Spectrum Navigator](https://zxsn.ru) (RomanRom2).

Руководство — [read_me.ru.md](docs/read_me.ru.md) и `F1` в программе; на других языках и описание форматов — в разделе «Форматы».

## Установка

[Releases](https://github.com/FasterHLM/spectrum-navigator/releases):

- **Windows** — `.zip`: `sn.exe`, `sn.toml`, руководство `read_me`, обзор форматов `formats` и их
  описание `formats-spec` на 7 языках (ru, en, es, it, sk, cz, pl). Перед распаковкой: «Свойства» архива → «Разблокировать»
  (иначе запуск остановит SmartScreen). Установка не нужна.
- **Linux** — `.deb` (команда `sn`, пункт в меню) или `.tar.gz` (`sn`, `sn.toml` и те же документы).
  Ubuntu 22.04 / Debian 12 и новее, графический рабочий стол.
- **macOS** (Apple Silicon) — `.dmg`: перетащите «Spectrum Navigator» в «Программы» (`sn.toml` и те же документы в образе). Программа
  подписана без сертификата Apple: при первом запуске «Системные настройки» → «Конфиденциальность и безопасность» → «Всё равно открыть». macOS 11 и новее.
  Скачанный `.dmg` надо вручную пропустить через Gatekeeper.
  Если кнопки «Всё равно открыть» нет — в Терминале: `xattr -dr com.apple.quarantine "/Applications/Spectrum Navigator.app"`.

## Форматы

| Формат | Система | Запись | Создание (`F2`) |
|---|---|:-:|:-:|
| TRD, SCL | TR-DOS | ✅ | ✅ |
| FDI, FDD | TR-DOS (FDI — и IS-DOS) | ✅ TR-DOS | — |
| Hobeta | файл TR-DOS на ПК | — | — |
| UDI, TD0 | TR-DOS, IS-DOS (Unreal Speccy, Teledisk) | — | — |
| TAP, TZX, PZX | ленты | ✅ | ✅ |
| CSW | ленты (импульсы) | — | — |
| WAV | записи лент | — | — |
| MDR | картриджи ZX Microdrive | ✅ | ✅ |
| DSK | +3DOS, Amstrad CPC | ✅ | ✅ |
| D80, D40 | Didaktik MDOS | ✅ | ✅ |
| MBD, MBH | MB-02 BS-DOS (дискета, жёсткий диск) | ✅ | ✅ |
| MGT | +D / DISCiPLE | ✅ | ✅ |
| SAD, DSK, MGT | SAM Coupé | ✅ | ✅ |
| OPD | Opus Discovery | ✅ | ✅ |
| KDI | Kempston Disk Interface | ✅ | ✅ |
| IMG, MDV, WIN | Sinclair QL: дискеты, картриджи Microdrive, жёсткие диски QXL.WIN | ✅ | ✅ |
| FDI, IMG, UDI, TD0 | диски IS-DOS | — | — |
| NEX, SPG | ZX Spectrum Next, TS-Config | — | — |
| Z80, SLT, SNA, SNX, SP, SZX | снимки памяти | — | — |
| P, Z81, O | программы ZX81, ZX80 | — | — |
| ROM, DCK | картриджи Interface 2, Timex | — | — |
| IMG, MMC, SD | образы SD-карт (FAT12/16/32) | ✅ | ✅ |
| HDF | жёсткие диски IDE: FAT, +3e IDEDOS | ✅ FAT | ✅ FAT |

Все образы открываются как папки (`Enter`) и копируются наружу (`F5`). Тип определяется по содержимому,
расширение только подсказывает.

Документация:

| Язык | Руководство | Форматы | Описание |
|---|---|---|---|
| Русский | [read_me.ru.md](docs/read_me.ru.md) | [formats.ru.md](docs/formats.ru.md) | [formats-spec.ru.md](docs/formats-spec.ru.md) |
| English | [read_me.en.md](docs/read_me.en.md) | [formats.en.md](docs/formats.en.md) | [formats-spec.en.md](docs/formats-spec.en.md) |
| Español | [read_me.es.md](docs/read_me.es.md) | [formats.es.md](docs/formats.es.md) | [formats-spec.es.md](docs/formats-spec.es.md) |
| Italiano | [read_me.it.md](docs/read_me.it.md) | [formats.it.md](docs/formats.it.md) | [formats-spec.it.md](docs/formats-spec.it.md) |
| Slovenčina | [read_me.sk.md](docs/read_me.sk.md) | [formats.sk.md](docs/formats.sk.md) | [formats-spec.sk.md](docs/formats-spec.sk.md) |
| Čeština | [read_me.cz.md](docs/read_me.cz.md) | [formats.cz.md](docs/formats.cz.md) | [formats-spec.cz.md](docs/formats-spec.cz.md) |
| Polski | [read_me.pl.md](docs/read_me.pl.md) | [formats.pl.md](docs/formats.pl.md) | [formats-spec.pl.md](docs/formats-spec.pl.md) |

## Возможности

- **Образы как папки.** Образы, архивы zip, tar, 7z и rar, SD-карты и HDF открываются как папки; копирование, перенос, удаление,
  переименование между ПК, образами и SD в обе стороны; `F4` — параметры файла (тип, старт, длина),
  `Alt+L` — метка диска. Файлы TR-DOS на ПК — Hobeta (`Alt+F5` — без заголовка, `Alt+R` — перевести туда и обратно).
- **Новые образы** (`F2`): TRD, SCL, TAP, TZX, PZX, MDR, DSK (+3 и SAM), D80, D40, MBD, MBH, MGT, SAD,
  OPD, KDI, дискеты, картриджи и жёсткие диски QL, SD-карты (FAT32) и HDF (FAT).
- **TR-DOS:** `F7` сдвигает файлы вплотную, `Alt+C` обнуляет неиспользуемые секторы, `Alt+P` сжимает и обрезает образ.
- **Просмотр** (`F3`): текст, hex, листинг BASIC (ZX Spectrum, SAM Coupé, ZX81, ZX80), каталог и раскладка образа; поиск текста и
  байтов; кодировки CP866, CP1251, KOI8-R, UTF-8, ZX.
- **Поиск файлов** (`Alt+F7`), в том числе внутри образов дисков и лент; `Alt+S` — быстрый поиск в панели.
- **Каталоги программ в панели** (меню дисков, только чтение):
  - [zxart.ee](https://zxart.ee) — платформы → категории → буквы → программы → релизы;
  - [vtrd.in](https://vtrd.in) (Virtual TR-DOS) — System, Demoz, Games, Press, GS;
  - [zxaaa.net](https://zxaaa.net) — демо, подарки, крэк-интро, группы, интро, сборники дисков;
  - [sinclairql.net](https://sinclairql.net/repository.html) — программы для Sinclair QL из THE DISTRIBUTION: 223 игры и более 1200 архивов с программами;
  - [ZXDB](https://github.com/zxdb/ZXDB) (открытая база [Spectrum Computing](https://spectrumcomputing.co.uk)) — локальный индекс из дампа с GitHub (27 МБ, один раз);
  - TOSEC с archive.org: [ZX Spectrum](https://archive.org/details/zx_spectrum_tosec_set_september_2023) (сентябрь 2023), [ZX81](https://archive.org/details/Sinclair_ZX81_TOSEC_2012_04_23) и [QL](https://archive.org/details/Sinclair_QL_TOSEC_2012_04_23) (2012).

  `Enter` открывает файл из кэша, `F5` копирует файл, программу, букву или весь раздел в папку ПК, SD или
  образ; уже скачанное пропускается, прерванное копирование продолжается повторным `F5`; `Ctrl+R` или
  выбор каталога в меню дисков перечитывает списки этого сайта.
- **Эмулятор:** `Shift+Enter` запускает файл (в образе — сам образ) командой из `sn.toml`.
- **Интерфейс как в FAR:** меню, полоса клавиш, меню дисков с избранными папками, справка `F1`, быстрый
  просмотр и информационная панель, режимы панелей, сравнение панелей, история папок, цветовые схемы,
  свои клавиши; мышь; отметка по маске, сортировка; долгие операции — в фоне с отменой. Если F-клавиши
  не доходят (удалённый рабочий стол): `Esc`, затем цифра или буква.

## Клавиши

| Клавиша | Действие |
|---|---|
| `Enter` / `Ctrl+PgUp` | войти / выйти |
| `F1` | справка |
| `F2` | новый образ |
| `F3` / `Alt+F3` | просмотр / как текст |
| `F4` | параметры файла |
| `F5` / `Alt+F5` | копировать / без заголовка Hobeta |
| `F6` / `F9` | перенести / переименовать |
| `F7` / `F8` | новая папка (в образе — сдвинуть файлы вплотную) / удалить |
| `F10` | меню |
| `Alt+F1` / `Alt+F2` | меню дисков левой / правой панели |
| `Alt+F7` / `Alt+S` | поиск файлов / быстрый поиск в панели |
| `Alt+L` | метка диска |
| `Alt+C` / `Alt+P` | TRD: обнулить неиспользуемые секторы / сжать и обрезать образ |
| `Alt+R` | файл на ПК: Hobeta ↔ файл без заголовка |
| `Shift+Enter` | запустить файл (в образе — сам образ) в эмуляторе из секции `[emulator]` файла `sn.toml` |
| `Ins`, пробел, `Ctrl+T` / `*` / `Ctrl+A` | отметить файл / инвертировать отметку / отметить все файлы |
| `+` / `-` | отметить / снять отметку по маске |
| `Shift+↑` / `Shift+↓` | отмечать, двигаясь по списку |
| `Ctrl+F3` / `F4` / `F5` / `F8` / `F6` | сортировка: имя / расширение / размер / дата / без сортировки; повторное нажатие переворачивает порядок (в рамке панели буква: n x s d u, заглавная — обратный порядок) |
| `Ctrl+1` … `Ctrl+4` | режим панели: Brief, Medium, Full, Wide |
| `Ctrl+Q` / `Ctrl+L` | быстрый просмотр / информация |
| `Ctrl+R` | перечитать панель (в каталоге сайта — спросить сайт заново) |
| `Ctrl+U` | поменять панели местами |
| `Alt+F11` | сравнить панели: отметить файлы, которых нет в другой панели или с другим размером |
| `Alt+F12` | история папок и образов |
| `Shift+F9` | сохранить настройки |
| `Ctrl+X` | выход |

В просмотре (`F3`): `F4` — режим (текст, hex, BASIC, каталог образа), `F7` / `Shift+F7` — поиск текста или hex-байтов
(`F3 00 C9`) / следующее совпадение, `F8` — кодировка.

## Настройки

Файл `sn.toml`:

- рядом с программой, если он там есть;
- иначе в Windows — `%APPDATA%\Spectrum Navigator\sn.toml`;
- в Linux — `~/.config/spectrum-navigator/sn.toml`;
- в macOS — `~/Library/Application Support/Spectrum Navigator/sn.toml`.

Программа сохраняет его при выходе и по `Shift+F9`.

Что настраивается:

- **цвета** — `F10` → Options → Colors;
- **эмулятор** для `Shift+Enter` — секция `[emulator]`: `command = 'C:\Emul\unreal.exe'`, `args = ["%f"]`
  (`%f` — полный путь файла); `[emulator.ext]` — своя команда для расширения (`trd = "..."`);
- **свои клавиши** — секция `[keys]`;
- **избранные папки** меню дисков — секция `[favorites]`.

Подробно — в руководстве.

## Сборка

Нужны Rust 1.88+ и компилятор C++ (для библиотеки UnRAR).

- **Windows:** `.\build.ps1` → `bin\sn.exe` (g++ из MinGW-w64: в `..\mingw64` или в PATH).
- **Linux:** `cargo build --release` → `target/release/sn`.
- **macOS** (Apple Silicon): `packaging/macos.sh` → `dist/spectrum-navigator_*_macos-arm64.dmg` (нужны Xcode Command Line Tools).

## Авторы

FasterHLM, Claude (Anthropic). На основе ZX Spectrum Navigator автора RomanRom2.

## Лицензия

MIT — см. [LICENSE](LICENSE). Исходники UnRAR в `vendor/` — под собственной лицензией UnRAR.
