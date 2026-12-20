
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

    pub fn emulator_dir(&self, manifest: &AddonManifest) -> PathBuf {
        self.root.join(&manifest.retrobat.emulator_dir)
    }

    pub fn roms_dir(&self, manifest: &AddonManifest) -> PathBuf {
        self.root.join("roms").join(&manifest.retrobat.system_id)
    }

    pub fn is_valid_install(root: &Path) -> bool {
        root.join("retrobat.exe").exists() && root.join("emulationstation").is_dir()
    }
}
