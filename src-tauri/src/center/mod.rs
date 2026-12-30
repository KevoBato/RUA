//! RUA's Control Center for every system: the part behind the panel.
//!
//! No game goes through RUA for it. EmulationStation runs what's in
//! `scripts\start` when it opens (RetroBat keeps a `.bat` of its own there),
//! and RUA's starts `RUA.exe --control-center`, a hidden watcher that:
//! - asks ES's local web API which game is running;
//! - while one is, waits for Select + B (or Ctrl + F12) and opens the panel;
//! - ends when ES does.
//!
//! The panel is drawn by this same program with what Windows has built in, and
//! takes no memory while it's closed (`overlay.rs`; what's in it: `panel.rs`).
//!
//! ES also has a `game-start` hook, but it passes the game's file name to the
//! script. In a `.bat`, a name with `&` in it would run as a command.
//!
//! RetroBat's own panel is turned off with RetroBat's own option
//! (`global.disable_controlcenter`), so the two never open together.

#[cfg(windows)]
pub(crate) mod overlay;
pub mod panel;

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::generator::escape_xml;
use crate::portable::RUA_DIR;
use crate::retrobat::RetroBatPaths;
use crate::running::{self, Process};

/// RUA's script in ES's `scripts\start`.
pub const HOOK_FILE: &str = "rua-control-center.bat";
/// RetroBat's option "DISABLE GAME CENTER".
pub const DISABLE_SETTING: &str = "global.disable_controlcenter";
const WATCHER_MUTEX: &str = "Local\\RUA-ControlCenter-Watcher";

#[derive(Debug, Error)]
pub enum CenterError {
    #[error("close RetroBat first: EmulationStation writes its settings back when it closes")]
    EsRunning,
    #[error("RUA.exe isn't in RetroBat's emulators\\rua folder")]
    NotPortable,
    #[error("couldn't change {path}: {reason}")]
    Io { path: String, reason: String },
    #[error("usage: RUA.exe --control-center [on|off|quit-game]")]
    Usage,
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> CenterError + '_ {
    move |e| CenterError::Io { path: path.display().to_string(), reason: e.to_string() }
}

/// `user\rua\control-center.json`, there while the Control Center is on.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    /// What the player had for RetroBat's option, to put back.
    previous_setting: Option<String>,
}

fn state_file(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("control-center.json")
}

pub fn hook_file(paths: &RetroBatPaths) -> PathBuf {
    paths.es_dir().join("scripts").join("start").join(HOOK_FILE)
}

/// Finds RUA from its own place, so RetroBat can be moved. Does nothing when
/// RUA was deleted, rather than have Windows show an error at every start.
fn hook_contents() -> String {
    format!(
        "@rem Written by RUA (RetroBat Unofficial Add-ons): starts its Control Center\r\n\
         @if exist \"%~dp0..\\..\\..\\..\\emulators\\{RUA_DIR}\\RUA.exe\" start \"\" /b \"%~dp0..\\..\\..\\..\\emulators\\{RUA_DIR}\\RUA.exe\" --control-center\r\n"
    )
}

pub fn is_on(paths: &RetroBatPaths) -> bool {
    state_file(paths).is_file() && hook_file(paths).is_file()
}

/// Turns the Control Center on: ES starts the watcher, and RetroBat's own
/// panel is off. EmulationStation must be closed.
pub fn turn_on(paths: &RetroBatPaths) -> Result<(), CenterError> {
    if running::status(paths, None).emulation_station {
        return Err(CenterError::EsRunning);
    }
    if !paths.root.join("emulators").join(RUA_DIR).join("RUA.exe").is_file() {
        return Err(CenterError::NotPortable);
    }
    let settings = paths.es_settings_cfg();
    let text = read_or_empty(&settings).map_err(io_error(&settings))?;
    // Only the first time: later, the option holds RUA's own "1"
    let state = state_file(paths);
    if !state.is_file() {
        let previous_setting = crate::settings::read_es_settings(&settings).remove(DISABLE_SETTING);
        let json = serde_json::to_string_pretty(&State { previous_setting }).unwrap_or_default();
        write_atomic(&state, &json).map_err(io_error(&state))?;
    }
    write_atomic(&settings, &with_setting(&text, DISABLE_SETTING, Some("1"))).map_err(io_error(&settings))?;
    let hook = hook_file(paths);
    write_atomic(&hook, &hook_contents()).map_err(io_error(&hook))
}

/// Takes the Control Center away and gives RetroBat's option its old value
/// back. EmulationStation must be closed.
pub fn turn_off(paths: &RetroBatPaths) -> Result<(), CenterError> {
    if running::status(paths, None).emulation_station {
        return Err(CenterError::EsRunning);
    }
    let hook = hook_file(paths);
    remove(&hook).map_err(io_error(&hook))?;
    let state = state_file(paths);
    if let Ok(json) = fs::read_to_string(&state) {
        let previous = serde_json::from_str::<State>(&json).ok().and_then(|s| s.previous_setting);
        let settings = paths.es_settings_cfg();
        let text = read_or_empty(&settings).map_err(io_error(&settings))?;
        write_atomic(&settings, &with_setting(&text, DISABLE_SETTING, previous.as_deref()))
            .map_err(io_error(&settings))?;
        remove(&state).map_err(io_error(&state))?;
    }
    Ok(())
}

fn read_or_empty(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        r => r,
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".rua-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

/// `es_settings.cfg` with one text setting set (or, with None, taken out) and
/// everything else as it was. ES writes one setting per line.
fn with_setting(text: &str, name: &str, value: Option<&str>) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let has = format!(" name=\"{}\"", escape_xml(name));
    let mut out: String = text.split_inclusive('\n').filter(|l| !l.contains(&has)).collect();
    let Some(value) = value else {
        return out;
    };
    let line = format!("\t<string name=\"{}\" value=\"{}\" />{nl}", escape_xml(name), escape_xml(value));
    match out.rfind("</config>") {
        Some(end) => out.insert_str(end, &line),
        None => out = format!("<?xml version=\"1.0\"?>{nl}<config>{nl}{line}</config>{nl}"),
    }
    out
}

/// The programs of the running game: everything under EmulationStation but
/// RetroBat's launcher and RUA (whose children do count: with an add-on
/// system, RUA starts the emulator), the shells in between, and anything
/// under `skip`, the watcher itself.
fn game_processes(all: &[Process], es: u32, skip: u32) -> Vec<u32> {
    const NOT_THE_GAME: [&str; 5] =
        ["emulatorlauncher.exe", "rua.exe", "cmd.exe", "conhost.exe", "emulationstation.exe"];
    let mut children: HashMap<u32, Vec<&Process>> = HashMap::new();
    for p in all {
        // Windows reuses ids: a "parent" younger than its child isn't one
        let parent_is_older = all.iter().any(|q| q.pid == p.parent && q.started <= p.started);
        if parent_is_older && p.pid != p.parent {
            children.entry(p.parent).or_default().push(p);
        }
    }
    let mut found = Vec::new();
    let mut seen = vec![es, skip];
    let mut next = vec![es];
    while let Some(pid) = next.pop() {
        for p in children.get(&pid).into_iter().flatten() {
            if seen.contains(&p.pid) {
                continue;
            }
            seen.push(p.pid);
            next.push(p.pid);
            if !NOT_THE_GAME.iter().any(|n| p.name.eq_ignore_ascii_case(n)) {
                found.push(p.pid);
            }
        }
    }
    found
}

/// Closes the running game: asks its windows to close, and ends what's left
/// after three seconds. With exit code 0, as RetroBat shows an error for any
/// other, and never RetroBat's launcher, which cleans up after the game.
/// Returns whether there was one.
pub fn quit_game(paths: &RetroBatPaths) -> bool {
    let find = || {
        let all = running::processes();
        let es = running::emulation_station_pid(paths, &all)?;
        Some(game_processes(&all, es, std::process::id()))
    };
    let first = find().unwrap_or_default();
    if first.is_empty() {
        return false;
    }
    for &pid in &first {
        running::close_windows_of(pid);
    }
    for _ in 0..15 {
        std::thread::sleep(Duration::from_millis(200));
        if find().unwrap_or_default().is_empty() {
            return true;
        }
    }
    for pid in find().unwrap_or_default() {
        win::end_process(pid);
    }
    true
}

/// `RUA.exe --control-center [on|off|quit-game]`, from `main`; without a word
/// after it, the watcher. RUA has no console, so a failure goes to
/// `user\rua\control-center.log`.
pub fn run_from_env() -> i32 {
    let root = std::env::var_os("RUA_RETROBAT")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| crate::portable::retrobat_root_from_exe(&std::env::current_exe().ok()?));
    let Some(root) = root else {
        return 1;
    };
    let paths = RetroBatPaths::new(root);
    let result = match std::env::args().nth(2).as_deref() {
        None => {
            crate::install::restore_after_retrobat_update(&paths);
            watch(&paths);
            Ok(())
        }
        Some("on") => turn_on(&paths),
        Some("off") => turn_off(&paths),
        Some("quit-game") => {
            quit_game(&paths);
            Ok(())
        }
        Some(_) => Err(CenterError::Usage),
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            log(&paths, &e.to_string());
            1
        }
    }
}

fn log_file(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("control-center.log")
}

fn log(paths: &RetroBatPaths, line: &str) {
    let when = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let file = log_file(paths);
    let _ = fs::create_dir_all(paths.user_rua_dir());
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = write!(f, "[unix time {when}] {line}\r\n");
    }
}

fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--control-center").spawn();
    }
}

/// The hidden watcher. One at a time; ends with EmulationStation.
fn watch(paths: &RetroBatPaths) {
    let Some(only) = win::Mutex::take(WATCHER_MUTEX) else {
        return;
    };
    // Kept across restarts, but never large
    if fs::metadata(log_file(paths)).is_ok_and(|m| m.len() > 64 * 1024) {
        let _ = remove(&log_file(paths));
    }
    let exe = std::env::current_exe().ok();
    let version = |exe: &Option<PathBuf>| exe.as_ref().and_then(|e| fs::metadata(e).ok()?.modified().ok());
    let started_as = version(&exe);
    let es_open = || running::emulation_station_pid(paths, &running::processes()).is_some();

    // ES answers a moment after it runs the script
    let mut silent = 0;
    for tick in 1u64.. {
        match running::running_game() {
            Ok(Some(game)) => {
                silent = 0;
                log(paths, &format!("game: {} ({})", game.name, game.system_name));
                let opened = watch_game(paths, &game);
                log(paths, "game ended");
                // Windows' graphics parts stay in memory once used (50 MB):
                // start afresh, so nothing but this small watcher waits
                if opened && es_open() {
                    drop(only);
                    restart();
                    return;
                }
            }
            Ok(None) => silent = 0,
            Err(_) => silent += 1,
        }
        // Another RetroBat's ES may answer in place of ours: look now and then
        if (silent >= 3 || tick % 10 == 0) && !es_open() {
            return;
        }
        // RUA updated itself: go on as the new one
        let now = version(&exe);
        if now.is_some() && now != started_as {
            drop(only);
            restart();
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(not(windows))]
fn watch_game(_: &RetroBatPaths, _: &running::RunningGame) -> bool {
    false
}

/// Watches for the hotkeys, and shows the panel, until the game ends. One
/// thread does it all; a second one only asks ES whether the game still runs.
/// Returns whether the panel was opened.
#[cfg(windows)]
fn watch_game(paths: &RetroBatPaths, game: &running::RunningGame) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    let over = AtomicBool::new(false);
    let started = std::time::Instant::now();
    let mut opened = false;
    // Only loaded during a game, so a RetroBat update can replace it
    let sdl = crate::sdl::Sdl::load(&paths.root.join("emulationstation").join("SDL3.dll"));
    std::thread::scope(|s| {
        // The game is over when ES says so, or is gone
        s.spawn(|| {
            let mut silent = 0;
            while silent < 3 && !over.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                match running::running_game() {
                    Ok(Some(g)) if g.path == game.path => silent = 0,
                    Ok(_) => break,
                    Err(_) => silent += 1,
                }
            }
            over.store(true, Ordering::Relaxed);
        });
        let session = overlay::Session::start();
        let mut pads = sdl.as_ref().and_then(crate::sdl::Pads::open);
        let mut was_held = true;
        while !over.load(Ordering::Relaxed) {
            let keys = session.events(33).contains(&overlay::Event::Hotkey);
            let held = pads.as_mut().is_some_and(|p| p.read().iter().any(|h| is_hotkey(*h)));
            if keys || (held && !was_held) {
                opened = true;
                let stop = || over.load(Ordering::Relaxed);
                match show(paths, game, started, &session, &mut pads, &stop) {
                    Ok(true) => {
                        quit_game(paths);
                    }
                    Ok(false) => {}
                    Err(e) => log(paths, &format!("couldn't show the panel: {e}")),
                }
                was_held = true;
                continue;
            }
            was_held = held;
        }
    });
    opened
}

/// Select + B, as RetroBat's own panel: B is the right-hand button.
#[cfg(windows)]
fn is_hotkey(held: crate::sdl::Held) -> bool {
    held.has(crate::sdl::BUTTON_BACK) && held.has(crate::sdl::BUTTON_EAST)
}

/// What a pad's buttons mean in the panel. `swapped`: ES's "switch confirm and
/// cancel buttons".
#[cfg(windows)]
fn pad_inputs(held: crate::sdl::Held, swapped: bool) -> Vec<panel::Input> {
    use crate::sdl::*;
    use panel::Input;
    let (ok, back) = if swapped { (BUTTON_EAST, BUTTON_SOUTH) } else { (BUTTON_SOUTH, BUTTON_EAST) };
    [
        (BUTTON_DPAD_UP, Input::Up),
        (BUTTON_DPAD_DOWN, Input::Down),
        (BUTTON_DPAD_LEFT, Input::Left),
        (BUTTON_DPAD_RIGHT, Input::Right),
        (ok, Input::Ok),
        (back, Input::Back),
    ]
    .into_iter()
    .filter(|(b, _)| held.has(*b))
    .map(|(_, i)| i)
    .collect()
}

/// Shows the panel until the player closes it. Returns whether to quit the
/// game. The game stands still meanwhile, so it can't see the pad.
#[cfg(windows)]
fn show(
    paths: &RetroBatPaths,
    game: &running::RunningGame,
    started: std::time::Instant,
    session: &overlay::Session,
    pads: &mut Option<crate::sdl::Pads>,
    stop: &dyn Fn() -> bool,
) -> windows::core::Result<bool> {
    use overlay::{Document, Event, Overlay, View};
    use panel::{Effect, Panel, Presses};
    use std::time::Instant;

    let all = running::processes();
    let pids = running::emulation_station_pid(paths, &all)
        .map(|es| game_processes(&all, es, std::process::id()))
        .unwrap_or_default();
    let game_window = overlay::game_window(&pids);
    let swapped = crate::settings::read_es_settings(&paths.es_settings_cfg())
        .get("InvertButtons")
        .is_some_and(|v| v == "true");
    let mut read = || -> Vec<crate::sdl::Held> { pads.as_mut().map(|p| p.read()).unwrap_or_default() };
    let inputs = |held: &[crate::sdl::Held]| held.iter().flat_map(|h| pad_inputs(*h, swapped)).collect::<Vec<_>>();

    let mut overlay = Overlay::open(game_window)?;
    let opened = Instant::now();
    let volume = overlay::Volume::open();
    let mut panel = Panel::new(game.manual.is_some(), game.map.is_some());
    let mut presses = Presses::starting_with(inputs(&read()));
    let mut hotkey_held = true;
    let mut frozen: Option<win::Frozen> = None;
    let mut document: Option<(Document, u32)> = None;
    let mut note: Option<String> = None;
    let mut mouse = None;
    let mut dirty = true;
    let mut drawn = Instant::now();
    let mut quit = false;

    // These come from ES, which may be slow while a game runs
    let mut system = game.system_name.clone();
    let (send_name, full_name) = std::sync::mpsc::channel();
    let short = system.clone();
    std::thread::spawn(move || {
        if let Some(name) = running::system_full_name(&short) {
            let _ = send_name.send(name);
        }
    });
    let (send, art) = std::sync::mpsc::channel();
    if let Some(url) = game.thumbnail.clone().or_else(|| game.image.clone()) {
        std::thread::spawn(move || {
            if let Ok(bytes) = running::es_file(&url) {
                let _ = send.send(bytes);
            }
        });
    }

    'open: while !stop() {
        if let Ok(name) = full_name.try_recv() {
            system = name;
            dirty = true;
        }
        if let Ok(bytes) = art.try_recv() {
            overlay.set_art(&bytes);
            dirty = true;
        }
        // Not at once: a fullscreen game first gets to see it lost the screen
        if frozen.is_none() && opened.elapsed() > Duration::from_millis(250) {
            frozen = Some(win::Frozen::freeze(&pids));
        }
        // The clock and the time played
        dirty |= drawn.elapsed() > Duration::from_secs(5);
        if dirty || overlay.moving() {
            overlay.draw(&View {
                panel: &panel,
                title: panel::title(&game.name),
                system: &system,
                played: panel::play_time(started.elapsed()),
                volume: volume.as_ref().map(|v| v.get()),
                note: note.as_deref(),
                page: document.as_ref().map(|(d, page)| (*page, d.pages())),
            })?;
            dirty = false;
            drawn = Instant::now();
        }

        let mut effects = Vec::new();
        for event in session.events(if overlay.moving() { 0 } else { 16 }) {
            match event {
                Event::Hotkey => break 'open,
                Event::Input(i) => effects.push(panel.input(i)),
                Event::MouseMove(x, y) => {
                    // Windows sends one when the window opens: only a real move
                    let moved = mouse.is_some_and(|m| m != (x, y));
                    mouse = Some((x, y));
                    if let (true, false, Ok(Some(i))) =
                        (moved, panel.reading, overlay.item_at(x, y, panel.items.len()))
                    {
                        effects.push(panel.select(i));
                    }
                }
                Event::Click(_, _) if panel.reading => effects.push(panel.input(panel::Input::Ok)),
                Event::Click(x, y) => match overlay.item_at(x, y, panel.items.len()) {
                    Ok(Some(i)) => {
                        panel.select(i);
                        effects.push(panel.input(panel::Input::Ok));
                    }
                    Ok(None) => {}
                    Err(()) => effects.push(Effect::Close),
                },
            }
        }
        let held = read();
        let hotkey = held.iter().any(|h| is_hotkey(*h));
        if hotkey && !hotkey_held {
            break;
        }
        hotkey_held = hotkey;
        effects.extend(presses.update(inputs(&held), Instant::now()).into_iter().map(|i| panel.input(i)));

        for effect in effects {
            if effect == Effect::None {
                continue;
            }
            dirty = true;
            note = None;
            match effect {
                Effect::None | Effect::Redraw => {}
                Effect::Close => break 'open,
                Effect::QuitGame => {
                    quit = true;
                    break 'open;
                }
                Effect::Volume(by) => {
                    if let Some(v) = &volume {
                        v.set(v.get().0 + by);
                        v.mute(false);
                    }
                }
                Effect::ToggleMute => {
                    if let Some(v) = &volume {
                        v.mute(!v.get().1);
                    }
                }
                Effect::Screenshot => {
                    let folder = paths.root.join("screenshots");
                    let _ = fs::create_dir_all(&folder);
                    let name = format!("{} {}.png", panel::file_name(panel::title(&game.name)), overlay::time_stamp());
                    note = Some(match overlay.screenshot(game_window, &folder.join(name)) {
                        Ok(()) => "Saved in RetroBat's screenshots folder".into(),
                        Err(e) => {
                            log(paths, &format!("screenshot: {e}"));
                            "Couldn't save the screenshot".into()
                        }
                    });
                }
                Effect::Open(item) => {
                    let url = if item == panel::Item::Map { &game.map } else { &game.manual };
                    let opened = running::es_file(url.as_deref().unwrap_or_default())
                        .and_then(|b| Document::read(b).map_err(|e| e.to_string()))
                        .and_then(|d| overlay.set_page(Some((&d, 0))).map(|_| d).map_err(|e| e.to_string()));
                    match opened {
                        Ok(d) => document = Some((d, 0)),
                        Err(e) => {
                            log(paths, &format!("{item:?}: {e}"));
                            panel.reading = false;
                            note = Some("Couldn't open it".into());
                        }
                    }
                }
                Effect::Turn(by) => {
                    if let Some((d, page)) = &mut document {
                        let to = (*page as i32 + by).clamp(0, d.pages() as i32 - 1) as u32;
                        if to != *page && overlay.set_page(Some((d, to))).is_ok() {
                            *page = to;
                        }
                    }
                }
                Effect::CloseDocument => {
                    document = None;
                    let _ = overlay.set_page(None);
                }
            }
        }
    }

    // The press that closed the panel isn't for the game
    let closing = Instant::now();
    while !quit && read().iter().any(|h| h.0 != 0) && closing.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(16));
    }
    drop(frozen);
    if let (false, Some(w)) = (quit, game_window) {
        overlay::return_to(w);
    }
    Ok(quit)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *const c_void, owned: i32, name: *const u16) -> Handle;
        fn CloseHandle(h: Handle) -> i32;
        fn GetLastError() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn TerminateProcess(h: Handle, code: u32) -> i32;
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(h: Handle) -> i32;
        fn NtResumeProcess(h: Handle) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// Held for as long as it lives; the name is free again after that.
    pub struct Mutex(Handle);
    impl Mutex {
        /// None if another program has it.
        pub fn take(name: &str) -> Option<Mutex> {
            const ERROR_ALREADY_EXISTS: u32 = 183;
            // SAFETY: plain Win32 calls with a NUL-terminated name
            unsafe {
                let h = CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr());
                let taken = GetLastError() == ERROR_ALREADY_EXISTS;
                if h.is_null() {
                    return None;
                }
                let m = Mutex(h);
                (!taken).then_some(m)
            }
        }
    }
    impl Drop for Mutex {
        fn drop(&mut self) {
            // SAFETY: the handle is ours and open
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Programs standing still; they go on when this is dropped.
    pub struct Frozen(Vec<Handle>);
    impl Frozen {
        pub fn freeze(pids: &[u32]) -> Frozen {
            const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
            // SAFETY: only handles that opened are used
            Frozen(unsafe {
                pids.iter()
                    .map(|&pid| OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid))
                    .filter(|h| !h.is_null())
                    .filter(|&h| {
                        let ok = NtSuspendProcess(h) >= 0;
                        if !ok {
                            CloseHandle(h);
                        }
                        ok
                    })
                    .collect()
            })
        }
    }
    impl Drop for Frozen {
        fn drop(&mut self) {
            for &h in &self.0 {
                // SAFETY: each was suspended once, and is closed once
                unsafe {
                    NtResumeProcess(h);
                    CloseHandle(h);
                }
            }
        }
    }

    pub fn end_process(pid: u32) {
        const PROCESS_TERMINATE: u32 = 1;
        // SAFETY: the handle is checked, used once and closed
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 0);
                CloseHandle(h);
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub struct Mutex;
    impl Mutex {
        pub fn take(_: &str) -> Option<Mutex> {
            None
        }
    }
    pub fn end_process(_: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_retrobat(tag: &str, settings: Option<&str>) -> RetroBatPaths {
        let root = std::env::temp_dir().join(format!("rua-center-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let paths = RetroBatPaths::new(&root);
        fs::create_dir_all(paths.es_dir()).unwrap();
        fs::create_dir_all(root.join("emulators").join("rua")).unwrap();
        fs::write(root.join("emulators").join("rua").join("RUA.exe"), b"").unwrap();
        if let Some(s) = settings {
            fs::write(paths.es_settings_cfg(), s).unwrap();
        }
        paths
    }

    const SETTINGS: &str = "<?xml version=\"1.0\"?>\n<config>\n\t<bool name=\"FavoritesFirst\" value=\"true\" />\n\t<string name=\"Lang\" value=\"en\" />\n</config>\n";

    #[test]
    fn on_and_off_leave_retrobat_as_it_was() {
        let paths = fake_retrobat("onoff", Some(SETTINGS));
        turn_on(&paths).unwrap();
        assert!(is_on(&paths));
        let on = fs::read_to_string(paths.es_settings_cfg()).unwrap();
        assert!(on.contains("\t<string name=\"global.disable_controlcenter\" value=\"1\" />\n</config>"));
        // Twice is the same as once
        turn_on(&paths).unwrap();
        assert_eq!(fs::read_to_string(paths.es_settings_cfg()).unwrap(), on);
        turn_off(&paths).unwrap();
        assert!(!is_on(&paths) && !hook_file(&paths).exists());
        assert_eq!(fs::read_to_string(paths.es_settings_cfg()).unwrap(), SETTINGS);
        turn_off(&paths).unwrap();
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn off_gives_the_players_own_choice_back() {
        let own = SETTINGS.replace("</config>", "\t<string name=\"global.disable_controlcenter\" value=\"0\" />\n</config>");
        let paths = fake_retrobat("own", Some(&own));
        turn_on(&paths).unwrap();
        turn_on(&paths).unwrap();
        turn_off(&paths).unwrap();
        assert_eq!(fs::read_to_string(paths.es_settings_cfg()).unwrap(), own);
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn a_retrobat_without_settings_yet() {
        let paths = fake_retrobat("fresh", None);
        turn_on(&paths).unwrap();
        let read = crate::settings::read_es_settings(&paths.es_settings_cfg());
        assert_eq!(read.get(DISABLE_SETTING).map(String::as_str), Some("1"));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn needs_rua_in_its_folder() {
        let paths = fake_retrobat("noexe", Some(SETTINGS));
        fs::remove_file(paths.root.join("emulators").join("rua").join("RUA.exe")).unwrap();
        assert!(matches!(turn_on(&paths), Err(CenterError::NotPortable)));
        assert_eq!(fs::read_to_string(paths.es_settings_cfg()).unwrap(), SETTINGS);
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn the_hook_passes_no_arguments_on() {
        assert!(!hook_contents().contains("%*") && !hook_contents().contains("%1"));
    }

    #[test]
    fn finds_the_game_under_either_launcher() {
        let p = |pid, parent, name: &str, started| Process { pid, parent, name: name.into(), exe: None, started };
        let all = [
            p(10, 1, "emulationstation.exe", 100),
            // RetroBat's launcher
            p(20, 10, "emulatorLauncher.exe", 200),
            p(21, 20, "retroarch.exe", 201),
            // An add-on system
            p(30, 10, "RUA.exe", 200),
            p(31, 30, "eglantine.exe", 201),
            // The watcher and its panel
            p(40, 10, "RUA.exe", 110),
            p(41, 40, "panel.exe", 111),
            // Someone else's, and an old process whose parent's id was reused
            p(50, 1, "obs64.exe", 50),
            p(51, 21, "explorer.exe", 5),
        ];
        let mut found = game_processes(&all, 10, 40);
        found.sort();
        assert_eq!(found, [21, 31]);
    }
}
