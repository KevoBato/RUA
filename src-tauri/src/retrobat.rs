
use std::path::{Path, PathBuf};

use crate::manifest::AddonManifest;

// The sidecar `<system>` XML is rendered (and escaped) in generator.rs.

/// Key update-safe paths inside a RetroBat 8.x installation.
#[derive(Debug, Clone)]
pub struct RetroBatPaths {
    pub root: PathBuf,
}

impl RetroBatPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn sidecar_systems_cfg(&self) -> PathBuf {
        self.root
            .join("emulationstation")
            .join(".emulationstation")
            .join("es_systems_rua.cfg")
    }

    pub fn user_rua_dir(&self) -> PathBuf {
        self.root.join("user").join("rua")
    }

    /// A manifest's `/`-separated relative path (already validated), with
    /// Windows separators.
    pub fn rel(&self, path: &str) -> PathBuf {
        path.split('/').filter(|p| !p.is_empty()).fold(self.root.clone(), |acc, p| acc.join(p))
    }

    pub fn emulator_dir(&self, manifest: &AddonManifest) -> PathBuf {
        self.rel(&manifest.retrobat.emulator_dir)
    }

    /// RetroBat's own es_systems.cfg (the sidecar sits next to it).
    pub fn builtin_systems_cfg(&self) -> PathBuf {
        self.root.join("emulationstation").join(".emulationstation").join("es_systems.cfg")
    }

    /// The system names RetroBat itself defines. An add-on must not reuse one:
    /// its sidecar entry would replace RetroBat's own system.
    pub fn builtin_system_names(&self) -> Vec<String> {
        let Ok(xml) = std::fs::read_to_string(self.builtin_systems_cfg()) else {
            return Vec::new();
        };
        xml.split("<name>")
            .skip(1)
            .filter_map(|rest| rest.split_once("</name>").map(|(name, _)| name.trim().to_string()))
            .collect()
    }

    pub fn roms_dir(&self, manifest: &AddonManifest) -> PathBuf {
        self.root.join("roms").join(&manifest.retrobat.system_id)
    }

    pub fn is_valid_install(root: &Path) -> bool {
        root.join("retrobat.exe").exists() && root.join("emulationstation").is_dir()
    }
}
