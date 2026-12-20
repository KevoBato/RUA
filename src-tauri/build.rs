fn main() {
    // Plain `cargo test` builds only the core; the desktop app needs Tauri's build step
    #[cfg(feature = "tauri-app")]
    tauri_build::build();
}
