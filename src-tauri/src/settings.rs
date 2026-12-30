//! Emulator options in EmulationStation, for the systems RUA adds.
//!
//! RetroBat's own systems get their options from `es_features.cfg`, and
//! RetroBat's emulatorLauncher applies them. For RUA's systems:
//!
//! - an add-on lists each emulator's options (`settings` in its manifest);
//! - RUA writes them to `emulationstation\.emulationstation\es_features_<system>.cfg`,
//!   which ES loads next to its own (any `es_features_*.cfg` there), so they
//!   show in a system's and a game's advanced options;
//! - ES saves what the player picks in `es_settings.cfg`, as
//!   `<system>.<option>` for the system and `<system>["<game file>"].<option>`
//!   for one game;
//! - when RUA starts a game it reads them back, the game's first, and applies
//!   each one: extra arguments on the command line, or a key in one of the
//!   emulator's own settings files. An option left on AUTO changes nothing,
//!   so the emulator's own setting stays.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::generator::escape_xml;
use crate::manifest::{AddonManifest, ManifestError, ROM_ARG};

/// One option of an emulator, as a system's or a game's advanced option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorSetting {
    /// What ES saves it as: `<emulator id>_<name>`, such as `kytyps5_resolution`.
    pub id: String,
    /// The option's name in the menu, such as `RESOLUTION`.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The menu section, such as `GENERAL SETTINGS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// A sub-menu inside the section, such as `EMULATION`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submenu: Option<String>,
    pub choices: Vec<SettingChoice>,
    /// Where the value goes in the emulator's own settings file, for options
    /// that aren't command-line arguments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ini: Option<IniTarget>,
    /// Keys set in the option's settings file while it's on AUTO, so one
    /// game's choice doesn't stay for the next. Without any, AUTO leaves
    /// the file as it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<IniValue>,
    /// Read by RUA's controller setup (dead zone, player type...) rather than
    /// written anywhere itself; only the names in `PAD_OPTIONS`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pads: bool,
}

/// The options RUA's controller setup reads, after `<emulator id>_`.
pub const PAD_OPTIONS: [&str; 10] = [
    "player1_type",
    "player2_type",
    "player3_type",
    "player4_type",
    "invert_buttons",
    "deadzone",
    "range",
    "motion",
    "norawinput",
    "controller_applet",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingChoice {
    pub name: String,
    pub value: String,
    /// Arguments added to the emulator's command line for this choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Keys to set in the option's settings file for this choice, in place
    /// of writing the value to its own key: for an option that is more than
    /// one key (a speed limit is `use_speed_limit` and `speed_limit`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set: Vec<IniValue>,
}

/// One key and its value in the option's settings file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniValue {
    pub section: String,
    pub key: String,
    pub value: String,
}

/// A key in an INI file inside the emulator's folder, such as Qt's
/// `user/config/qt-config.ini`, `[Renderer]`, `resolution_setup`. The choice's
/// value is written to it, with `<key>\default=false` as Qt expects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniTarget {
    /// Relative to the emulator's folder, `/`-separated.
    pub file: String,
    pub section: String,
    pub key: String,
    /// A plain INI file, without Qt's `<key>\default` keys.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
}

fn bad(field: &'static str, value: &str) -> ManifestError {
    ManifestError::InvalidField { field, value: value.to_string() }
}

fn is_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn is_ini_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '%' | '.' | '-'))
}

/// A choice's value: what ES saves and what goes in an INI file.
fn is_value(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// A value written to an INI file that isn't also saved by ES, such as
/// `Auto (Game Native)` or `16:9`.
fn is_ini_value(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.trim() == s
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+' | ' ' | ':' | '/' | '(' | ')'))
}

/// Checks an emulator's options. They end up in `es_features_<system>.cfg`, on its
/// command line and in its settings files.
pub fn validate(emulator_id: &str, settings: &[EmulatorSetting]) -> Result<(), ManifestError> {
    if settings.len() > 64 {
        return Err(bad("emulators.settings", "more than 64"));
    }
    let prefix = format!("{emulator_id}_");
    for (i, s) in settings.iter().enumerate() {
        let rest = s.id.strip_prefix(&prefix).unwrap_or("");
        if rest.is_empty()
            || s.id.len() > 64
            || !rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            || settings[..i].iter().any(|o| o.id == s.id)
        {
            return Err(bad("emulators.settings.id", &s.id));
        }
        if !is_text(&s.name, 60) {
            return Err(bad("emulators.settings.name", &s.name));
        }
        for (field, text) in [("description", &s.description), ("group", &s.group), ("submenu", &s.submenu)] {
            if let Some(t) = text {
                let max = if field == "description" { 300 } else { 40 };
                if !is_text(t, max) {
                    return Err(bad("emulators.settings.text", t));
                }
            }
        }
        if s.choices.is_empty() || s.choices.len() > 40 {
            return Err(bad("emulators.settings.choices", &s.id));
        }
        for (j, c) in s.choices.iter().enumerate() {
            if !is_text(&c.name, 60) || !is_value(&c.value) || s.choices[..j].iter().any(|o| o.value == c.value) {
                return Err(bad("emulators.settings.choices", &format!("{} {}", c.name, c.value)));
            }
            if c.args.len() > 8
                || c.args.iter().any(|a| a.is_empty() || a.len() > 128 || a.chars().any(char::is_control) || a.contains('"') || a.contains(ROM_ARG))
            {
                return Err(bad("emulators.settings.args", &c.args.join(" ")));
            }
            if c.set.len() > 8
                || (!c.set.is_empty() && s.ini.is_none())
                || c.set.iter().any(|v| !is_ini_name(&v.section) || !is_ini_name(&v.key) || !is_ini_value(&v.value))
            {
                return Err(bad("emulators.settings.set", &format!("{} {}", s.id, c.value)));
            }
        }
        if s.auto.len() > 8
            || (!s.auto.is_empty() && s.ini.is_none())
            || s.auto.iter().any(|v| !is_ini_name(&v.section) || !is_ini_name(&v.key) || !is_ini_value(&v.value))
        {
            return Err(bad("emulators.settings.auto", &s.id));
        }
        if let Some(ini) = &s.ini {
            if !crate::manifest::is_safe_rel_path(&ini.file) || !is_ini_name(&ini.section) || !is_ini_name(&ini.key) {
                return Err(bad("emulators.settings.ini", &format!("{} [{}] {}", ini.file, ini.section, ini.key)));
            }
        }
        if s.pads {
            if !PAD_OPTIONS.contains(&rest) || s.ini.is_some() || s.choices.iter().any(|c| !c.args.is_empty()) {
                return Err(bad("emulators.settings.pads", &s.id));
            }
            continue;
        }
        if s.ini.is_none() && s.choices.iter().all(|c| c.args.is_empty()) {
            return Err(bad("emulators.settings", &format!("{} does nothing", s.id)));
        }
    }
    Ok(())
}

/// `es_features_<system>.cfg` for an add-on with a system of its own, or None
/// when none of its emulators has options.
pub fn features_cfg(manifest: &AddonManifest) -> Option<String> {
    if manifest.retrobat.builtin_system {
        return None;
    }
    let emulators: Vec<_> = manifest.retrobat.emulators.iter().filter(|e| !e.settings.is_empty()).collect();
    if emulators.is_empty() {
        return None;
    }
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         {} The options of {}'s emulators: RUA rewrites it on every\n     \
         install and update, and removes it when the add-on is uninstalled.\n     \
         RetroBat's own es_features.cfg is never edited. -->\n<features>\n",
        crate::retrobat::RUA_MARKER,
        escape_xml(&manifest.name)
    );
    for e in emulators {
        out += &format!("  <emulator name=\"{}\">\n", escape_xml(&e.id));
        for (i, s) in e.settings.iter().enumerate() {
            out += &format!("    <feature name=\"{}\"", escape_xml(&s.name));
            if let Some(g) = &s.group {
                out += &format!(" group=\"{}\"", escape_xml(g));
            }
            if let Some(m) = &s.submenu {
                out += &format!(" submenu=\"{}\"", escape_xml(m));
            }
            out += &format!(" value=\"{}\"", escape_xml(&s.id));
            if let Some(d) = &s.description {
                out += &format!(" description=\"{}\"", escape_xml(d));
            }
            out += &format!(" order=\"{}\">\n", 10 + i * 5);
            for c in &s.choices {
                out += &format!("      <choice name=\"{}\" value=\"{}\" />\n", escape_xml(&c.name), escape_xml(&c.value));
            }
            out += "    </feature>\n";
        }
        out += "  </emulator>\n";
    }
    out += "</features>\n";
    Some(out)
}

pub(crate) fn unescape_xml(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The `name="..." value="..."` pairs of `es_settings.cfg`.
pub fn read_es_settings(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(text) = fs::read_to_string(path) else {
        return map;
    };
    let attr = |line: &str, name: &str| -> Option<String> {
        let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
        let end = line[start..].find('"')? + start;
        Some(unescape_xml(&line[start..end]))
    };
    for line in text.lines() {
        if let (Some(n), Some(v)) = (attr(line, "name"), attr(line, "value")) {
            map.insert(n, v);
        }
    }
    map
}

/// ES's name for a game's options: `ps5["Some Game.ps5"]`, from the file or
/// folder name with `=` and `#` taken out (FileData::getConfigurationName).
pub fn game_config_name(system: &str, rom: &str) -> String {
    let file = rom.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(rom);
    format!("{system}[\"{}\"]", file.replace(['=', '#'], ""))
}

/// One key to set in an emulator's settings file before a game.
#[derive(Debug, Clone, PartialEq)]
pub struct IniEdit {
    pub file: PathBuf,
    pub section: String,
    pub key: String,
    pub value: String,
    /// Without Qt's `<key>\default`.
    pub plain: bool,
}

/// What a game's options add: arguments, keys to set, and the options for
/// RUA's controller setup (by their name in `PAD_OPTIONS`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    pub args: Vec<String>,
    pub ini: Vec<IniEdit>,
    pub pads: HashMap<String, String>,
}

/// The game's choice for each option, else the system's. AUTO (unset, empty
/// or `auto`) and values that aren't one of the choices only set the option's
/// `auto` keys, if it has any.
pub fn resolve(
    settings: &[EmulatorSetting],
    saved: &HashMap<String, String>,
    system: &str,
    rom: &str,
    emulator_dir: &Path,
) -> Applied {
    let game = game_config_name(system, rom);
    let mut out = Applied::default();
    for s in settings {
        let pick = [format!("{game}.{}", s.id), format!("{system}.{}", s.id)]
            .iter()
            .filter_map(|k| saved.get(k))
            .map(|v| v.trim())
            .find(|v| !v.is_empty() && !v.eq_ignore_ascii_case("auto"))
            .and_then(|v| s.choices.iter().find(|c| c.value == v));
        let Some(choice) = pick else {
            if let Some(ini) = &s.ini {
                out.ini.extend(s.auto.iter().map(|v| ini_edit(emulator_dir, ini, &v.section, &v.key, &v.value)));
            }
            continue;
        };
        if s.pads {
            if let Some(name) = PAD_OPTIONS.iter().find(|n| s.id.ends_with(&format!("_{n}"))) {
                out.pads.insert(name.to_string(), choice.value.clone());
            }
            continue;
        }
        out.args.extend(choice.args.iter().cloned());
        if let Some(ini) = &s.ini {
            if choice.set.is_empty() {
                out.ini.push(ini_edit(emulator_dir, ini, &ini.section, &ini.key, &choice.value));
            } else {
                out.ini.extend(choice.set.iter().map(|v| ini_edit(emulator_dir, ini, &v.section, &v.key, &v.value)));
            }
        }
    }
    out
}

fn ini_edit(emulator_dir: &Path, target: &IniTarget, section: &str, key: &str, value: &str) -> IniEdit {
    IniEdit {
        file: emulator_dir.join(target.file.replace('/', std::path::MAIN_SEPARATOR_STR)),
        section: section.to_string(),
        key: key.to_string(),
        value: value.to_string(),
        plain: target.plain,
    }
}

/// Sets each edit's `key=value` in its `[section]` (and `key\default=false`
/// unless it's plain), in order, keeping everything else in the files as it
/// is; makes a file or section if missing. Each file is written once.
pub fn apply_ini(edits: &[IniEdit]) -> Result<(), (PathBuf, std::io::Error)> {
    let mut files: Vec<&PathBuf> = Vec::new();
    for e in edits {
        if !files.contains(&&e.file) {
            files.push(&e.file);
        }
    }
    for file in files {
        let failed = |e| (file.clone(), e);
        let mut ini = crate::ini::Ini::load(file).map_err(failed)?;
        for e in edits.iter().filter(|e| &e.file == file) {
            if !e.plain {
                ini.set(&e.section, &format!("{}\\default", e.key), "false");
            }
            ini.set(&e.section, &e.key, &e.value);
        }
        ini.save(file).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kyty() -> Vec<EmulatorSetting> {
        serde_json::from_value(serde_json::json!([
            { "id": "kytyps5_resolution", "name": "RESOLUTION", "choices": [
                { "name": "720p", "value": "720", "args": ["--screen-width", "1280", "--screen-height", "720"] },
                { "name": "1080p", "value": "1080", "args": ["--screen-width", "1920", "--screen-height", "1080"] } ] },
            { "id": "kytyps5_hdr", "name": "HDR", "choices": [
                { "name": "Off", "value": "0" }, { "name": "On", "value": "1", "args": ["--hdr"] } ] },
            { "id": "kytyps5_vsync", "name": "VSYNC", "ini": { "file": "user/config/qt-config.ini", "section": "Renderer", "key": "use_vsync" },
              "choices": [ { "name": "Off", "value": "0" }, { "name": "On", "value": "2" } ] },
            { "id": "kytyps5_speed", "name": "SPEED", "ini": { "file": "user/config/qt-config.ini", "section": "Core", "key": "speed_limit" },
              "choices": [ { "name": "150%", "value": "150" },
                           { "name": "No limit", "value": "none", "set": [ { "section": "Core", "key": "use_speed_limit", "value": "false" } ] } ] },
            { "id": "kytyps5_deadzone", "name": "DEAD ZONE", "pads": true, "choices": [ { "name": "20%", "value": "20" } ] }
        ]))
        .unwrap()
    }

    #[test]
    fn checks_options() {
        assert!(validate("kytyps5", &kyty()).is_ok());
        let mut s = kyty();
        s[0].id = "other_resolution".into();
        assert!(validate("kytyps5", &s).is_err(), "named after its emulator");
        let mut s = kyty();
        s[1].choices[1].args = vec!["{rom}".into()];
        assert!(validate("kytyps5", &s).is_err());
        let mut s = kyty();
        s[2].ini.as_mut().unwrap().file = "../x.ini".into();
        assert!(validate("kytyps5", &s).is_err());
        let mut s = kyty();
        s[1].choices[1].args.clear();
        assert!(validate("kytyps5", &s).is_err(), "an option that does nothing");
        let mut s = kyty();
        s[4].id = "kytyps5_volume".into();
        assert!(validate("kytyps5", &s).is_err(), "not an option the pad setup reads");
        let mut s = kyty();
        s[3].choices[1].set[0].value = "a=b".into();
        assert!(validate("kytyps5", &s).is_err());
    }

    #[test]
    fn a_games_choice_wins_and_auto_changes_nothing() {
        let saved: HashMap<String, String> = [
            ("ps5.kytyps5_resolution", "720"),
            ("ps5[\"Some Game.ps5\"].kytyps5_resolution", "1080"),
            ("ps5.kytyps5_hdr", "1"),
            ("ps5[\"Some Game.ps5\"].kytyps5_hdr", "auto"),
            ("ps5.kytyps5_vsync", "7"),
            ("ps5.kytyps5_speed", "none"),
            ("ps5.kytyps5_deadzone", "20"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let a = resolve(&kyty(), &saved, "ps5", r"C:\RetroBat\roms\ps5\Some Game.ps5", Path::new(r"C:\emu"));
        assert_eq!(a.args, ["--screen-width", "1920", "--screen-height", "1080", "--hdr"]);
        assert_eq!(a.ini.len(), 1, "7 isn't one of the choices");
        assert_eq!((a.ini[0].key.as_str(), a.ini[0].value.as_str()), ("use_speed_limit", "false"), "a choice's own keys");
        assert_eq!(a.pads.get("deadzone").map(String::as_str), Some("20"));

        let other = resolve(&kyty(), &saved, "ps5", r"C:\RetroBat\roms\ps5\Other.ps5\", Path::new(r"C:\emu"));
        assert_eq!(other.args, ["--screen-width", "1280", "--screen-height", "720", "--hdr"]);
        assert_eq!(game_config_name("ps5", r"C:\r\A=B#1.ps5\"), "ps5[\"AB1.ps5\"]");
    }

    #[test]
    fn auto_puts_an_options_own_keys_back() {
        let mut s = kyty();
        s.truncate(3);
        s.remove(0);
        s[1].auto = vec![IniValue { section: "Renderer".into(), key: "use_vsync".into(), value: "Auto (Game Native)".into() }];
        validate("kytyps5", &s).unwrap();
        let a = resolve(&s, &HashMap::new(), "ps5", "a.ps5", Path::new(""));
        assert_eq!((a.ini.len(), a.ini[0].value.as_str()), (1, "Auto (Game Native)"));
        let on = HashMap::from([("ps5.kytyps5_vsync".to_string(), "2".to_string())]);
        assert_eq!(resolve(&s, &on, "ps5", "a.ps5", Path::new("")).ini[0].value, "2");
        s[1].auto[0].value = "a=b\n".into();
        assert!(validate("kytyps5", &s).is_err());
    }

    #[test]
    fn reads_es_settings_and_writes_the_features_file() {
        let d = std::env::temp_dir().join(format!("rua-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let cfg = d.join("es_settings.cfg");
        fs::write(&cfg, "<?xml version=\"1.0\"?>\n<config>\n  <string name=\"ps5.kytyps5_hdr\" value=\"1\" />\n  <string name=\"ps5[&quot;A &amp; B.ps5&quot;].kytyps5_hdr\" value=\"0\" />\n</config>\n").unwrap();
        let saved = read_es_settings(&cfg);
        assert_eq!(saved.get("ps5.kytyps5_hdr").map(String::as_str), Some("1"));
        assert_eq!(saved.get("ps5[\"A & B.ps5\"].kytyps5_hdr").map(String::as_str), Some("0"));

        let mut m: AddonManifest = serde_json::from_str(include_str!("../../manifests/ps5.manifest.json")).unwrap();
        m.retrobat.emulators[0].settings = kyty();
        let xml = features_cfg(&m).unwrap();
        assert!(xml.contains("<emulator name=\"kytyps5\">"));
        assert!(xml.contains("value=\"kytyps5_hdr\""));
        m.retrobat.builtin_system = true;
        assert!(features_cfg(&m).is_none(), "RetroBat runs these with its own options");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn sets_qt_keys_and_keeps_the_rest() {
        let d = std::env::temp_dir().join(format!("rua-ini-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let set_ini = |file: &Path, section: &str, key: &str, value: &str| {
            apply_ini(&[IniEdit { file: file.into(), section: section.into(), key: key.into(), value: value.into(), plain: false }])
        };
        let ini = d.join("qt-config.ini");
        fs::write(&ini, "[Renderer]\r\nbackend=1\r\nuse_vsync\\default=true\r\nuse_vsync=2\r\n\r\n[UI]\r\nfullscreen=true\r\n").unwrap();
        set_ini(&ini, "Renderer", "use_vsync", "0").unwrap();
        set_ini(&ini, "Renderer", "resolution_setup", "6").unwrap();
        set_ini(&ini, "System", "use_docked_mode", "1").unwrap();
        assert_eq!(
            fs::read_to_string(&ini).unwrap(),
            "[Renderer]\r\nbackend=1\r\nuse_vsync\\default=false\r\nuse_vsync=0\r\nresolution_setup\\default=false\r\nresolution_setup=6\r\n\r\n[UI]\r\nfullscreen=true\r\n\r\n[System]\r\nuse_docked_mode\\default=false\r\nuse_docked_mode=1\r\n"
        );
        let fresh = d.join("new").join("qt-config.ini");
        set_ini(&fresh, "Renderer", "use_vsync", "1").unwrap();
        assert_eq!(fs::read_to_string(&fresh).unwrap(), "[Renderer]\nuse_vsync\\default=false\nuse_vsync=1\n");
        fs::remove_dir_all(&d).ok();
    }
}
