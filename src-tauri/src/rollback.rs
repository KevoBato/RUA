
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRecord {
    pub addon_id: String,
    pub previous_version: String,
    pub timestamp: String,
    pub emulator_source: PathBuf,
    pub emulator_backup: PathBuf,
    pub sidecar_source: PathBuf,
    pub sidecar_backup: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackPlan {
    pub addon_id: String,
    pub restore_emulator_from: PathBuf,
    pub restore_emulator_to: PathBuf,
    pub restore_sidecar_from: PathBuf,
    pub restore_sidecar_to: PathBuf,
}

/// Plans a transactional backup snapshot under `user/rua/backups/<id>/<timestamp>/`,
/// taken before `manifest` (the new version) replaces `installed_version`.
pub fn plan_backup(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    installed_version: &str,
    timestamp: &str,
) -> SnapshotRecord {
    let backup_root = paths
        .user_rua_dir()
        .join("backups")
        .join(&manifest.id)
        .join(timestamp);
    SnapshotRecord {
        addon_id: manifest.id.clone(),
        previous_version: installed_version.to_string(),
        timestamp: timestamp.to_string(),
        emulator_source: paths.emulator_dir(manifest),
        emulator_backup: backup_root.join("emulator"),
        sidecar_source: paths.sidecar_systems_cfg(),
        sidecar_backup: backup_root.join("es_systems_rua.cfg"),
    }
}

/// Produces the reverse restore plan from a previously recorded snapshot.
pub fn plan_rollback(snapshot: &SnapshotRecord) -> RollbackPlan {
    RollbackPlan {
        addon_id: snapshot.addon_id.clone(),
        restore_emulator_from: snapshot.emulator_backup.clone(),
        restore_emulator_to: snapshot.emulator_source.clone(),
        restore_sidecar_from: snapshot.sidecar_backup.clone(),
        restore_sidecar_to: snapshot.sidecar_source.clone(),
    }
}
