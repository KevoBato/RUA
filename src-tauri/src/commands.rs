
use crate::generator::{generate_addon_install_plan, generate_sidecar_systems_cfg, InstallPlan};
use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;
use crate::verifier::{check_requirements, PreflightReport};

/// Manifests shipped inside the app. Later these come from a signed catalog.
const BUNDLED_MANIFESTS: &[&str] = &[
    include_str!("../../manifests/switch.manifest.json"),
    include_str!("../../manifests/switch2.manifest.json"),
];

/// Every bundled manifest that parses and validates.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn list_bundled_manifests() -> Vec<AddonManifest> {
    BUNDLED_MANIFESTS
        .iter()
        .filter_map(|json| validate_manifest_json(json.to_string()).ok())
        .collect()
}

/// The RetroBat folder RUA was started for, if any, which the UI takes over
/// the saved one: RUA_RETROBAT when set (to point RUA at a test install),
/// else the RetroBat that RUA.exe sits in (`<RetroBat>\emulators\rua\`).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn startup_retrobat_root() -> Option<String> {
    let given = std::env::var("RUA_RETROBAT").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    given.or_else(|| {
        let exe = std::env::current_exe().ok()?;
        crate::portable::retrobat_root_from_exe(&exe).map(|p| p.display().to_string())
    })
}

/// Validates a manifest JSON string against schema v1.0 rules.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn validate_manifest_json(json: String) -> Result<AddonManifest, String> {
    let manifest: AddonManifest =
        serde_json::from_str(&json).map_err(|e| format!("invalid JSON: {e}"))?;
    manifest.validate().map_err(|e| e.to_string())?;
    Ok(manifest)
}

/// Checks whether the supplied path looks like a valid RetroBat 8.x installation.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn detect_retrobat_install(path: String) -> bool {
    let p = std::path::Path::new(&path);
    RetroBatPaths::is_valid_install(p)
}

/// Generates a preview of `es_systems_rua.cfg` from a JSON array of manifests.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn preview_sidecar_cfg(manifests_json: String) -> Result<String, String> {
    let manifests: Vec<AddonManifest> =
        serde_json::from_str(&manifests_json).map_err(|e| format!("invalid manifests JSON: {e}"))?;
    generate_sidecar_systems_cfg(&manifests).map_err(|e| e.to_string())
}

/// Returns an auditable install plan without modifying the filesystem.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn preview_install_plan(
    retrobat_root: String,
    manifest_json: String,
) -> Result<InstallPlan, String> {
    let manifest = validate_manifest_json(manifest_json)?;
    let paths = RetroBatPaths::new(retrobat_root);
    generate_addon_install_plan(&paths, &manifest).map_err(|e| e.to_string())
}

/// Evaluates hardware pre-flight requirements (RAM / VRAM) for a manifest.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn check_preflight(
    manifest_json: String,
    ram_gb: u32,
    vram_gb: u32,
) -> Result<PreflightReport, String> {
    let manifest = validate_manifest_json(manifest_json)?;
    Ok(check_requirements(manifest.requirements.as_ref(), ram_gb, vram_gb))
}

/// What RUA has installed in this RetroBat (`user\\rua\\installed.json`).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn installed_addons(retrobat_root: String) -> crate::install::InstalledState {
    crate::install::read_installed(&RetroBatPaths::new(retrobat_root))
}
