
pub mod commands;
pub mod generator;
pub mod install;
pub mod launch;
pub mod manifest;
pub mod portable;
pub mod retrobat;
pub mod rollback;
pub mod verifier;

/// Installs an add-on in the background, sending `rua-install` events with
/// its progress. Resolves with the installed record, or the error as text.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn install_addon(
    app: tauri::AppHandle,
    retrobat_root: String,
    manifest_json: String,
) -> Result<install::InstalledAddon, String> {
    use tauri::Emitter;
    let manifest = commands::validate_manifest_json(manifest_json)?;
    tauri::async_runtime::spawn_blocking(move || {
        let paths = retrobat::RetroBatPaths::new(retrobat_root);
        let report = |p: install::Progress| {
            let _ = app.emit("rua-install", p);
        };
        install::install_addon(&paths, &manifest, &report).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Runs blocking work (network, disk) off the UI thread.
#[cfg(feature = "tauri-app")]
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Whether each emulator of an add-on has a newer release than installed.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn check_updates(retrobat_root: String, manifest_json: String) -> Result<install::UpdateCheck, String> {
    let manifest = commands::validate_manifest_json(manifest_json)?;
    blocking(move || Ok(install::check_updates(&retrobat::RetroBatPaths::new(retrobat_root), &manifest))).await
}

/// Removes an installed add-on (see `install::uninstall_addon`).
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn uninstall_addon(retrobat_root: String, addon_id: String, delete_data: bool) -> Result<(), String> {
    blocking(move || {
        install::uninstall_addon(&retrobat::RetroBatPaths::new(retrobat_root), &addon_id, delete_data)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Copies keys and firmware from the bios folder into an installed add-on's
/// emulators. Returns how many files changed.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn sync_bios_files(retrobat_root: String, addon_id: String) -> Result<usize, String> {
    blocking(move || {
        let paths = retrobat::RetroBatPaths::new(retrobat_root);
        let state = install::read_installed(&paths);
        let addon = state
            .addons
            .iter()
            .find(|a| a.manifest.id == addon_id)
            .ok_or_else(|| format!("{addon_id} isn't installed with RUA"))?;
        install::sync_addon_bios(&paths, &addon.manifest).map_err(|e| e.to_string())
    })
    .await
}

/// Starts the RUA desktop app (`cargo tauri dev`, or the `rua` binary).
#[cfg(feature = "tauri-app")]
pub fn run() {
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let mut window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("RetroBat Unofficial Add-ons (RUA)")
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0)
                .resizable(true);

            // Portable inside RetroBat (emulators\rua\RUA.exe): keep the
            // window's data next to the exe, and keep RUA in RetroBat's menu
            let exe = std::env::current_exe().ok();
            if let Some((exe, root)) = exe.as_deref().and_then(|e| Some((e, portable::retrobat_root_from_exe(e)?))) {
                if let Some(dir) = exe.parent() {
                    window = window.data_directory(dir.join("data"));
                }
                let name = exe.file_name().and_then(|n| n.to_str()).unwrap_or("RUA.exe");
                if let Err(e) = portable::ensure_menu_entry(&root, name) {
                    eprintln!("RUA: couldn't write {}: {e}", portable::MENU_FILE);
                }
            }
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_bundled_manifests,
            commands::startup_retrobat_root,
            commands::validate_manifest_json,
            commands::detect_retrobat_install,
            commands::preview_sidecar_cfg,
            commands::preview_install_plan,
            commands::check_preflight,
            commands::installed_addons,
            install_addon,
            check_updates,
            uninstall_addon,
            sync_bios_files,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RetroBat Unofficial Add-ons");
}
