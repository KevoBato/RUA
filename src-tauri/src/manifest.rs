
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
    pub source: SourceSpec,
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
    pub emulator_dir: String,
    pub executable: String,
    pub rom_extensions: Vec<String>,
    pub requires_bios: bool,
    #[serde(default)]
    pub bios_hints: Vec<String>,
    pub saves_dir: Option<String>,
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
        if !matches!(
            self.source.source_type.as_str(),
            "direct-release" | "github-release" | "local-archive"
        ) {
            return Err(bad("source.type", &self.source.source_type));
        }
        if self.source.sha256.len() != 64
            || !self.source.sha256.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(ManifestError::InvalidSha256(self.source.sha256.clone()));
        }

        let rb = &self.retrobat;
        if !is_system_id(&rb.system_id) {
            return Err(bad("retrobat.systemId", &rb.system_id));
        }
        if !rb.emulator_dir.starts_with("emulators/") {
            return Err(ManifestError::InvalidEmulatorDir(rb.emulator_dir.clone()));
        }
        if !is_safe_rel_path(&rb.emulator_dir) {
            return Err(bad("retrobat.emulatorDir", &rb.emulator_dir));
        }
        if !is_file_name(&rb.executable) {
            return Err(bad("retrobat.executable", &rb.executable));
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
        if let Some(saves) = &rb.saves_dir {
            if !is_safe_rel_path(saves) {
                return Err(bad("retrobat.savesDir", saves));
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
fn is_system_id(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// A plain file name such as `eglantine.exe`: no folders, no quotes.
fn is_file_name(s: &str) -> bool {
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
fn is_safe_rel_path(s: &str) -> bool {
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
        serde_json::from_str(include_str!("../../manifests/switch2-eglantine.manifest.json"))
            .expect("sample manifest parses")
    }

    #[test]
    fn sample_manifest_is_valid() {
        sample().validate().expect("valid");
    }

    #[test]
    fn refuses_paths_that_leave_the_root() {
        let mut m = sample();
        m.retrobat.emulator_dir = "emulators/../system".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.saves_dir = Some("../../Windows".into());
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.executable = "..\\evil.exe".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn refuses_values_that_break_the_bat_wrapper() {
        let mut m = sample();
        m.name = "Nice\r\ncalc.exe".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.retrobat.executable = "a\" & calc.exe".into();
        assert!(m.validate().is_err());

        let mut m = sample();
        m.id = "Bad_ID".into();
        assert!(m.validate().is_err());
    }
}
