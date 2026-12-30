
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
    Emulators,
    Utilities,
    Media,
    Other,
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
    /// `github-release`: the newest release of `repo` with a file matching
    /// `asset`, checked against the SHA-256 GitHub lists for it.
    /// `forgejo-release`: the same from a project's own Forgejo/Gitea site
    /// (`host`), for emulators that publish there. These sites list no
    /// checksum, so RUA only takes files served over HTTPS from `host` or
    /// `downloadHosts`, and records the SHA-256 of what it got.
    /// `github-tag`: for a project that puts its versions on GitHub but its
    /// Windows files on its own server. The newest release of `repo` gives the
    /// version; `url`, with `{tag}` in it, is the project's own list of that
    /// version's files and their SHA-256. The file must match `asset` and come
    /// over HTTPS from one of `downloadHosts`.
    /// `direct-release` / `local-archive`: a fixed `url` and `sha256`.
    #[serde(rename = "type")]
    pub source_type: String,
    pub url: Option<String>,
    pub sha256: Option<String>,
    /// `owner/name` on GitHub or the Forgejo site.
    pub repo: Option<String>,
    /// The Forgejo site, such as `git.eden-emu.dev`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Other sites the release files may be served from (Eden's are on
    /// `stable.eden-emu.dev`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub download_hosts: Vec<String>,
    /// The release file to take; `*` matches any text (such as a build date).
    pub asset: Option<String>,
    /// Whether pre-releases count as the newest release.
    #[serde(default)]
    pub prerelease: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroBatSpec {
    pub system_id: String,
    /// The system's name in EmulationStation, when it isn't the add-on's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_name: Option<String>,
    /// More systems the same emulators run, such as an arcade loader's one
    /// per arcade board. Same ROM types and options as the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_systems: Vec<SystemSpec>,
    pub rom_extensions: Vec<String>,
    pub requires_bios: bool,
    #[serde(default)]
    pub bios_hints: Vec<String>,
    /// The add-on fills one of RetroBat's own systems (such as `switch`):
    /// it puts the emulators where RetroBat expects them and RetroBat runs
    /// them. RUA adds no system to EmulationStation and no launch table.
    #[serde(default)]
    pub builtin_system: bool,
    /// The add-on adds its emulators to the choices of one of RetroBat's own
    /// systems (such as Riverhorse to `psx`), per system and per game.
    /// RetroBat keeps running its own emulators; RUA runs these. Here
    /// `rom_extensions` are the system's files these emulators can open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub extends_system: bool,
    /// The emulators this system can run games with, the default first. Each
    /// shows in EmulationStation's emulator choice for the system and its games.
    pub emulators: Vec<EmulatorSpec>,
}

/// One of an add-on's systems: its id (also its roms folder) and name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSpec {
    pub system_id: String,
    pub name: String,
}

/// The most systems one add-on can add besides its first.
pub const MAX_MORE_SYSTEMS: usize = 31;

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
    /// A folder inside `emulator_dir` where the emulator keeps saves,
    /// settings and keys when it exists (its portable mode, such as `user`).
    /// RUA creates it, and keeps it when the emulator is updated.
    pub data_dir: Option<String>,
    /// Folders RUA makes inside `data_dir`, such as `config`: Eglantine asks
    /// on its first start whether to import another Eden install's data
    /// unless `user\config` already exists.
    #[serde(default)]
    pub data_subdirs: Vec<String>,
    /// Other files or folders in `emulator_dir` that aren't the emulator's
    /// own and stay through updates and uninstalls, such as RetroBat's
    /// `Configure Ryujinx.bat`. Top-level names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    /// The player's settings and data in `emulator_dir`, for an emulator
    /// that has no data folder of its own: they stay through updates, and go
    /// with an uninstall only when the player asks. Top-level names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_files: Vec<String>,
    /// Files RUA copies from RetroBat's `bios` folder into the emulator
    /// before every game, such as keys and firmware.
    #[serde(default)]
    pub bios_files: Vec<BiosFiles>,
    /// Its options in EmulationStation, for systems of RUA's own (see
    /// `settings.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<crate::settings::EmulatorSetting>,
    /// How RUA sets up the player's pads in the emulator before each game,
    /// as RetroBat does for its own: `eden` for the Eden family (Eglantine,
    /// Lichii), `duckstation` for DuckStation and its forks (Riverhorse).
    /// Both get RetroBat's Select + Start exit shortcut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controllers: Option<String>,
    /// RUA closes the emulator when a pad holds Select + Start, RetroBat's
    /// exit hotkey, for an emulator that has no such shortcut of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exit_hotkey: bool,
    /// It's an app rather than an emulator (see `apps.rs`): it has no games,
    /// so its command line has no `{rom}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<AppSpec>,
    /// Small text files RUA puts in the emulator's folder when they aren't
    /// there, such as settings the options above point to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<TextFile>,
}

/// How RUA runs an app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSpec {
    /// RUA makes its window full screen. Not for an app that does it itself.
    #[serde(default)]
    pub fullscreen: bool,
}

/// A text file of an emulator's (see [`EmulatorSpec::files`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    /// Inside the emulator's folder, `/`-separated.
    pub path: String,
    pub text: String,
}

/// What [`TextFile`]s can be: settings and notes, nothing Windows runs.
const TEXT_FILE_TYPES: [&str; 5] = [".txt", ".yaml", ".json", ".ini", ".properties"];

/// The controller setups RUA knows (see `controls.rs`).
pub const CONTROLLER_STYLES: [&str; 2] = ["eden", "duckstation"];

/// One set of files kept in RetroBat's `bios` folder and copied into an
/// emulator's own folder, where it reads them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosFiles {
    /// A folder under `bios/`, such as `bios/switch2/firmware`.
    pub from: String,
    /// File names or patterns (`*.nca`) in `from`; only its top level.
    pub files: Vec<String>,
    /// Where they go, inside the emulator's folder (or with `to_root`,
    /// inside RetroBat's `saves` folder).
    pub to: String,
    /// `to` is relative to the RetroBat folder and starts with `saves/`, for
    /// emulators RetroBat keeps data for there (Ryujinx).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_root: bool,
    /// How each file is laid out in `to`: as is, or `nca-folder`, the way
    /// Ryujinx keeps installed firmware (`<id>.nca\00`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// Make `to` hold exactly these files: matching files that are not in
    /// `from` are removed (only once `from` has at least one), as the
    /// emulator's own firmware install does.
    #[serde(default)]
    pub mirror: bool,
}

impl BiosFiles {
    pub fn validate(&self) -> Result<(), ManifestError> {
        let bad = |field: &'static str, value: &str| ManifestError::InvalidField {
            field,
            value: value.to_string(),
        };
        if !self.from.starts_with("bios/") || !is_safe_rel_path(&self.from) {
            return Err(bad("biosFiles.from", &self.from));
        }
        if !is_safe_rel_path(&self.to) || (self.to_root && !self.to.starts_with("saves/")) {
            return Err(bad("biosFiles.to", &self.to));
        }
        if !matches!(self.layout.as_deref(), None | Some("nca-folder")) {
            return Err(bad("biosFiles.layout", self.layout.as_deref().unwrap_or("")));
        }
        if self.files.is_empty() || self.files.len() > 16 {
            return Err(bad("biosFiles.files", &self.files.join(" ")));
        }
        for f in &self.files {
            if f.is_empty() || f.len() > 100 || f == "*"
                || !f.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '*'))
                || f.starts_with('.')
            {
                return Err(bad("biosFiles.files", f));
            }
        }
        Ok(())
    }

    /// Whether a file named `name` is one of these.
    pub fn matches(&self, name: &str) -> bool {
        self.files.iter().any(|p| glob_match(&p.to_ascii_lowercase(), &name.to_ascii_lowercase()))
    }

    /// The name a source file gets in `to`: itself, or for `nca-folder` the
    /// folder `<id>.nca` (Ryujinx names it by the part before the first dot,
    /// so `abc.cnmt.nca` becomes `abc.nca`).
    pub fn dest_name(&self, name: &str) -> String {
        match self.layout.as_deref() {
            Some("nca-folder") => format!("{}.nca", name.split('.').next().unwrap_or(name)),
            _ => name.to_string(),
        }
    }
}

fn default_args() -> Vec<String> {
    vec![ROM_ARG.to_string()]
}

/// Where the version goes in a `github-tag` source's `url`.
pub const TAG_ARG: &str = "{tag}";

/// Where the game's path goes in [`EmulatorSpec::args`].
pub const ROM_ARG: &str = "{rom}";

impl EmulatorSpec {
    /// The data folder relative to the RetroBat root, if the emulator has one.
    pub fn data_path(&self) -> Option<String> {
        self.data_dir.as_ref().map(|d| format!("{}/{d}", self.emulator_dir))
    }
}

impl AddonManifest {
    /// The emulator EmulationStation uses unless the player picks another.
    pub fn default_emulator(&self) -> &EmulatorSpec {
        &self.retrobat.emulators[0]
    }

    /// Whether it brings apps (Stremio, Nuvio) rather than emulators.
    pub fn is_app(&self) -> bool {
        self.default_emulator().app.is_some()
    }

    /// Every system of the add-on, the first one first.
    pub fn systems(&self) -> Vec<SystemSpec> {
        let rb = &self.retrobat;
        std::iter::once(SystemSpec {
            system_id: rb.system_id.clone(),
            name: rb.system_name.clone().unwrap_or_else(|| self.name.clone()),
        })
        .chain(rb.more_systems.iter().cloned())
        .collect()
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
    /// in a path, in an `es_systems_<system>.cfg`, so anything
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
        if rb.extends_system && (rb.builtin_system || rb.emulators.iter().any(|e| e.app.is_some())) {
            return Err(bad("retrobat.extendsSystem", &rb.system_id));
        }
        if rb.more_systems.len() > MAX_MORE_SYSTEMS || ((rb.builtin_system || rb.extends_system) && !rb.more_systems.is_empty()) {
            return Err(bad("retrobat.moreSystems", &rb.more_systems.len().to_string()));
        }
        let systems = self.systems();
        for (i, s) in systems.iter().enumerate() {
            if !is_system_id(&s.system_id) || systems[..i].iter().any(|o| o.system_id.eq_ignore_ascii_case(&s.system_id)) {
                return Err(bad("retrobat.moreSystems.systemId", &s.system_id));
            }
            if s.name.is_empty() || s.name.chars().count() > 120 || has_control(&s.name) {
                return Err(bad("retrobat.moreSystems.name", &s.name));
            }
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
        // An app's system holds only apps, its own and other add-ons'
        if rb.emulators.iter().any(|e| e.app.is_some())
            && (rb.emulators.iter().any(|e| e.app.is_none()) || rb.builtin_system || !rb.more_systems.is_empty() || rb.rom_extensions != [crate::apps::APP_EXT])
        {
            return Err(bad("retrobat.emulators.app", &rb.system_id));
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
    /// Every value here ends up in a path, in an `es_systems_<system>.cfg` or on the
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
        self.source.validate()?;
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
            || self.args.iter().filter(|a| a.contains(ROM_ARG)).count() != usize::from(self.app.is_none())
        {
            return Err(bad("emulators.args", &self.args.join(" ")));
        }
        if let Some(data) = &self.data_dir {
            if !is_safe_rel_path(data) {
                return Err(bad("emulators.dataDir", data));
            }
        }
        // Without a data folder an app would use the Windows user's own
        if self.app.is_some() && (self.data_dir.is_none() || !self.settings.is_empty() || self.controllers.is_some()) {
            return Err(bad("emulators.app", &self.id));
        }
        if (!self.data_subdirs.is_empty() && self.data_dir.is_none()) || self.data_subdirs.len() > 16 {
            return Err(bad("emulators.dataSubdirs", &self.data_subdirs.join(" ")));
        }
        for d in &self.data_subdirs {
            if !is_safe_rel_path(d) {
                return Err(bad("emulators.dataSubdirs", d));
            }
        }
        if self.keep.len() > 16 || self.keep.iter().any(|k| !is_file_name(k)) {
            return Err(bad("emulators.keep", &self.keep.join(" ")));
        }
        if self.data_files.len() > 32 || self.data_files.iter().any(|k| !is_file_name(k)) {
            return Err(bad("emulators.dataFiles", &self.data_files.join(" ")));
        }
        if let Some(d) = &self.data_dir {
            if self.keep.iter().any(|k| k.eq_ignore_ascii_case(d)) {
                return Err(bad("emulators.keep", d));
            }
        }
        if self.bios_files.len() > 8 {
            return Err(bad("emulators.biosFiles", "more than 8"));
        }
        for b in &self.bios_files {
            b.validate()?;
        }
        crate::settings::validate(&self.id, &self.settings)?;
        if self.files.len() > 64 {
            return Err(bad("emulators.files", "more than 64"));
        }
        for f in &self.files {
            if !is_safe_rel_path(&f.path)
                || !TEXT_FILE_TYPES.iter().any(|t| f.path.ends_with(t))
                || f.text.len() > 4096
                || f.text.chars().any(|c| c.is_control() && c != '\n')
            {
                return Err(bad("emulators.files", &f.path));
            }
        }
        if let Some(style) = &self.controllers {
            // Eden-family settings live in the portable `user` folder,
            // DuckStation's next to its program
            let has_config = match style.as_str() {
                "eden" => self.data_dir.as_deref() == Some("user"),
                "duckstation" => self.data_files.iter().any(|f| f == crate::duckstation::CONFIG),
                _ => false,
            };
            if !has_config {
                return Err(bad("emulators.controllers", style));
            }
        }
        Ok(())
    }
}

impl SourceSpec {
    pub fn validate(&self) -> Result<(), ManifestError> {
        let bad = |field: &'static str, value: &str| ManifestError::InvalidField {
            field,
            value: value.to_string(),
        };
        let is_sha = |s: &str| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit());
        if let Some(sha) = &self.sha256 {
            if !is_sha(sha) {
                return Err(ManifestError::InvalidSha256(sha.clone()));
            }
        }
        match self.source_type.as_str() {
            "github-release" => {
                let repo = self.repo.as_deref().unwrap_or("");
                let ok_part = |p: &str| !p.is_empty() && p != "." && p != ".."
                    && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
                if !matches!(repo.split_once('/'), Some((o, n)) if ok_part(o) && ok_part(n)) {
                    return Err(bad("source.repo", repo));
                }
                let asset = self.asset.as_deref().unwrap_or("");
                if asset.is_empty() || asset.len() > 200
                    || !asset.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '*'))
                {
                    return Err(bad("source.asset", asset));
                }
            }
            "forgejo-release" => {
                let host = self.host.as_deref().unwrap_or("");
                if !is_host(host) {
                    return Err(bad("source.host", host));
                }
                for h in &self.download_hosts {
                    if !is_host(h) {
                        return Err(bad("source.downloadHosts", h));
                    }
                }
                let repo = self.repo.as_deref().unwrap_or("");
                let ok_part = |p: &str| !p.is_empty() && p != "." && p != ".."
                    && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
                if !matches!(repo.split_once('/'), Some((o, n)) if ok_part(o) && ok_part(n)) {
                    return Err(bad("source.repo", repo));
                }
                let asset = self.asset.as_deref().unwrap_or("");
                if asset.is_empty() || asset.len() > 200
                    || !asset.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '*'))
                {
                    return Err(bad("source.asset", asset));
                }
            }
            "github-tag" => {
                let repo = self.repo.as_deref().unwrap_or("");
                let ok_part = |p: &str| !p.is_empty() && p != "." && p != ".."
                    && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
                if !matches!(repo.split_once('/'), Some((o, n)) if ok_part(o) && ok_part(n)) {
                    return Err(bad("source.repo", repo));
                }
                let asset = self.asset.as_deref().unwrap_or("");
                if asset.is_empty() || asset.len() > 200
                    || !asset.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '*'))
                {
                    return Err(bad("source.asset", asset));
                }
                if self.download_hosts.is_empty() || self.download_hosts.len() > 8 {
                    return Err(bad("source.downloadHosts", ""));
                }
                for h in &self.download_hosts {
                    if !is_host(h) {
                        return Err(bad("source.downloadHosts", h));
                    }
                }
                let url = self.url.as_deref().unwrap_or("");
                if !self.download_hosts.iter().any(|h| url.starts_with(&format!("https://{h}/")))
                    || url.len() > 2048 || !url.contains(TAG_ARG) || url.chars().any(|c| c.is_control() || c == ' ')
                {
                    return Err(bad("source.url", url));
                }
            }
            "direct-release" | "local-archive" => {
                let url = self.url.as_deref().unwrap_or("");
                if !url.starts_with("https://") || url.len() > 2048 || url.chars().any(|c| c.is_control() || c == ' ') {
                    return Err(bad("source.url", url));
                }
                if self.sha256.is_none() {
                    return Err(ManifestError::InvalidSha256(String::new()));
                }
            }
            other => return Err(bad("source.type", other)),
        }
        Ok(())
    }

    /// Whether a release file named `name` is the one this source wants.
    pub fn asset_matches(&self, name: &str) -> bool {
        self.asset.as_deref().is_some_and(|pattern| glob_match(pattern, name))
    }
}

/// `*` matches any run of characters; everything else matches itself.
fn glob_match(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else { return false };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else { return rest.is_empty() };
    for part in middle {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// A host name such as `git.eden-emu.dev`: no port, user or path.
fn is_host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.contains('.')
        && s.split('.').all(|l| {
            !l.is_empty() && !l.starts_with('-') && !l.ends_with('-')
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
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

    #[test]
    fn an_app_has_no_games_and_its_own_data_folder() {
        let nuvio = || -> AddonManifest { serde_json::from_str(include_str!("../../manifests/nuvio.manifest.json")).unwrap() };
        nuvio().validate().unwrap();
        let mut m = nuvio();
        m.retrobat.emulators[0].args = vec![ROM_ARG.into()];
        assert!(m.validate().is_err());
        let mut m = nuvio();
        m.retrobat.emulators[0].data_dir = None;
        assert!(m.validate().is_err());
        let mut m = nuvio();
        m.retrobat.rom_extensions = vec![".exe".into()];
        assert!(m.validate().is_err());
    }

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
    fn github_sources_need_a_repo_and_a_file_pattern() {
        let m = sample();
        let egl = &m.retrobat.emulators[0].source;
        assert!(egl.asset_matches("eglantine_daily-20261218_windows-x86_64.zip"));
        assert!(!egl.asset_matches("eglantine_daily-20261218_windows-x86_64-pgo.zip"));
        assert!(!egl.asset_matches("eglantine_daily-20261218_linux-x86_64.tar.gz"));
        let lic = &m.retrobat.emulators[1].source;
        assert!(lic.asset_matches("lichii-windows-x86_64.zip"));
        assert!(!lic.asset_matches("lichii-windows-x86_64-pgo.zip"));

        let mut m = sample();
        m.retrobat.emulators[1].source.repo = Some("../evil".into());
        assert!(m.validate().is_err());
        let mut m = sample();
        m.retrobat.emulators[1].source.asset = Some("..\\x.zip".into());
        assert!(m.validate().is_err());
    }

    #[test]
    fn bios_files_come_from_the_bios_folder() {
        let m = sample();
        for e in &m.retrobat.emulators {
            let firmware = e.bios_files.iter().find(|b| b.from == "bios/switch2/firmware").unwrap();
            assert!(firmware.mirror && firmware.matches("0a1b.NCA") && !firmware.matches("readme.txt"));
            assert!(e.bios_files.iter().any(|b| b.from == "bios/switch2" && b.matches("prod.keys")));
        }

        for (from, to, files) in [
            ("roms/switch2", "user/keys", "prod.keys"),
            ("bios/../system", "user/keys", "prod.keys"),
            ("bios/switch2", "../../x", "prod.keys"),
            ("bios/switch2", "user/keys", "*"),
            ("bios/switch2", "user/keys", "..\\x"),
        ] {
            let b = BiosFiles { from: from.into(), files: vec![files.into()], to: to.into(), mirror: false, to_root: false, layout: None };
            assert!(b.validate().is_err(), "{from} {to} {files}");
        }
    }

    fn switch() -> AddonManifest {
        serde_json::from_str(include_str!("../../manifests/switch.manifest.json")).expect("switch manifest parses")
    }

    #[test]
    fn switch_fills_retrobats_own_system() {
        let m = switch();
        m.validate().expect("valid");
        assert!(m.retrobat.builtin_system);
        let ids: Vec<_> = m.retrobat.emulators.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["eden", "ryujinx"]);
        let eden = &m.retrobat.emulators[0];
        assert_eq!((eden.emulator_dir.as_str(), eden.executable.as_str()), ("emulators/eden", "eden.exe"));
        assert!(eden.source.asset_matches("Eden-Windows-v0.2.1-amd64-clang-pgo.zip"));
        assert!(!eden.source.asset_matches("Eden-Windows-v0.2.1-arm64-clang-pgo.zip"));
        let ryu = &m.retrobat.emulators[1];
        assert!(ryu.source.asset_matches("ryujinx-1.4.0-win_x64.zip"));
        assert!(!ryu.source.asset_matches("ryujinx-1.4.0-win_arm64.zip"));
        assert!(ryu.keep.contains(&"Configure Ryujinx.bat".to_string()));
        for e in &m.retrobat.emulators {
            assert!(e.bios_files.iter().all(|b| b.from.starts_with("bios/switch")));
        }
        let fw = ryu.bios_files.iter().find(|b| b.layout.is_some()).unwrap();
        assert!(fw.to_root && fw.mirror);
        assert_eq!(fw.dest_name("0a1b.cnmt.nca"), "0a1b.nca");
    }

    #[test]
    fn forgejo_sources_name_their_sites() {
        let mut m = switch();
        m.retrobat.emulators[0].source.host = Some("evil.example/x".into());
        assert!(m.validate().is_err());
        let mut m = switch();
        m.retrobat.emulators[0].source.download_hosts = vec!["user@host.example".into()];
        assert!(m.validate().is_err());
        let mut m = switch();
        m.retrobat.emulators[1].keep = vec!["..\\x".into()];
        assert!(m.validate().is_err());
        let mut m = switch();
        let b = m.retrobat.emulators[1].bios_files.iter_mut().find(|b| b.to_root).unwrap();
        b.to = "system/x".into();
        assert!(m.validate().is_err(), "toRoot only into saves");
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
        m.retrobat.emulators[0].data_dir = Some("../../Windows".into());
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
