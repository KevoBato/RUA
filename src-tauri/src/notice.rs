//! Telling the player why a game didn't start, and finding WinFsp, which Open
//! Arcade Loader needs for games in `.squashfs` files.

use crate::manifest::AddonManifest;

/// How long a message stays: a pad can't press its OK button.
#[cfg(windows)]
const SHOWN_FOR_MS: u32 = 15_000;

/// Shows a message over everything, until it's closed or its time is up.
#[cfg(windows)]
pub fn show(text: &str) {
    use std::ffi::c_void;
    type MessageBoxTimeout = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, u32, u16, u32) -> i32;
    const ICON_WARNING: u32 = 0x30;
    const SET_FOREGROUND: u32 = 0x1_0000;
    const TOPMOST: u32 = 0x4_0000;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("RUA"));
    // SAFETY: user32's own function (in no import library), with
    // NUL-terminated texts that outlive the call
    unsafe {
        let Ok(user32) = libloading::Library::new("user32.dll") else { return };
        let Ok(message_box) = user32.get::<MessageBoxTimeout>(b"MessageBoxTimeoutW\0") else { return };
        message_box(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), ICON_WARNING | SET_FOREGROUND | TOPMOST, 0, SHOWN_FOR_MS);
    }
}

#[cfg(not(windows))]
pub fn show(_text: &str) {}

/// Whether the add-on's games need WinFsp and this PC doesn't have it.
pub fn needs_winfsp(manifest: &AddonManifest) -> bool {
    manifest.retrobat.rom_extensions.iter().any(|e| e.eq_ignore_ascii_case(".squashfs")) && !winfsp_installed()
}

/// WinFsp's installer writes its folder to the registry.
#[cfg(windows)]
pub fn winfsp_installed() -> bool {
    use std::path::PathBuf;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u16, size: *mut u32) -> i32;
    }
    const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const STRING: u32 = 2;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let value = wide("InstallDir");
    let from_registry = [r"SOFTWARE\WOW6432Node\WinFsp", r"SOFTWARE\WinFsp"].into_iter().filter_map(|key| {
        let key = wide(key);
        let mut data = [0u16; 1024];
        let mut size = std::mem::size_of_val(&data) as u32;
        // SAFETY: NUL-terminated names, and a buffer of the size given
        let failed = unsafe {
            RegGetValueW(LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), STRING, std::ptr::null_mut(), data.as_mut_ptr(), &mut size)
        };
        let end = data.iter().position(|&c| c == 0)?;
        (failed == 0 && end > 0).then(|| PathBuf::from(String::from_utf16_lossy(&data[..end])))
    });
    let usual = std::env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("WinFsp"));
    from_registry.chain(usual).any(|dir| dir.join("bin").join("winfsp-x64.dll").is_file())
}

#[cfg(not(windows))]
pub fn winfsp_installed() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_squashfs_games_need_winfsp() {
        let ps5: AddonManifest = serde_json::from_str(include_str!("../../manifests/ps5.manifest.json")).unwrap();
        assert!(!needs_winfsp(&ps5));
        let arcade: AddonManifest = serde_json::from_str(include_str!("../../manifests/openarcadeloader.manifest.json")).unwrap();
        assert_eq!(needs_winfsp(&arcade), !winfsp_installed());
    }
}
