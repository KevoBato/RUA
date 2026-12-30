//! Unpacking what an add-on downloads. Most emulators come as a zip. Some apps
//! only come as an installer: RUA takes the files out and never runs it, so
//! nothing is installed in Windows (no shortcuts, file types or uninstall
//! entries) and the app stays inside RetroBat.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::install::{check_space, free_space, unzip_until, InstallError};

/// The downloads RUA can unpack, by file type: a zip, a Windows Installer
/// package, or an Inno Setup installer. `cancelled` stops it (an MSI only
/// before it starts); the caller clears `into` away.
pub fn unpack(file: &Path, into: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), InstallError> {
    match file.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some(kind @ ("msi" | "exe")) => {
            if cancelled() {
                return Err(InstallError::Cancelled);
            }
            fs::create_dir_all(into).map_err(|e| failed(file, e))?;
            let packed = fs::metadata(file).map_err(|e| failed(file, e))?.len();
            check_space(packed.saturating_mul(UNPACKED), free_space(into))?;
            if kind == "msi" { unpack_msi(file, into) } else { unpack_inno(file, into, cancelled) }
        }
        _ => unzip_until(file, into, cancelled).map(|_| ()),
    }
}

/// Installers don't say up front how big they are unpacked: allow for this
/// many times the download.
const UNPACKED: u64 = 4;

fn failed(file: &Path, reason: impl ToString) -> InstallError {
    InstallError::Unzip { file: file.display().to_string(), reason: reason.to_string() }
}

/// Windows Installer's "administrative install" only copies a package's files
/// into a folder. It needs no administrator.
#[cfg(windows)]
fn unpack_msi(file: &Path, into: &Path) -> Result<(), InstallError> {
    use std::os::windows::process::CommandExt;
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    // msiexec reads its own command line: TARGETDIR="..." must be quoted like this
    let status = std::process::Command::new(system.join("System32").join("msiexec.exe"))
        .raw_arg(format!("/a \"{}\" /qn TARGETDIR=\"{}\"", file.display(), into.display()))
        .status()
        .map_err(|e| failed(file, e))?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(file, format!("Windows Installer stopped with code {}", status.code().unwrap_or(-1))))
    }
}

#[cfg(not(windows))]
fn unpack_msi(file: &Path, _into: &Path) -> Result<(), InstallError> {
    Err(failed(file, "Windows Installer packages need Windows"))
}

fn unpack_inno(file: &Path, into: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), InstallError> {
    let bytes = fs::read(file).map_err(|e| failed(file, e))?;
    let setup = innospect::InnoInstaller::from_bytes(&bytes).map_err(|e| failed(file, e))?;
    let mut count = 0;
    for entry in setup.extract_files() {
        if cancelled() {
            return Err(InstallError::Cancelled);
        }
        let (info, contents) = entry.map_err(|e| failed(file, e))?;
        let Some(rel) = app_path(&info.destination) else { continue };
        let out = into.join(rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| failed(file, e))?;
        }
        fs::write(&out, contents).map_err(|e| failed(file, e))?;
        count += 1;
    }
    if count == 0 {
        return Err(failed(file, "it has no program files"));
    }
    Ok(())
}

/// Where a file of an Inno Setup installer goes inside the app's folder, or
/// None for one that belongs elsewhere (a temporary or system file).
fn app_path(destination: &str) -> Option<PathBuf> {
    let rest = destination.get(..6).filter(|p| p.eq_ignore_ascii_case(r"{app}\")).map(|_| &destination[6..])?;
    let path = PathBuf::from(rest.replace('/', "\\").split('\\').collect::<PathBuf>());
    let plain = !rest.contains([':', '{', '}']) && path.components().all(|c| matches!(c, Component::Normal(_)));
    (plain && !path.as_os_str().is_empty()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_folder_is_unpacked() {
        assert_eq!(app_path(r"{app}\server.js"), Some(PathBuf::from("server.js")));
        assert_eq!(app_path(r"{app}\bin\a.dll"), Some(Path::new("bin").join("a.dll")));
        for bad in [r"{tmp}\x.exe", r"{app}\..\x.exe", r"{app}\C:\x.exe", r"{app}\", r"{sys}\x.dll", r"{app}\{sys}\x", ""] {
            assert_eq!(app_path(bad), None, "{bad}");
        }
    }
}
