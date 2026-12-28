// No console window behind the app in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // EmulationStation starting a game in an add-on system
    if std::env::args().nth(1).as_deref() == Some("--launch") {
        std::process::exit(rua_core::launch::run_from_env());
    }
    // The Control Center: its watcher, and turning it on and off
    if std::env::args().nth(1).as_deref() == Some("--control-center") {
        std::process::exit(rua_core::center::run_from_env());
    }
    rua_core::run();
}
