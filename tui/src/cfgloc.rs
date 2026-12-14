//! Where the settings file `sn.toml` is (and what is read when it is not there yet).
//!
//! - Next to the program, when `sn.toml` (or the `config.cfg` of earlier versions)
//!   is there: a portable copy (the Windows zip, `bin\`, the Linux `.tar.gz`).
//! - In a macOS app (`X.app/Contents/MacOS/sn`): `~/Library/Application Support/
//!   Spectrum Navigator/sn.toml`; the signed app is never written. Its
//!   `Contents/Resources/sn.toml` is the template a new file starts from.
//! - Windows, the program's folder not writable (Program Files):
//!   `%APPDATA%\Spectrum Navigator\sn.toml`; writable: next to the program.
//! - Linux and other Unix systems: `$XDG_CONFIG_HOME/spectrum-navigator/sn.toml`
//!   (else `~/.config/...`), the template `/usr/share/spectrum-navigator/sn.toml`.

use std::path::{Path, PathBuf};

/// The settings file.
pub const FILE_NAME: &str = "sn.toml";
/// Its name in earlier versions: read when `sn.toml` is not there, never written.
pub const LEGACY_NAME: &str = "config.cfg";
/// The folder of the user's settings on macOS and Windows.
pub const APP_DIR: &str = "Spectrum Navigator";
/// The folder of the user's settings on Linux (under `~/.config`).
pub const XDG_DIR: &str = "spectrum-navigator";
/// The template the Linux package installs.
pub const SHARE_TEMPLATE: &str = "/usr/share/spectrum-navigator/sn.toml";

/// The settings file, and what is read in its place while it does not exist:
/// the old `config.cfg` of the same place, then the template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigLoc {
    /// Read first, and the only file ever written.
    pub file: PathBuf,
    pub legacy: Option<PathBuf>,
    pub template: Option<PathBuf>,
}

impl ConfigLoc {
    /// Just `file` (tests, a file named on purpose).
    pub fn at(file: impl Into<PathBuf>) -> ConfigLoc {
        ConfigLoc { file: file.into(), legacy: None, template: None }
    }

    /// The file to read now: `file`, else `legacy`, else `template`, whichever exists.
    pub fn source(&self) -> Option<PathBuf> {
        std::iter::once(&self.file).chain(&self.legacy).chain(&self.template).find(|p| p.exists()).cloned()
    }

    /// Where the reason an exit save failed waits for the next start.
    pub fn failure_note(&self) -> PathBuf {
        self.file.with_file_name(format!("{FILE_NAME}.unsaved"))
    }
}

/// The kind of system, for [`resolve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Unix,
}

impl Os {
    pub const THIS: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Unix
    };
}

/// The environment [`resolve`] looks at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    pub home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub appdata: Option<PathBuf>,
}

impl Env {
    /// The real environment (empty and relative values do not count).
    pub fn current() -> Env {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
        Env { home: var("HOME").or_else(|| var("USERPROFILE")), xdg_config_home: var("XDG_CONFIG_HOME"), appdata: var("APPDATA") }
    }
}

/// The `Contents` folder when `dir` is the `Contents/MacOS` of an app.
fn bundle_contents(dir: &Path) -> Option<&Path> {
    let contents = dir.parent()?;
    (dir.file_name()? == "MacOS" && contents.file_name()? == "Contents").then_some(contents)
}

/// Where the settings of a program in folder `exe_dir` are (see the module notes);
/// `exists` and `writable` ask the file system. `None`: an app with no home folder.
pub fn resolve(
    exe_dir: &Path,
    os: Os,
    env: &Env,
    exists: impl Fn(&Path) -> bool,
    writable: impl Fn(&Path) -> bool,
) -> Option<ConfigLoc> {
    if let Some(contents) = bundle_contents(exe_dir) {
        let res = contents.join("Resources");
        let home = env.home.as_ref()?;
        return Some(ConfigLoc {
            file: home.join("Library").join("Application Support").join(APP_DIR).join(FILE_NAME),
            legacy: Some(res.join(LEGACY_NAME)),
            template: Some(res.join(FILE_NAME)),
        });
    }
    let here = ConfigLoc { file: exe_dir.join(FILE_NAME), legacy: Some(exe_dir.join(LEGACY_NAME)), template: None };
    if exists(&here.file) || here.legacy.as_deref().is_some_and(&exists) {
        return Some(here);
    }
    match os {
        Os::Windows if writable(exe_dir) => Some(here),
        Os::Windows => match &env.appdata {
            Some(a) => Some(ConfigLoc::at(a.join(APP_DIR).join(FILE_NAME))),
            None => Some(here),
        },
        Os::Mac | Os::Unix => {
            let base = env.xdg_config_home.clone().or_else(|| env.home.as_ref().map(|h| h.join(".config")));
            match base {
                Some(b) => Some(ConfigLoc {
                    file: b.join(XDG_DIR).join(FILE_NAME),
                    legacy: None,
                    template: Some(PathBuf::from(SHARE_TEMPLATE)),
                }),
                None => Some(here),
            }
        }
    }
}

/// Whether a file can be made in folder `dir` (tried, then removed).
pub fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".sn-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// The settings of the running program (`None`: its path is unknown).
pub fn locate() -> Option<ConfigLoc> {
    let exe = std::env::current_exe().ok()?;
    resolve(exe.parent()?, Os::THIS, &Env::current(), Path::exists, dir_writable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            home: Some(PathBuf::from("/home/u")),
            xdg_config_home: None,
            appdata: Some(PathBuf::from("C:/Users/u/AppData/Roaming")),
        }
    }

    #[test]
    fn mac_app_writes_to_application_support_and_reads_its_template() {
        let dir = Path::new("/Applications/Spectrum Navigator.app/Contents/MacOS");
        let l = resolve(dir, Os::Mac, &env(), |_| true, |_| true).unwrap();
        assert_eq!(l.file, Path::new("/home/u/Library/Application Support/Spectrum Navigator/sn.toml"));
        let res = Path::new("/Applications/Spectrum Navigator.app/Contents/Resources");
        assert_eq!(l.template.as_deref(), Some(res.join("sn.toml").as_path()));
        assert_eq!(l.legacy.as_deref(), Some(res.join("config.cfg").as_path()));
        assert_eq!(resolve(dir, Os::Mac, &Env::default(), |_| true, |_| true), None);
    }

    #[test]
    fn a_file_next_to_the_program_is_a_portable_copy() {
        let dir = Path::new("/opt/sn");
        let here = |name: &'static str| move |p: &Path| p == Path::new("/opt/sn").join(name);
        for name in ["sn.toml", "config.cfg"] {
            let l = resolve(dir, Os::Unix, &env(), here(name), |_| false).unwrap();
            assert_eq!((l.file.as_path(), l.legacy.as_deref()), (dir.join("sn.toml").as_path(), Some(dir.join("config.cfg").as_path())));
            let l = resolve(dir, Os::Windows, &env(), here(name), |_| false).unwrap();
            assert_eq!(l.file, dir.join("sn.toml"));
        }
    }

    #[test]
    fn unix_install_uses_xdg_and_the_shared_template() {
        let l = resolve(Path::new("/usr/bin"), Os::Unix, &env(), |_| false, |_| false).unwrap();
        assert_eq!(l.file, Path::new("/home/u/.config/spectrum-navigator/sn.toml"));
        assert_eq!(l.template.as_deref(), Some(Path::new(SHARE_TEMPLATE)));
        let e = Env { xdg_config_home: Some(PathBuf::from("/x/cfg")), ..env() };
        let l = resolve(Path::new("/usr/bin"), Os::Unix, &e, |_| false, |_| false).unwrap();
        assert_eq!(l.file, Path::new("/x/cfg/spectrum-navigator/sn.toml"));
    }

    #[test]
    fn windows_program_files_uses_appdata() {
        let dir = Path::new("C:/Program Files/Spectrum Navigator");
        let l = resolve(dir, Os::Windows, &env(), |_| false, |_| false).unwrap();
        assert_eq!(l, ConfigLoc::at(Path::new("C:/Users/u/AppData/Roaming/Spectrum Navigator/sn.toml")));
        let l = resolve(dir, Os::Windows, &env(), |_| false, |_| true).unwrap();
        assert_eq!(l.file, dir.join("sn.toml"));
    }
}
