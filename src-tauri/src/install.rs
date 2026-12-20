//! Installing an add-on into RetroBat: for each emulator, find the release,
//! download it, check its SHA-256, unzip it next to RetroBat and swap it in,
//! keeping the emulator's own data folder; then write the system's launch
//! table, `es_systems_rua.cfg` and RUA's record of what is installed.
//!
//! Everything happens inside the RetroBat root (`user\rua\downloads`,
//! `user\rua\tmp`, `user\rua\backups`), so the swaps are renames on one drive.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::generator::{generate_launch_table, generate_sidecar_systems_cfg, GeneratorError};
use crate::manifest::{AddonManifest, EmulatorSpec, SourceSpec};
use crate::retrobat::RetroBatPaths;

const USER_AGENT: &str = concat!("RUA/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("{0}")]
    Invalid(String),
    #[error("RetroBat already has a \"{0}\" system")]
    SystemExists(String),
    #[error("couldn't reach GitHub for {repo}: {reason}")]
    Github { repo: String, reason: String },
    #[error("{repo} has no release with a file named like {asset}")]
    NoRelease { repo: String, asset: String },
    #[error("{0}")]
    Unverifiable(String),
    #[error("download of {file} failed: {reason}")]
    Download { file: String, reason: String },
    #[error("{file} is corrupt or changed: its SHA-256 is {actual}, expected {expected}")]
    Checksum { file: String, expected: String, actual: String },
    #[error("couldn't unzip {file}: {reason}")]
    Unzip { file: String, reason: String },
    #[error("{exe} isn't in the download for {emulator}")]
    NoProgram { emulator: String, exe: String },
    #[error("{what} {path}: {source}")]
    Io {
        what: &'static str,
        path: String,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Generate(#[from] GeneratorError),
}

fn io_err(what: &'static str, path: &Path) -> impl FnOnce(io::Error) -> InstallError {
    let path = path.display().to_string();
    move |source| InstallError::Io { what, path, source }
}

/// One file to fetch for an emulator, with the checksum to hold it to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedDownload {
    pub emulator_id: String,
    /// The release's tag (`daily-20261218`, `build-715`), or the manifest version.
    pub version: String,
    pub file_name: String,
    pub url: String,
    pub sha256: String,
    pub size: Option<u64>,
}

/// What the UI hears while an install runs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Progress {
    /// A new step for an emulator: `finding`, `downloading`, `checking`,
    /// `unzipping`, `installing`; or `system` (writing the system files).
    Step { emulator: String, step: String, detail: String },
    Bytes { emulator: String, done: u64, total: Option<u64> },
}

/// `user\rua\installed.json`: the add-ons RUA has installed. Keeps each
/// manifest whole, so the system files can be written again from it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledState {
    pub addons: Vec<InstalledAddon>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAddon {
    pub manifest: AddonManifest,
    /// Unix time.
    pub installed_at: u64,
    pub emulators: Vec<InstalledEmulator>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledEmulator {
    pub id: String,
    pub version: String,
    pub file_name: String,
    pub sha256: String,
}

// ---- GitHub ----

#[derive(Debug, Clone, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
    /// `sha256:<hex>`, which GitHub works out itself when the file is uploaded.
    pub digest: Option<String>,
}

/// The newest release (GitHub lists them newest first) that has a file
/// matching the source, skipping drafts, and pre-releases unless allowed.
pub fn pick_release(
    emulator_id: &str,
    source: &SourceSpec,
    releases: &[GithubRelease],
) -> Result<ResolvedDownload, InstallError> {
    let repo = source.repo.clone().unwrap_or_default();
    let asset_pattern = source.asset.clone().unwrap_or_default();
    let found = releases
        .iter()
        .filter(|r| !r.draft && (source.prerelease || !r.prerelease))
        .find_map(|r| r.assets.iter().find(|a| source.asset_matches(&a.name)).map(|a| (r, a)));
    let Some((release, asset)) = found else {
        return Err(InstallError::NoRelease { repo, asset: asset_pattern });
    };
    // Only ever this repo's own release files (GitHub names ignore case:
    // the links spell the repo as its owner does, zortos293/Lichii)
    let expected_prefix = format!("https://github.com/{repo}/releases/download/").to_ascii_lowercase();
    if !asset.browser_download_url.to_ascii_lowercase().starts_with(&expected_prefix) {
        return Err(InstallError::Unverifiable(format!(
            "{} is not a release file of {repo}: {}",
            asset.name, asset.browser_download_url
        )));
    }
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| {
            InstallError::Unverifiable(format!(
                "GitHub lists no SHA-256 for {} in {repo} {}, so RUA won't install it",
                asset.name, release.tag_name
            ))
        })?;
    Ok(ResolvedDownload {
        emulator_id: emulator_id.to_string(),
        version: release.tag_name.clone(),
        file_name: asset.name.clone(),
        url: asset.browser_download_url.clone(),
        sha256,
        size: Some(asset.size),
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent(USER_AGENT)
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(60))
        .build()
}

/// Where to get an emulator from: asks GitHub for `github-release` sources.
pub fn resolve(emulator: &EmulatorSpec) -> Result<ResolvedDownload, InstallError> {
    let source = &emulator.source;
    match source.source_type.as_str() {
        "github-release" => {
            let repo = source.repo.clone().unwrap_or_default();
            let gh = |reason: String| InstallError::Github { repo: repo.clone(), reason };
            let url = format!("https://api.github.com/repos/{repo}/releases?per_page=30");
            let releases: Vec<GithubRelease> = agent()
                .get(&url)
                .set("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| gh(e.to_string()))?
                .into_json()
                .map_err(|e| gh(e.to_string()))?;
            pick_release(&emulator.id, source, &releases)
        }
        _ => {
            let url = source.url.clone().unwrap_or_default();
            let file_name = url.rsplit('/').next().unwrap_or("download.zip").to_string();
            Ok(ResolvedDownload {
                emulator_id: emulator.id.clone(),
                version: emulator.version.clone(),
                file_name,
                url,
                sha256: source.sha256.clone().unwrap_or_default().to_ascii_lowercase(),
                size: None,
            })
        }
    }
}

// ---- download and check ----

/// SHA-256 of a file, as lowercase hex.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads `dl` into `dir` and checks it, or reuses an earlier download
/// that already matches. Returns the file.
pub fn download(
    dl: &ResolvedDownload,
    dir: &Path,
    progress: &dyn Fn(Progress),
) -> Result<PathBuf, InstallError> {
    fs::create_dir_all(dir).map_err(io_err("couldn't create", dir))?;
    // The name comes from GitHub: keep only what is safe in a file name
    let safe: String = dl
        .file_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' })
        .collect();
    let dest = dir.join(format!("{}-{safe}", dl.emulator_id));
    if dest.is_file() && sha256_file(&dest).is_ok_and(|h| h == dl.sha256) {
        return Ok(dest);
    }

    let failed = |reason: String| InstallError::Download { file: dl.file_name.clone(), reason };
    let response = agent().get(&dl.url).call().map_err(|e| failed(e.to_string()))?;
    let total = response
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(dl.size);
    let part = dest.with_extension("part");
    let mut out = File::create(&part).map_err(io_err("couldn't create", &part))?;
    let mut body = response.into_reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last_report) = (0u64, 0u64);
    loop {
        let n = body.read(&mut buf).map_err(|e| failed(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(io_err("couldn't write", &part))?;
        done += n as u64;
        if done - last_report >= 1 << 20 {
            last_report = done;
            progress(Progress::Bytes { emulator: dl.emulator_id.clone(), done, total });
        }
    }
    out.flush().map_err(io_err("couldn't write", &part))?;
    drop(out);
    progress(Progress::Bytes { emulator: dl.emulator_id.clone(), done, total });

    let actual = hex(&hasher.finalize());
    if actual != dl.sha256 {
        let _ = fs::remove_file(&part);
        return Err(InstallError::Checksum { file: dl.file_name.clone(), expected: dl.sha256.clone(), actual });
    }
    fs::rename(&part, &dest).map_err(io_err("couldn't save", &dest))?;
    Ok(dest)
}

// ---- unzip and swap ----

/// Unzips `zip_path` into the empty folder `into`. Refuses entries that would
/// land outside it (`..`, absolute paths).
pub fn unzip(zip_path: &Path, into: &Path) -> Result<usize, InstallError> {
    let name = zip_path.display().to_string();
    let bad = |reason: String| InstallError::Unzip { file: name.clone(), reason };
    let file = File::open(zip_path).map_err(io_err("couldn't open", zip_path))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| bad(e.to_string()))?;
    fs::create_dir_all(into).map_err(io_err("couldn't create", into))?;
    let mut files = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| bad(e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(bad(format!("{} points outside the folder", entry.name())));
        };
        let out = into.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(io_err("couldn't create", &out))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
        }
        let mut f = File::create(&out).map_err(io_err("couldn't create", &out))?;
        io::copy(&mut entry, &mut f).map_err(|e| bad(format!("{}: {e}", rel.display())))?;
        files += 1;
    }
    Ok(files)
}

/// The folder holding `exe` in an unzipped download: its top level, or the
/// one folder a zip wraps everything in.
pub fn program_root(unzipped: &Path, exe: &str) -> Option<PathBuf> {
    if unzipped.join(exe).is_file() {
        return Some(unzipped.to_path_buf());
    }
    let mut dirs = fs::read_dir(unzipped).ok()?.flatten().filter(|e| e.path().is_dir());
    let only = dirs.next()?;
    if dirs.next().is_some() {
        return None;
    }
    only.path().join(exe).is_file().then(|| only.path())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Puts the new program files `new_root` in place at the emulator's folder.
/// An existing folder goes to `backup` (the previous backup of it is dropped),
/// and its data folder moves into the new one, so saves, settings and keys
/// stay. Nothing is lost if a step fails: the old folder is put back.
pub fn swap_in(new_root: &Path, target: &Path, data_dir: Option<&str>, backup: &Path) -> Result<(), InstallError> {
    if target.exists() {
        if backup.exists() {
            fs::remove_dir_all(backup).map_err(io_err("couldn't clear the old backup", backup))?;
        }
        if let Some(parent) = backup.parent() {
            fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
        }
        // Fails here, with nothing changed, if the emulator is running
        fs::rename(target, backup).map_err(io_err("couldn't move aside (is the emulator open?)", target))?;
        if let Some(data) = data_dir {
            let old_data = backup.join(data);
            let new_data = new_root.join(data);
            if old_data.exists() {
                let moved = (|| {
                    if new_data.exists() {
                        fs::remove_dir_all(&new_data)?;
                    }
                    fs::rename(&old_data, &new_data)
                })();
                if let Err(e) = moved {
                    let _ = fs::rename(backup, target);
                    return Err(io_err("couldn't keep the emulator's data", &old_data)(e));
                }
            }
        }
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
    }
    if let Err(e) = fs::rename(new_root, target) {
        // Put the old folder and its data back
        if backup.exists() && !target.exists() {
            if let Some(data) = data_dir {
                let _ = fs::rename(new_root.join(data), backup.join(data));
            }
            let _ = fs::rename(backup, target);
        }
        return Err(io_err("couldn't put in place", target)(e));
    }
    if let Some(data) = data_dir {
        let d = target.join(data);
        fs::create_dir_all(&d).map_err(io_err("couldn't create", &d))?;
    }
    Ok(())
}

// ---- installed state and system files ----

pub fn installed_state_path(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("installed.json")
}

pub fn read_installed(paths: &RetroBatPaths) -> InstalledState {
    fs::read_to_string(installed_state_path(paths))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), InstallError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
    }
    let tmp = path.with_extension("rua-tmp");
    fs::write(&tmp, contents).map_err(io_err("couldn't write", &tmp))?;
    fs::rename(&tmp, path).map_err(io_err("couldn't write", path))
}

/// Writes RUA's record and, from it, every installed add-on's launch table
/// and the one `es_systems_rua.cfg`.
pub fn write_system_files(paths: &RetroBatPaths, state: &InstalledState) -> Result<(), InstallError> {
    let manifests: Vec<AddonManifest> = state.addons.iter().map(|a| a.manifest.clone()).collect();
    for m in &manifests {
        write_atomic(&paths.launch_table(&m.retrobat.system_id), &generate_launch_table(m)?)?;
    }
    write_atomic(&paths.sidecar_systems_cfg(), &generate_sidecar_systems_cfg(&manifests)?)?;
    write_atomic(
        &installed_state_path(paths),
        &(serde_json::to_string_pretty(state).expect("plain data serializes") + "\n"),
    )
}

// ---- the whole install ----

/// Installs (or updates) every emulator of `manifest` in RetroBat, then the
/// system files. Downloads are kept in `user\rua\downloads` until the whole
/// add-on is in, so a retry after a failure doesn't fetch them again.
pub fn install_addon(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    progress: &dyn Fn(Progress),
) -> Result<InstalledAddon, InstallError> {
    let result = install_addon_inner(paths, manifest, progress);
    // Unzipped files never outlive the install, whatever happened
    let tmp_dir = paths.user_rua_dir().join("tmp");
    if result.is_err() {
        if let Ok(entries) = fs::read_dir(&tmp_dir) {
            for e in entries.flatten() {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    let _ = fs::remove_dir(&tmp_dir);
    result
}

fn install_addon_inner(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    progress: &dyn Fn(Progress),
) -> Result<InstalledAddon, InstallError> {
    manifest.validate().map_err(|e| InstallError::Invalid(e.to_string()))?;
    if !RetroBatPaths::is_valid_install(&paths.root) {
        return Err(InstallError::Invalid(format!("no RetroBat in {}", paths.root.display())));
    }
    let system = &manifest.retrobat.system_id;
    if paths.builtin_system_names().iter().any(|n| n.eq_ignore_ascii_case(system)) {
        return Err(InstallError::SystemExists(system.clone()));
    }
    let step = |emulator: &str, step: &str, detail: String| {
        progress(Progress::Step { emulator: emulator.to_string(), step: step.to_string(), detail })
    };

    let downloads_dir = paths.user_rua_dir().join("downloads");
    let tmp_dir = paths.user_rua_dir().join("tmp");
    let stamp = now();
    let mut installed = Vec::new();
    let mut downloaded = Vec::new();

    for emu in &manifest.retrobat.emulators {
        step(&emu.id, "finding", format!("Finding the newest {}", emu.name));
        let dl = resolve(emu)?;

        step(&emu.id, "downloading", format!("{} {} ({})", emu.name, dl.version, dl.file_name));
        let file = download(&dl, &downloads_dir, progress)?;
        downloaded.push(file.clone());

        step(&emu.id, "unzipping", format!("Unzipping {}", dl.file_name));
        let staging = tmp_dir.join(format!("{}-{stamp}", emu.id));
        let _ = fs::remove_dir_all(&staging);
        unzip(&file, &staging)?;
        let Some(root) = program_root(&staging, &emu.executable) else {
            let _ = fs::remove_dir_all(&staging);
            return Err(InstallError::NoProgram { emulator: emu.name.clone(), exe: emu.executable.clone() });
        };

        step(&emu.id, "installing", format!("Putting {} in {}", emu.name, emu.emulator_dir));
        let target = paths.emulator_dir(emu);
        let backup = paths.user_rua_dir().join("backups").join(&manifest.id).join(&emu.id);
        let swapped = swap_in(&root, &target, emu.data_dir.as_deref(), &backup);
        let _ = fs::remove_dir_all(&staging);
        swapped?;
        if let Some(data) = &emu.data_dir {
            for sub in &emu.data_subdirs {
                let d = target.join(data).join(sub);
                fs::create_dir_all(&d).map_err(io_err("couldn't create", &d))?;
            }
        }

        installed.push(InstalledEmulator {
            id: emu.id.clone(),
            version: dl.version,
            file_name: dl.file_name,
            sha256: dl.sha256,
        });
    }

    step("", "system", format!("Adding the {system} system to EmulationStation"));
    for dir in std::iter::once(paths.roms_dir(manifest)).chain(
        manifest.retrobat.emulators.iter().flat_map(|e| &e.bios_files).map(|b| paths.rel(&b.from)),
    ) {
        fs::create_dir_all(&dir).map_err(io_err("couldn't create", &dir))?;
    }
    let record = InstalledAddon { manifest: manifest.clone(), installed_at: stamp, emulators: installed };
    let mut state = read_installed(paths);
    state.addons.retain(|a| a.manifest.id != manifest.id);
    state.addons.push(record.clone());
    write_system_files(paths, &state)?;

    for f in downloaded {
        let _ = fs::remove_file(f);
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rua-install-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn release(tag: &str, pre: bool, assets: &[(&str, &str)]) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: pre,
            assets: assets
                .iter()
                .map(|(name, digest)| GithubAsset {
                    name: name.to_string(),
                    size: 10,
                    browser_download_url: format!("https://github.com/o/r/releases/download/{tag}/{name}"),
                    digest: (!digest.is_empty()).then(|| format!("sha256:{digest}")),
                })
                .collect(),
        }
    }

    fn source(asset: &str, prerelease: bool) -> SourceSpec {
        SourceSpec {
            source_type: "github-release".into(),
            url: None,
            sha256: None,
            repo: Some("o/r".into()),
            asset: Some(asset.into()),
            prerelease,
        }
    }

    #[test]
    fn picks_the_newest_matching_release() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let releases = [
            release("nightly", true, &[("emu-windows-x86_64.zip", &a), ("emu-linux.tar.gz", &a)]),
            release("build-715", false, &[("emu-windows-x86_64-pgo.zip", &a), ("emu-windows-x86_64.zip", &b)]),
        ];
        let stable = pick_release("emu", &source("emu-windows-x86_64.zip", false), &releases).unwrap();
        assert_eq!(stable.version, "build-715");
        assert_eq!(stable.sha256, "b".repeat(64), "lowercased");
        let newest = pick_release("emu", &source("emu-windows-x86_64.zip", true), &releases).unwrap();
        assert_eq!(newest.version, "nightly");

        let dated = [release("daily-2", true, &[("egl_daily-2_windows-x86_64.zip", &a)])];
        let d = pick_release("egl", &source("egl_daily-*_windows-x86_64.zip", true), &dated).unwrap();
        assert_eq!(d.file_name, "egl_daily-2_windows-x86_64.zip");
    }

    #[test]
    fn refuses_files_it_cannot_check_or_from_elsewhere() {
        let no_digest = [release("v1", false, &[("emu.zip", "")])];
        assert!(matches!(pick_release("emu", &source("emu.zip", false), &no_digest), Err(InstallError::Unverifiable(_))));

        let mut other_case = release("v1", false, &[("emu.zip", &"a".repeat(64))]);
        other_case.assets[0].browser_download_url = "https://github.com/O/R/releases/download/v1/emu.zip".into();
        assert!(pick_release("emu", &source("emu.zip", false), &[other_case]).is_ok(), "same repo, other case");

        let mut elsewhere = release("v1", false, &[("emu.zip", &"a".repeat(64))]);
        elsewhere.assets[0].browser_download_url = "https://evil.example/emu.zip".into();
        assert!(matches!(pick_release("emu", &source("emu.zip", false), &[elsewhere]), Err(InstallError::Unverifiable(_))));

        assert!(matches!(pick_release("emu", &source("other.zip", false), &no_digest), Err(InstallError::NoRelease { .. })));
    }

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn unzips_and_finds_the_program() {
        let d = temp("unzip");
        let flat = d.join("flat.zip");
        make_zip(&flat, &[("emu.exe", "x"), ("platforms/qwindows.dll", "y")]);
        assert_eq!(unzip(&flat, &d.join("a")).unwrap(), 2);
        assert_eq!(program_root(&d.join("a"), "emu.exe").unwrap(), d.join("a"));

        let wrapped = d.join("wrapped.zip");
        make_zip(&wrapped, &[("emu-1.0/emu.exe", "x"), ("emu-1.0/x.dll", "y")]);
        unzip(&wrapped, &d.join("b")).unwrap();
        assert_eq!(program_root(&d.join("b"), "emu.exe").unwrap(), d.join("b").join("emu-1.0"));
        assert_eq!(program_root(&d.join("b"), "other.exe"), None);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn refuses_zip_entries_that_leave_the_folder() {
        let d = temp("zipslip");
        let evil = d.join("evil.zip");
        make_zip(&evil, &[("../../outside.txt", "gotcha")]);
        assert!(matches!(unzip(&evil, &d.join("into")), Err(InstallError::Unzip { .. })));
        assert!(!d.join("outside.txt").exists() && !d.parent().unwrap().join("outside.txt").exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn checks_the_download_and_reuses_a_good_one() {
        let d = temp("cache");
        let body = "pretend zip";
        let mut h = Sha256::new();
        h.update(body.as_bytes());
        let sha = hex(&h.finalize());
        let dl = ResolvedDownload {
            emulator_id: "emu".into(),
            version: "v1".into(),
            file_name: "emu.zip".into(),
            // Never fetched: the matching file is already there
            url: "https://invalid.invalid/emu.zip".into(),
            sha256: sha.clone(),
            size: None,
        };
        fs::write(d.join("emu-emu.zip"), body).unwrap();
        assert_eq!(download(&dl, &d, &|_| {}).unwrap(), d.join("emu-emu.zip"));
        assert_eq!(sha256_file(&d.join("emu-emu.zip")).unwrap(), sha);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn swapping_keeps_the_user_folder_and_one_backup() {
        let d = temp("swap");
        let target = d.join("emulators").join("emu");
        let backup = d.join("backups").join("emu");
        // Installed v1 with a save
        fs::create_dir_all(target.join("user").join("nand")).unwrap();
        fs::write(target.join("emu.exe"), "v1").unwrap();
        fs::write(target.join("user").join("nand").join("save.bin"), "my save").unwrap();
        // v2 unzipped
        let new = d.join("tmp").join("emu");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("emu.exe"), "v2").unwrap();

        swap_in(&new, &target, Some("user"), &backup).unwrap();
        assert_eq!(fs::read_to_string(target.join("emu.exe")).unwrap(), "v2");
        assert_eq!(fs::read_to_string(target.join("user").join("nand").join("save.bin")).unwrap(), "my save");
        assert_eq!(fs::read_to_string(backup.join("emu.exe")).unwrap(), "v1");
        assert!(!backup.join("user").exists(), "the data moved, it isn't copied");
        assert!(!new.exists());

        // A fresh install still gets its data folder
        let fresh = d.join("tmp").join("other");
        fs::create_dir_all(&fresh).unwrap();
        fs::write(fresh.join("o.exe"), "x").unwrap();
        let t2 = d.join("emulators").join("other");
        swap_in(&fresh, &t2, Some("user"), &d.join("backups").join("other")).unwrap();
        assert!(t2.join("user").is_dir());
        fs::remove_dir_all(&d).ok();
    }
}
