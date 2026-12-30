
pub mod apps;
pub mod bios;
pub mod catalog;
pub mod center;
pub mod commands;
pub mod controls;
pub mod duckstation;
pub mod generator;
pub mod ini;
pub mod install;
pub mod launch;
pub mod manifest;
pub mod notice;
pub mod portable;
pub mod retrobat;
pub mod running;
pub mod sdl;
pub mod settings;
pub mod selfupdate;
pub mod trust;
pub mod unpack;
pub mod verifier;

/// The player pressed Cancel on the running install.
#[cfg(feature = "tauri-app")]
static CANCEL_INSTALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "tauri-app")]
#[tauri::command]
fn cancel_install() {
    CANCEL_INSTALL.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Closes RUA, for a pad's Select + Start.
#[cfg(feature = "tauri-app")]
#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// Applies the catalog's newer settings to an installed add-on.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn refresh_addon(retrobat_root: String, manifest_json: String) -> Result<install::InstalledAddon, String> {
    let manifest = commands::validate_manifest_json(manifest_json)?;
    blocking(move || install::refresh_addon(&retrobat::RetroBatPaths::new(retrobat_root), &manifest).map_err(|e| e.to_string())).await
}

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
    use std::sync::atomic::Ordering;
    let manifest = commands::validate_manifest_json(manifest_json)?;
    CANCEL_INSTALL.store(false, Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let paths = retrobat::RetroBatPaths::new(retrobat_root);
        let report = |p: install::Progress| {
            let _ = app.emit("rua-install", p);
        };
        install::install_addon_until(&paths, &manifest, &report, &|| CANCEL_INSTALL.load(Ordering::Relaxed)).map_err(|e| e.to_string())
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
        let state = install::load_installed(&paths).map_err(|e| e.to_string())?;
        let addon = state
            .addons
            .iter()
            .find(|a| a.manifest.id == addon_id)
            .ok_or_else(|| format!("{addon_id} isn't installed with RUA"))?;
        install::sync_addon_bios(&paths, &addon.manifest).map_err(|e| e.to_string())
    })
    .await
}

/// The newest add-on catalog RUA can trust (see `catalog::load`).
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn load_catalog(retrobat_root: Option<String>) -> Result<catalog::LoadedCatalog, String> {
    blocking(move || {
        let paths = retrobat_root.filter(|r| !r.trim().is_empty()).map(retrobat::RetroBatPaths::new);
        Ok(catalog::load(paths.as_ref(), true))
    })
    .await
}

/// Whether there's a newer signed RUA on GitHub.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn check_app_update() -> Result<selfupdate::AppUpdate, String> {
    blocking(|| Ok(selfupdate::check(std::env::current_exe().ok().as_deref()))).await
}

/// Downloads the newest RUA, puts it in place, starts it and closes this one.
#[cfg(feature = "tauri-app")]
#[tauri::command]
async fn apply_app_update(app: tauri::AppHandle) -> Result<String, String> {
    use tauri::Emitter;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let handle = app.clone();
    let version = blocking({
        let exe = exe.clone();
        move || selfupdate::apply(&exe, &|p| {
            let _ = handle.emit("rua-selfupdate", p);
        })
    })
    .await?;
    std::process::Command::new(&exe).spawn().map_err(|e| format!("RUA {version} is in place, but didn't start: {e}"))?;
    app.exit(0);
    Ok(version)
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
            // What an update left behind: the old RUA.exe
            // (in the background, as the old RUA may still be exiting)
            if let Some(e) = exe.clone() {
                std::thread::spawn(move || selfupdate::clean_up(&e));
            }
            if let Some((exe, root)) = exe.as_deref().and_then(|e| Some((e, portable::retrobat_root_from_exe(e)?))) {
                if let Some(dir) = exe.parent() {
                    window = window.data_directory(dir.join("data"));
                }
                let name = exe.file_name().and_then(|n| n.to_str()).unwrap_or("RUA.exe");
                if let Err(e) = portable::ensure_menu_entry(&root, name) {
                    eprintln!("RUA: couldn't write {}: {e}", portable::MENU_FILE);
                }
                install::restore_after_retrobat_update(&retrobat::RetroBatPaths::new(&root));
            }
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_bundled_manifests,
            commands::startup_retrobat_root,
            commands::validate_manifest_json,
            commands::detect_retrobat_install,
            commands::preview_system_cfg,
            commands::preview_install_plan,
            commands::check_preflight,
            commands::installed_addons,
            commands::running_status,
            commands::refresh_emulation_station,
            commands::app_version,
            commands::bios_status,
            commands::open_bios_folder,
            commands::open_project_page,
            commands::control_center_on,
            commands::set_control_center,
            commands::needs_winfsp,
            commands::open_winfsp_page,
            commands::pad_buttons_swapped,
            cancel_install,
            quit_app,
            refresh_addon,
            load_catalog,
            check_app_update,
            apply_app_update,
            install_addon,
            check_updates,
            uninstall_addon,
            sync_bios_files,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RetroBat Unofficial Add-ons");
}
