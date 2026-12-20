//! `RUA.exe --launch <system> <emulator> <game>`: what EmulationStation runs
//! for a game in an add-on system (see `generator::launch_command`). It looks
//! the emulator up in the system's launch table, `user\rua\launch\<system>.json`,
//! starts it with the game and waits, so ES knows when the game has ended.
//!
//! The table is a file on disk, so everything in it is checked again here as
//! strictly as the manifest it came from.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::manifest::{is_file_name, is_safe_rel_path, is_system_id, ROM_ARG};
use crate::retrobat::RetroBatPaths;

/// `user\rua\launch\<system>.json`, written when an add-on is installed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchTable {
    pub addon_id: String,
    pub system_id: String,
    pub version: String,
    /// The default emulator first.
    pub emulators: Vec<LaunchEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchEntry {
    pub id: String,
    pub emulator_dir: String,
    pub executable: String,
    pub args: Vec<String>,
    /// The emulator's portable data folder inside its own, if it has one.
    #[serde(default)]
    pub data_dir: Option<String>,
}

#[derive(Debug, Error)]
pub enum LaunchError {
    #[error("usage: RUA.exe --launch <system> [<emulator>] <game>")]
    Usage,
    #[error("RUA.exe isn't in a RetroBat's emulators\\rua folder, and RUA_RETROBAT isn't set")]
    NoRetroBat,
    #[error("no add-on system \"{0}\"")]
    BadSystem(String),
    #[error("can't read {path}: {reason}")]
    Table { path: String, reason: String },
    #[error("{path} has no emulators")]
    Empty { path: String },
    #[error("unsafe {field} in the launch table: {value}")]
    Unsafe { field: &'static str, value: String },
    #[error("{0} isn't installed")]
    Missing(String),
    #[error("couldn't start {path}: {reason}")]
    Start { path: String, reason: String },
}

/// One game launch, resolved from the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub emulator_id: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
    pub data_dir: Option<PathBuf>,
}

/// The arguments after `--launch`: system, emulator (may be left out or
/// empty: the default) and game.
pub fn parse_args(args: &[String]) -> Result<(String, String, String), LaunchError> {
    match args {
        [system, rom] => Ok((system.clone(), String::new(), rom.clone())),
        [system, emulator, rom] => Ok((system.clone(), emulator.clone(), rom.clone())),
        _ => Err(LaunchError::Usage),
    }
}

/// Works out what to run for `rom` with `emulator` (the default when empty
/// or not in the table, such as an emulator an update removed).
pub fn resolve(paths: &RetroBatPaths, system: &str, emulator: &str, rom: &str) -> Result<Launch, LaunchError> {
    if !is_system_id(system) {
        return Err(LaunchError::BadSystem(system.to_string()));
    }
    let table_path = paths.launch_table(system);
    let shown = table_path.display().to_string();
    let json = fs::read_to_string(&table_path).map_err(|e| LaunchError::Table {
        path: shown.clone(),
        reason: e.to_string(),
    })?;
    let table: LaunchTable = serde_json::from_str(&json).map_err(|e| LaunchError::Table {
        path: shown.clone(),
        reason: e.to_string(),
    })?;
    if !table.system_id.eq_ignore_ascii_case(system) {
        return Err(LaunchError::Table { path: shown, reason: format!("it is for \"{}\"", table.system_id) });
    }
    let entry = table
        .emulators
        .iter()
        .find(|e| !emulator.is_empty() && e.id.eq_ignore_ascii_case(emulator))
        .or(table.emulators.first())
        .ok_or(LaunchError::Empty { path: shown })?;

    let unsafe_ = |field: &'static str, value: &str| LaunchError::Unsafe { field, value: value.to_string() };
    if !entry.emulator_dir.starts_with("emulators/") || !is_safe_rel_path(&entry.emulator_dir) {
        return Err(unsafe_("emulatorDir", &entry.emulator_dir));
    }
    if !is_file_name(&entry.executable) {
        return Err(unsafe_("executable", &entry.executable));
    }
    if let Some(data) = &entry.data_dir {
        if !is_safe_rel_path(data) {
            return Err(unsafe_("dataDir", data));
        }
    }
    if entry.args.iter().filter(|a| a.contains(ROM_ARG)).count() != 1
        || entry.args.iter().any(|a| a.chars().any(char::is_control))
    {
        return Err(unsafe_("args", &entry.args.join(" ")));
    }

    let working_dir = paths.rel(&entry.emulator_dir);
    Ok(Launch {
        emulator_id: entry.id.clone(),
        program: working_dir.join(&entry.executable),
        args: entry.args.iter().map(|a| a.replace(ROM_ARG, rom)).collect(),
        working_dir,
        data_dir: entry.data_dir.as_ref().map(|d| paths.rel(&format!("{}/{d}", entry.emulator_dir))),
    })
}

/// Starts the launch and waits for the emulator to close. Returns its exit code.
pub fn run(launch: &Launch) -> Result<i32, LaunchError> {
    if !launch.program.is_file() {
        return Err(LaunchError::Missing(launch.program.display().to_string()));
    }
    let start = |e: std::io::Error| LaunchError::Start {
        path: launch.program.display().to_string(),
        reason: e.to_string(),
    };
    // The emulator only runs portable while its data folder exists
    if let Some(data) = &launch.data_dir {
        fs::create_dir_all(data).map_err(start)?;
    }
    let status = Command::new(&launch.program)
        .args(&launch.args)
        .current_dir(&launch.working_dir)
        .status()
        .map_err(start)?;
    Ok(status.code().unwrap_or(1))
}

/// `RUA.exe --launch ...`, from `main`. RUA has no console, so a failure goes
/// to `user\rua\launch\last-error.log` and the exit code is 1.
pub fn run_from_env() -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let root = std::env::var_os("RUA_RETROBAT")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| crate::portable::retrobat_root_from_exe(&std::env::current_exe().ok()?));
    let Some(root) = root else {
        return 1;
    };
    let paths = RetroBatPaths::new(root);
    let result = parse_args(&args)
        .and_then(|(system, emulator, rom)| resolve(&paths, &system, &emulator, &rom))
        .and_then(|launch| run(&launch));
    match result {
        Ok(code) => code,
        Err(e) => {
            log_error(&paths, &args, &e);
            1
        }
    }
}

fn log_error(paths: &RetroBatPaths, args: &[String], err: &LaunchError) {
    let dir = paths.launch_dir();
    if fs::create_dir_all(&dir).is_ok() {
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!("[unix time {when}] RUA.exe --launch {}\r\n{err}\r\n", args.join(" "));
        let _ = fs::write(dir.join("last-error.log"), line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_retrobat(tag: &str, table: &str) -> RetroBatPaths {
        let root = std::env::temp_dir().join(format!("rua-launch-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = RetroBatPaths::new(&root);
        fs::create_dir_all(paths.launch_dir()).unwrap();
        fs::write(paths.launch_table("switch2"), table).unwrap();
        paths
    }

    const TABLE: &str = r#"{
      "addonId": "switch2", "systemId": "switch2", "version": "0.1.0",
      "emulators": [
        { "id": "eglantine", "emulatorDir": "emulators/eglantine", "executable": "eglantine.exe",
          "args": ["{rom}"] },
        { "id": "lichii", "emulatorDir": "emulators/lichii", "executable": "lichii.exe",
          "args": ["-f", "-g", "{rom}"], "dataDir": "user" }
      ]
    }"#;

    #[test]
    fn picks_the_emulator_es_asked_for() {
        let paths = fake_retrobat("pick", TABLE);
        let rom = r"C:\RetroBat\roms\switch2\Some Game.xci";
        let l = resolve(&paths, "switch2", "lichii", rom).unwrap();
        assert_eq!(l.emulator_id, "lichii");
        assert_eq!(l.program, paths.rel("emulators/lichii/lichii.exe"));
        assert_eq!(l.args, ["-f", "-g", rom]);
        assert_eq!(l.working_dir, paths.rel("emulators/lichii"));
        assert_eq!(l.data_dir, Some(paths.rel("emulators/lichii/user")));
        assert_eq!(resolve(&paths, "switch2", "eglantine", "g.xci").unwrap().data_dir, None);
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn falls_back_to_the_default() {
        let paths = fake_retrobat("default", TABLE);
        for asked in ["", "removed-emu", "eglantine"] {
            assert_eq!(resolve(&paths, "switch2", asked, "g.xci").unwrap().emulator_id, "eglantine", "{asked}");
        }
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn refuses_an_edited_table_that_leaves_retrobat() {
        let paths = fake_retrobat("unsafe", &TABLE.replace("emulators/lichii\"", "emulators/../../Windows\""));
        assert!(matches!(resolve(&paths, "switch2", "lichii", "g.xci"), Err(LaunchError::Unsafe { .. })));
        assert!(matches!(resolve(&paths, "..\\x", "lichii", "g.xci"), Err(LaunchError::BadSystem(_))));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn says_when_the_emulator_is_not_installed() {
        let paths = fake_retrobat("missing", TABLE);
        let l = resolve(&paths, "switch2", "lichii", "g.xci").unwrap();
        assert!(matches!(run(&l), Err(LaunchError::Missing(_))));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn reads_es_arguments() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&s(&["switch2", "lichii", "g.xci"])).unwrap().1, "lichii");
        assert_eq!(parse_args(&s(&["switch2", "g.xci"])).unwrap().1, "");
        assert!(parse_args(&s(&["switch2"])).is_err());
    }
}
