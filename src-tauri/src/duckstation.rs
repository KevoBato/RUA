//! DuckStation and its forks (Riverhorse), set up before every game the way
//! RetroBat's emulatorLauncher sets up its own DuckStation (ported from
//! `Duckstation.Generator.cs` and `Duckstation.Controllers.cs`): RetroBat's
//! bios and saves folders, no first-start wizard or questions, the players'
//! pads, and RetroBat's shortcuts (Select + Start closes the game).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::controls::EsPlayer;
use crate::ini::Ini;
use crate::retrobat::RetroBatPaths;
use crate::sdl::Device;
use crate::settings::IniEdit;

/// Its settings file, next to its program (which makes it portable).
pub const CONFIG: &str = "settings.ini";

/// Where it keeps what RetroBat keeps in folders of its own.
fn folders(paths: &RetroBatPaths, system: &str, emulator: &str) -> [(&'static str, &'static str, PathBuf); 3] {
    let saves = paths.root.join("saves").join(system).join(emulator);
    [
        ("MemoryCards", "Directory", saves.join("memcards")),
        ("Folders", "SaveStates", saves.join("sstates")),
        ("Folders", "Screenshots", paths.root.join("screenshots").join(emulator)),
    ]
}

/// The folders to make before it starts.
pub fn folders_to_make(paths: &RetroBatPaths, system: &str, emulator: &str) -> Vec<PathBuf> {
    folders(paths, system, emulator).into_iter().map(|(_, _, dir)| dir).collect()
}

/// The settings every game starts with.
pub fn basics(paths: &RetroBatPaths, system: &str, emulator: &str, emulator_dir: &Path) -> Vec<IniEdit> {
    let edit = |section: &str, key: &str, value: String| IniEdit {
        file: emulator_dir.join(CONFIG),
        section: section.to_string(),
        key: key.to_string(),
        value,
        plain: true,
    };
    let mut out: Vec<IniEdit> = [
        ("Main", "SetupWizardIncomplete", "false"),
        ("Main", "StartFullscreen", "true"),
        ("Main", "ConfirmPowerOff", "false"),
        ("Main", "SaveStateOnExit", "false"),
        ("Main", "PauseOnFocusLoss", "true"),
        ("Main", "DoubleClickTogglesFullscreen", "false"),
        // RUA does the updates
        ("AutoUpdater", "CheckAtStartup", "false"),
        ("MemoryCards", "UsePlaylistTitle", "true"),
    ]
    .iter()
    .map(|(s, k, v)| edit(s, k, v.to_string()))
    .collect();
    out.push(edit("BIOS", "SearchDirectory", paths.root.join("bios").display().to_string()));
    out.extend(folders(paths, system, emulator).into_iter().map(|(s, k, dir)| edit(s, k, dir.display().to_string())));
    out
}

/// Whether RetroBat's bios folder has a file that can be a PlayStation BIOS:
/// DuckStation takes any name, and goes by the size (a PS1's, PS2's or PS3's).
pub fn has_bios(paths: &RetroBatPaths) -> bool {
    const SIZES: [u64; 3] = [0x80000, 0x400000, 0x3E66F0];
    std::fs::read_dir(paths.root.join("bios")).is_ok_and(|dir| {
        dir.flatten().any(|f| f.metadata().is_ok_and(|m| m.is_file() && SIZES.contains(&m.len())))
    })
}

/// A controller's button and the SDL input it's on, by place: the bottom
/// button is Cross on every pad.
const BUTTONS: [(&str, &str); 24] = [
    ("Up", "DPadUp"),
    ("Right", "DPadRight"),
    ("Down", "DPadDown"),
    ("Left", "DPadLeft"),
    ("Triangle", "Y"),
    ("Circle", "B"),
    ("Cross", "A"),
    ("Square", "X"),
    ("Select", "Back"),
    ("Start", "Start"),
    ("L1", "LeftShoulder"),
    ("R1", "RightShoulder"),
    ("L2", "+LeftTrigger"),
    ("R2", "+RightTrigger"),
    ("L3", "LeftStick"),
    ("R3", "RightStick"),
    ("LLeft", "-LeftX"),
    ("LRight", "+LeftX"),
    ("LUp", "-LeftY"),
    ("LDown", "+LeftY"),
    ("RLeft", "-RightX"),
    ("RRight", "+RightX"),
    ("RUp", "-RightY"),
    ("RDown", "+RightY"),
];

/// The emulator's own keyboard layout, for a player without a pad.
const KEYS: [(&str, &str); 24] = [
    ("Up", "Up"),
    ("Right", "Right"),
    ("Down", "Down"),
    ("Left", "Left"),
    ("Triangle", "I"),
    ("Circle", "L"),
    ("Cross", "K"),
    ("Square", "J"),
    ("Select", "Backspace"),
    ("Start", "Return"),
    ("L1", "Q"),
    ("R1", "E"),
    ("L2", "1"),
    ("R2", "3"),
    ("L3", "2"),
    ("R3", "4"),
    ("LLeft", "A"),
    ("LRight", "D"),
    ("LUp", "W"),
    ("LDown", "S"),
    ("RLeft", "F"),
    ("RRight", "H"),
    ("RUp", "T"),
    ("RDown", "G"),
];

/// RetroBat's shortcuts for DuckStation: what it does, its key, and the
/// button held together with Select. Select + B is RetroBat's own (its
/// in-game panel, or RUA's Control Center).
const SHORTCUTS: [(&str, &str, &str); 11] = [
    ("PowerOff", "Escape", "Start"),
    ("OpenPauseMenu", "F1", "A"),
    ("SaveSelectedSaveState", "F2", "X"),
    ("LoadSelectedSaveState", "F4", "Y"),
    ("SelectPreviousSaveStateSlot", "F6", "DPadDown"),
    ("SelectNextSaveStateSlot", "F7", "DPadUp"),
    ("Screenshot", "F8", "RightStick"),
    ("ChangeDisc", "F11", "RightShoulder"),
    ("TogglePause", "P", "LeftStick"),
    ("Rewind", "Backspace", "DPadLeft"),
    ("FastForward", "L", "DPadRight"),
];

/// The number DuckStation gives each of `devices` (`SDL-0`): SDL's player
/// number, or the first free one (`SDLInputSource::OpenDevice`).
fn numbers(devices: &[Device]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for d in devices {
        let n = if d.player >= 0 && !out.contains(&d.player) {
            d.player
        } else {
            (0..).find(|n| !out.contains(n)).unwrap_or(0)
        };
        out.push(n);
    }
    out
}

/// Which `[PadN]` a player is: with three or more, a multitap in the first
/// port holds players 1 to 4 (RetroBat's `multitapPadNb`).
fn pad_section(player: u32, multitap: bool) -> u32 {
    match player {
        2..=4 if multitap => player + 1,
        5 if multitap => 2,
        p => p,
    }
}

/// Writes the players' pads and RetroBat's shortcuts. `choices` are the
/// player's controller options (`player1_type`, `deadzone`).
pub fn controls(ini: &mut Ini, pads: &[(EsPlayer, &Device)], devices: &[Device], choices: &HashMap<String, String>) {
    // Without an SDL gamepad mapping it has no buttons by these names
    let pads: Vec<_> = pads.iter().filter(|(p, d)| (1..=8).contains(&p.player) && d.mapping.is_some()).collect();
    let last = pads.iter().map(|(p, _)| p.player).max().unwrap_or(0);
    let multitap = last > 2;
    let mode = match last {
        0..=2 => "Disabled",
        3..=5 => "Port1Only",
        _ => "BothPorts",
    };
    let kind = |player: u32| choices.get(&format!("player{player}_type")).map_or("AnalogController", String::as_str);
    ini.set("ControllerPorts", "MultitapMode", mode);
    ini.set("InputSources", "SDL", "true");
    for other in ["XInput", "DInput", "RawInput"] {
        ini.set("InputSources", other, "false");
    }

    // A keyboard layout of the player's own stays
    let own_keys = pads.is_empty() && ini.keys("Pad1").iter().any(|k| ini.get("Pad1", k).is_some_and(|v| v.contains("Keyboard/")));
    for n in 1..=8 {
        if n > 1 || !own_keys {
            ini.remove_where(&format!("Pad{n}"), |_| true);
        }
    }
    ini.set("Pad1", "Type", kind(1));
    if pads.is_empty() && !own_keys {
        for (button, key) in KEYS {
            ini.set("Pad1", button, &format!("Keyboard/{key}"));
        }
    }

    let numbers = numbers(devices);
    let number_of = |d: &Device| devices.iter().position(|o| o.order == d.order).map_or(0, |i| numbers[i]);
    for (p, d) in &pads {
        let section = format!("Pad{}", pad_section(p.player, multitap));
        let pad = format!("SDL-{}", number_of(d));
        ini.set(&section, "Type", kind(p.player));
        for (button, input) in BUTTONS {
            ini.set(&section, button, &format!("{pad}/{input}"));
        }
        ini.set(&section, "Analog", &format!("{pad}/Guide"));
        if kind(p.player) == "AnalogController" {
            ini.set(&section, "LargeMotor", &format!("{pad}/LargeMotor"));
            ini.set(&section, "SmallMotor", &format!("{pad}/SmallMotor"));
            let zone = choices.get("deadzone").and_then(|v| v.parse::<u32>().ok()).filter(|v| *v <= 100).unwrap_or(15);
            ini.set(&section, "AnalogDeadzone", &format!("{:.6}", zone as f64 / 100.0));
            ini.set(&section, "AnalogSensitivity", "1.330000");
        }
    }

    let first = pads.iter().find(|(p, _)| p.player == 1).map(|(_, d)| format!("SDL-{}", number_of(d)));
    ini.remove_where("Hotkeys", |k| SHORTCUTS.iter().any(|(name, ..)| *name == k));
    // Without one set, the emulator puts it on both sticks' buttons
    ini.set("Hotkeys", "ToggleFastForward", "Keyboard/Space");
    for (name, key, button) in SHORTCUTS {
        // These two are buttons in the keyboard layout above
        let key = match name {
            "FastForward" if pads.is_empty() => "Tab",
            "Rewind" if pads.is_empty() => "R",
            _ => key,
        };
        ini.add("Hotkeys", name, &format!("Keyboard/{key}"));
        if let Some(pad) = &first {
            ini.add("Hotkeys", name, &format!("{pad}/Back & {pad}/{button}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(order: usize, player: i32, mapping: bool) -> Device {
        Device {
            order,
            name: format!("Pad {order}"),
            path: String::new(),
            guid: "0".repeat(32),
            vendor: 1,
            product: 2,
            mapping: mapping.then(|| "guid,Pad,a:b0,".to_string()),
            player,
        }
    }

    fn player(n: u32) -> EsPlayer {
        EsPlayer { player: n, ..Default::default() }
    }

    fn empty() -> Ini {
        Ini::load(Path::new("no such file.ini")).unwrap()
    }

    #[test]
    fn pads_and_shortcuts_are_written_by_sdl_number() {
        let devices = [device(0, 1, true), device(1, 1, true), device(2, -1, false)];
        assert_eq!(numbers(&devices), [1, 0, 2], "a number in use goes to the next free one");
        let mut ini = empty();
        ini.set("Pad1", "Cross", "Keyboard/K");
        ini.set("Pad2", "Cross", "SDL-9/A");
        ini.set("Hotkeys", "PowerOff", "Keyboard/Z");
        ini.set("Hotkeys", "AudioMute", "Keyboard/M");
        let choices = HashMap::from([("deadzone".to_string(), "20".to_string()), ("player2_type".into(), "DigitalController".into())]);
        controls(&mut ini, &[(player(1), &devices[0]), (player(2), &devices[1])], &devices, &choices);
        assert_eq!(ini.get("Pad1", "Cross").as_deref(), Some("SDL-1/A"));
        assert_eq!(ini.get("Pad1", "LUp").as_deref(), Some("SDL-1/-LeftY"));
        assert_eq!(ini.get("Pad1", "AnalogDeadzone").as_deref(), Some("0.200000"));
        assert_eq!(ini.get("Pad2", "Type").as_deref(), Some("DigitalController"));
        assert_eq!(ini.get("Pad2", "Cross").as_deref(), Some("SDL-0/A"));
        assert_eq!(ini.get("ControllerPorts", "MultitapMode").as_deref(), Some("Disabled"));
        assert_eq!(ini.all("Hotkeys", "PowerOff"), ["Keyboard/Escape", "SDL-1/Back & SDL-1/Start"]);
        assert_eq!(ini.get("Hotkeys", "AudioMute").as_deref(), Some("Keyboard/M"), "the player's own");
    }

    #[test]
    fn three_players_share_a_multitap() {
        let devices: Vec<Device> = (0..3).map(|i| device(i, i as i32, true)).collect();
        let mut ini = empty();
        let pads: Vec<_> = devices.iter().enumerate().map(|(i, d)| (player(i as u32 + 1), d)).collect();
        controls(&mut ini, &pads, &devices, &HashMap::new());
        assert_eq!(ini.get("ControllerPorts", "MultitapMode").as_deref(), Some("Port1Only"));
        assert_eq!(ini.get("Pad3", "Cross").as_deref(), Some("SDL-1/A"));
        assert_eq!(ini.get("Pad4", "Cross").as_deref(), Some("SDL-2/A"));
        assert_eq!(ini.get("Pad2", "Cross"), None);
    }

    #[test]
    fn without_a_pad_the_keyboard_plays() {
        let mut ini = empty();
        ini.set("Pad1", "Cross", "SDL-0/A");
        controls(&mut ini, &[], &[], &HashMap::new());
        assert_eq!(ini.get("Pad1", "Cross").as_deref(), Some("Keyboard/K"));
        ini.set("Pad1", "Cross", "Keyboard/X");
        controls(&mut ini, &[], &[], &HashMap::new());
        assert_eq!(ini.get("Pad1", "Cross").as_deref(), Some("Keyboard/X"), "the player's own layout");
        assert_eq!(ini.all("Hotkeys", "PowerOff"), ["Keyboard/Escape"]);
        assert_eq!(ini.all("Hotkeys", "Rewind"), ["Keyboard/R"], "Backspace is Select");
    }

    #[test]
    fn a_bios_goes_by_its_size() {
        let root = std::env::temp_dir().join(format!("rua-duck-{}", std::process::id()));
        std::fs::create_dir_all(root.join("bios")).unwrap();
        let paths = RetroBatPaths::new(&root);
        std::fs::write(root.join("bios").join("scph5501.bin"), "cut off").unwrap();
        assert!(!has_bios(&paths));
        std::fs::write(root.join("bios").join("any name.bin"), vec![0u8; 0x80000]).unwrap();
        assert!(has_bios(&paths));
        std::fs::remove_dir_all(&root).ok();
    }
}
