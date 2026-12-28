//! What's running from the RetroBat folder. RUA doesn't change an emulator
//! while it's open, and after adding or removing a system it asks a running
//! EmulationStation to reload its systems through ES's local web API, so the
//! change shows without restarting RetroBat.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;

/// EmulationStation's local API (RetroBat 8.x, `http://127.0.0.1:1234`).
const ES_API: &str = "http://127.0.0.1:1234";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningStatus {
    /// This RetroBat's EmulationStation is open.
    pub emulation_station: bool,
    /// Programs open from the add-on's emulator folders (`eden.exe`).
    pub emulators: Vec<String>,
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Every running program's path.
fn running_programs() -> Vec<PathBuf> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    sys.processes().values().filter_map(|p| p.exe().map(Path::to_path_buf)).collect()
}

/// One running program.
#[derive(Debug, Clone)]
pub struct Process {
    pub pid: u32,
    /// 0 if Windows doesn't say.
    pub parent: u32,
    pub name: String,
    pub exe: Option<PathBuf>,
    /// Unix time.
    pub started: u64,
}

pub fn processes() -> Vec<Process> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    sys.processes()
        .values()
        .map(|p| Process {
            pid: p.pid().as_u32(),
            parent: p.parent().map_or(0, |p| p.as_u32()),
            name: p.name().to_string_lossy().into_owned(),
            exe: p.exe().map(Path::to_path_buf),
            started: p.start_time(),
        })
        .collect()
}

/// This RetroBat's EmulationStation, if it's open.
pub fn emulation_station_pid(paths: &RetroBatPaths, all: &[Process]) -> Option<u32> {
    let es = lower(&paths.root.join("emulationstation").join("emulationstation.exe"));
    all.iter().find(|p| p.exe.as_deref().is_some_and(|e| lower(e) == es)).map(|p| p.pid)
}

/// What ES's API says about the game being played.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGame {
    pub path: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub system_name: String,
    /// Addresses on ES's API, for `es_file`.
    pub thumbnail: Option<String>,
    pub image: Option<String>,
    pub manual: Option<String>,
    pub map: Option<String>,
}

/// The name ES shows for a system: "Nintendo Switch 2" for `switch2`.
pub fn system_full_name(system: &str) -> Option<String> {
    if !system.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c)) {
        return None;
    }
    let bytes = es_file(&format!("/systems/{system}")).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    json.get("fullname")?.as_str().filter(|n| !n.is_empty()).map(str::to_string)
}

/// A game's picture or manual, from ES's API.
pub fn es_file(address: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if !address.starts_with('/') {
        return Err("not an address of ES's API".into());
    }
    let reply = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build()
        .get(&format!("{ES_API}{address}"))
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    // Scanned manuals are large; anything above this isn't one
    reply.into_reader().take(300 << 20).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.is_empty() { Err("the file is missing".into()) } else { Ok(bytes) }
}

/// The game EmulationStation is running, None if there isn't one. An error
/// if ES doesn't answer.
pub fn running_game() -> Result<Option<RunningGame>, String> {
    let reply = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(3))
        .build()
        .get(&format!("{ES_API}/runningGame"))
        .call()
        .map_err(|e| e.to_string())?;
    // 201: no game
    if reply.status() != 200 {
        return Ok(None);
    }
    reply.into_json().map(Some).map_err(|e| e.to_string())
}

/// The programs in `programs` that are inside one of `dirs`.
pub fn inside(programs: &[PathBuf], dirs: &[PathBuf]) -> Vec<String> {
    let dirs: Vec<String> = dirs.iter().map(|d| format!("{}\\", lower(d).trim_end_matches('\\'))).collect();
    let mut found: Vec<String> = programs
        .iter()
        .filter(|p| {
            let p = lower(p);
            dirs.iter().any(|d| p.starts_with(d))
        })
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    found.sort();
    found.dedup();
    found
}

pub fn status(paths: &RetroBatPaths, manifest: Option<&AddonManifest>) -> RunningStatus {
    let programs = running_programs();
    let es = paths.root.join("emulationstation").join("emulationstation.exe");
    let emulators = manifest
        .map(|m| inside(&programs, &m.retrobat.emulators.iter().map(|e| paths.emulator_dir(e)).collect::<Vec<_>>()))
        .unwrap_or_default();
    RunningStatus { emulation_station: programs.iter().any(|p| lower(p) == lower(&es)), emulators }
}

/// Asks this RetroBat's EmulationStation, if it's open, to reload its
/// systems and games. Returns whether it was asked.
pub fn reload_emulation_station(paths: &RetroBatPaths) -> bool {
    if !status(paths, None).emulation_station {
        return false;
    }
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build()
        .get(&format!("{ES_API}/reloadgames"))
        .call()
        .is_ok()
}

/// Asks the windows of a process to close (WM_CLOSE), as clicking their X.
#[cfg(windows)]
pub fn close_windows_of(pid: u32) {
    type Hwnd = *mut std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(f: extern "system" fn(Hwnd, isize) -> i32, data: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn PostMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> i32;
    }
    const WM_CLOSE: u32 = 0x0010;
    extern "system" fn each(hwnd: Hwnd, data: isize) -> i32 {
        let mut owner = 0u32;
        // SAFETY: plain Win32 calls on a window handle EnumWindows gave
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == data as u32 {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    // SAFETY: the callback only reads its arguments
    unsafe {
        EnumWindows(each, pid as isize);
    }
}

#[cfg(not(windows))]
pub fn close_windows_of(_pid: u32) {}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_inside_folders() {
        let programs = [
            PathBuf::from(r"C:\RetroBat\emulators\eden\eden.exe"),
            PathBuf::from(r"C:\RetroBat\emulators\edenx\other.exe"),
            PathBuf::from(r"C:\RetroBat\emulators\Ryujinx\publish\Ryujinx.exe"),
            PathBuf::from(r"C:\Windows\explorer.exe"),
        ];
        let dirs = [PathBuf::from(r"C:\RetroBat\emulators\eden"), PathBuf::from("C:/RetroBat/emulators/ryujinx")];
        assert_eq!(inside(&programs, &dirs), ["Ryujinx.exe", "eden.exe"]);
    }

    #[test]
    fn this_test_is_running() {
        let me = std::env::current_exe().unwrap();
        assert!(!inside(&running_programs(), &[me.parent().unwrap().to_path_buf()]).is_empty());
    }
}
