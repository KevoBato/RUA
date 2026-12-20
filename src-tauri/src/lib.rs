
pub mod commands;
pub mod generator;
pub mod manifest;
pub mod retrobat;
pub mod rollback;
pub mod verifier;

/// Starts the RUA desktop app (`cargo tauri dev`, or the `rua` binary).
#[cfg(feature = "tauri-app")]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::list_bundled_manifests,
            commands::startup_retrobat_root,
            commands::validate_manifest_json,
            commands::detect_retrobat_install,
            commands::preview_sidecar_cfg,
            commands::preview_install_plan,
            commands::check_preflight,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RetroBat Unofficial Add-ons");
}
