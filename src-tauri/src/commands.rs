
use crate::generator::{generate_addon_install_plan, generate_system_cfg, InstallPlan};
use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;
use crate::verifier::{check_requirements, PreflightReport};

/// The add-ons in the catalog built into this RUA.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn list_bundled_manifests() -> Vec<AddonManifest> {
    crate::catalog::built_in().valid_manifests()
}

/// What's open from this RetroBat: EmulationStation, and the add-on's
/// emulators when one is given.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn running_status(retrobat_root: String, manifest_json: Option<String>) -> Result<crate::running::RunningStatus, String> {
    let manifest = manifest_json.map(validate_manifest_json).transpose()?;
    Ok(crate::running::status(&RetroBatPaths::new(retrobat_root), manifest.as_ref()))
}

/// Asks an open EmulationStation to reload its systems. Returns whether it
/// was open.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn refresh_emulation_station(retrobat_root: String) -> bool {
    crate::running::reload_emulation_station(&RetroBatPaths::new(retrobat_root))
}

/// This RUA's version.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn app_version() -> String {
    crate::selfupdate::current_version().to_string()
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

/// What RUA writes as an add-on's `es_systems_<system>.cfg` (empty for one
/// that fills a system of RetroBat's).
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn preview_system_cfg(manifest_json: String, retrobat_root: Option<String>) -> Result<String, String> {
    let manifest: AddonManifest =
        serde_json::from_str(&manifest_json).map_err(|e| format!("invalid manifest JSON: {e}"))?;
    if manifest.retrobat.extends_system {
        manifest.validate().map_err(|e| e.to_string())?;
        // RetroBat's own list goes in it too
        let paths = RetroBatPaths::new(retrobat_root.unwrap_or_default());
        let system = &manifest.retrobat.system_id;
        let theirs = paths.builtin_emulators(system).unwrap_or_else(|| "<!-- RetroBat's own emulators -->".to_string());
        return Ok(crate::generator::extended_system_cfg(system, &paths.builtin_extensions(system), &theirs, &[&manifest]));
    }
    let all: Result<Vec<_>, _> = manifest.systems().iter().map(|s| generate_system_cfg(&manifest, s)).collect();
    all.map(|v| v.into_iter().flatten().collect::<Vec<_>>().join("\n")).map_err(|e| e.to_string())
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
pub fn installed_addons(retrobat_root: String) -> Result<crate::install::InstalledState, String> {
    crate::install::load_installed(&RetroBatPaths::new(retrobat_root)).map_err(|e| e.to_string())
}

/// Whether the add-on's games need WinFsp and this PC doesn't have it.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn needs_winfsp(manifest_json: String) -> Result<bool, String> {
    Ok(crate::notice::needs_winfsp(&validate_manifest_json(manifest_json)?))
}

/// Opens WinFsp's site in the default browser.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn open_winfsp_page() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("https://winfsp.dev/rel/").spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Whether the player switched the confirm and cancel buttons in ES.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn pad_buttons_swapped(retrobat_root: String) -> bool {
    crate::settings::read_es_settings(&RetroBatPaths::new(retrobat_root).es_settings_cfg())
        .get("InvertButtons")
        .is_some_and(|v| v == "true")
}

/// Whether the add-on's keys and firmware are in RetroBat's bios folder, and
/// how many still need copying into its emulators.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn bios_status(retrobat_root: String, manifest_json: String) -> Result<crate::bios::BiosStatus, String> {
    let manifest = validate_manifest_json(manifest_json)?;
    Ok(crate::bios::status(&RetroBatPaths::new(retrobat_root), &manifest))
}

/// Whether RUA's Control Center is on in this RetroBat.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn control_center_on(retrobat_root: String) -> bool {
    crate::center::is_on(&RetroBatPaths::new(retrobat_root))
}

/// Turns the Control Center on or off. RetroBat must be closed.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn set_control_center(retrobat_root: String, on: bool) -> Result<bool, String> {
    if !detect_retrobat_install(retrobat_root.clone()) {
        return Err("there's no RetroBat in that folder".into());
    }
    let paths = RetroBatPaths::new(retrobat_root);
    if on { crate::center::turn_on(&paths) } else { crate::center::turn_off(&paths) }.map_err(|e| e.to_string())?;
    Ok(crate::center::is_on(&paths))
}

/// Opens RUA's GitHub page in the default browser. The address is fixed here,
/// so the UI can't open anything else.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn open_project_page() -> Result<(), String> {
    let url = format!("https://github.com/{}", crate::selfupdate::REPO);
    std::process::Command::new("explorer.exe").arg(url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Opens one of the add-on's bios folders in Explorer, making it first.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn open_bios_folder(retrobat_root: String, manifest_json: String, folder: String) -> Result<(), String> {
    let manifest = validate_manifest_json(manifest_json)?;
    let dir = crate::bios::folder_to_open(&RetroBatPaths::new(retrobat_root), &manifest, &folder)?;
    std::process::Command::new("explorer.exe").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}
