//! A reader of the MySQL dump of ZXDB (`ZXDB_mysql.sql`, github.com/zxdb/ZXDB):
//! only what is needed of it, as a stream. The dump is 140 MB; of its
//! statements only `INSERT INTO `table` (`columns`) VALUES (...),(...);` of the
//! tables asked for are read, a row at a time (no statement and no file is held
//! whole), everything else (comments, `CREATE TABLE`, `SET`, the other tables)
//! is skipped by one scan that knows quotes. Strings follow MySQL's escapes
//! (`\'` `\\` `\n` `\r` `\t` `\0` `\b` `\Z`, `''`); a string longer than
//! [`MAX_TEXT`] is cut (and scanned to its end).

use std::io::Read;

/// Longest string kept (more of it is read and thrown away).
pub const MAX_TEXT: usize = 64 * 1024;

/// A value of a row.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    /// A string, or a number that is not an integer (`9.99`), as written.
    Text(String),
}

impl Val {
    pub fn int(&self) -> Option<i64> {
        match self {
            Val::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// The text of a string value (`None` for NULL and numbers).
    pub fn text(&self) -> Option<&str> {
        match self {
            Val::Text(s) => Some(s),
            _ => None,
        }
    }

    /// The text of a string or the digits of a number (a `char(1)` id may be `5`).
    pub fn show(&self) -> Option<String> {
        match self {
            Val::Null => None,
            Val::Int(n) => Some(n.to_string()),
            Val::Text(s) => Some(s.clone()),
        }
    }
}

/// What reads the dump decides for each table and takes its rows.
pub trait Sink {
    /// An `INSERT` into `table` with `columns` begins: true to read its rows.
    fn want(&mut self, table: &str, columns: &[String]) -> Result<bool, String>;
    /// A row of the table last wanted.
    fn row(&mut self, values: &[Val]) -> Result<(), String>;
}

const BUF: usize = 64 * 1024;

struct Src<R: Read> {
    r: R,
    buf: Box<[u8]>,
    pos: usize,
    len: usize,
    /// Bytes read from `r`.
    total: u64,
    /// Next report of progress at this many bytes.
    next_report: u64,
    err: Option<String>,
    stopped: bool,
    /// A lone `-` was taken while skipping blanks (the sign of a number).
    minus: bool,
}

/// Bytes between two calls of the progress function.
const REPORT: u64 = 1 << 20;

impl<R: Read> Src<R> {
    fn new(r: R) -> Src<R> {
        Src { r, buf: vec![0; BUF].into_boxed_slice(), pos: 0, len: 0, total: 0, next_report: REPORT, err: None, stopped: false, minus: false }
    }

    /// The next byte, not taken (`None` at the end, after an error or a stop).
    #[inline]
    fn peek(&mut self, progress: &mut dyn FnMut(u64) -> bool) -> Option<u8> {
        if self.pos == self.len && !self.refill(progress) {
            return None;
        }
        Some(self.buf[self.pos])
    }

    fn refill(&mut self, progress: &mut dyn FnMut(u64) -> bool) -> bool {
        if self.err.is_some() || self.stopped {
            return false;
        }
        loop {
            match self.r.read(&mut self.buf) {
                Ok(0) => return false,
                Ok(n) => {
                    self.pos = 0;
                    self.len = n;
                    self.total += n as u64;
                    if self.total >= self.next_report {
                        self.next_report = self.total + REPORT;
                        if !progress(self.total) {
                            self.stopped = true;
                            return false;
                        }
                    }
                    return true;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    self.err = Some(e.to_string());
                    return false;
                }
            }
        }
    }

    #[inline]
    fn bump(&mut self) {
        self.pos += 1;
    }

    fn skip_ws(&mut self, p: &mut dyn FnMut(u64) -> bool) {
        while let Some(c) = self.peek(p) {
            if c.is_ascii_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    /// Whitespace and comments (`-- ...`, `# ...`, `/* ... */`, which includes
    /// MySQL's `/*!40101 ... */` conditional ones).
    fn skip_blank(&mut self, p: &mut dyn FnMut(u64) -> bool) {
        loop {
            self.skip_ws(p);
            match self.peek(p) {
                Some(b'#') => self.skip_line(p),
                Some(b'-') => {
                    self.bump();
                    if self.peek(p) == Some(b'-') {
                        self.skip_line(p);
                    } else {
                        // A lone `-`: not a comment; the caller sees what follows.
                        self.minus = true;
                        return;
                    }
                }
                Some(b'/') => {
                    self.bump();
                    if self.peek(p) == Some(b'*') {
                        self.bump();
                        let mut prev = 0u8;
                        while let Some(c) = self.peek(p) {
                            self.bump();
                            if prev == b'*' && c == b'/' {
                                break;
                            }
                            prev = c;
                        }
                    } else {
                        return;
                    }
                }
                _ => return,
            }
        }
    }

    fn skip_line(&mut self, p: &mut dyn FnMut(u64) -> bool) {
        while let Some(c) = self.peek(p) {
            self.bump();
            if c == b'\n' {
                break;
            }
        }
    }

    /// Up to and including the `;` that ends the statement (not one in quotes).
    fn skip_statement(&mut self, p: &mut dyn FnMut(u64) -> bool) {
        while let Some(c) = self.peek(p) {
            self.bump();
            match c {
                b';' => return,
                b'\'' | b'"' | b'`' => self.skip_quoted(c, p),
                _ => {}
            }
        }
    }

    /// The rest of a quoted part (the opening quote `q` is taken already).
    fn skip_quoted(&mut self, q: u8, p: &mut dyn FnMut(u64) -> bool) {
        while let Some(c) = self.peek(p) {
            self.bump();
            if c == b'\\' && q != b'`' {
                if self.peek(p).is_some() {
                    self.bump();
                }
            } else if c == q {
                // A doubled quote goes on.
                if self.peek(p) == Some(q) {
                    self.bump();
                } else {
                    return;
                }
            }
        }
    }

    /// A word of letters, digits and `_`, in upper case (empty: none here).
    fn word(&mut self, p: &mut dyn FnMut(u64) -> bool) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek(p) {
            if c.is_ascii_alphanumeric() || c == b'_' {
                s.push(c.to_ascii_uppercase() as char);
                self.bump();
            } else {
                break;
            }
        }
        s
    }

    /// A name, in backticks or bare.
    fn name(&mut self, p: &mut dyn FnMut(u64) -> bool) -> Result<String, String> {
        self.skip_blank(p);
        if self.peek(p) == Some(b'`') {
            self.bump();
            let mut b = Vec::new();
            loop {
                match self.peek(p) {
                    Some(b'`') => {
                        self.bump();
                        if self.peek(p) == Some(b'`') {
                            self.bump();
                            b.push(b'`');
                        } else {
                            break;
                        }
                    }
                    Some(c) => {
                        self.bump();
                        if b.len() < 256 {
                            b.push(c);
                        }
                    }
                    None => return Err("The dump ends inside a name".into()),
                }
            }
            return Ok(String::from_utf8_lossy(&b).into_owned());
        }
        let mut s = String::new();
        while let Some(c) = self.peek(p) {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
                s.push(c as char);
                self.bump();
            } else {
                break;
            }
        }
        if s.is_empty() {
            return Err("A name was expected in the dump".into());
        }
        // `db`.`table`: the last part is the table.
        Ok(s.rsplit('.').next().unwrap_or("").to_string())
    }

    /// A string after its opening quote `q`.
    fn string(&mut self, q: u8, p: &mut dyn FnMut(u64) -> bool) -> Result<String, String> {
        let mut b: Vec<u8> = Vec::new();
        loop {
            let Some(c) = self.peek(p) else { return Err("The dump ends inside a string".into()) };
            self.bump();
            if c == q {
                if self.peek(p) == Some(q) {
                    self.bump();
                    if b.len() < MAX_TEXT {
                        b.push(q);
                    }
                    continue;
                }
                break;
            }
            let c = if c == b'\\' {
                let Some(e) = self.peek(p) else { return Err("The dump ends inside a string".into()) };
                self.bump();
                match e {
                    b'0' => 0,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'b' => 8,
                    b'Z' => 26,
                    // `\\`, `\'`, `\"`, and any other: the character itself.
                    other => other,
                }
            } else {
                c
            };
            if b.len() < MAX_TEXT {
                b.push(c);
            }
        }
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    /// One value: a string, NULL, a number.
    fn value(&mut self, p: &mut dyn FnMut(u64) -> bool) -> Result<Val, String> {
        self.skip_blank(p);
        let neg = std::mem::take(&mut self.minus);
        match self.peek(p) {
            Some(q @ (b'\'' | b'"')) => {
                self.bump();
                Ok(Val::Text(self.string(q, p)?))
            }
            None => Err("The dump ends inside a row".into()),
            Some(_) => {
                let mut tok = String::new();
                if neg {
                    tok.push('-');
                }
                while let Some(c) = self.peek(p) {
                    if c == b',' || c == b')' || c.is_ascii_whitespace() {
                        break;
                    }
                    if tok.len() < 64 {
                        tok.push(c as char);
                    }
                    self.bump();
                }
                if tok.is_empty() {
                    return Err("A value was expected in the dump".into());
                }
                // `_binary 'x'`, `_utf8mb4'x'`: a string with a charset marker.
                if tok.starts_with('_') {
                    self.skip_ws(p);
                    if let Some(q @ (b'\'' | b'"')) = self.peek(p) {
                        self.bump();
                        return Ok(Val::Text(self.string(q, p)?));
                    }
                }
                if tok.eq_ignore_ascii_case("null") {
                    return Ok(Val::Null);
                }
                Ok(tok.parse::<i64>().map(Val::Int).unwrap_or(Val::Text(tok)))
            }
        }
    }

    /// The columns `(`a`, `b`)` of an INSERT, if given.
    fn columns(&mut self, p: &mut dyn FnMut(u64) -> bool) -> Result<Vec<String>, String> {
        let mut cols = Vec::new();
        self.skip_blank(p);
        if self.peek(p) != Some(b'(') {
            return Ok(cols);
        }
        self.bump();
        loop {
            cols.push(self.name(p)?);
            self.skip_blank(p);
            match self.peek(p) {
                Some(b',') => self.bump(),
                Some(b')') => {
                    self.bump();
                    return Ok(cols);
                }
                _ => return Err("A column list in the dump is not closed".into()),
            }
        }
    }
}

/// Reads the dump `r`: for each `INSERT` of a table `sink` wants, its rows go
/// to `sink`. `progress` hears the bytes read so far (about every megabyte)
/// and stops the reading by returning false (the error is `Cancelled`).
pub fn read<R: Read>(r: R, sink: &mut dyn Sink, progress: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
    let mut s = Src::new(r);
    let p = progress;
    let result = (|| -> Result<(), String> {
        loop {
            s.skip_blank(p);
            let Some(c) = s.peek(p) else { return Ok(()) };
            if c == b';' {
                s.bump();
                continue;
            }
            let w = s.word(p);
            if w != "INSERT" {
                // Another statement (or a stray byte: it is taken, or the loop would not move).
                if w.is_empty() {
                    s.bump();
                }
                s.skip_statement(p);
                continue;
            }
            // `INSERT [IGNORE] INTO table [(columns)] VALUES rows;`
            s.skip_blank(p);
            let mut next = s.word(p);
            if next == "IGNORE" {
                s.skip_blank(p);
                next = s.word(p);
            }
            if next != "INTO" {
                s.skip_statement(p);
                continue;
            }
            let table = s.name(p)?;
            let cols = s.columns(p)?;
            s.skip_blank(p);
            if s.word(p) != "VALUES" {
                s.skip_statement(p);
                continue;
            }
            if !sink.want(&table, &cols)? {
                s.skip_statement(p);
                continue;
            }
            let mut row: Vec<Val> = Vec::with_capacity(cols.len().max(8));
            loop {
                s.skip_blank(p);
                match s.peek(p) {
                    Some(b'(') => s.bump(),
                    None => return Err(format!("The dump ends inside the rows of {table}")),
                    Some(_) => return Err(format!("A row of {table} was expected in the dump")),
                }
                row.clear();
                loop {
                    row.push(s.value(p)?);
                    s.skip_blank(p);
                    match s.peek(p) {
                        Some(b',') => s.bump(),
                        Some(b')') => {
                            s.bump();
                            break;
                        }
                        _ => return Err(format!("A row of {table} in the dump is not closed")),
                    }
                }
                sink.row(&row)?;
                s.skip_blank(p);
                match s.peek(p) {
                    Some(b',') => s.bump(),
                    Some(b';') => {
                        s.bump();
                        break;
                    }
                    // No `;` at the very end of the file: the statement is over.
                    None => break,
                    Some(_) => return Err(format!("The rows of {table} in the dump do not end properly")),
                }
            }
        }
    })();
    if s.stopped {
        return Err("Cancelled".into());
    }
    if let Some(e) = s.err {
        return Err(format!("Cannot read the dump: {e}"));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rows {
        wanted: Vec<&'static str>,
        seen: Vec<(String, Vec<String>)>,
        rows: Vec<Vec<Val>>,
    }

    impl Sink for Rows {
        fn want(&mut self, table: &str, columns: &[String]) -> Result<bool, String> {
            if self.wanted.contains(&table) {
                self.seen.push((table.to_string(), columns.to_vec()));
                return Ok(true);
            }
            Ok(false)
        }

        fn row(&mut self, values: &[Val]) -> Result<(), String> {
            self.rows.push(values.to_vec());
            Ok(())
        }
    }

    fn run(sql: &str, wanted: &[&'static str]) -> Result<Rows, String> {
        let mut r = Rows { wanted: wanted.to_vec(), ..Rows::default() };
        read(sql.as_bytes(), &mut r, &mut |_| true)?;
        Ok(r)
    }

    fn t(s: &str) -> Val {
        Val::Text(s.to_string())
    }

    #[test]
    fn rows_of_the_tables_asked_for() {
        let sql = "-- header\n/*!40101 SET NAMES utf8 */;\nCREATE TABLE `a` (\n  `x` int COMMENT 'one; two'\n);\n\
                   INSERT INTO `a` (`x`) VALUES\n\t(1),\n\t(2);\n\
                   INSERT INTO `b` (`id`, `title`, `n`, `p`) VALUES\n\t(7, 'Jet Set Willy', NULL, 9.99),\n\t(-8, 'x', 3, 0);\n";
        let r = run(sql, &["b"]).unwrap();
        assert_eq!(r.seen, [("b".to_string(), vec!["id".to_string(), "title".into(), "n".into(), "p".into()])]);
        assert_eq!(r.rows, [vec![Val::Int(7), t("Jet Set Willy"), Val::Null, t("9.99")], vec![Val::Int(-8), t("x"), Val::Int(3), Val::Int(0)]]);
    }

    #[test]
    fn strings_with_escapes_and_semicolons() {
        let sql = r"INSERT INTO `s` (`t`) VALUES ('It\'s; (a), b'), ('back\\slash'), ('line\nnext\ttab'), ('two '' quotes'), (''), ('Café é');";
        let r = run(sql, &["s"]).unwrap();
        let got: Vec<&str> = r.rows.iter().map(|v| v[0].text().unwrap()).collect();
        assert_eq!(got, ["It's; (a), b", "back\\slash", "line\nnext\ttab", "two ' quotes", "", "Café é"]);
    }

    #[test]
    fn a_semicolon_inside_a_skipped_table_does_not_end_it() {
        let sql = "INSERT INTO `skip` (`t`) VALUES ('a;b\\';INSERT INTO `s` VALUES (1);'), ('c');\nINSERT INTO `s` (`n`) VALUES (5);";
        let r = run(sql, &["s"]).unwrap();
        assert_eq!(r.rows, [vec![Val::Int(5)]]);
    }

    #[test]
    fn the_last_statement_may_lack_its_semicolon_and_a_table_may_repeat() {
        let sql = "INSERT INTO `s` (`n`) VALUES (1),(2);\nINSERT INTO `s` (`n`) VALUES (3)";
        let r = run(sql, &["s"]).unwrap();
        assert_eq!(r.rows.len(), 3);
        assert_eq!(r.seen.len(), 2);
    }

    #[test]
    fn a_huge_string_is_cut_not_held() {
        let big = "x".repeat(MAX_TEXT * 3);
        let sql = format!("INSERT INTO `s` (`t`, `n`) VALUES ('{big}', 4);");
        let r = run(&sql, &["s"]).unwrap();
        assert_eq!(r.rows[0][0].text().unwrap().len(), MAX_TEXT);
        assert_eq!(r.rows[0][1], Val::Int(4));
    }

    #[test]
    fn broken_dumps_are_errors() {
        for sql in ["INSERT INTO `s` (`n`) VALUES (1", "INSERT INTO `s` (`t`) VALUES ('abc", "INSERT INTO `s` (`n`) VALUES (1) (2);", "INSERT INTO `s` (`n` VALUES (1);"] {
            assert!(run(sql, &["s"]).is_err(), "{sql}");
        }
    }

    #[test]
    fn progress_can_stop_the_reading() {
        let sql = format!("INSERT INTO `s` (`t`) VALUES {};", vec!["('0123456789012345678901234567890123456789')"; 100_000].join(","));
        let mut r = Rows { wanted: vec!["s"], ..Rows::default() };
        let e = read(sql.as_bytes(), &mut r, &mut |_| false).unwrap_err();
        assert_eq!(e, "Cancelled");
        let mut n = 0;
        let mut r = Rows { wanted: vec!["s"], ..Rows::default() };
        read(sql.as_bytes(), &mut r, &mut |_| {
            n += 1;
            true
        })
        .unwrap();
        assert!(n >= 3 && r.rows.len() == 100_000);
    }
}
