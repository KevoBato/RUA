//! Controllers for the emulators of RUA's systems, set up before every game
//! the way RetroBat's emulatorLauncher does for its own:
//! - which pad is which player comes from EmulationStation
//!   (`%CONTROLLERSCONFIG%`: `-p1index 0 -p1guid ... -p1path "..." -p1name "..."`);
//! - each player's pad is found among the devices RetroBat's SDL3 lists, by
//!   device path, then make and model, then name (as `Controller.Sdl3Controller`);
//! - its buttons are written into the emulator's settings from its SDL3
//!   gamepad mapping.
//!
//! `eden`: the Eden family (Eglantine, Lichii), a port of RetroBat's
//! `Eden.Controllers.cs` for SDL3 builds, with its exit and pause shortcuts.

use std::path::Path;

use crate::ini::Ini;
use crate::sdl::Device;

/// A player as EmulationStation passes them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsPlayer {
    /// 1 for player 1.
    pub player: u32,
    pub index: i64,
    /// ES's SDL2 GUID of the pad.
    pub guid: String,
    pub path: String,
    pub name: String,
}

/// The `-pN...` arguments of `%CONTROLLERSCONFIG%`, by player.
pub fn parse_players(args: &[String]) -> Vec<EsPlayer> {
    let mut players: Vec<EsPlayer> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let Some(rest) = a.strip_prefix("-p") else {
            i += 1;
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let field = &rest[digits.len()..];
        let (Ok(n), Some(value)) = (digits.parse::<u32>(), args.get(i + 1)) else {
            i += 1;
            continue;
        };
        let p = match players.iter_mut().position(|p| p.player == n) {
            Some(at) => &mut players[at],
            None => {
                players.push(EsPlayer { player: n, ..Default::default() });
                players.last_mut().unwrap()
            }
        };
        match field {
            "index" => p.index = value.parse().unwrap_or(-1),
            "guid" => p.guid = value.to_ascii_lowercase(),
            "path" => p.path = value.clone(),
            "name" => p.name = value.clone(),
            _ => {}
        }
        i += 2;
    }
    players.sort_by_key(|p| p.player);
    players
}

/// `USB\VID_x&PID_y\7&abc&0&1` without what changes with the port
/// (RetroBat's `ShortenDevicePath`).
fn shorten(path: &str) -> String {
    if path.to_ascii_uppercase().starts_with("USB\\") {
        if let (Some(split), Some(and)) = (path.rfind('\\'), path.rfind('&')) {
            if and > split {
                return format!("{}{}", &path[..=split], &path[and + 1..]);
            }
        }
    }
    path.to_string()
}

fn same_path(a: &str, b: &str) -> bool {
    !a.is_empty() && (a.eq_ignore_ascii_case(b) || shorten(a).eq_ignore_ascii_case(&shorten(b)))
}

/// Bus, vendor and product from an SDL GUID string.
fn guid_ids(guid: &str) -> Option<(String, u16, u16)> {
    if guid.len() != 32 || !guid.is_ascii() {
        return None;
    }
    let le = |at: usize| u16::from_str_radix(&format!("{}{}", &guid[at + 2..at + 4], &guid[at..at + 2]), 16).ok();
    Some((guid[..4].to_string(), le(8)?, le(16)?))
}

/// Each player's device, the way RetroBat pairs them: by path, then by bus,
/// vendor and product in order, then by name, then the last one left.
pub fn match_players<'a>(players: &[EsPlayer], devices: &'a [Device]) -> Vec<(EsPlayer, &'a Device)> {
    let mut free: Vec<&Device> = devices.iter().collect();
    let mut found: Vec<Option<&Device>> = vec![None; players.len()];
    fn take<'a>(free: &mut Vec<&'a Device>, pick: &dyn Fn(&Device) -> bool) -> Option<&'a Device> {
        let at = free.iter().position(|d| pick(d))?;
        Some(free.remove(at))
    }
    for (i, p) in players.iter().enumerate() {
        found[i] = take(&mut free, &|d| d.path.eq_ignore_ascii_case(&p.path) && !p.path.is_empty())
            .or_else(|| take(&mut free, &|d| same_path(&d.path, &p.path)));
    }
    let mut order: Vec<usize> = (0..players.len()).filter(|&i| found[i].is_none()).collect();
    order.sort_by_key(|&i| players[i].index);
    for i in order {
        if let Some((bus, vendor, product)) = guid_ids(&players[i].guid) {
            found[i] = take(&mut free, &|d| {
                let dbus = d.guid.get(..4).unwrap_or("");
                d.vendor == vendor && d.product == product && (dbus == "0000" || dbus == bus)
            });
        }
    }
    for (i, p) in players.iter().enumerate() {
        if found[i].is_none() {
            found[i] = take(&mut free, &|d| d.name.eq_ignore_ascii_case(&p.name));
        }
    }
    let left: Vec<usize> = (0..players.len()).filter(|&i| found[i].is_none()).collect();
    if left.len() == 1 && free.len() == 1 {
        found[left[0]] = Some(free[0]);
    }
    players.iter().cloned().zip(found).filter_map(|(p, d)| Some((p, d?))).collect()
}

/// What a pad position is wired to on the device: SDL3 mapping element
/// (`a:b0`, `dpup:h0.1`, `lefttrigger:a4`) to button, hat or axis.
#[derive(Debug, Clone, PartialEq)]
enum Raw {
    Button(u32),
    /// Hat and its direction mask (1 up, 2 right, 4 down, 8 left).
    Hat(u32, u32),
    /// Axis and its pressed side (-1 or +1).
    Axis(u32, i32),
}

fn raw_input(mapping: &str, element: &str) -> Option<Raw> {
    let value = mapping.split(',').skip(2).find_map(|item| {
        let (k, v) = item.split_once(':')?;
        (k.trim() == element).then(|| v.trim().to_string())
    })?;
    let (value, inverted) = match value.strip_suffix('~') {
        Some(v) => (v.to_string(), true),
        None => (value, false),
    };
    let (sign, value) = match value.as_bytes().first() {
        Some(b'+') => (1, &value[1..]),
        Some(b'-') => (-1, &value[1..]),
        _ => (0, value.as_str()),
    };
    let num = |s: &str| s.parse::<u32>().ok();
    match value.get(..1)? {
        "b" => Some(Raw::Button(num(&value[1..])?)),
        "h" => {
            let (hat, mask) = value[1..].split_once('.')?;
            Some(Raw::Hat(num(hat)?, num(mask)?))
        }
        "a" => {
            let mut side = if sign != 0 {
                sign
            } else if element.ends_with("trigger") {
                1
            } else {
                -1
            };
            if inverted {
                side = -side;
            }
            Some(Raw::Axis(num(&value[1..])?, side))
        }
        _ => None,
    }
}

/// Eden's settings name, the SDL3 element it's read from. A Switch pad's
/// A is on the right: SDL's east; its B is south (RetroBat's own layout).
const EDEN_BUTTONS: [(&str, &str); 16] = [
    ("button_minus", "back"),
    ("button_plus", "start"),
    ("button_a", "b"),
    ("button_b", "a"),
    ("button_y", "x"),
    ("button_x", "y"),
    ("button_dup", "dpup"),
    ("button_ddown", "dpdown"),
    ("button_dleft", "dpleft"),
    ("button_dright", "dpright"),
    ("button_l", "leftshoulder"),
    ("button_r", "rightshoulder"),
    ("button_zl", "lefttrigger"),
    ("button_zr", "righttrigger"),
    ("button_lstick", "leftstick"),
    ("button_rstick", "rightstick"),
];

/// Eden leaves out the name CRC (characters 4 to 8) of the SDL GUID.
fn eden_guid(guid: &str) -> String {
    if guid.len() == 32 && guid.is_ascii() {
        format!("{}0000{}", &guid[..4], &guid[8..])
    } else {
        guid.to_string()
    }
}

fn eden_input(raw: &Raw, port: usize, guid: &str) -> String {
    let base = format!("engine:sdl,port:{port},guid:{guid}");
    match raw {
        Raw::Button(b) => format!("{base},button:{b}"),
        Raw::Hat(h, mask) => {
            let dir = match mask {
                1 => "up",
                2 => "right",
                4 => "down",
                8 => "left",
                _ => "",
            };
            format!("{base},hat:{h},direction:{dir}")
        }
        Raw::Axis(a, side) => format!("{base},axis:{a},threshold:0.500000,invert:{}", if *side < 0 { "-" } else { "+" }),
    }
}

/// The player's controller options (RetroBat's Eden ones), from the
/// system's or the game's advanced options; AUTO keeps RetroBat's defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PadOptions {
    /// Players 1 to 4: 0 Pro Controller, 1 dual Joy-Con, 2 left Joy-Con,
    /// 3 right Joy-Con, 4 handheld, 5 GameCube.
    pub types: [u8; 4],
    /// A/B and X/Y swapped: A at the bottom, as on an Xbox pad.
    pub invert_buttons: bool,
    /// In percent.
    pub deadzone: u32,
    pub range: u32,
    pub motion: bool,
    /// SDL3's own pad view, without Windows raw input.
    pub no_raw_input: bool,
    /// The emulator's "which controllers?" screen in multiplayer games.
    pub controller_applet: bool,
}

impl Default for PadOptions {
    fn default() -> Self {
        PadOptions { types: [0; 4], invert_buttons: false, deadzone: 15, range: 100, motion: false, no_raw_input: false, controller_applet: false }
    }
}

impl PadOptions {
    pub fn from_options(options: &std::collections::HashMap<String, String>) -> Self {
        let mut o = PadOptions::default();
        let get = |name: &str| options.get(name).map(|v| v.trim());
        let on = |name: &str| get(name).map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        for (i, t) in o.types.iter_mut().enumerate() {
            if let Some(v) = get(&format!("player{}_type", i + 1)).and_then(|v| v.parse::<u8>().ok()).filter(|v| *v <= 5) {
                *t = v;
            }
        }
        o.invert_buttons = on("invert_buttons").unwrap_or(false);
        if let Some(v) = get("deadzone").and_then(|v| v.parse().ok()).filter(|v| *v <= 100) {
            o.deadzone = v;
        }
        if let Some(v) = get("range").and_then(|v| v.parse().ok()).filter(|v| (10..=200).contains(v)) {
            o.range = v;
        }
        o.motion = on("motion").unwrap_or(false);
        o.no_raw_input = on("norawinput").unwrap_or(false);
        o.controller_applet = on("controller_applet").unwrap_or(false);
        o
    }

    /// The `deadzone:..,range:..` of a stick entry, as RetroBat writes them.
    fn stick(&self) -> String {
        format!("deadzone:{},range:{:.6}", self.deadzone as f64 / 100.0, self.range as f64 / 100.0)
    }
}

/// RetroBat's controller shortcuts for an Eden-family emulator, with its own
/// name in "Exit <name>": Minus + Plus (Select + Start) quits, as everywhere
/// in RetroBat, without asking first.
pub fn eden_shortcuts(ini: &mut Ini, app: &str, options: &PadOptions) {
    let exit = format!("Exit%20{}", app.replace(' ', "%20"));
    let prefix = "Shortcuts\\Main%20Window";
    for k in ini.keys("UI") {
        if !(k.starts_with(prefix) && k.ends_with("KeySeq")) {
            continue;
        }
        let v = ini.get("UI", &k).unwrap_or_default();
        let clash = (v == "F8" && !k.contains("Capture%20Screenshot"))
            || (v == "P" && !k.contains("Pause%20Emulation"))
            || (v == "Esc" && !k.contains(&exit))
            || (v == "F" && !k.contains("\\Fullscreen\\"));
        if clash {
            ini.set("UI", &k, "");
        }
    }
    // RetroBat's own Eden basics: quit without "are you sure?", hide the
    // mouse, pause in the background, no NCA check pop-up. And no "Update
    // Available" one: a pad can't close it, and RUA does the updates
    for (section, key, default, value) in [
        ("UI", "confirmStop", "false", "2"),
        ("UI", "hideInactiveMouse", "true", "true"),
        ("UI", "pauseWhenInBackground", "false", "true"),
        ("System", "hide_nca_verification_popup", "false", "true"),
        ("UI", "check_for_updates", "false", "false"),
    ] {
        ini.set(section, &format!("{key}\\default"), default);
        ini.set(section, key, value);
    }
    // RetroBat turns the "which controllers?" screen off unless asked; newer
    // builds read controller_applet_mode (2 off, 1 real hardware)
    if options.controller_applet {
        ini.set("UI", "disableControllerApplet\\default", "true");
        ini.set("UI", "disableControllerApplet", "false");
        if ini.get("LibraryApplet", "controller_applet_mode").as_deref() != Some("1") {
            ini.set("LibraryApplet", "controller_applet_mode\\default", "true");
            ini.set("LibraryApplet", "controller_applet_mode", "0");
        }
    } else {
        ini.set("UI", "disableControllerApplet\\default", "false");
        ini.set("UI", "disableControllerApplet", "true");
        ini.set("LibraryApplet", "controller_applet_mode\\default", "false");
        ini.set("LibraryApplet", "controller_applet_mode", "2");
    }
    let mut set = |name: &str, keys: &str, pad: &str| {
        ini.set("UI", &format!("{prefix}\\{name}\\KeySeq\\default"), "false");
        ini.set("UI", &format!("{prefix}\\{name}\\KeySeq"), keys);
        ini.set("UI", &format!("{prefix}\\{name}\\Controller_KeySeq\\default"), "false");
        ini.set("UI", &format!("{prefix}\\{name}\\Controller_KeySeq"), pad);
    };
    set("Capture%20Screenshot", "F8", "Right_Stick+Minus");
    // No pad shortcut: Select + B opens the Control Center, as in RetroBat
    set("Continue\\Pause%20Emulation", "P", "");
    set(&exit, "Esc", "Minus+Plus");
    set("Fullscreen", "F", "Left_Stick+Minus");
    ini.set("UI", &format!("{prefix}\\Toggle%20Cheat%20Overlay\\Controller_KeySeq\\default"), "false");
    ini.set("UI", &format!("{prefix}\\Toggle%20Cheat%20Overlay\\Controller_KeySeq"), "");
}

/// Writes the players' pads into an Eden-family `qt-config.ini`: RetroBat's
/// `CreateControllerConfiguration` for SDL3 builds, with its defaults (Pro
/// Controller, dead zone 15%, motion off). Players whose pad has no SDL3
/// gamepad mapping are left out.
pub fn eden_controls(ini: &mut Ini, pads: &[(EsPlayer, &Device)], devices: &[Device], options: &PadOptions) {
    let set = |ini: &mut Ini, key: &str, default: bool, value: &str| {
        ini.set("Controls", &format!("{key}\\default"), if default { "true" } else { "false" });
        ini.set("Controls", key, value);
    };
    ini.set("Controls", "enable_raw_input\\default", if options.no_raw_input { "true" } else { "false" });
    ini.set("Controls", "enable_raw_input", if options.no_raw_input { "false" } else { "true" });
    ini.remove_where("Controls", |k| (0..10).any(|i| k.starts_with(&format!("player_{i}"))));
    if options.motion {
        set(ini, "motion_device", true, "\"engine:motion_emu,update_period:100,sensitivity:0.01\"");
        set(ini, "motion_enabled", true, "true");
    } else {
        set(ini, "motion_device", true, "[empty]");
        set(ini, "motion_enabled", false, "false");
    }
    set(ini, "enable_accurate_vibrations", false, "true");
    let zone = options.stick();

    let mut joycon_port = 0;
    for (p, d) in pads {
        let index = p.player.saturating_sub(1);
        let kind = options.types.get(index as usize).copied().unwrap_or(0);
        // Handheld is Eden's player 9
        let player = if kind == 4 { "player_8_".to_string() } else { format!("player_{index}_") };
        let k = |name: &str| format!("{player}{name}");
        let joycons = d.name.contains("Joy-Con") && d.name.contains("L/R");
        let Some(mapping) = d.mapping.as_deref().filter(|_| !joycons).or(joycons.then_some("")) else {
            continue;
        };
        let guid = eden_guid(&d.guid);
        let port = devices.iter().filter(|o| o.order < d.order && eden_guid(&o.guid) == guid).count();
        let xinput = d.vendor == 0x045e;

        set(ini, &k("type"), kind == 0, &kind.to_string());
        set(ini, &k("connected"), p.player == 1 && kind != 4, "true");
        set(ini, &k("vibration_enabled"), true, "true");
        ini.set("Controls", &format!("{}\\default", k("left_vibration_device")), "true");
        ini.set("Controls", &format!("{}\\default", k("right_vibration_device")), "true");
        set(ini, &k("vibration_strength"), !xinput, if xinput { "70" } else { "100" });

        if joycons {
            let jc = |pad: u8, what: &str| {
                format!("\"engine:joycon,guid:0000000000000000000000000000000{pad},port:{joycon_port},pad:{pad},{what}\"")
            };
            set(ini, &k("motionleft"), false, &jc(1, "motion:0"));
            set(ini, &k("motionright"), false, &jc(2, "motion:1"));
            for (name, pad, button) in [
                ("button_minus", 1, 65536),
                ("button_plus", 2, 131072),
                ("button_b", 2, 1024),
                ("button_a", 2, 2048),
                ("button_x", 2, 512),
                ("button_y", 2, 256),
                ("button_dup", 1, 2),
                ("button_ddown", 1, 1),
                ("button_dleft", 1, 8),
                ("button_dright", 1, 4),
                ("button_l", 1, 64),
                ("button_r", 2, 16384),
                ("button_zl", 1, 128),
                ("button_zr", 2, 32768),
                ("button_lstick", 1, 524288),
                ("button_rstick", 2, 262144),
                ("button_home", 2, 1048576),
                ("button_screenshot", 1, 2097152),
            ] {
                set(ini, &k(name), false, &jc(pad, &format!("button:{button}")));
            }
            for name in ["button_slleft", "button_srleft", "button_slright", "button_srright"] {
                set(ini, &k(name), false, "[empty]");
            }
            set(ini, &k("lstick"), false, &format!(
                "\"engine:joycon,axis_x:0,guid:00000000000000000000000000000001,port:{joycon_port},pad:1,axis_y:1,{zone}\""));
            set(ini, &k("rstick"), false, &format!(
                "\"engine:joycon,axis_x:2,guid:00000000000000000000000000000002,port:{joycon_port},pad:2,axis_y:3,{zone}\""));
            joycon_port += 1;
            continue;
        }

        if xinput {
            set(ini, &k("motionleft"), true, "[empty]");
            set(ini, &k("motionright"), true, "[empty]");
            // An Xbox pad has no motion: with motion on, a single Joy-Con
            // player tilts with a stick click, as in RetroBat
            if options.motion && (kind == 2 || kind == 3) {
                if let Some(raw) = raw_input(mapping, if kind == 3 { "leftstick" } else { "rightstick" }) {
                    let v = format!("\"{}\"", eden_input(&raw, port, &guid));
                    let (on, off) = if kind == 2 { ("motionleft", "motionright") } else { ("motionright", "motionleft") };
                    set(ini, &k(on), false, &v);
                    set(ini, &k(off), false, "[empty]");
                }
            }
        } else {
            let motion = format!("\"engine:sdl,motion:0,port:{port},guid:{guid}\"");
            set(ini, &k("motionleft"), false, &motion);
            set(ini, &k("motionright"), false, &motion);
        }
        for (name, element) in EDEN_BUTTONS {
            let name = match (options.invert_buttons, name) {
                (true, "button_a") => "button_b",
                (true, "button_b") => "button_a",
                (true, "button_x") => "button_y",
                (true, "button_y") => "button_x",
                _ => name,
            };
            match raw_input(mapping, element) {
                Some(raw) => set(ini, &k(name), false, &format!("\"{}\"", eden_input(&raw, port, &guid))),
                None => set(ini, &k(name), false, "[empty]"),
            }
        }
        for name in [
            "button_sl",
            "button_sr",
            "button_slleft",
            "button_srleft",
            "button_slright",
            "button_srright",
            "button_home",
            "button_screenshot",
        ] {
            set(ini, &k(name), false, "[empty]");
        }
        for (stick, x, y) in [("lstick", "leftx", "lefty"), ("rstick", "rightx", "righty")] {
            match (raw_input(mapping, x), raw_input(mapping, y)) {
                (Some(Raw::Axis(ax, sx)), Some(Raw::Axis(ay, sy))) => {
                    let mut v = format!("engine:sdl,axis_x:{ax},port:{port},guid:{guid},axis_y:{ay},{zone}");
                    if sx > 0 {
                        v += ",invert_x:-";
                    }
                    if sy > 0 {
                        v += ",invert_y:-";
                    }
                    set(ini, &k(stick), false, &format!("\"{v}\""));
                }
                _ => set(ini, &k(stick), false, "[empty]"),
            }
        }
    }
}

/// Whether the player turned automatic controller setup off in RetroBat
/// (for every system, this one, or this game).
pub fn auto_controllers_off(es_settings: &std::collections::HashMap<String, String>, system: &str, game_key: &str) -> bool {
    [
        format!("{game_key}.disableautocontrollers"),
        format!("{system}.disableautocontrollers"),
        "global.disableautocontrollers".to_string(),
    ]
    .iter()
    .find_map(|k| es_settings.get(k))
    .is_some_and(|v| v == "1")
}

/// The file an Eden-family emulator keeps its settings in.
pub fn eden_config(emulator_dir: &Path) -> std::path::PathBuf {
    emulator_dir.join("user").join("config").join("qt-config.ini")
}

#[cfg(test)]
mod tests {
    use super::*;

    const XBOX: &str = "030003f05e0400008e02000000007200,Xbox 360 Controller,a:b0,b:b1,x:b2,y:b3,back:b6,start:b7,guide:b8,leftshoulder:b4,rightshoulder:b5,leftstick:b9,rightstick:b10,dpup:h0.1,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,leftx:a0,lefty:a1,rightx:a2,righty:a3,lefttrigger:a4,righttrigger:a5,platform:Windows,";

    fn dev(order: usize, guid: &str, path: &str, name: &str) -> Device {
        let (_, vendor, product) = guid_ids(guid).unwrap();
        Device {
            order,
            name: name.into(),
            path: path.into(),
            guid: guid.into(),
            vendor,
            product,
            mapping: Some(XBOX.into()),
            player: order as i32,
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn reads_es_players() {
        let p = parse_players(&s(&[
            "-p1index", "0", "-p1guid", "030003F05E0400008E02000000007200", "-p1path", r"\\?\HID#VID_045E&PID_028E#1", "-p1name", "Xbox 360 Controller",
            "-p1nbbuttons", "11", "-p2index", "1", "-p2name", "Pad Two",
        ]));
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].player, p[0].index, p[0].guid.as_str()), (1, 0, "030003f05e0400008e02000000007200"));
        assert_eq!((p[1].player, p[1].name.as_str()), (2, "Pad Two"));
    }

    #[test]
    fn pairs_players_and_pads_like_retrobat() {
        let a = dev(0, "030003f05e0400008e02000000007200", r"\\?\HID#VID_045E&PID_028E&IG_00#a", "Xbox 360 Controller");
        let b = dev(1, "030003f05e0400008e02000000007200", r"\\?\HID#VID_045E&PID_028E&IG_01#b", "Xbox 360 Controller");
        let c = dev(2, "0300f2a54c050000e60c000000006800", r"\\?\HID#VID_054C&PID_0CE6#c", "DualSense Wireless Controller");
        let devices = vec![a, b, c];
        let players = vec![
            EsPlayer { player: 1, index: 0, guid: "0300f2a54c050000e60c000000006800".into(), path: r"\\?\hid#vid_054c&pid_0ce6#c".into(), name: "PS5".into() },
            EsPlayer { player: 2, index: 1, guid: "030003f05e0400008e02000000007200".into(), path: "xinput#1".into(), name: "X".into() },
        ];
        let m = match_players(&players, &devices);
        assert_eq!(m[0].1.order, 2, "by path");
        assert_eq!(m[1].1.order, 0, "by make and model, in order");
    }

    #[test]
    fn writes_retrobats_eden_entries() {
        let devices = vec![
            dev(0, "030003f05e0400008e02000000007200", "p0", "Xbox 360 Controller"),
            dev(1, "030003f05e0400008e02000000007200", "p1", "Xbox 360 Controller"),
        ];
        let players = vec![
            EsPlayer { player: 1, path: "p1".into(), ..Default::default() },
            EsPlayer { player: 2, path: "p0".into(), ..Default::default() },
        ];
        let pads = match_players(&players, &devices);
        let d = std::env::temp_dir().join(format!("rua-controls-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("qt-config.ini");
        std::fs::write(&f, "[Controls]\nplayer_0_button_a=old\nplayer_5_type=3\n\n[UI]\nShortcuts\\Main%20Window\\Load%20File\\KeySeq=Esc\n").unwrap();
        let mut ini = Ini::load(&f).unwrap();
        eden_controls(&mut ini, &pads, &devices, &PadOptions::default());
        eden_shortcuts(&mut ini, "Eglantine", &PadOptions::default());
        let g = "03000000" .to_string() + "5e0400008e02000000007200";
        assert_eq!(eden_guid("030003f05e0400008e02000000007200"), g);
        assert_eq!(ini.get("Controls", "player_0_button_a").unwrap(), format!("\"engine:sdl,port:1,guid:{g},button:1\""), "second of two same pads, east = b1");
        assert_eq!(ini.get("Controls", "player_1_button_b").unwrap(), format!("\"engine:sdl,port:0,guid:{g},button:0\""));
        assert_eq!(ini.get("Controls", "player_0_button_dup").unwrap(), format!("\"engine:sdl,port:1,guid:{g},hat:0,direction:up\""));
        assert_eq!(ini.get("Controls", "player_0_button_zl").unwrap(), format!("\"engine:sdl,port:1,guid:{g},axis:4,threshold:0.500000,invert:+\""));
        assert_eq!(ini.get("Controls", "player_0_lstick").unwrap(), format!("\"engine:sdl,axis_x:0,port:1,guid:{g},axis_y:1,deadzone:0.15,range:1.000000\""));
        assert_eq!(ini.get("Controls", "player_0_connected\\default").unwrap(), "true");
        assert_eq!(ini.get("Controls", "player_1_connected\\default").unwrap(), "false");
        assert!(ini.get("Controls", "player_5_type").is_none(), "old players cleared");
        assert_eq!(ini.get("UI", "Shortcuts\\Main%20Window\\Exit%20Eglantine\\Controller_KeySeq").unwrap(), "Minus+Plus");
        assert_eq!(ini.get("UI", "Shortcuts\\Main%20Window\\Continue\\Pause%20Emulation\\Controller_KeySeq").unwrap(), "");
        assert_eq!(ini.get("UI", "Shortcuts\\Main%20Window\\Load%20File\\KeySeq").unwrap(), "", "Esc is Exit's");
        assert_eq!(ini.get("UI", "confirmStop").unwrap(), "2", "quits without asking");
        assert_eq!(ini.get("UI", "check_for_updates").unwrap(), "false", "a pad can't close the update pop-up");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn follows_the_players_options() {
        let devices = vec![dev(0, "030003f05e0400008e02000000007200", "p0", "Xbox 360 Controller")];
        let players = vec![EsPlayer { player: 1, path: "p0".into(), ..Default::default() }];
        let pads = match_players(&players, &devices);
        let opts: std::collections::HashMap<String, String> =
            [("player1_type", "4"), ("invert_buttons", "1"), ("deadzone", "20"), ("range", "110"), ("norawinput", "1"), ("controller_applet", "1")]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        let o = PadOptions::from_options(&opts);
        let mut ini = Ini::load(std::path::Path::new("no-such-dir/qt-config.ini")).unwrap();
        eden_controls(&mut ini, &pads, &devices, &o);
        eden_shortcuts(&mut ini, "Eglantine", &o);
        let g = eden_guid("030003f05e0400008e02000000007200");
        assert_eq!(ini.get("Controls", "player_8_type").unwrap(), "4", "handheld is player 9");
        assert!(ini.get("Controls", "player_0_type").is_none());
        assert_eq!(ini.get("Controls", "player_8_button_b").unwrap(), format!("\"engine:sdl,port:0,guid:{g},button:1\""), "A and B swapped");
        assert_eq!(ini.get("Controls", "player_8_lstick").unwrap(), format!("\"engine:sdl,axis_x:0,port:0,guid:{g},axis_y:1,deadzone:0.2,range:1.100000\""));
        assert_eq!(ini.get("Controls", "enable_raw_input").unwrap(), "false");
        assert_eq!(ini.get("LibraryApplet", "controller_applet_mode").unwrap(), "0");
        assert_eq!(PadOptions::from_options(&Default::default()), PadOptions::default());
    }

    #[test]
    fn reads_inverted_and_half_axes() {
        let m = "g,n,lefty:a1~,righttrigger:+a5,dpup:-a1";
        assert_eq!(raw_input(m, "lefty"), Some(Raw::Axis(1, 1)));
        assert_eq!(raw_input(m, "righttrigger"), Some(Raw::Axis(5, 1)));
        assert_eq!(raw_input(m, "dpup"), Some(Raw::Axis(1, -1)));
        assert_eq!(raw_input(m, "a"), None);
    }

    #[test]
    fn respects_retrobats_auto_controllers_switch() {
        let mut es = std::collections::HashMap::new();
        assert!(!auto_controllers_off(&es, "switch2", "switch2[\"g\"]"));
        es.insert("switch2.disableautocontrollers".to_string(), "1".to_string());
        assert!(auto_controllers_off(&es, "switch2", "switch2[\"g\"]"));
        es.insert("switch2[\"g\"].disableautocontrollers".to_string(), "0".to_string());
        assert!(!auto_controllers_off(&es, "switch2", "switch2[\"g\"]"), "the game's own choice wins");
    }
}
