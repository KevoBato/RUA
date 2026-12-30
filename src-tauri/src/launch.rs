//! `RUA.exe --launch -system <system> -emulator <emulator> <players> -rom <game>`:
//! what EmulationStation runs for a game in an add-on system (see
//! `generator::launch_command`), laid out like RetroBat's own emulatorLauncher
//! command. It looks the emulator up in the system's launch table,
//! `user\rua\launch\<system>.json`, sets up the players' pads and the game's
//! options, starts it with the game and waits, so ES knows when the game has
//! ended.
//!
//! The table is a file on disk, so everything in it is checked again here as
//! strictly as the manifest it came from.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::manifest::{is_file_name, is_safe_rel_path, is_system_id, BiosFiles, ROM_ARG};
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
    #[serde(default)]
    pub data_subdirs: Vec<String>,
    /// Keys, firmware and such, copied from RetroBat's `bios` folder first.
    #[serde(default)]
    pub bios_files: Vec<BiosFiles>,
    /// Its options in EmulationStation, applied before each game.
    #[serde(default)]
    pub settings: Vec<crate::settings::EmulatorSetting>,
    /// What people see (`Eglantine`): its exit shortcut is named after it.
    #[serde(default)]
    pub name: String,
    /// How its pads are set up (`eden`), see `controls.rs`.
    #[serde(default)]
    pub controllers: Option<String>,
    /// RUA closes it on Select + Start.
    #[serde(default)]
    pub exit_hotkey: bool,
    /// It's an app, not an emulator (see `apps.rs`).
    #[serde(default)]
    pub app: Option<crate::manifest::AppSpec>,
}

#[derive(Debug, Error)]
pub enum LaunchError {
    #[error("the game isn't there: {0}. If it's on another drive, connect that drive")]
    GameGone(String),
    #[error("there's no eboot.bin in {0}, so it isn't a complete PS5 game folder")]
    NoEboot(String),
    #[error("usage: RUA.exe --launch -system <system> [-emulator <emulator>] [<ES players>] -rom <game>")]
    Usage,
    #[error("RUA.exe isn't in a RetroBat's emulators\\rua folder, and RUA_RETROBAT isn't set")]
    NoRetroBat,
    #[error("there's no PlayStation BIOS in RetroBat's bios folder. Put your own there, such as scph5501.bin (US), scph5502.bin (Europe) or scph5500.bin (Japan)")]
    NoPsxBios,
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
    #[error("couldn't copy {from} to {to}: {reason}")]
    Bios { from: String, to: String, reason: String },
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
    /// Folders to make inside `data_dir` before starting.
    pub data_subdirs: Vec<PathBuf>,
    pub bios: Vec<BiosCopy>,
    /// Keys set in the emulator's settings files from the game's options.
    pub ini: Vec<crate::settings::IniEdit>,
    /// The players' pads to set up, when the emulator has a setup of RUA's
    /// and the player hasn't turned RetroBat's automatic setup off.
    pub pads: Option<PadSetup>,
    /// RetroBat's SDL3.dll, for the pads and the exit hotkey.
    pub sdl_dll: PathBuf,
    pub exit_hotkey: bool,
    /// A DuckStation, which can't start without a BIOS.
    pub needs_psx_bios: bool,
    pub app: Option<crate::manifest::AppSpec>,
}

/// The pads to write into an emulator's settings before the game.
#[derive(Debug, Clone, PartialEq)]
pub struct PadSetup {
    pub style: String,
    pub players: Vec<crate::controls::EsPlayer>,
    /// The emulator's settings file.
    pub config: PathBuf,
    /// Its name, for its own exit shortcut.
    pub app: String,
    /// The player's controller options for this game.
    pub options: crate::controls::PadOptions,
    /// The same options as the player picked them.
    pub choices: std::collections::HashMap<String, String>,
}

/// What ES passes after `--launch`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LaunchArgs {
    pub system: String,
    /// Empty for the default.
    pub emulator: String,
    pub rom: String,
    pub players: Vec<crate::controls::EsPlayer>,
}

/// A [`BiosFiles`] rule with its folders resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct BiosCopy {
    pub from: PathBuf,
    pub to: PathBuf,
    pub rule: BiosFiles,
}

/// The arguments after `--launch`: `-system`, `-emulator` (may be left out or
/// empty: the default), ES's `-pN...` players and `-rom`, the game (the rest
/// of the line, in case a path arrives in pieces).
pub fn parse_args(args: &[String]) -> Result<LaunchArgs, LaunchError> {
    let mut out = LaunchArgs { players: crate::controls::parse_players(args), ..Default::default() };
    let value = |i: usize| args.get(i + 1).filter(|v| !v.starts_with('-') || v.len() == 1).cloned();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-system" => out.system = value(i).unwrap_or_default(),
            "-emulator" => out.emulator = value(i).unwrap_or_default(),
            "-rom" => {
                out.rom = args[i + 1..].join(" ");
                break;
            }
            _ => {}
        }
        i += 1;
    }
    if out.system.is_empty() || out.rom.is_empty() {
        return Err(LaunchError::Usage);
    }
    Ok(out)
}

/// The file to give the emulator for `rom`. A game can be an unpacked folder,
/// which ES lists as one game:
/// - PS5 (`Some Game.ps5`): its `eboot.bin`, or `sce_module\eboot.bin`;
/// - Switch 2 (`Mario Kart World.sw2\base\exefs`, `romfs`): its
///   `exefs\main`, and the emulator finds `romfs` next to `exefs`.
/// Anything else is passed as it is.
pub fn game_file(rom: &str) -> String {
    let dir = std::path::Path::new(rom);
    if !dir.is_dir() {
        return rom.to_string();
    }
    let main = |d: PathBuf| d.join("exefs").join("main");
    let mut candidates = vec![
        dir.join("eboot.bin"),
        dir.join("sce_module").join("eboot.bin"),
        main(dir.to_path_buf()),
        main(dir.join("base")),
    ];
    if let Ok(entries) = fs::read_dir(dir) {
        let mut subdirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subdirs.sort();
        candidates.extend(subdirs.into_iter().map(main));
    }
    candidates
        .into_iter()
        .find(|m| m.is_file())
        .map(|m| m.display().to_string())
        .unwrap_or_else(|| rom.to_string())
}

/// Says what's wrong with a game the emulator couldn't open: some only close.
fn check_game(rom: &str) -> Result<(), LaunchError> {
    let path = std::path::Path::new(rom);
    // Follows a link, so one to a drive that isn't connected counts as gone
    if !path.exists() {
        return Err(LaunchError::GameGone(rom.to_string()));
    }
    let ps5 = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ps5"));
    if ps5 && path.is_dir() && game_file(rom) == rom {
        return Err(LaunchError::NoEboot(rom.to_string()));
    }
    Ok(())
}

/// Works out what to run for `rom` with `emulator` (the default when empty
/// or not in the table, such as an emulator an update removed).
pub fn resolve(paths: &RetroBatPaths, launch: &LaunchArgs) -> Result<Launch, LaunchError> {
    let (system, emulator, rom) = (launch.system.as_str(), launch.emulator.as_str(), launch.rom.as_str());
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
    // An app is picked by its own entry (`stremio.app`), not by ES
    let opened = std::path::Path::new(rom).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let entry = table
        .emulators
        .iter()
        .find(|e| e.app.is_some() && e.id.eq_ignore_ascii_case(opened))
        .or(table.emulators.iter().find(|e| !emulator.is_empty() && e.id.eq_ignore_ascii_case(emulator)))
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
    if entry.data_subdirs.iter().any(|d| !is_safe_rel_path(d)) || (!entry.data_subdirs.is_empty() && entry.data_dir.is_none()) {
        return Err(unsafe_("dataSubdirs", &entry.data_subdirs.join(" ")));
    }
    if crate::settings::validate(&entry.id, &entry.settings).is_err() {
        return Err(unsafe_("settings", &entry.id));
    }
    for b in &entry.bios_files {
        if b.validate().is_err() {
            return Err(unsafe_("biosFiles", &format!("{} -> {}", b.from, b.to)));
        }
    }
    if entry.args.iter().filter(|a| a.contains(ROM_ARG)).count() != usize::from(entry.app.is_none())
        || entry.args.iter().any(|a| a.chars().any(char::is_control))
    {
        return Err(unsafe_("args", &entry.args.join(" ")));
    }

    if entry.app.is_some() && entry.data_dir.is_none() {
        return Err(unsafe_("app", &entry.id));
    }
    if entry.controllers.as_deref().is_some_and(|c| !crate::manifest::CONTROLLER_STYLES.contains(&c)) {
        return Err(unsafe_("controllers", entry.controllers.as_deref().unwrap_or("")));
    }

    let working_dir = paths.rel(&entry.emulator_dir);
    let saved = crate::settings::read_es_settings(&paths.es_settings_cfg());
    // The player's options for this game, else for the system
    let options = if entry.settings.is_empty() {
        crate::settings::Applied::default()
    } else {
        crate::settings::resolve(&entry.settings, &saved, system, rom, &working_dir)
    };
    let duckstation = entry.controllers.as_deref() == Some("duckstation");
    let mut ini = options.ini;
    let mut data_subdirs: Vec<PathBuf> = entry
        .data_dir
        .iter()
        .flat_map(|d| entry.data_subdirs.iter().map(move |s| format!("{}/{d}/{s}", entry.emulator_dir)))
        .map(|p| paths.rel(&p))
        .collect();
    if duckstation {
        // The player's options go over these
        let mut basics = crate::duckstation::basics(paths, system, &entry.id, &working_dir);
        basics.append(&mut ini);
        ini = basics;
        data_subdirs.extend(crate::duckstation::folders_to_make(paths, system, &entry.id));
    }
    let game_key = crate::settings::game_config_name(system, rom);
    let pads = entry
        .controllers
        .clone()
        .filter(|_| !crate::controls::auto_controllers_off(&saved, system, &game_key))
        .map(|style| PadSetup {
            config: if duckstation {
                working_dir.join(crate::duckstation::CONFIG)
            } else {
                crate::controls::eden_config(&working_dir)
            },
            style,
            players: launch.players.clone(),
            app: if entry.name.is_empty() { entry.id.clone() } else { entry.name.clone() },
            options: crate::controls::PadOptions::from_options(&options.pads),
            choices: options.pads,
        });
    Ok(Launch {
        emulator_id: entry.id.clone(),
        program: working_dir.join(&entry.executable),
        args: {
            let game = game_file(rom);
            let mut args: Vec<String> = entry.args.iter().map(|a| a.replace(ROM_ARG, &game)).collect();
            args.extend(options.args);
            args
        },
        ini,
        // Its own shortcut closes it, unless its pads aren't RUA's to set up
        exit_hotkey: entry.exit_hotkey && !(duckstation && pads.is_some()),
        working_dir,
        data_dir: entry.data_dir.as_ref().map(|d| paths.rel(&format!("{}/{d}", entry.emulator_dir))),
        data_subdirs,
        bios: bios_copies(paths, &entry.emulator_dir, &entry.bios_files),
        pads,
        sdl_dll: paths.root.join("emulationstation").join("SDL3.dll"),
        needs_psx_bios: duckstation,
        app: entry.app.clone(),
    })
}

/// The rules of an emulator in `emulator_dir`, with their folders resolved.
pub fn bios_copies(paths: &RetroBatPaths, emulator_dir: &str, rules: &[BiosFiles]) -> Vec<BiosCopy> {
    rules
        .iter()
        .map(|b| BiosCopy {
            from: paths.rel(&b.from),
            to: if b.to_root { paths.rel(&b.to) } else { paths.rel(&format!("{emulator_dir}/{}", b.to)) },
            rule: b.clone(),
        })
        .collect()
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
    for d in &launch.data_subdirs {
        fs::create_dir_all(d).map_err(start)?;
    }
    for copy in &launch.bios {
        sync_bios(copy).map_err(|e| LaunchError::Bios {
            from: copy.from.display().to_string(),
            to: copy.to.display().to_string(),
            reason: e.to_string(),
        })?;
    }
    crate::settings::apply_ini(&launch.ini).map_err(|(file, e)| LaunchError::Start {
        path: file.display().to_string(),
        reason: e.to_string(),
    })?;
    if let Some(setup) = &launch.pads {
        set_up_pads(launch, setup);
    }
    let mut command = Command::new(&launch.program);
    command.args(&launch.args).current_dir(&launch.working_dir);
    // As RetroBat starts Eden: SDL reads pads through raw input, unless the
    // player turned it off
    if !launch.pads.as_ref().is_some_and(|p| p.options.no_raw_input) {
        command.env("SDL_JOYSTICK_RAWINPUT", "1");
    }
    if let (Some(_), Some(data)) = (&launch.app, &launch.data_dir) {
        for (name, dir) in crate::apps::environment(data) {
            fs::create_dir_all(&dir).map_err(start)?;
            command.env(name, dir);
        }
    }
    let mut child = command.spawn().map_err(start)?;
    if let Some(app) = &launch.app {
        return run_app(launch, app.fullscreen, &mut child).map_err(start);
    }
    if launch.exit_hotkey {
        watch_exit_hotkey(&launch.sdl_dll, &mut child, false);
    }
    let status = child.wait().map_err(start)?;
    Ok(status.code().unwrap_or(1))
}

/// Waits for an app to close, while looking after its window and its exit
/// hotkey (see `apps.rs`).
fn run_app(launch: &Launch, fullscreen: bool, child: &mut std::process::Child) -> std::io::Result<i32> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let pid = child.id();
    let closed = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| crate::apps::look_after(pid, fullscreen, &|| closed.load(Ordering::Relaxed)));
        if launch.exit_hotkey {
            watch_exit_hotkey(&launch.sdl_dll, child, true);
        }
        let status = child.wait();
        closed.store(true, Ordering::Relaxed);
        // Closing it is how an app ends: whatever code it gives, ES needn't warn
        status.map(|_| 0)
    })
}

/// Writes the players' pads into the emulator's settings, and its RetroBat
/// shortcuts. With no pads seen (or RetroBat's SDL3 missing), the emulator
/// keeps the pads it has.
fn set_up_pads(launch: &Launch, setup: &PadSetup) {
    if setup.style == "duckstation" {
        let own = crate::sdl::Sdl::load(&launch.working_dir.join("SDL3.dll")).or_else(|| crate::sdl::Sdl::load(&launch.sdl_dll));
        let list = launch.working_dir.join("resources").join("gamecontrollerdb.txt");
        let devices = own.map(|sdl| sdl.duckstation_devices(&list)).unwrap_or_default();
        let pads = crate::controls::match_players(&setup.players, &devices);
        if let Ok(mut ini) = crate::ini::Ini::load(&setup.config) {
            crate::duckstation::controls(&mut ini, &pads, &devices, &setup.choices);
            let _ = ini.save(&setup.config);
        }
        return;
    }
    let version = crate::sdl::emulator_sdl_version(&launch.program);
    let raw_input = !setup.options.no_raw_input;
    let devices = crate::sdl::Sdl::load(&launch.sdl_dll).map(|sdl| sdl.devices(version, raw_input)).unwrap_or_default();
    let pads = crate::controls::match_players(&setup.players, &devices);
    // Unreadable: the emulator keeps the pads it has
    let Ok(mut ini) = crate::ini::Ini::load(&setup.config) else {
        return;
    };
    match setup.style.as_str() {
        "eden" => {
            if !devices.is_empty() {
                crate::controls::eden_controls(&mut ini, &pads, &devices, &setup.options);
            }
            crate::controls::eden_shortcuts(&mut ini, &setup.app, &setup.options);
        }
        _ => return,
    }
    let _ = ini.save(&setup.config);
}

/// Closes the game on RetroBat's exit hotkey (Select + Start), for an emulator
/// without a shortcut of its own: asks its windows to close, then ends it if
/// it's still there after a few seconds.
fn watch_exit_hotkey(dll: &std::path::Path, child: &mut std::process::Child, app: bool) {
    let Some(sdl) = crate::sdl::Sdl::load(dll) else {
        return;
    };
    let pid = child.id();
    let cell = std::cell::RefCell::new(&mut *child);
    let hit = sdl.wait_for_exit_hotkey(&|| matches!(cell.borrow_mut().try_wait(), Ok(Some(_))));
    drop(sdl);
    if hit {
        // An app's window can belong to a process it started
        let pids = if app { crate::apps::tree(pid, &crate::running::processes()) } else { vec![pid] };
        for p in pids {
            crate::running::close_windows_of(p);
        }
        for _ in 0..30 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if app {
            crate::apps::end_tree(pid);
        }
        let _ = child.kill();
    }
}

/// Brings `copy.to` up to date with the matching files in `copy.from`: copies
/// the ones that are missing, a different size or newer, and with `mirror`
/// removes matching ones `from` doesn't have. Nothing happens while `from`
/// has none of the files, so an emulator keeps what it has until the player
/// puts theirs in RetroBat's bios folder. Returns how many files it changed.
pub fn sync_bios(copy: &BiosCopy) -> std::io::Result<usize> {
    sync_inner(copy, true)
}

/// How many files [`sync_bios`] would change, without changing anything.
pub fn bios_pending(copy: &BiosCopy) -> std::io::Result<usize> {
    sync_inner(copy, false)
}

fn sync_inner(copy: &BiosCopy, apply: bool) -> std::io::Result<usize> {
    let Ok(entries) = fs::read_dir(&copy.from) else {
        return Ok(0);
    };
    let mut sources = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata()?;
        if meta.is_file() && copy.rule.matches(&name) {
            sources.push((name, entry.path(), meta));
        }
    }
    if sources.is_empty() {
        return Ok(0);
    }
    if apply {
        fs::create_dir_all(&copy.to)?;
    }
    let mut changed = 0;

    let rule = &copy.rule;
    if rule.mirror && copy.to.is_dir() {
        for entry in fs::read_dir(&copy.to)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if rule.matches(&name) && !sources.iter().any(|(s, ..)| rule.dest_name(s).eq_ignore_ascii_case(&name)) {
                let path = entry.path();
                if !apply {
                } else if entry.file_type()?.is_dir() {
                    fs::remove_dir_all(&path)?;
                } else {
                    fs::remove_file(&path)?;
                }
                changed += 1;
            }
        }
    }

    for (name, src, meta) in &sources {
        // nca-folder: the file goes in as `<id>.nca\00`
        let (dest_dir, dest_file) = match rule.layout.as_deref() {
            Some("nca-folder") => (copy.to.join(rule.dest_name(name)), "00".to_string()),
            _ => (copy.to.clone(), name.clone()),
        };
        if dest_dir != copy.to && apply {
            if fs::metadata(&dest_dir).is_ok_and(|m| m.is_file()) {
                fs::remove_file(&dest_dir)?;
            }
            fs::create_dir_all(&dest_dir)?;
        }
        let dest = dest_dir.join(&dest_file);
        let up_to_date = fs::metadata(&dest).is_ok_and(|d| {
            d.is_file()
                && d.len() == meta.len()
                && match (meta.modified(), d.modified()) {
                    (Ok(s), Ok(d)) => s <= d,
                    _ => false,
                }
        });
        if !up_to_date && !apply {
            changed += 1;
        } else if !up_to_date {
            if fs::metadata(&dest).is_ok_and(|d| d.is_dir()) {
                fs::remove_dir_all(&dest)?;
            }
            let tmp = dest_dir.join(format!("{dest_file}.rua-tmp"));
            fs::copy(src, &tmp)?;
            fs::rename(&tmp, &dest)?;
            changed += 1;
        }
    }
    Ok(changed)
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
        .and_then(|a| check_game(&a.rom).and_then(|_| resolve(&paths, &a)))
        .and_then(|launch| {
            if launch.app.is_some() {
                crate::apps::restore_theme_logos(&paths);
            }
            if launch.needs_psx_bios && !crate::duckstation::has_bios(&paths) {
                return Err(LaunchError::NoPsxBios);
            }
            let started = std::time::Instant::now();
            let ended = run(&launch);
            // The loader just closes without it
            let squashfs = launch.args.iter().any(|a| a.to_ascii_lowercase().ends_with(".squashfs"));
            if ended.is_ok() && squashfs && started.elapsed().as_secs() < 15 && !crate::notice::winfsp_installed() {
                crate::notice::show("The game closed straight away. Games in .squashfs files need WinFsp, which isn't on this PC.\n\nGet it for free from winfsp.dev.");
            }
            ended
        });
    match result {
        Ok(code) => code,
        Err(e) => {
            log_error(&paths, &args, &e);
            // Reinstalling doesn't bring back a missing game
            let advice = if matches!(e, LaunchError::GameGone(_) | LaunchError::NoEboot(_) | LaunchError::NoPsxBios) { "" } else { "\n\nOpen RUA to check or reinstall the add-on." };
            crate::notice::show(&format!("The game couldn't start: {e}.{advice}"));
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

    fn la(system: &str, emulator: &str, rom: &str) -> LaunchArgs {
        LaunchArgs { system: system.into(), emulator: emulator.into(), rom: rom.into(), players: Vec::new() }
    }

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
          "args": ["-f", "-g", "{rom}"], "dataDir": "user", "dataSubdirs": ["config"] }
      ]
    }"#;

    #[test]
    fn picks_the_emulator_es_asked_for() {
        let paths = fake_retrobat("pick", TABLE);
        let rom = r"C:\RetroBat\roms\switch2\Some Game.xci";
        let l = resolve(&paths, &la("switch2", "lichii", rom)).unwrap();
        assert_eq!(l.emulator_id, "lichii");
        assert_eq!(l.program, paths.rel("emulators/lichii/lichii.exe"));
        assert_eq!(l.args, ["-f", "-g", rom]);
        assert_eq!(l.working_dir, paths.rel("emulators/lichii"));
        assert_eq!(l.data_dir, Some(paths.rel("emulators/lichii/user")));
        assert_eq!(l.data_subdirs, [paths.rel("emulators/lichii/user/config")]);
        assert_eq!(resolve(&paths, &la("switch2", "eglantine", "g.xci")).unwrap().data_dir, None);
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn falls_back_to_the_default() {
        let paths = fake_retrobat("default", TABLE);
        for asked in ["", "removed-emu", "eglantine"] {
            assert_eq!(resolve(&paths, &la("switch2", asked, "g.xci")).unwrap().emulator_id, "eglantine", "{asked}");
        }
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn refuses_an_edited_table_that_leaves_retrobat() {
        let paths = fake_retrobat("unsafe", &TABLE.replace("emulators/lichii\"", "emulators/../../Windows\""));
        assert!(matches!(resolve(&paths, &la("switch2", "lichii", "g.xci")), Err(LaunchError::Unsafe { .. })));
        assert!(matches!(resolve(&paths, &la("..\\x", "lichii", "g.xci")), Err(LaunchError::BadSystem(_))));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn says_when_the_emulator_is_not_installed() {
        let paths = fake_retrobat("missing", TABLE);
        let l = resolve(&paths, &la("switch2", "lichii", "g.xci")).unwrap();
        assert!(matches!(run(&l), Err(LaunchError::Missing(_))));
        fs::remove_dir_all(&paths.root).ok();
    }

    fn copy_rule(paths: &RetroBatPaths, from: &str, files: &[&str], to: &str, mirror: bool) -> BiosCopy {
        BiosCopy {
            from: paths.rel(from),
            to: paths.rel(to),
            rule: BiosFiles {
                from: from.into(),
                files: files.iter().map(|f| f.to_string()).collect(),
                to: "unused".into(),
                mirror,
                to_root: false,
                layout: None,
            },
        }
    }

    #[test]
    fn copies_keys_from_the_bios_folder_once() {
        let paths = fake_retrobat("keys", TABLE);
        let keys = copy_rule(&paths, "bios/switch2", &["prod.keys", "title.keys"], "emulators/eglantine/user/keys", false);
        assert_eq!(sync_bios(&keys).unwrap(), 0, "no bios folder yet: nothing to do");

        fs::create_dir_all(&keys.from).unwrap();
        fs::write(keys.from.join("prod.keys"), "a = 1").unwrap();
        fs::write(keys.from.join("readme.txt"), "not a key").unwrap();
        assert_eq!(bios_pending(&keys).unwrap(), 1);
        assert!(!keys.to.exists(), "checking changes nothing");
        assert_eq!(sync_bios(&keys).unwrap(), 1);
        assert_eq!(bios_pending(&keys).unwrap(), 0);
        assert_eq!(fs::read_to_string(keys.to.join("prod.keys")).unwrap(), "a = 1");
        assert!(!keys.to.join("readme.txt").exists());
        assert_eq!(sync_bios(&keys).unwrap(), 0, "already there");

        fs::write(keys.from.join("prod.keys"), "a = 1\nb = 2").unwrap();
        assert_eq!(sync_bios(&keys).unwrap(), 1, "changed key file copied again");
        assert_eq!(fs::read_to_string(keys.to.join("prod.keys")).unwrap(), "a = 1\nb = 2");
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn mirrors_firmware_like_the_emulator_install() {
        let paths = fake_retrobat("fw", TABLE);
        let fw = copy_rule(&paths, "bios/switch2/firmware", &["*.nca"], "emulators/lichii/user/nand/system/Contents/registered", true);
        // The emulator has an older firmware, one file as a folder
        fs::create_dir_all(fw.to.join("old2.nca")).unwrap();
        fs::write(fw.to.join("old1.nca"), "old").unwrap();
        fs::write(fw.to.join("keep.txt"), "not firmware").unwrap();
        assert_eq!(sync_bios(&fw).unwrap(), 0, "no firmware in bios: the emulator's stays");
        assert!(fw.to.join("old1.nca").exists());

        fs::create_dir_all(&fw.from).unwrap();
        fs::write(fw.from.join("new1.nca"), "n1").unwrap();
        fs::write(fw.from.join("new2.nca"), "n2").unwrap();
        assert_eq!(sync_bios(&fw).unwrap(), 4);
        let mut have: Vec<String> = fs::read_dir(&fw.to).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        have.sort();
        assert_eq!(have, ["keep.txt", "new1.nca", "new2.nca"]);
        assert_eq!(sync_bios(&fw).unwrap(), 0);
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn lays_firmware_out_the_ryujinx_way() {
        let paths = fake_retrobat("ryufw", TABLE);
        let mut fw = copy_rule(&paths, "bios/switch/firmware", &["*.nca"], "saves/switch/ryujinx/portable/bis/system/Contents/registered", true);
        fw.rule.layout = Some("nca-folder".into());
        fs::create_dir_all(fw.to.join("old.nca")).unwrap();
        fs::write(fw.to.join("old.nca").join("00"), "old").unwrap();
        fs::create_dir_all(&fw.from).unwrap();
        fs::write(fw.from.join("aa11.nca"), "a").unwrap();
        fs::write(fw.from.join("bb22.cnmt.nca"), "meta").unwrap();
        assert_eq!(bios_pending(&fw).unwrap(), 3);
        assert!(fw.to.join("old.nca").exists() && !fw.to.join("aa11.nca").exists(), "checking changes nothing");
        assert_eq!(sync_bios(&fw).unwrap(), 3, "old one out, two in");
        assert_eq!(fs::read_to_string(fw.to.join("aa11.nca").join("00")).unwrap(), "a");
        assert_eq!(fs::read_to_string(fw.to.join("bb22.nca").join("00")).unwrap(), "meta");
        assert!(!fw.to.join("old.nca").exists());
        assert_eq!(sync_bios(&fw).unwrap(), 0, "up to date");
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn launch_brings_its_bios_rules() {
        let table = TABLE.replace(r#""dataSubdirs": ["config"] }"#, r#""dataSubdirs": ["config"],
          "biosFiles": [{ "from": "bios/switch2", "files": ["prod.keys"], "to": "user/keys" }] }"#);
        let paths = fake_retrobat("rules", &table);
        let l = resolve(&paths, &la("switch2", "lichii", "g.xci")).unwrap();
        assert_eq!(l.bios.len(), 1);
        assert_eq!(l.bios[0].from, paths.rel("bios/switch2"));
        assert_eq!(l.bios[0].to, paths.rel("emulators/lichii/user/keys"));
        let evil = table.replace(r#""to": "user/keys""#, r#""to": "../../../Windows""#);
        let paths = fake_retrobat("rules-evil", &evil);
        assert!(matches!(resolve(&paths, &la("switch2", "lichii", "g.xci")), Err(LaunchError::Unsafe { .. })));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn reads_es_arguments() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let a = parse_args(&s(&[
            "-system", "switch2", "-emulator", "lichii", "-p1index", "0", "-p1guid", "0300abcd", "-p1path", r"\\?\HID#1",
            "-p1name", "Pad", "-p1nbbuttons", "11", "-rom", r"C:\roms\switch2\My Game.sw2",
        ]))
        .unwrap();
        assert_eq!((a.system.as_str(), a.emulator.as_str()), ("switch2", "lichii"));
        assert_eq!(a.rom, r"C:\roms\switch2\My Game.sw2");
        assert_eq!((a.players.len(), a.players[0].name.as_str()), (1, "Pad"));
        // An empty %EMULATOR%, and a path that arrived in pieces
        let a = parse_args(&s(&["-system", "switch2", "-emulator", "-rom", r"C:\My", "Game.xci"])).unwrap();
        assert_eq!((a.emulator.as_str(), a.rom.as_str()), ("", r"C:\My Game.xci"));
        assert!(parse_args(&s(&["-system", "switch2"])).is_err());
    }

    #[test]
    fn unpacked_games_start_from_exefs_main() {
        let d = std::env::temp_dir().join(format!("rua-unpacked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let game = d.join("Some Game.sw2");
        fs::create_dir_all(game.join("base").join("exefs")).unwrap();
        fs::create_dir_all(game.join("base").join("romfs")).unwrap();
        fs::write(game.join("base").join("exefs").join("main"), "m").unwrap();
        let main = game.join("base").join("exefs").join("main").display().to_string();
        assert_eq!(game_file(&game.display().to_string()), main);

        let flat = d.join("Flat.sw2");
        fs::create_dir_all(flat.join("exefs")).unwrap();
        fs::write(flat.join("exefs").join("main"), "m").unwrap();
        assert_eq!(game_file(&flat.display().to_string()), flat.join("exefs").join("main").display().to_string());

        let ps5 = d.join("Some Game.ps5");
        fs::create_dir_all(ps5.join("sce_module")).unwrap();
        let rom = ps5.display().to_string();
        assert!(matches!(check_game(&rom), Err(LaunchError::NoEboot(_))));
        assert!(matches!(check_game(&format!("{rom}-gone")), Err(LaunchError::GameGone(_))));
        fs::write(ps5.join("sce_module").join("eboot.bin"), "e").unwrap();
        assert!(check_game(&rom).is_ok());
        assert_eq!(game_file(&ps5.display().to_string()), ps5.join("sce_module").join("eboot.bin").display().to_string());
        fs::write(ps5.join("eboot.bin"), "e").unwrap();
        assert_eq!(game_file(&ps5.display().to_string()), ps5.join("eboot.bin").display().to_string());

        let file = d.join("Game.xci");
        fs::write(&file, "x").unwrap();
        assert_eq!(game_file(&file.display().to_string()), file.display().to_string());
        let empty = d.join("Empty.sw2");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(game_file(&empty.display().to_string()), empty.display().to_string());
        fs::remove_dir_all(&d).ok();
    }
}
