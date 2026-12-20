//! RUA as a portable app inside RetroBat: `RetroBat\emulators\rua\RUA.exe`.
//!
//! From there it finds RetroBat by itself (three folders up) and puts itself
//! in RetroBat's own "RetroBat" system, which lists the `.menu` files in
//! `system\es_menu`. That folder belongs to RetroBat and an update can
//! replace it, so RUA writes its one file again whenever it starts. It is the
//! only thing RUA writes under `system\`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::retrobat::RetroBatPaths;

/// RUA's folder under RetroBat's `emulators`.
pub const RUA_DIR: &str = "rua";
/// RUA's entry in `system\es_menu`; RetroBat shows it as "RUA".
pub const MENU_FILE: &str = "RUA.menu";

/// The RetroBat root when `exe` is `<root>\emulators\rua\<exe>` and `<root>` is
/// a RetroBat install.
pub fn retrobat_root_from_exe(exe: &Path) -> Option<PathBuf> {
    let rua_dir = exe.parent()?;
    let emulators = rua_dir.parent()?;
    let root = emulators.parent()?;
    let named = |p: &Path, name: &str| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    (named(rua_dir, RUA_DIR) && named(emulators, "emulators") && RetroBatPaths::is_valid_install(root))
        .then(|| root.to_path_buf())
}

/// What `RUA.menu` holds: the exe's path under `emulators`, as RetroBat's own
/// menu files do (`\xbased\xbased.exe`), with no line break.
pub fn menu_contents(exe_name: &str) -> String {
    format!("\\{RUA_DIR}\\{exe_name}")
}

/// Writes `system\es_menu\RUA.menu` when it is missing or wrong. Returns
/// whether it wrote. Never creates `system\es_menu` itself: if RetroBat has
/// no such folder, there is no menu to join.
pub fn ensure_menu_entry(root: &Path, exe_name: &str) -> io::Result<bool> {
    let es_menu = root.join("system").join("es_menu");
    if !es_menu.is_dir() {
        return Ok(false);
    }
    let file = es_menu.join(MENU_FILE);
    let want = menu_contents(exe_name);
    if fs::read_to_string(&file).is_ok_and(|have| have == want) {
        return Ok(false);
    }
    fs::write(&file, want)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_retrobat(tag: &str, with_menu: bool) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rua-portable-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("emulationstation")).unwrap();
        fs::create_dir_all(root.join("emulators").join("rua")).unwrap();
        fs::write(root.join("RetroBat.exe"), b"").unwrap();
        if with_menu {
            fs::create_dir_all(root.join("system").join("es_menu")).unwrap();
        }
        root
    }

    #[test]
    fn finds_retrobat_from_the_exe() {
        let root = fake_retrobat("find", false);
        let exe = root.join("emulators").join("rua").join("RUA.exe");
        assert_eq!(retrobat_root_from_exe(&exe).as_deref(), Some(root.as_path()));
        // Anywhere else: no RetroBat
        assert_eq!(retrobat_root_from_exe(&root.join("RUA.exe")), None);
        assert_eq!(retrobat_root_from_exe(&root.join("emulators").join("other").join("RUA.exe")), None);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn writes_the_menu_entry_once_and_repairs_it() {
        let root = fake_retrobat("menu", true);
        let file = root.join("system").join("es_menu").join(MENU_FILE);
        assert!(ensure_menu_entry(&root, "RUA.exe").unwrap());
        assert_eq!(fs::read_to_string(&file).unwrap(), "\\rua\\RUA.exe");
        assert!(!ensure_menu_entry(&root, "RUA.exe").unwrap(), "already right: no write");
        fs::write(&file, "something else").unwrap();
        assert!(ensure_menu_entry(&root, "RUA.exe").unwrap(), "repaired");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn never_creates_system_folders() {
        let root = fake_retrobat("nosys", false);
        assert!(!ensure_menu_entry(&root, "RUA.exe").unwrap());
        assert!(!root.join("system").exists());
        fs::remove_dir_all(&root).ok();
    }
}
