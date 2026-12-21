
use std::path::{Path, PathBuf};

use crate::manifest::{AddonManifest, EmulatorSpec};

// The `<system>` XML is rendered (and escaped) in generator.rs.

/// The first line of every file RUA writes for EmulationStation, so it never
/// replaces or removes one it didn't write (another build's es_systems_ps5.cfg).
pub const RUA_MARKER: &str = "<!-- Written by RUA (RetroBat Unofficial Add-ons).";

/// Whether RUA wrote this EmulationStation file.
pub fn is_rua_file(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.contains(RUA_MARKER))
}

/// Key update-safe paths inside a RetroBat 8.x installation.
#[derive(Debug, Clone)]
pub struct RetroBatPaths {
    pub root: PathBuf,
}

impl RetroBatPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// EmulationStation's settings folder, `emulationstation\.emulationstation`.
    pub fn es_dir(&self) -> PathBuf {
        self.root.join("emulationstation").join(".emulationstation")
    }

    /// An add-on system's own file, `es_systems_<system>.cfg`, the way RetroBat
    /// and its builds add systems next to `es_systems.cfg`.
    pub fn system_cfg(&self, system_id: &str) -> PathBuf {
        self.es_dir().join(format!("es_systems_{system_id}.cfg"))
    }

    /// The options of an add-on system's emulators, `es_features_<system>.cfg`,
    /// which EmulationStation loads next to its own `es_features.cfg`.
    pub fn features_cfg(&self, system_id: &str) -> PathBuf {
        self.es_dir().join(format!("es_features_{system_id}.cfg"))
    }

    /// Where EmulationStation saves the options picked in its menus.
    pub fn es_settings_cfg(&self) -> PathBuf {
        self.es_dir().join("es_settings.cfg")
    }

    pub fn user_rua_dir(&self) -> PathBuf {
        self.root.join("user").join("rua")
    }

    /// A manifest's `/`-separated relative path (already validated), with
    /// Windows separators.
    pub fn rel(&self, path: &str) -> PathBuf {
        path.split('/').filter(|p| !p.is_empty()).fold(self.root.clone(), |acc, p| acc.join(p))
    }

    pub fn emulator_dir(&self, emulator: &EmulatorSpec) -> PathBuf {
        self.rel(&emulator.emulator_dir)
    }

    /// RUA's launch tables, one per add-on system: `user\rua\launch`.
    pub fn launch_dir(&self) -> PathBuf {
        self.user_rua_dir().join("launch")
    }

    /// The launch table `RUA.exe --launch <system>` reads.
    pub fn launch_table(&self, system_id: &str) -> PathBuf {
        self.launch_dir().join(format!("{system_id}.json"))
    }

    /// RetroBat's own es_systems.cfg.
    pub fn builtin_systems_cfg(&self) -> PathBuf {
        self.es_dir().join("es_systems.cfg")
    }

    /// The systems this RetroBat already has: its own `es_systems.cfg` and
    /// every `es_systems_*.cfg` RUA didn't write (its own extras, or a build's
    /// such as PixN's). An add-on must not reuse one of these names.
    pub fn builtin_system_names(&self) -> Vec<String> {
        let mut files = vec![self.builtin_systems_cfg()];
        if let Ok(dir) = std::fs::read_dir(self.es_dir()) {
            let mut extra: Vec<PathBuf> = dir
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
                    name.starts_with("es_systems_") && name.ends_with(".cfg") && !is_rua_file(p)
                })
                .collect();
            extra.sort();
            files.extend(extra);
        }
        files
            .iter()
            .filter_map(|f| std::fs::read_to_string(f).ok())
            .flat_map(|xml| {
                xml.split("<name>")
                    .skip(1)
                    .filter_map(|rest| rest.split_once("</name>").map(|(name, _)| name.trim().to_string()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub fn roms_dir(&self, manifest: &AddonManifest) -> PathBuf {
        self.root.join("roms").join(&manifest.retrobat.system_id)
    }

    pub fn is_valid_install(root: &Path) -> bool {
        root.join("retrobat.exe").exists() && root.join("emulationstation").is_dir()
    }
}
