//! Run in emulator (Shift+Enter): the program of `[emulator]` in `sn.toml`
//! started on the file under the cursor and left running on its own.

use std::path::Path;
use std::process::Command;

use crate::config::Emulator;

pub const NOT_SET: &str = "No emulator set: add [emulator] command to sn.toml";
pub const COPY_FIRST: &str = "Copy the image to a PC folder to run it";

/// The program and its arguments for `file`: the command of its extension
/// (`[emulator.ext]`) or the general one, every `%f` in the arguments replaced
/// by the file's full path. `None`: no command is set.
pub fn command_for(emu: &Emulator, file: &Path) -> Option<(String, Vec<String>)> {
    let ext = file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let program = emu.ext.get(&ext).or(emu.command.as_ref()).filter(|c| !c.trim().is_empty())?;
    let path = file.to_string_lossy();
    Some((program.clone(), emu.args.iter().map(|a| a.replace("%f", &path)).collect()))
}

/// Starts `program` with `args` and does not wait for it.
pub fn spawn(program: &str, args: &[String]) -> Result<(), String> {
    let mut c = Command::new(program);
    c.args(args);
    if let Some(dir) = Path::new(program).parent().filter(|d| d.is_dir()) {
        // Emulators look for their ROMs and settings beside themselves.
        c.current_dir(dir);
    }
    c.spawn().map(drop).map_err(|e| format!("Cannot run {program}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn emu(command: Option<&str>, args: &[&str], ext: &[(&str, &str)]) -> Emulator {
        Emulator {
            command: command.map(str::to_string),
            args: args.iter().map(|a| a.to_string()).collect(),
            ext: ext.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>(),
        }
    }

    #[test]
    fn percent_f_is_the_full_path() {
        let e = emu(Some("unreal"), &["--load", "%f", "-x"], &[]);
        let (p, a) = command_for(&e, Path::new("/zx/a b/game.trd")).unwrap();
        assert_eq!(p, "unreal");
        assert_eq!(a, ["--load", "/zx/a b/game.trd", "-x"]);
        // Part of an argument, and twice.
        let e = emu(Some("x"), &["/disk=%f", "%f%f"], &[]);
        let a = command_for(&e, Path::new("f.trd")).unwrap().1;
        assert_eq!(a, ["/disk=f.trd", "f.trdf.trd"]);
    }

    #[test]
    fn extension_overrides_the_command_and_not_set_is_none() {
        let e = emu(Some("general"), &["%f"], &[("nex", "cspect")]);
        assert_eq!(command_for(&e, Path::new("a.NEX")).unwrap().0, "cspect");
        assert_eq!(command_for(&e, Path::new("a.trd")).unwrap().0, "general");
        assert_eq!(command_for(&e, Path::new("noext")).unwrap().0, "general");
        let only_ext = emu(None, &["%f"], &[("nex", "cspect")]);
        assert_eq!(command_for(&only_ext, Path::new("a.nex")).unwrap().0, "cspect");
        assert_eq!(command_for(&only_ext, Path::new("a.trd")), None);
        assert_eq!(command_for(&emu(None, &["%f"], &[]), Path::new("a.trd")), None);
        assert_eq!(command_for(&emu(Some("  "), &["%f"], &[]), Path::new("a.trd")), None);
    }
}
