use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;

/// One folder or file saved before an update, and where it came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupItem {
    pub source: PathBuf,
    pub backup: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRecord {
    pub addon_id: String,
    pub previous_version: String,
    pub timestamp: String,
    /// Each emulator's folder, under `emulators/<emulator id>` in the backup.
    pub emulators: Vec<BackupItem>,
    pub launch_table: BackupItem,
    pub sidecar: BackupItem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackPlan {
    pub addon_id: String,
    /// The snapshot's items, each copied back where it came from.
    pub restore: Vec<RestoreItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreItem {
    pub from: PathBuf,
    pub to: PathBuf,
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
    let system = &manifest.retrobat.system_id;
    SnapshotRecord {
        addon_id: manifest.id.clone(),
        previous_version: installed_version.to_string(),
        timestamp: timestamp.to_string(),
        emulators: manifest
            .retrobat
            .emulators
            .iter()
            .map(|e| BackupItem {
                source: paths.emulator_dir(e),
                backup: backup_root.join("emulators").join(&e.id),
            })
            .collect(),
        launch_table: BackupItem {
            source: paths.launch_table(system),
            backup: backup_root.join(format!("{system}.json")),
        },
        sidecar: BackupItem {
            source: paths.system_cfg(system),
            backup: backup_root.join(format!("es_systems_{system}.cfg")),
        },
    }
}

/// Produces the reverse restore plan from a previously recorded snapshot.
pub fn plan_rollback(snapshot: &SnapshotRecord) -> RollbackPlan {
    let items = snapshot
        .emulators
        .iter()
        .chain([&snapshot.launch_table, &snapshot.sidecar]);
    RollbackPlan {
        addon_id: snapshot.addon_id.clone(),
        restore: items
            .map(|i| RestoreItem { from: i.backup.clone(), to: i.source.clone() })
            .collect(),
    }
}
