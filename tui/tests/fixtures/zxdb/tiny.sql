-- ZXDB (a tiny dump written as the real one is: HeidiSQL, one INSERT per table)
/*!40101 SET NAMES utf8 */;
/*!40014 SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0 */;

CREATE DATABASE IF NOT EXISTS `zxdb` /*!40100 DEFAULT CHARACTER SET utf8 COLLATE utf8_bin */;
USE `zxdb`;

-- Dumping structure for table zxdb.aliases
CREATE TABLE IF NOT EXISTS `aliases` (
  `entry_id` int(11) NOT NULL,
  `title` varchar(250) COLLATE utf8_bin NOT NULL COMMENT 'a; b'
) ENGINE=InnoDB DEFAULT CHARSET=utf8 COLLATE=utf8_bin;

/*!40000 ALTER TABLE `aliases` DISABLE KEYS */;
INSERT INTO `aliases` (`entry_id`, `title`) VALUES
	(1, 'Cabeza sobre talones; ''Spanish'''),
	(5, 'Something \'else\'; INSERT INTO `entries` VALUES (99, ''no'')');
/*!40000 ALTER TABLE `aliases` ENABLE KEYS */;

INSERT INTO `availabletypes` (`id`, `text`) VALUES
	('A', 'Available'),
	('D', 'Distribution denied'),
	('N', 'Never released'),
	('R', 'Never released - recovered'),
	('?', 'MIA');

INSERT INTO `machinetypes` (`id`, `text`) VALUES
	(14, 'Pentagon 128'),
	(28, 'Jupiter ACE'),
	(21, 'ZX81 16K'),
	(5, 'ZX-Spectrum 128K'),
	(3, 'ZX-Spectrum 48K'),
	(4, 'ZX-Spectrum 48K/128K');

INSERT INTO `genretypes` (`id`, `text`) VALUES
	(8, 'Arcade Game: Adventure'),
	(11, 'Arcade Game: Maze'),
	(79, 'Tech Demo'),
	(90, 'Book: undetermined'),
	(98, 'Hardware: Joystick');

INSERT INTO `filetypes` (`id`, `text`) VALUES
	(1, 'Loading screen'),
	(8, 'Tape image'),
	(11, 'Disk image'),
	(28, 'Instructions'),
	(0, 'Remote link');

INSERT INTO `labels` (`id`, `name`, `country_id`, `from_id`, `labeltype_id`) VALUES
	(1, 'Jon Ritman', 'GB', NULL, '+'),
	(2, 'Bernie Drummond', 'GB', NULL, '+'),
	(3, 'Ocean Software Ltd', 'GB', NULL, 'Z'),
	(4, 'Zenobi Software', 'GB', NULL, 'Z'),
	(5, 'Domark Ltd', 'GB', NULL, 'Z'),
	(6, 'Erbe Software S.A.', 'ES', NULL, 'Z');

INSERT INTO `entries` (`id`, `title`, `is_xrated`, `machinetype_id`, `max_players`, `genretype_id`, `spot_genretype_id`, `availabletype_id`, `without_load_screen`, `without_inlay`, `language_id`, `issue_id`) VALUES
	(1, 'Head over Heels', 0, 4, 1, 8, NULL, 'A', 0, 0, 'en', NULL),
	(2, 'Heartland', 0, 3, 1, 8, NULL, 'N', 0, 0, 'en', NULL),
	(3, 'Hard Drivin\'', 0, 3, 1, 8, NULL, 'D', 0, 0, 'en', NULL),
	(4, 'Hunchback Returns', 0, 3, 1, 8, NULL, 'A', 0, 0, 'en', NULL),
	(5, 'Head over Heels', 0, 3, 1, 8, NULL, 'A', 0, 0, 'en', NULL),
	(6, '3D Deathchase', 0, 3, 1, 11, NULL, 'A', 0, 0, 'en', NULL),
	(7, '\'Allo \'Allo', 0, NULL, 1, NULL, NULL, 'A', 0, 0, 'en', NULL),
	(8, 'ZX81 Chess', 0, 21, 1, 8, NULL, 'A', 0, 0, 'en', NULL),
	(9, 'Pentagon Demo', 0, 14, 1, 79, NULL, '?', 0, 0, NULL, NULL),
	(10, 'The Sinclair Book', 0, NULL, 1, 90, NULL, 'A', 0, 0, 'en', NULL),
	(11, 'Joystick Interface', 0, NULL, 1, 98, NULL, 'A', 0, 0, 'en', NULL),
	(12, 'Jupiter Thing', 0, 28, 1, 8, NULL, 'R', 0, 0, 'en', NULL);

INSERT INTO `releases` (`entry_id`, `release_seq`, `release_year`, `release_month`, `release_day`, `currency_id`, `release_price`, `budget_price`, `microdrive_price`, `disk_price`, `cartridge_price`, `book_isbn`, `book_pages`) VALUES
	(1, 0, 1987, 3, NULL, 'GBP', 7.95, NULL, NULL, NULL, NULL, NULL, NULL),
	(1, 1, 1988, NULL, NULL, 'ESP', 1200.00, NULL, NULL, NULL, NULL, NULL, NULL),
	(3, 0, 1989, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(4, 0, 1984, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(5, 0, 1996, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(6, 0, 1983, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(12, 1, 1990, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);

INSERT INTO `publishers` (`entry_id`, `release_seq`, `label_id`, `publisher_seq`) VALUES
	(1, 0, 3, 1),
	(1, 1, 6, 1),
	(3, 0, 5, 1),
	(5, 0, 4, 1);

INSERT INTO `authors` (`entry_id`, `label_id`, `team_id`, `author_seq`) VALUES
	(1, 2, NULL, 2),
	(1, 1, NULL, 1);

INSERT INTO `downloads` (`id`, `entry_id`, `release_seq`, `file_link`, `file_date`, `file_size`, `file_md5`, `filetype_id`, `scr_border`, `language_id`, `is_demo`, `schemetype_id`, `machinetype_id`, `file_code`, `file_barcode`, `file_dl`, `casetype_id`, `sourcetype_id`, `release_year`, `comments`) VALUES
	(1, 1, 0, '/pub/sinclair/games/h/HeadOverHeels.tzx.zip', 'Feb 02 2007', 38570, NULL, 8, 0, 'en', 0, '--', 3, NULL, NULL, NULL, NULL, 'O', 1987, NULL),
	(2, 1, 0, '/pub/sinclair/games/h/HeadOverHeels.tap.zip', 'Feb 02 2007', 38000, NULL, 8, 0, 'en', 0, '--', 5, NULL, NULL, NULL, NULL, NULL, 1987, NULL),
	(3, 1, 1, '/zxdb/sinclair/entries/0000001/HeadOverHeels%20disk.dsk.zip', NULL, NULL, NULL, 11, 0, 'en', 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 1988, NULL),
	(4, 1, 0, '/zxdb/sinclair/entries/0000001/loading.scr', NULL, 6912, NULL, 1, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(5, 1, 0, 'https://archive.org/download/x/HeadOverHeels.tzx.zip', NULL, NULL, NULL, 0, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(6, 3, 0, '/denied/entries/0000003/HardDrivin.tzx.zip', NULL, 9000, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(7, 3, 0, '/pub/sinclair/games/h/HardDrivin.tzx.zip', NULL, 9000, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(8, 4, 0, '/pub/sinclair/games/h/HunchbackReturns.tap.zip', NULL, 5000, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(9, 5, 0, '/pub/sinclair/games/h/HeadOverHeels.tzx.zip', NULL, 38570, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(10, 6, 0, '/pub/sinclair/games/0-9/3DDeathchase.tap.zip', NULL, 6000, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(11, 6, 0, '/pub/sinclair/games-inlays/0-9/3DDeathchase.pdf', NULL, 600, NULL, 28, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(12, 10, 0, '/pub/sinclair/books/x.pdf', NULL, 600, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
	(13, 12, 1, '/pub/sinclair/games/j/JupiterThing.tap.zip', NULL, 700, NULL, 8, 0, NULL, 0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);
