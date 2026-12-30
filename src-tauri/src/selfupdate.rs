//! RUA updating itself from the project's GitHub releases. A release counts
//! when it has the portable zip, GitHub lists a SHA-256 for it, and it has a
//! `.sig` made with RUA's key (`trust.rs`), so a release no one signed isn't
//! installed even if it's in the repo. The new RUA.exe replaces the running
//! one: Windows lets a running program be renamed, so the old one moves to
//! RUA.exe.old (removed when the new one starts) and the new one is started.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::install::{download, GithubAsset, GithubRelease, Progress, ResolvedDownload};

pub const REPO: &str = "KevoBato/RUA";

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `v0.1.2` or `0.1.2-beta` as numbers, and whether it's a pre-release.
fn parse_version(s: &str) -> Option<([u64; 3], bool)> {
    let s = s.trim().trim_start_matches('v');
    let (core, pre) = match s.split_once('-') {
        Some((c, _)) => (c, true),
        None => (s, false),
    };
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some((v, pre))
}

/// Whether `candidate` is a newer version than `current` (`1.2.0` is newer
/// than `1.2.0-beta`).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some((a, a_pre)), Some((b, b_pre))) => a > b || (a == b && b_pre && !a_pre),
        _ => false,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdate {
    pub current: String,
    pub latest: Option<String>,
    pub available: bool,
    /// The release page, for its notes.
    pub url: Option<String>,
    /// Updating needs RUA to run from a RetroBat's emulators\rua folder.
    pub can_apply: bool,
    pub error: Option<String>,
}

/// The newest release newer than `current` that RUA can install itself
/// from: its zip (with a GitHub SHA-256) and the zip's signature.
pub fn pick<'a>(releases: &'a [GithubRelease], current: &str) -> Option<(&'a GithubRelease, &'a GithubAsset, &'a GithubAsset)> {
    let prefix = format!("https://github.com/{REPO}/releases/download/").to_ascii_lowercase();
    let ours = |a: &GithubAsset| a.browser_download_url.to_ascii_lowercase().starts_with(&prefix);
    let mut candidates: Vec<_> = releases
        .iter()
        .filter(|r| !r.draft && is_newer(&r.tag_name, current))
        .filter_map(|r| {
            let zip = r.assets.iter().find(|a| {
                a.name.starts_with("RUA-portable-") && a.name.ends_with(".zip") && ours(a)
                    && a.digest.as_deref().is_some_and(|d| d.starts_with("sha256:"))
            })?;
            let sig = r.assets.iter().find(|a| a.name == format!("{}.sig", zip.name) && ours(a))?;
            Some((r, zip, sig))
        })
        .collect();
    candidates.sort_by(|a, b| {
        // 0.2.0 comes before 0.2.0-beta
        let key = |r: &GithubRelease| parse_version(&r.tag_name).map(|(v, pre)| (v, !pre));
        key(b.0).cmp(&key(a.0))
    });
    candidates.into_iter().next()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent(concat!("RUA/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(60))
        .build()
}

fn releases() -> Result<Vec<GithubRelease>, String> {
    agent()
        .get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=20"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(crate::install::github_error)?
        .into_json()
        .map_err(|e| e.to_string())
}

/// Asks GitHub whether there's a newer RUA.
pub fn check(exe: Option<&Path>) -> AppUpdate {
    let can_apply = exe.and_then(crate::portable::retrobat_root_from_exe).is_some();
    let mut out = AppUpdate { current: current_version().into(), latest: None, available: false, url: None, can_apply, error: None };
    match releases() {
        Ok(list) => {
            if let Some((r, ..)) = pick(&list, current_version()) {
                out.latest = Some(r.tag_name.trim_start_matches('v').to_string());
                out.available = true;
                out.url = Some(format!("https://github.com/{REPO}/releases/tag/{}", r.tag_name));
            }
        }
        Err(e) => out.error = Some(e),
    }
    out
}

/// Takes `emulators/rua/RUA.exe` (and its README and license) out of the release zip.
fn extract(zip_path: &Path, dir: &Path) -> Result<PathBuf, String> {
    let mut archive = zip::ZipArchive::new(File::open(zip_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let new_exe = dir.join("RUA.exe.new");
    // 0.1.0 and 0.1.1 zips were made with backslashes in their paths
    let find = |archive: &zip::ZipArchive<File>, want: &str| {
        archive.file_names().find(|n| n.replace('\\', "/").eq_ignore_ascii_case(want)).map(str::to_string)
    };
    let exe_name = find(&archive, "emulators/rua/RUA.exe").ok_or("the zip has no emulators/rua/RUA.exe")?;
    {
        let mut entry = archive.by_name(&exe_name).map_err(|e| e.to_string())?;
        let mut out = File::create(&new_exe).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    for text_file in ["README.txt", "LICENSE.txt"] {
        let name = find(&archive, &format!("emulators/rua/{text_file}"));
        if let Some(mut entry) = name.and_then(|n| archive.by_name(&n).ok()) {
            let mut text = Vec::new();
            if entry.read_to_end(&mut text).is_ok() {
                let _ = fs::write(dir.join(text_file), text);
            }
        }
    }
    Ok(new_exe)
}

/// Puts `new_exe` in place of `exe`, keeping the old one as RUA.exe.old
/// until the new one starts. Puts the old one back if that fails.
pub fn swap_exe(exe: &Path, new_exe: &Path) -> Result<(), String> {
    let old = exe.with_extension("exe.old");
    if old.exists() {
        fs::remove_file(&old).map_err(|e| format!("can't remove {}: {e}", old.display()))?;
    }
    fs::rename(exe, &old).map_err(|e| format!("can't move {} aside: {e}", exe.display()))?;
    if let Err(e) = fs::rename(new_exe, exe) {
        let _ = fs::rename(&old, exe);
        return Err(format!("can't put the new RUA in place: {e}"));
    }
    Ok(())
}

/// Removes what an update left: RUA.exe.old (now that the new RUA runs) and
/// the update folder. The old RUA starts the new one and then exits, so for a
/// moment it still holds RUA.exe.old: keep trying for up to 15 seconds.
pub fn clean_up(exe: &Path) {
    let old = exe.with_extension("exe.old");
    for _ in 0..60 {
        if !old.exists() || fs::remove_file(&old).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if let Some(dir) = exe.parent() {
        let _ = fs::remove_dir_all(dir.join("update"));
        let _ = fs::remove_file(dir.join("RUA.exe.new"));
    }
}

/// Downloads and checks the newest RUA and puts it in place of `exe`. The
/// caller starts the new one and exits.
pub fn apply(exe: &Path, progress: &dyn Fn(Progress)) -> Result<String, String> {
    if crate::portable::retrobat_root_from_exe(exe).is_none() {
        return Err("RUA can only update itself when it runs from a RetroBat's emulators\\rua folder".into());
    }
    let dir = exe.parent().ok_or("no folder")?;
    let list = releases()?;
    let (release, zip, sig) = pick(&list, current_version()).ok_or("there's no newer signed RUA release")?;
    let version = release.tag_name.trim_start_matches('v').to_string();
    let sha256 = zip.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase);
    let dl = ResolvedDownload {
        emulator_id: "rua".into(),
        version: version.clone(),
        file_name: zip.name.clone(),
        url: zip.browser_download_url.clone(),
        sha256,
        size: Some(zip.size),
    };
    let update_dir = dir.join("update");
    let (zip_path, _) = download(&dl, &update_dir, progress).map_err(|e| e.to_string())?;

    let mut sig_text = String::new();
    agent()
        .get(&sig.browser_download_url)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .take(1024)
        .read_to_string(&mut sig_text)
        .map_err(|e| e.to_string())?;
    let bytes = fs::read(&zip_path).map_err(|e| e.to_string())?;
    if let Err(e) = crate::trust::verify(&bytes, &sig_text) {
        let _ = fs::remove_dir_all(&update_dir);
        return Err(format!("RUA {version} isn't signed with RUA's key, so it won't be installed: {e}"));
    }

    let new_exe = extract(&zip_path, dir)?;
    swap_exe(exe, &new_exe)?;
    let _ = fs::remove_dir_all(&update_dir);
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "1.0.0-beta"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0-beta", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
        assert!(!is_newer("0.1", "0.0.9"));
    }

    fn rel(tag: &str, assets: &[(&str, bool)]) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: true,
            assets: assets
                .iter()
                .map(|(name, digest)| GithubAsset {
                    name: name.to_string(),
                    size: 1,
                    browser_download_url: format!("https://github.com/KevoBato/RUA/releases/download/{tag}/{name}"),
                    digest: digest.then(|| format!("sha256:{}", "a".repeat(64))),
                })
                .collect(),
        }
    }

    #[test]
    fn picks_the_newest_signed_release() {
        let list = [
            rel("v0.3.0", &[("RUA-portable-0.3.0.zip", true)]),
            rel("v0.2.0", &[("RUA-portable-0.2.0.zip", true), ("RUA-portable-0.2.0.zip.sig", false)]),
            rel("v0.1.0", &[("RUA-portable-0.1.0.zip", true), ("RUA-portable-0.1.0.zip.sig", false)]),
        ];
        let (r, zip, sig) = pick(&list, "0.1.0").unwrap();
        assert_eq!(r.tag_name, "v0.2.0", "0.3.0 has no signature");
        assert_eq!(zip.name, "RUA-portable-0.2.0.zip");
        assert_eq!(sig.name, "RUA-portable-0.2.0.zip.sig");
        assert!(pick(&list, "0.2.0").is_none());

        let signed = |tag: &str| rel(tag, &[("RUA-portable-x.zip", true), ("RUA-portable-x.zip.sig", false)]);
        let both = [signed("v0.4.0-beta"), signed("v0.4.0")];
        assert_eq!(pick(&both, "0.1.0").unwrap().0.tag_name, "v0.4.0", "the final version, not its beta");

        let mut elsewhere = rel("v0.4.0", &[("RUA-portable-0.4.0.zip", true), ("RUA-portable-0.4.0.zip.sig", false)]);
        elsewhere.assets[0].browser_download_url = "https://evil.example/RUA-portable-0.4.0.zip".into();
        assert!(pick(&[elsewhere], "0.1.0").is_none());
    }

    #[test]
    fn swaps_the_running_exe() {
        let d = std::env::temp_dir().join(format!("rua-selfupdate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let exe = d.join("RUA.exe");
        fs::write(&exe, "old").unwrap();
        fs::write(d.join("RUA.exe.new"), "new").unwrap();
        swap_exe(&exe, &d.join("RUA.exe.new")).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(d.join("RUA.exe.old")).unwrap(), "old");
        clean_up(&exe);
        assert!(!d.join("RUA.exe.old").exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn takes_the_exe_from_zips_with_either_slash() {
        use std::io::Write;
        for name in ["emulators/rua/RUA.exe", "emulators\\rua\\RUA.exe"] {
            let d = std::env::temp_dir().join(format!("rua-extract-{}-{}", std::process::id(), name.len()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            let zip_path = d.join("u.zip");
            let mut z = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"new rua").unwrap();
            z.finish().unwrap();
            let exe = extract(&zip_path, &d).unwrap();
            assert_eq!(fs::read_to_string(exe).unwrap(), "new rua", "{name}");
            fs::remove_dir_all(&d).ok();
        }
    }
}
