
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("unsupported schemaVersion: {0} (expected 1.0)")]
    UnsupportedSchema(String),
    #[error("invalid sha256 digest length: {0} (expected 64 hex chars)")]
    InvalidSha256(String),
    #[error("emulatorDir must start with 'emulators/': {0}")]
    InvalidEmulatorDir(String),
    #[error("invalid {field}: {value}")]
    InvalidField { field: &'static str, value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddonManifest {
    pub schema_version: String,
    pub id: String,
    pub name: String,
    pub category: Category,
    pub subcategory: String,
    pub version: String,
    pub status: Status,
    pub description: Option<String>,
    pub retrobat: RetroBatSpec,
    pub requirements: Option<Requirements>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Games,
    Utilities,
    Developer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Stable,
    Beta,
    Experimental,
    Deprecated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpec {
    #[serde(rename = "type")]
    pub source_type: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroBatSpec {
    pub system_id: String,
    pub rom_extensions: Vec<String>,
    pub requires_bios: bool,
    #[serde(default)]
    pub bios_hints: Vec<String>,
    /// The emulators this system can run games with, the default first. Each
    /// shows in EmulationStation's emulator choice for the system and its games.
    pub emulators: Vec<EmulatorSpec>,
}

/// The most emulators one add-on can bring.
pub const MAX_EMULATORS: usize = 8;

/// One emulator of an add-on's system.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorSpec {
    /// EmulationStation's name for it (`eglantine`), also its id in RUA.
    pub id: String,
    /// What people see (`Eglantine`).
    pub name: String,
    pub version: String,
    pub source: SourceSpec,
    pub emulator_dir: String,
    pub executable: String,
    /// Its command line, with `{rom}` where the game goes.
    #[serde(default = "default_args")]
    pub args: Vec<String>,
    /// Defaults to `saves/<systemId>/<id>`.
    pub saves_dir: Option<String>,
}

fn default_args() -> Vec<String> {
    vec![ROM_ARG.to_string()]
}

/// Where the game's path goes in [`EmulatorSpec::args`].
pub const ROM_ARG: &str = "{rom}";

impl EmulatorSpec {
    /// `saves_dir`, or the default `saves/<system>/<id>`.
    pub fn saves_dir_or_default(&self, system_id: &str) -> String {
        self.saves_dir.clone().unwrap_or_else(|| format!("saves/{system_id}/{}", self.id))
    }
}

impl AddonManifest {
    /// The emulator EmulationStation uses unless the player picks another.
    pub fn default_emulator(&self) -> &EmulatorSpec {
        &self.retrobat.emulators[0]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirements {
    pub os: Option<String>,
    pub min_ram_gb: Option<u32>,
    pub min_vram_gb: Option<u32>,
}

impl AddonManifest {
    /// Mirrors `schemas/manifest.schema.json`. Every value checked here ends up
    /// in a path, in `es_systems_rua.cfg` or in a `.bat` wrapper, so anything
    /// that could leave the RetroBat root or break out of a quote is refused.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let bad = |field: &'static str, value: &str| ManifestError::InvalidField {
            field,
            value: value.to_string(),
        };

        if self.schema_version != "1.0" {
            return Err(ManifestError::UnsupportedSchema(self.schema_version.clone()));
        }
        if !is_kebab_id(&self.id) {
            return Err(bad("id", &self.id));
        }
        if self.name.is_empty() || self.name.chars().count() > 120 || has_control(&self.name) {
            return Err(bad("name", &self.name));
        }
        if self.version.is_empty() || self.version.len() > 64 || !is_plain(&self.version) {
            return Err(bad("version", &self.version));
        }
        if self.subcategory.is_empty() || self.subcategory.len() > 64 || !is_plain(&self.subcategory) {
            return Err(bad("subcategory", &self.subcategory));
        }
        let rb = &self.retrobat;
        if !is_system_id(&rb.system_id) {
            return Err(bad("retrobat.systemId", &rb.system_id));
        }
        if rb.emulators.is_empty() || rb.emulators.len() > MAX_EMULATORS {
            return Err(bad("retrobat.emulators", &format!("{} emulators (1 to {MAX_EMULATORS})", rb.emulators.len())));
        }
        for (i, emu) in rb.emulators.iter().enumerate() {
            emu.validate()?;
            let earlier = &rb.emulators[..i];
            if earlier.iter().any(|e| e.id == emu.id) {
                return Err(bad("retrobat.emulators.id", &emu.id));
            }
            if earlier.iter().any(|e| e.emulator_dir.eq_ignore_ascii_case(&emu.emulator_dir)) {
                return Err(bad("retrobat.emulators.emulatorDir", &emu.emulator_dir));
            }
        }
        if rb.rom_extensions.is_empty() {
            return Err(bad("retrobat.romExtensions", ""));
        }
        for ext in &rb.rom_extensions {
            let body = ext.strip_prefix('.').unwrap_or("");
            if body.is_empty() || !body.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(bad("retrobat.romExtensions", ext));
            }
        }
        for hint in &rb.bios_hints {
            if !is_safe_rel_path(hint.trim_end_matches('/')) {
                return Err(bad("retrobat.biosHints", hint));
            }
        }
        Ok(())
    }
}

impl EmulatorSpec {
    /// Every value here ends up in a path, in `es_systems_rua.cfg` or on the
    /// emulator's command line.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let bad = |field: &'static str, value: &str| ManifestError::InvalidField {
            field,
            value: value.to_string(),
        };
        if !is_system_id(&self.id) || self.id.len() > 64 {
            return Err(bad("emulators.id", &self.id));
        }
        if self.name.is_empty() || self.name.chars().count() > 80 || has_control(&self.name) {
            return Err(bad("emulators.name", &self.name));
        }
        if self.version.is_empty() || self.version.len() > 64 || !is_plain(&self.version) {
            return Err(bad("emulators.version", &self.version));
        }
        if !matches!(
            self.source.source_type.as_str(),
            "direct-release" | "github-release" | "local-archive"
        ) {
            return Err(bad("emulators.source.type", &self.source.source_type));
        }
        if self.source.sha256.len() != 64
            || !self.source.sha256.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(ManifestError::InvalidSha256(self.source.sha256.clone()));
        }
        if !self.emulator_dir.starts_with("emulators/") {
            return Err(ManifestError::InvalidEmulatorDir(self.emulator_dir.clone()));
        }
        if !is_safe_rel_path(&self.emulator_dir) {
            return Err(bad("emulators.emulatorDir", &self.emulator_dir));
        }
        if !is_file_name(&self.executable) {
            return Err(bad("emulators.executable", &self.executable));
        }
        if self.args.len() > 32
            || self.args.iter().any(|a| a.is_empty() || a.len() > 256 || has_control(a) || a.contains('"'))
            || self.args.iter().filter(|a| a.contains(ROM_ARG)).count() != 1
        {
            return Err(bad("emulators.args", &self.args.join(" ")));
        }
        if let Some(saves) = &self.saves_dir {
            if !is_safe_rel_path(saves) || !saves.starts_with("saves/") {
                return Err(bad("emulators.savesDir", saves));
            }
        }
        Ok(())
    }
}

fn has_control(s: &str) -> bool {
    s.chars().any(char::is_control)
}

/// Letters, digits and `.`, `_`, `-`, `+` only (versions, subcategories).
fn is_plain(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// `^[a-z0-9][a-z0-9-]{1,63}$`
fn is_kebab_id(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && (2..=64).contains(&s.len())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `^[a-z0-9][a-z0-9_-]*$`
pub(crate) fn is_system_id(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// A plain file name such as `eglantine.exe`: no folders, no quotes.
pub(crate) fn is_file_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s != "."
        && s != ".."
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        && !s.starts_with(' ')
        && !s.ends_with(' ')
}

/// A relative path inside the RetroBat root, `/`-separated: every part a plain
/// name, never `..`, no drive letters, backslashes or leading slash.
pub(crate) fn is_safe_rel_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 260
        && !s.starts_with('/')
        && s.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AddonManifest {
        serde_json::from_str(include_str!("../../manifests/switch2.manifest.json"))
            .expect("sample manifest parses")
    }

    #[test]
    fn sample_manifest_is_valid() {
        let m = sample();
        m.validate().expect("valid");
        let ids: Vec<_> = m.retrobat.emulators.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["eglantine", "lichii"]);
        assert_eq!(m.default_emulator().id, "eglantine");
    }

    #[test]
    fn needs_one_to_eight_distinct_emulators() {
        let mut m = sample();
        m.retrobat.emulators.clear();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.emulators[1].id = "eglantine".into();
        assert!(m.validate().is_err(), "same id twice");

        let mut m = sample();
        m.retrobat.emulators[1].emulator_dir = "emulators/Eglantine".into();
        assert!(m.validate().is_err(), "same folder twice");

        let mut m = sample();
        m.retrobat.emulators[0].args = vec!["-f".into()];
        assert!(m.validate().is_err(), "no {{rom}}");
    }

    #[test]
    fn refuses_paths_that_leave_the_root() {
        let mut m = sample();
        m.retrobat.emulators[1].emulator_dir = "emulators/../system".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.emulators[0].saves_dir = Some("saves/../../Windows".into());
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.emulators[0].executable = "..\\evil.exe".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn refuses_values_that_break_the_bat_wrapper() {
        let mut m = sample();
        m.name = "Nice\r\ncalc.exe".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.emulators[1].executable = "a\" & calc.exe".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.emulators[0].args = vec!["-g".into(), "\"{rom}\" & calc".into()];
        assert!(m.validate().is_err());

        let mut m = sample();
        m.id = "Bad_ID".into();
        assert!(m.validate().is_err());
    }
}
