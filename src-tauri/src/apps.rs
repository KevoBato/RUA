//! Apps rather than emulators: media players such as Stremio and Nuvio. An
//! app has no games, so RUA puts one entry for it in its system's roms folder
//! (`roms\medias\stremio.app`) and gamelist, and EmulationStation opens the
//! app from there. Add-ons can share the system: Stremio and Nuvio are both in
//! `medias`, a name some themes have art for. It keeps its data in its own folder instead of
//! the Windows user's, starts full screen, and closes on Select + Start.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::generator::escape_xml;
use crate::manifest::{AddonManifest, EmulatorSpec};
use crate::retrobat::RetroBatPaths;

/// The file type of an app's entry in its roms folder.
pub const APP_EXT: &str = ".app";

/// The picture for an app's entry, from RUA's own screenshots.
fn picture(app_id: &str) -> Option<&'static [u8]> {
    match app_id {
        "nuvio" => Some(include_bytes!("../../ui/shots/nuvio.jpg")),
        "stremio" => Some(include_bytes!("../../ui/shots/stremio.jpg")),
        _ => None,
    }
}

struct Entry {
    dir: PathBuf,
    file: PathBuf,
    gamelist: PathBuf,
    picture: PathBuf,
}

fn entry(paths: &RetroBatPaths, manifest: &AddonManifest, app: &EmulatorSpec) -> Entry {
    let dir = paths.roms_dir(&manifest.retrobat.system_id);
    Entry {
        file: dir.join(format!("{}{APP_EXT}", app.id)),
        gamelist: dir.join("gamelist.xml"),
        picture: dir.join("images").join(format!("{}.jpg", app.id)),
        dir,
    }
}

const EMPTY_GAMELIST: &str = "<?xml version=\"1.0\"?>\n<gameList>\n</gameList>\n";

fn listed(manifest: &AddonManifest, app: &EmulatorSpec) -> String {
    let image = picture(&app.id).map(|_| format!("\t\t<image>./images/{}.jpg</image>\n", app.id)).unwrap_or_default();
    format!(
        "\t<game>\n\t\t<path>./{}{APP_EXT}</path>\n\t\t<name>{}</name>\n\t\t<desc>{}</desc>\n{image}\t</game>\n",
        app.id,
        escape_xml(&app.name),
        escape_xml(manifest.description.as_deref().unwrap_or(""))
    )
}

/// Where an app's `<game>` is in a gamelist, whole lines.
fn find_listed(list: &str, app_id: &str) -> Option<std::ops::Range<usize>> {
    let path = list.find(&format!("<path>./{app_id}{APP_EXT}</path>"))?;
    let start = list[..path].rfind("<game").filter(|&s| !list[s..path].contains("</game>"))?;
    let start = list[..start].rfind('\n').map_or(start, |n| if list[n..start].trim().is_empty() { n + 1 } else { start });
    let end = path + list[path..].find("</game>")? + "</game>".len();
    let end = end + (list[end..].len() - list[end..].trim_start_matches(['\r', '\n']).len());
    Some(start..end)
}

/// Adds the entries EmulationStation shows for an add-on's apps, next to
/// those of other add-ons in the same system. One that's listed already
/// stays: EmulationStation keeps play counts and edits in it.
pub fn add_entries(paths: &RetroBatPaths, manifest: &AddonManifest) -> io::Result<()> {
    for app in manifest.retrobat.emulators.iter().filter(|e| e.app.is_some()) {
        let e = entry(paths, manifest, app);
        fs::create_dir_all(&e.dir)?;
        fs::write(&e.file, format!("{} opens from here. RUA made this file.\r\n", app.name))?;
        if let Some(bytes) = picture(&app.id) {
            fs::create_dir_all(e.dir.join("images"))?;
            fs::write(&e.picture, bytes)?;
        }
        let mut list = match fs::read_to_string(&e.gamelist) {
            Ok(list) => list,
            Err(err) if err.kind() == io::ErrorKind::NotFound => EMPTY_GAMELIST.to_string(),
            Err(err) => return Err(err),
        };
        if find_listed(&list, &app.id).is_none() {
            // ES writes an empty list as <gameList />
            let Some(at) = list.rfind("</gameList>").or_else(|| {
                list = EMPTY_GAMELIST.to_string();
                list.rfind("</gameList>")
            }) else { continue };
            list.insert_str(at, &listed(manifest, app));
            fs::write(&e.gamelist, list)?;
        }
    }
    Ok(())
}

/// Takes the entries away again, and the roms folder when nothing else is in it.
pub fn remove_entries(paths: &RetroBatPaths, manifest: &AddonManifest) {
    for app in manifest.retrobat.emulators.iter().filter(|e| e.app.is_some()) {
        let e = entry(paths, manifest, app);
        let _ = fs::remove_file(&e.file);
        let _ = fs::remove_file(&e.picture);
        if let Ok(mut list) = fs::read_to_string(&e.gamelist) {
            if let Some(at) = find_listed(&list, &app.id) {
                list.replace_range(at, "");
            }
            let _ = if list.contains("<game>") || list.contains("<game ") {
                fs::write(&e.gamelist, list)
            } else {
                fs::remove_file(&e.gamelist)
            };
        }
        let _ = fs::remove_dir(e.dir.join("images"));
        let _ = fs::remove_dir(&e.dir);
    }
}

/// The Media system's logos for Carbon, RetroBat's own theme, which has none
/// for it: in grey, and in white for the theme's dark looks.
const CARBON_LOGOS: [(&str, &str); 2] =
    [("medias.svg", include_str!("../art/medias.svg")), ("medias-w.svg", include_str!("../art/medias-w.svg"))];

/// Keeps the Media logos in Carbon while a media app is installed, and takes
/// them away after the last one. A theme update can remove them, so RUA calls
/// this whenever it starts. A logo there that isn't RUA's (the theme's own,
/// one day) stays as it is, and without Carbon there's nothing to do.
pub fn keep_theme_logos(paths: &RetroBatPaths, installed: &crate::install::InstalledState) -> io::Result<()> {
    let logos = paths.es_dir().join("themes").join("es-theme-carbon").join("art").join("logos");
    if !logos.is_dir() {
        return Ok(());
    }
    let wanted = installed.addons.iter().any(|a| a.manifest.is_app() && a.manifest.retrobat.system_id == "medias");
    for (name, svg) in CARBON_LOGOS {
        let file = logos.join(name);
        let there = file.exists();
        if there && !crate::retrobat::is_rua_file(&file) {
            continue;
        }
        if !wanted {
            if there {
                fs::remove_file(&file)?;
            }
        } else if !fs::read_to_string(&file).is_ok_and(|have| have == svg) {
            fs::write(&file, svg)?;
        }
    }
    Ok(())
}

/// [`keep_theme_logos`] when RUA starts. A logo isn't worth an error there.
pub fn restore_theme_logos(paths: &RetroBatPaths) {
    if let Ok(installed) = crate::install::load_installed(paths) {
        let _ = keep_theme_logos(paths, &installed);
    }
}

/// Where an app is told to keep its data: these stand in for the Windows
/// user's own folders, inside the app's data folder.
pub fn environment(data: &Path) -> [(&'static str, PathBuf); 3] {
    [
        ("APPDATA", data.join("Roaming")),
        ("LOCALAPPDATA", data.join("Local")),
        ("WEBVIEW2_USER_DATA_FOLDER", data.join("WebView2")),
    ]
}

/// A process and everything it started: Nuvio's window belongs to a second
/// Nuvio.exe that the first one starts.
pub fn tree(root: u32, all: &[crate::running::Process]) -> Vec<u32> {
    let mut found = vec![root];
    let mut i = 0;
    while i < found.len() {
        let parent = found[i];
        // Windows reuses process ids: something older than its "parent" was
        // started by an earlier process that had the same id
        let since = all.iter().find(|p| p.pid == parent).map_or(0, |p| p.started);
        for p in all {
            if p.parent == parent && p.started >= since && !found.contains(&p.pid) {
                found.push(p.pid);
            }
        }
        i += 1;
    }
    found
}

/// Ends an app and everything it started, the first process last.
pub fn end_tree(root: u32) {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    for pid in tree(root, &crate::running::processes()).into_iter().rev() {
        if let Some(p) = sys.process(sysinfo::Pid::from_u32(pid)) {
            p.kill();
        }
    }
}

/// How long an app may go without a window before it counts as closed. Some
/// hide to the notification area instead of quitting, and EmulationStation
/// would wait for them forever.
const HIDDEN_MS: u64 = 4000;

/// How long after its window opens an app is still put in front.
#[cfg(windows)]
const OPENING_MS: u64 = 8000;

/// Looks after a running app until `closed`: makes its window full screen when
/// it opens, and ends the app once its windows are gone.
#[cfg(windows)]
pub fn look_after(root: u32, fullscreen: bool, closed: &dyn Fn() -> bool) {
    use std::time::{Duration, Instant};
    let mut done: Vec<isize> = Vec::new();
    let mut last_seen: Option<Instant> = None;
    let mut opened: Option<Instant> = None;
    while !closed() {
        let pids = tree(root, &crate::running::processes());
        let windows = win::main_windows(&pids);
        if !windows.is_empty() {
            last_seen = Some(Instant::now());
        }
        if fullscreen && done.is_empty() {
            for &w in &windows {
                win::fill_screen(w);
                done.push(w);
            }
        }
        // Windows can refuse to put an app in front, or EmulationStation takes
        // the keyboard back: ask again while the app is opening
        if let Some(&w) = windows.first() {
            if opened.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(OPENING_MS) && !win::in_front(&pids) {
                win::bring_to_front(w);
            }
        }
        if last_seen.is_some_and(|t| t.elapsed() > Duration::from_millis(HIDDEN_MS)) {
            end_tree(root);
            return;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

#[cfg(not(windows))]
pub fn look_after(_root: u32, _fullscreen: bool, _closed: &dyn Fn() -> bool) {}

#[cfg(windows)]
mod win {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// The visible windows of `pids` large enough to be an app's own.
    pub fn main_windows(pids: &[u32]) -> Vec<isize> {
        struct Search<'a> {
            pids: &'a [u32],
            found: Vec<isize>,
        }
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
            // SAFETY: `data` is the Search below, alive for the whole EnumWindows call
            let search = unsafe { &mut *(data.0 as *mut Search) };
            let mut owner = 0u32;
            let mut r = RECT::default();
            unsafe {
                GetWindowThreadProcessId(hwnd, Some(&mut owner));
                if search.pids.contains(&owner) && IsWindowVisible(hwnd).as_bool() {
                    let minimized = IsIconic(hwnd).as_bool();
                    let _ = GetWindowRect(hwnd, &mut r);
                    if minimized || (r.right - r.left >= 300 && r.bottom - r.top >= 200) {
                        search.found.push(hwnd.0 as isize);
                    }
                }
            }
            true.into()
        }
        let mut search = Search { pids, found: Vec::new() };
        // SAFETY: the callback only uses `search` during this call
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut search as *mut Search as isize));
        }
        search.found
    }

    /// Takes a window's frame off and fits it to its screen.
    pub fn fill_screen(window: isize) {
        let hwnd = HWND(window as *mut _);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: plain Win32 calls on a window handle EnumWindows gave
        unsafe {
            if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
                return;
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let frame = (WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE).0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style & !frame);
            let r = info.rcMonitor;
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
        }
    }

    /// Whether one of `pids` has the keyboard.
    pub fn in_front(pids: &[u32]) -> bool {
        let mut owner = 0u32;
        // SAFETY: plain Win32 calls
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
        pids.contains(&owner)
    }

    pub fn bring_to_front(window: isize) {
        crate::center::overlay::bring_to_front(HWND(window as *mut _));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::running::Process;

    #[test]
    fn carbon_has_the_media_logo_while_an_app_is_installed() {
        use crate::install::{InstalledAddon, InstalledState};
        let root = std::env::temp_dir().join(format!("rua-logos-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = RetroBatPaths::new(&root);
        let manifest: AddonManifest = serde_json::from_str(include_str!("../../manifests/stremio.manifest.json")).unwrap();
        let mut with = InstalledState::default();
        with.addons.push(InstalledAddon { manifest, installed_at: 0, emulators: Vec::new() });
        let logos = paths.es_dir().join("themes").join("es-theme-carbon").join("art").join("logos");
        keep_theme_logos(&paths, &with).unwrap();
        assert!(!logos.exists(), "no Carbon, no folder");
        fs::create_dir_all(&logos).unwrap();
        keep_theme_logos(&paths, &with).unwrap();
        assert!(logos.join("medias.svg").exists() && logos.join("medias-w.svg").exists());
        // The theme gets one of its own: that one stays
        fs::write(logos.join("medias.svg"), "<svg/>").unwrap();
        keep_theme_logos(&paths, &with).unwrap();
        keep_theme_logos(&paths, &InstalledState::default()).unwrap();
        assert_eq!(fs::read_to_string(logos.join("medias.svg")).unwrap(), "<svg/>");
        assert!(!logos.join("medias-w.svg").exists());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn two_apps_share_a_system() {
        let load = |json: &str| -> AddonManifest { serde_json::from_str(json).unwrap() };
        let stremio = load(include_str!("../../manifests/stremio.manifest.json"));
        let nuvio = load(include_str!("../../manifests/nuvio.manifest.json"));
        let root = std::env::temp_dir().join(format!("rua-apps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = RetroBatPaths::new(&root);
        let dir = paths.roms_dir("medias");
        let list = || fs::read_to_string(dir.join("gamelist.xml")).unwrap();
        add_entries(&paths, &stremio).unwrap();
        // As EmulationStation leaves it after opening the app
        let played = list().replace("\t</game>", "\t\t<playcount>3</playcount>\n\t</game>");
        fs::write(dir.join("gamelist.xml"), played).unwrap();
        add_entries(&paths, &nuvio).unwrap();
        add_entries(&paths, &stremio).unwrap();
        assert_eq!(list().matches("<game>").count(), 2, "{}", list());
        remove_entries(&paths, &nuvio);
        assert!(list().contains("stremio.app") && list().contains("<playcount>3") && !list().contains("nuvio"), "{}", list());
        assert!(dir.join("stremio.app").exists() && !dir.join("nuvio.app").exists());
        remove_entries(&paths, &stremio);
        assert!(!dir.exists());
        fs::remove_dir_all(&root).ok();

        // Both in one system file and launch table, whichever is written last
        for m in [&stremio, &nuvio] {
            let both = crate::generator::with_shared_apps(m, [&stremio, &nuvio].into_iter());
            let system = &both.systems()[0];
            let xml = crate::generator::generate_system_cfg(&both, system).unwrap().unwrap();
            assert!(xml.contains("<name>medias</name>") && xml.contains("<fullname>Media</fullname>") && !xml.contains("<emulators>"), "{xml}");
            fs::create_dir_all(paths.launch_dir()).unwrap();
            fs::write(paths.launch_table("medias"), crate::generator::generate_launch_table(&both, system).unwrap()).unwrap();
            for id in ["stremio", "nuvio"] {
                let args = crate::launch::LaunchArgs { system: "medias".into(), rom: format!("{id}.app"), ..Default::default() };
                assert_eq!(crate::launch::resolve(&paths, &args).unwrap().emulator_id, id);
            }
        }
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn follows_a_process_to_what_it_started() {
        let p = |pid, parent, started| Process { pid, parent, name: String::new(), exe: None, started };
        // 7 was started by an older process 2, not by this one
        let all = [p(1, 0, 5), p(4, 3, 11), p(2, 1, 10), p(3, 2, 10), p(9, 8, 1), p(7, 2, 6)];
        assert_eq!(tree(2, &all), [2, 3, 4]);
    }
}
