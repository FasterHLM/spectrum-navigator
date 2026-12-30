//! Getting things from zxart.ee and vtrd.in: the [`Fetch`] trait (tests give their own),
//! the HTTPS client behind it, and a wait that Esc can cut short.

use std::fmt;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use crate::progress::ProgressCtx;

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// The server answered with this HTTP status.
    Status(u16),
    /// HTTP 429 or 503: the server asks to come back later (`Retry-After`, seconds, if it said).
    Busy { status: u16, retry_after: Option<u64> },
    /// Longer than the limit asked.
    TooLarge,
    /// Stopped by the caller (Esc).
    Stopped,
    /// No answer: offline, a proxy or TLS failure, a timeout.
    Other(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::Status(404) => write!(f, "Not found on zxart.ee (HTTP 404)"),
            NetError::Status(s) => write!(f, "zxart.ee answered HTTP {s}"),
            NetError::Busy { status, .. } => write!(f, "zxart.ee answered HTTP {status}"),
            NetError::TooLarge => write!(f, "Too large to take from zxart.ee"),
            NetError::Stopped => write!(f, "Cancelled"),
            NetError::Other(s) => write!(f, "Cannot reach zxart.ee: {s}"),
        }
    }
}

/// A GET over HTTP(S).
pub trait Fetch: Send + Sync {
    /// The body of `url`, at most `max` bytes. `seen` hears of each piece read
    /// (its length) and stops the transfer by returning false.
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError>;
}

/// [`Fetch::get`] on a thread of its own, waited for here: the progress
/// window counts the bytes, and a cancel (Esc, Yes) returns at once, the
/// request left to finish or time out by itself.
/// The waits before a request is made again, the same for every catalogue and
/// site (zxart.ee, vtrd.in, TOSEC, ZXDB): a long copy should not stop on a hiccup.
pub const RETRY_WAITS: [Duration; 3] = [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];
/// The longest wait a `Retry-After` asks for that is kept to.
pub const RETRY_AFTER_MAX: Duration = Duration::from_secs(60);

/// Whether a request that ended in `e` is made again (after [`RETRY_WAITS`]): a
/// server error (HTTP 5xx), busy (429) or a connection that timed out or broke.
pub fn worth_retrying(e: &NetError) -> bool {
    match e {
        NetError::Status(500..=599) | NetError::Busy { .. } => true,
        NetError::Other(m) => m.contains("timeout") || m.contains("onnect"),
        _ => false,
    }
}

/// The wait before the `attempt`th (from 0) repeat after `e`: its `Retry-After`
/// (up to [`RETRY_AFTER_MAX`]), else [`RETRY_WAITS`].
pub fn retry_wait(e: &NetError, attempt: usize) -> Duration {
    match e {
        NetError::Busy { retry_after: Some(s), .. } => Duration::from_secs(*s).min(RETRY_AFTER_MAX),
        _ => RETRY_WAITS[attempt.min(RETRY_WAITS.len() - 1)],
    }
}

/// [`get_cancellable`], made again up to [`RETRY_WAITS`] times when
/// [`worth_retrying`] (at once when nobody watches: tests, an action run in
/// place). A cancel stops it.
pub fn get_retrying(fetch: &Arc<dyn Fetch>, url: &str, max: u64, pg: &ProgressCtx) -> Result<Vec<u8>, NetError> {
    let mut attempt = 0;
    loop {
        let r = get_cancellable(fetch, url, max, pg);
        let wait = match &r {
            Err(e) if attempt < RETRY_WAITS.len() && worth_retrying(e) => retry_wait(e, attempt),
            _ => return r,
        };
        attempt += 1;
        if pg.is_live() {
            let until = std::time::Instant::now() + wait;
            while std::time::Instant::now() < until {
                if pg.cancelled() {
                    return Err(NetError::Stopped);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

pub fn get_cancellable(fetch: &Arc<dyn Fetch>, url: &str, max: u64, pg: &ProgressCtx) -> Result<Vec<u8>, NetError> {
    // Nobody watches (tests, a quick action run in place): no thread needed.
    if !pg.is_live() {
        return fetch.get(url, max, &mut |n| {
            pg.advance(n);
            !pg.is_cancelled()
        });
    }
    let (tx, rx) = mpsc::channel();
    let (f, u, p) = (Arc::clone(fetch), url.to_string(), pg.clone());
    let spawned = std::thread::Builder::new().name("zxart-get".into()).spawn(move || {
        let r = f.get(&u, max, &mut |n| {
            p.advance(n);
            !p.is_cancelled()
        });
        let _ = tx.send(r);
    });
    if spawned.is_err() {
        return Err(NetError::Other("cannot start a thread".into()));
    }
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(r) => return r,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(NetError::Other("the request failed".into())),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Waits while the question is shown; a Yes stops here.
                if pg.cancelled() {
                    return Err(NetError::Stopped);
                }
            }
        }
    }
}

/// A whole API answer at most.
pub const JSON_TIMEOUT: Duration = Duration::from_secs(90);
/// The head of the answer to a zip's listing on archive.org at most.
#[cfg(feature = "net")]
const LISTING_TIMEOUT: Duration = Duration::from_secs(180);
/// Redirects followed at most.
#[cfg(feature = "net")]
const MAX_HOPS: usize = 5;

/// The `User-Agent` sent: the program and its version, nothing about the user.
pub fn user_agent() -> String {
    format!("SpectrumNavigator/{}", crate::help::version())
}

/// The HTTPS client: proxies from `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY` (and
/// `NO_PROXY`; on Windows else the system's), 10 s to connect, 30 s for each
/// read, [`JSON_TIMEOUT`] for a whole API answer. Only `https://` on zxart.ee
/// ([`crate::zxart::api::allowed_url`]) and vtrd.in ([`allowed_host`]), redirects too.
pub struct Http {
    #[cfg(feature = "net")]
    agent: std::sync::OnceLock<ureq::Agent>,
}

impl Default for Http {
    fn default() -> Http {
        Http::new()
    }
}

impl Http {
    pub fn new() -> Http {
        Http {
            #[cfg(feature = "net")]
            agent: std::sync::OnceLock::new(),
        }
    }

    #[cfg(feature = "net")]
    fn agent(&self) -> &ureq::Agent {
        self.agent.get_or_init(|| {
            use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
            // The system's TLS and its certificates where it has them (Windows,
            // macOS); rustls with the Mozilla roots elsewhere.
            #[cfg(any(windows, target_os = "macos"))]
            let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
            #[cfg(not(any(windows, target_os = "macos")))]
            let tls = TlsConfig::builder().provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki).build();
            ureq::Agent::config_builder()
                .proxy(proxy())
                .user_agent(user_agent())
                .timeout_connect(Some(Duration::from_secs(10)))
                .timeout_recv_response(Some(Duration::from_secs(30)))
                .timeout_per_read(Some(Duration::from_secs(30)))
                .http_status_as_error(false)
                .https_only(true)
                // Redirects are followed here, checked one by one.
                .max_redirects(0)
                .max_redirects_will_error(false)
                .tls_config(tls)
                .build()
                .into()
        })
    }
}

/// The proxy to use: the first of `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`
/// (either case) that parses; else on Windows the system's (Internet settings:
/// `ProxyEnable`, `ProxyServer`, see [`system_proxy_uri`]).
#[cfg(feature = "net")]
fn proxy() -> Option<ureq::Proxy> {
    const VARS: [&str; 6] = ["ALL_PROXY", "all_proxy", "HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];
    for v in VARS {
        let found = std::env::var(v).ok().filter(|s| !s.trim().is_empty());
        if let Some(p) = found.and_then(|s| ureq::Proxy::new(s.trim()).ok()) {
            return Some(p);
        }
    }
    system_proxy()
}

#[cfg(all(feature = "net", windows))]
fn system_proxy() -> Option<ureq::Proxy> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    let key = winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings", KEY_READ)
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? != 1 {
        return None;
    }
    let server: String = key.get_value("ProxyServer").ok()?;
    ureq::Proxy::new(&system_proxy_uri(&server)?).ok()
}

#[cfg(all(feature = "net", not(windows)))]
fn system_proxy() -> Option<ureq::Proxy> {
    None
}

/// The proxy URI of a Windows `ProxyServer` value: `host:port`,
/// `http://host:port`, or per protocol `http=host:port;https=host:port`
/// (the `https` one first, else `http`, else the first given). `None` when empty.
pub fn system_proxy_uri(server: &str) -> Option<String> {
    let server = server.trim();
    let pick = if server.contains('=') {
        let parts: Vec<(&str, &str)> =
            server.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let by = |name: &str| parts.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| *v);
        by("https").or_else(|| by("http")).or_else(|| parts.first().map(|(_, v)| *v))?
    } else {
        server.split(';').next()?.trim()
    };
    if pick.is_empty() {
        return None;
    }
    Some(if pick.contains("://") { pick.to_string() } else { format!("http://{pick}") })
}

/// True if `url` may be asked: zxart.ee ([`crate::zxart::api::allowed_url`]) or
/// `https://` on vtrd.in (and `www.`; no other host, no port or user tricks), the
/// catalogues' hosts ([`zxdb_host`], [`tosec_host`], [`zxaaa_host`], [`qldist_host`]).
pub fn allowed_host(url: &str) -> bool {
    if crate::zxart::api::allowed_url(url) || zxdb_host(url) || tosec_host(url) || zxaaa_host(url) || qldist_host(url) {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    !host.contains(['@', ':', '\\']) && (host == "vtrd.in" || host == "www.vtrd.in")
}

/// The host and path of an `https://` address (the host in lower case), or
/// `None` for one with a port, user, backslash or a `..` step (a name with
/// dots, `Rihanna... FACT!`, is no step).
fn split_https(url: &str) -> Option<(String, &str)> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let path = &rest[end..];
    let step_up = path.split(['/', '?', '&', '=']).any(|s| s == ".." || s.eq_ignore_ascii_case("%2e%2e"));
    (!host.contains(['@', ':', '\\']) && !step_up && !path.contains('\\')).then_some((host, path))
}

/// True if `url` is one of ZXDB's: the dump of the database on GitHub, or a host of
/// the files its paths name (`/pub/...`, `/zxdb/...`): the media mirror
/// `zxinfo.dk/media/`, spectrumcomputing.co.uk, worldofspectrum.org.
pub fn zxdb_host(url: &str) -> bool {
    let Some((host, path)) = split_https(url) else { return false };
    let under = |p: &str| path.starts_with(p);
    match host.as_str() {
        "github.com" => path == "/zxdb/ZXDB/raw/master/ZXDB_mysql.sql.zip",
        // When the dump last changed (a copy updates the database first if it is newer).
        "api.github.com" => path == "/repos/zxdb/ZXDB/commits?path=ZXDB_mysql.sql.zip&per_page=1",
        "raw.githubusercontent.com" => path == "/zxdb/ZXDB/master/ZXDB_mysql.sql.zip",
        "zxinfo.dk" => under("/media/pub/") || under("/media/zxdb/"),
        "spectrumcomputing.co.uk" => under("/pub/") || under("/zxdb/"),
        "worldofspectrum.org" => under("/pub/"),
        _ => false,
    }
}

/// True if `url` is on zxaaa.net: `https://zxaaa.net/...` only (no `www.`, port, user or `..` step).
pub fn zxaaa_host(url: &str) -> bool {
    split_https(url).is_some_and(|(host, path)| host == "zxaaa.net" && (path.is_empty() || path.starts_with(['/', '?', '#'])))
}

/// True if `url` is the zip of sinclairql.net, with a part of it named ([`part_url`]): the
/// whole of it (3 GB) is never asked for.
pub fn qldist_host(url: &str) -> bool {
    split_part(url).is_some_and(|(u, _)| u == super::qldist::URL)
}

/// What names a part of a file in an address of [`Fetch::get`]: it goes as a `Range` header.
const PART: &str = "#bytes=";

/// The address of `len` bytes of `url` from `from` on.
pub fn part_url(url: &str, from: u64, len: u64) -> String {
    format!("{url}{PART}{from}-{}", from + len.max(1) - 1)
}

/// The address of the last `len` bytes of `url`.
pub fn tail_url(url: &str, len: u64) -> String {
    format!("{url}{PART}-{len}")
}

/// An address of a part: the file's address and the part (`0-99`, `-100`).
fn split_part(url: &str) -> Option<(&str, &str)> {
    let (file, part) = url.split_once(PART)?;
    let (from, to) = part.split_once('-')?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    (digits(from) && digits(to) && !to.is_empty()).then_some((file, part))
}

/// The archive.org item the TOSEC panel reads (the September 2023 set of ZX Spectrum).
pub const TOSEC_ITEM: &str = "zx_spectrum_tosec_set_september_2023";
/// The archive.org items of the other Sinclair machines of the TOSEC panel: one
/// zip each (the 2012 sets; the newer ones there are not open to download).
pub const TOSEC_MACHINE_ITEMS: [&str; 2] = ["Sinclair_QL_TOSEC_2012_04_23", "Sinclair_ZX81_TOSEC_2012_04_23"];

/// True if `host` is one of archive.org's storage servers (`ia800905.us.archive.org`),
/// where its downloads and zip listings are redirected to.
fn ia_host(host: &str) -> bool {
    let Some(rest) = host.strip_suffix(".archive.org") else { return false };
    let mut labels = rest.split('.');
    let node = labels.next().and_then(|n| n.strip_prefix("ia")).unwrap_or("");
    let region_ok = labels.next().is_none_or(|r| (1..=3).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_lowercase()));
    !node.is_empty() && node.bytes().all(|b| b.is_ascii_digit()) && region_ok && labels.next().is_none()
}

/// True if `url` is one of the TOSEC panel's: the item's file list and its zips'
/// contents and files on archive.org, and the storage server those redirect to.
pub fn tosec_host(url: &str) -> bool {
    let Some((host, path)) = split_https(url) else { return false };
    match host.as_str() {
        "archive.org" => {
            path.starts_with(&format!("/download/{TOSEC_ITEM}/"))
                || path == format!("/metadata/{TOSEC_ITEM}/files")
                || TOSEC_MACHINE_ITEMS.iter().any(|i| path.starts_with(&format!("/download/{i}/{i}.zip/")))
        }
        h if ia_host(h) => {
            path.starts_with("/view_archive.php?")
                && std::iter::once(TOSEC_ITEM).chain(TOSEC_MACHINE_ITEMS).any(|i| path.contains(&format!("/items/{i}/")))
        }
        _ => false,
    }
}

/// `https://host` of `url` (for a redirect to a path).
#[cfg_attr(not(feature = "net"), allow(dead_code))]
fn origin(url: &str) -> String {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    format!("https://{}", rest.split(['/', '?', '#']).next().unwrap_or("zxart.ee"))
}

/// `url` as HTTP takes it: the site gives file addresses as they are named
/// (`…/id:410942/BLOK BOY (ZX Spectrum Next).zip`), so spaces, non-ASCII
/// letters, `#`, `?`, brackets and other characters not allowed in a path are percent-encoded
/// (UTF-8 bytes); `%` escapes already there stay.
pub fn safe_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for b in url.bytes() {
        let ok = b.is_ascii_alphanumeric() || b"-._~:/@!$&'()*+,;=%".contains(&b);
        if ok {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl Fetch for Http {
    #[cfg(feature = "net")]
    fn get(&self, url: &str, max: u64, seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        use std::io::Read;
        let other = |e: &dyn fmt::Display| NetError::Other(short_error(&e.to_string()));
        let mut url = url.to_string();
        let mut hops = 0;
        let mut resp = loop {
            if !allowed_host(&url) {
                return Err(NetError::Other("not an address of a site of the catalogues".into()));
            }
            // vtrd.in's lists are `games.php?t=a`: the query stays as it is.
            let part = split_part(&url).map(|(u, p)| (u.to_string(), format!("bytes={p}")));
            let target = match url.split_once('?') {
                _ if part.is_some() => part.as_ref().map(|p| safe_url(&p.0)).unwrap_or_default(),
                // The storage server of archive.org too: `view_archive.php?archive=...&file=...`.
                Some((path, query)) if path.contains("://vtrd.in/") || path.contains("://www.vtrd.in/") || tosec_host(&url) => {
                    format!("{}?{query}", safe_url(path))
                }
                // zxaaa.net's `get.php?id=..&f=DEMO/a b.zip&..`: the query is escaped as a whole.
                Some((path, query)) if zxaaa_host(&url) => format!("{}?{}", safe_url(path), safe_url(query)),
                _ => safe_url(&url),
            };
            let mut req = self.agent().get(&target);
            if let Some((_, range)) = &part {
                req = req.header("range", range);
            }
            // A zip's listing is made when asked for (half a minute for a large one):
            // the answer's head takes its time, the rest comes at once.
            if tosec_host(&url) && !url.contains("file=") {
                req = req.config().timeout_recv_response(Some(LISTING_TIMEOUT)).build();
            }
            // An API answer has a time limit of its own; a file only per read.
            if url.contains("/api/") {
                req = req.config().timeout_global(Some(JSON_TIMEOUT)).build();
            }
            let resp = req.call().map_err(|e| other(&e))?;
            let status = resp.status().as_u16();
            // Read as UTF-8 when not plain ASCII (zxaaa.net sends `DEMO8/сolor...zip` as it is): escaped below.
            let to = resp.headers().get("location").map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
            match (status, to) {
                (301 | 302 | 303 | 307 | 308, Some(to)) if hops < MAX_HOPS => {
                    hops += 1;
                    url = if to.starts_with('/') { format!("{}{to}", origin(&url)) } else { to };
                }
                _ => break resp,
            }
        };
        let status = resp.status().as_u16();
        let part = split_part(&url).is_some();
        if part && status == 200 {
            return Err(NetError::Other("the site does not give parts of the file".into()));
        }
        if status != if part { 206 } else { 200 } {
            if matches!(status, 429 | 503) {
                let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok());
                return Err(NetError::Busy { status, retry_after });
            }
            return Err(NetError::Status(status));
        }
        // One byte over the limit tells a file that is too large.
        let mut r = resp.body_mut().with_config().limit(max.saturating_add(1)).reader();
        let mut out = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        loop {
            let n = match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                // The body limit hit.
                Err(_) if out.len() as u64 >= max => return Err(NetError::TooLarge),
                Err(e) => return Err(other(&e)),
            };
            out.extend_from_slice(&buf[..n]);
            if out.len() as u64 > max {
                return Err(NetError::TooLarge);
            }
            if !seen(n as u64) {
                return Err(NetError::Stopped);
            }
        }
        Ok(out)
    }

    /// Built without the `net` feature: no network at all.
    #[cfg(not(feature = "net"))]
    fn get(&self, _url: &str, _max: u64, _seen: &mut dyn FnMut(u64) -> bool) -> Result<Vec<u8>, NetError> {
        Err(NetError::Other("this build has no network support".into()))
    }
}

/// An error text for the status line: one line, not too long.
#[cfg_attr(not(feature = "net"), allow(dead_code))]
fn short_error(s: &str) -> String {
    let line = s.lines().next().unwrap_or("").trim();
    let mut out: String = line.chars().filter(|c| !c.is_control()).take(120).collect();
    if out.is_empty() {
        out = "no answer".into();
    }
    out
}

#[cfg(test)]
mod proxy_tests {
    use super::{allowed_host, origin, system_proxy_uri};

    #[test]
    fn dots_in_a_name_are_no_step_up() {
        let item = super::TOSEC_ITEM;
        assert!(allowed_host(&format!("https://archive.org/download/{item}/Games.zip/Cliff%20Richard%20loves%20Rihanna...%20FACT%21.tap")));
        assert!(allowed_host(&format!("https://archive.org/download/{item}/Games.zip/Doors%20...%20The%20Saga.tzx")));
        assert!(!allowed_host(&format!("https://archive.org/download/{item}/../other/x.zip")));
        assert!(!allowed_host(&format!("https://archive.org/download/{item}/%2e%2e/other/x.zip")));
    }

    #[test]
    fn hosts_allowed() {
        assert!(allowed_host("https://vtrd.in/games.php?t=a"));
        assert!(allowed_host("https://zxart.ee/x"));
        for bad in ["http://vtrd.in/", "https://vtrd.in.evil.com/", "https://evil.com/vtrd.in", "https://vtrd.in@evil.com/", "https://vtrd.in:81/"] {
            assert!(!allowed_host(bad), "{bad}");
        }
        assert_eq!(origin("https://vtrd.in/a/b?c"), "https://vtrd.in");
    }

    #[test]
    fn zxdb_hosts_allowed() {
        for ok in [
            "https://github.com/zxdb/ZXDB/raw/master/ZXDB_mysql.sql.zip",
            "https://raw.githubusercontent.com/zxdb/ZXDB/master/ZXDB_mysql.sql.zip",
            "https://zxinfo.dk/media/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
            "https://spectrumcomputing.co.uk/zxdb/sinclair/entries/0002259/x.zip",
            "https://worldofspectrum.org/pub/sinclair/games/h/HeadOverHeels.tzx.zip",
        ] {
            assert!(allowed_host(ok), "{ok}");
        }
        for bad in [
            "http://github.com/zxdb/ZXDB/raw/master/ZXDB_mysql.sql.zip",
            "https://github.com/zxdb/ZXDB/raw/master/other.zip",
            "https://github.com.evil.com/zxdb/ZXDB/raw/master/ZXDB_mysql.sql.zip",
            "https://raw.githubusercontent.com/evil/ZXDB/master/ZXDB_mysql.sql.zip",
            "https://zxinfo.dk/",
            "https://zxinfo.dk/media/../x",
            "https://spectrumcomputing.co.uk/forums/",
            "https://spectrumcomputing.co.uk@evil.com/pub/x",
            "https://worldofspectrum.org:81/pub/x",
            "https://evil.com/pub/sinclair/x.zip",
        ] {
            assert!(!allowed_host(bad), "{bad}");
        }
    }

    #[test]
    fn tosec_hosts_allowed() {
        let item = super::TOSEC_ITEM;
        for ok in [
            format!("https://archive.org/metadata/{item}/files"),
            format!("https://archive.org/download/{item}/Music.zip/"),
            format!("https://archive.org/download/{item}/Games.zip/Games%2FA%2Fa.tap"),
            format!("https://ia800905.us.archive.org/view_archive.php?archive=/27/items/{item}/Music.zip"),
            format!("https://ia600905.us.archive.org/view_archive.php?archive=/27/items/{item}/Music.zip&file=Music%2FA%2Fx"),
            format!("https://ia800905.archive.org/view_archive.php?archive=/27/items/{item}/Music.zip"),
            "https://archive.org/download/Sinclair_ZX81_TOSEC_2012_04_23/Sinclair_ZX81_TOSEC_2012_04_23.zip/".to_string(),
            "https://archive.org/download/Sinclair_QL_TOSEC_2012_04_23/Sinclair_QL_TOSEC_2012_04_23.zip/Sinclair%20QL%20%5BTOSEC%5D%2Fa.zip".to_string(),
            "https://ia600905.us.archive.org/view_archive.php?archive=/27/items/Sinclair_ZX81_TOSEC_2012_04_23/Sinclair_ZX81_TOSEC_2012_04_23.zip".to_string(),
        ] {
            assert!(allowed_host(&ok), "{ok}");
        }
        for bad in [
            format!("http://archive.org/download/{item}/Music.zip/"),
            "https://archive.org/download/other_item/Music.zip/".to_string(),
            "https://archive.org/metadata/other_item/files".to_string(),
            "https://archive.org/download/Sinclair_ZX81_TOSEC_2012_04_23/other.zip/".to_string(),
            format!("https://archive.org/download/{item}/../x"),
            format!("https://archive.org.evil.com/download/{item}/Music.zip/"),
            format!("https://archive.org@evil.com/download/{item}/Music.zip/"),
            format!("https://archive.org:81/download/{item}/Music.zip/"),
            format!("https://evil.com/view_archive.php?archive=/27/items/{item}/Music.zip"),
            format!("https://iaevil.us.archive.org/view_archive.php?archive=/27/items/{item}/Music.zip"),
            format!("https://ia1.us.archive.org.evil.com/view_archive.php?archive=/27/items/{item}/Music.zip"),
            "https://ia800905.us.archive.org/view_archive.php?archive=/27/items/other/Music.zip".to_string(),
            "https://ia800905.us.archive.org/download/x".to_string(),
        ] {
            assert!(!allowed_host(&bad), "{bad}");
        }
    }

    #[test]
    fn qldist_only_in_parts() {
        let zip = crate::zxart::qldist::URL;
        assert_eq!(super::part_url(zip, 10, 5), format!("{zip}#bytes=10-14"));
        for ok in [super::part_url(zip, 0, 100), super::tail_url(zip, 100)] {
            assert!(allowed_host(&ok), "{ok}");
        }
        for bad in [zip.to_string(), format!("{zip}#bytes="), format!("{zip}#bytes=5-"), format!("{zip}#bytes=0-9,20-30"), "https://sinclairql.net/x.zip#bytes=0-9".into()] {
            assert!(!allowed_host(&bad), "{bad}");
        }
    }

    #[test]
    fn zxaaa_hosts_allowed() {
        for ok in ["https://zxaaa.net/DEMA.html", "https://zxaaa.net/DEMO/newmus1.zip", "https://zxaaa.net/ARHIVE/a%20b.zip", "https://ZXAAA.net/"] {
            assert!(allowed_host(ok), "{ok}");
        }
        for bad in [
            "http://zxaaa.net/DEMA.html",
            "https://www.zxaaa.net/DEMA.html",
            "https://zxaaa.net.evil.com/a.zip",
            "https://evil.com/zxaaa.net/a.zip",
            "https://zxaaa.net@evil.com/a.zip",
            "https://zxaaa.net:81/a.zip",
            "https://zxaaa.net/DEMO/../x.zip",
            "https://zxaaa.net/%2e%2e/x.zip",
            "https://zxaaa.netx/a.zip",
            "https://zxaaa.net\\@evil.com/a.zip",
        ] {
            assert!(!allowed_host(bad), "{bad}");
        }
    }

    #[test]
    fn windows_proxy_server_values() {
        // The user's setting: a scheme given already (ureq doubled it).
        assert_eq!(system_proxy_uri("http://127.0.0.1:2080").as_deref(), Some("http://127.0.0.1:2080"));
        assert_eq!(system_proxy_uri("127.0.0.1:2080").as_deref(), Some("http://127.0.0.1:2080"));
        assert_eq!(system_proxy_uri("http=a:1;https=b:2").as_deref(), Some("http://b:2"));
        assert_eq!(system_proxy_uri("ftp=c:3;http=a:1").as_deref(), Some("http://a:1"));
        assert_eq!(system_proxy_uri("socks=s:9").as_deref(), Some("http://s:9"));
        assert_eq!(system_proxy_uri("  "), None);
        assert_eq!(system_proxy_uri("https="), None);
    }
}
