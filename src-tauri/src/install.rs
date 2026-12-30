//! Installing an add-on into RetroBat: for each emulator, find the release,
//! download it, check its SHA-256, unzip it next to RetroBat and swap it in,
//! keeping the emulator's own data folder; then write the system's launch
//! table, its `es_systems_<system>.cfg` and `es_features_<system>.cfg`, and
//! RUA's record of what is installed.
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

use crate::generator::{generate_launch_table, generate_system_cfg, GeneratorError};
use crate::manifest::{AddonManifest, EmulatorSpec, SourceSpec};
use crate::retrobat::RetroBatPaths;

const USER_AGENT: &str = concat!("RUA/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("{0}")]
    Invalid(String),
    #[error("RetroBat already has a \"{0}\" system")]
    SystemExists(String),
    #[error("this RetroBat has no \"{0}\" system")]
    NoSuchSystem(String),
    #[error("{0} isn't installed with RUA")]
    NotInstalled(String),
    #[error("{0} is open: close it first")]
    Running(String),
    #[error("couldn't reach {host} for {repo}: {reason}")]
    Forge { host: String, repo: String, reason: String },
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
    /// The UI knows it by this text.
    #[error("cancelled")]
    Cancelled,
    #[error("not enough space on the drive: this needs {}, and {} is free", gb(*need), gb(*free))]
    NoSpace { need: u64, free: u64 },
    #[error("RUA's record of what's installed is damaged, so RUA won't change anything: {path} ({reason})")]
    Record { path: String, reason: String },
}

fn io_err(what: &'static str, path: &Path) -> impl FnOnce(io::Error) -> InstallError {
    let path = path.display().to_string();
    move |source| InstallError::Io { what, path, source }
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

/// Free space for this user on the drive of `dir`, if Windows says.
#[cfg(windows)]
pub(crate) fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all_free: *mut u64) -> i32;
    }
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-terminated path, and the two pointers that may be null are
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub(crate) fn free_space(_dir: &Path) -> Option<u64> {
    None
}

/// Refuses when `bytes` more wouldn't fit, leaving a little room to spare.
pub(crate) fn check_space(bytes: u64, free: Option<u64>) -> Result<(), InstallError> {
    let need = bytes.saturating_add(256 << 20);
    match free {
        Some(free) if free < need => Err(InstallError::NoSpace { need, free }),
        _ => Ok(()),
    }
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
    /// The checksum the source lists. Forgejo sites list none.
    pub sha256: Option<String>,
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
        sha256: Some(sha256),
        size: Some(asset.size),
    })
}

// ---- Forgejo (a project's own site) ----

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeRelease {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<ForgeAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgeAsset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
}

/// The host of an `https://` URL, or None for anything else (`http`, a
/// user or port in it).
fn https_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !host.contains(['@', ':'])).then_some(host)
}

/// Like [`pick_release`] for a Forgejo/Gitea site: the newest matching
/// release, whose file must come over HTTPS from the site itself or one of
/// `downloadHosts`. There's no checksum to hold it to.
pub fn pick_forge_release(
    emulator_id: &str,
    source: &SourceSpec,
    releases: &[ForgeRelease],
) -> Result<ResolvedDownload, InstallError> {
    let repo = source.repo.clone().unwrap_or_default();
    let host = source.host.clone().unwrap_or_default();
    let found = releases
        .iter()
        .filter(|r| !r.draft && (source.prerelease || !r.prerelease))
        .find_map(|r| r.assets.iter().find(|a| source.asset_matches(&a.name)).map(|a| (r, a)));
    let Some((release, asset)) = found else {
        return Err(InstallError::NoRelease { repo, asset: source.asset.clone().unwrap_or_default() });
    };
    let allowed = std::iter::once(&host).chain(&source.download_hosts);
    let url_host = https_host(&asset.browser_download_url);
    if !url_host.is_some_and(|h| allowed.into_iter().any(|a| a.eq_ignore_ascii_case(h))) {
        return Err(InstallError::Unverifiable(format!(
            "{} isn't served from {host}: {}",
            asset.name, asset.browser_download_url
        )));
    }
    Ok(ResolvedDownload {
        emulator_id: emulator_id.to_string(),
        version: release.tag_name.clone(),
        file_name: asset.name.clone(),
        url: asset.browser_download_url.clone(),
        sha256: None,
        size: (asset.size > 0).then_some(asset.size),
    })
}

// ---- a version on GitHub, its files on the project's own server ----

/// A project's list of one version's files (Stremio's update descriptor).
#[derive(Debug, Clone, Deserialize)]
pub struct FileList {
    pub files: Vec<ListedFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListedFile {
    pub url: String,
    /// SHA-256.
    pub checksum: String,
}

/// The file of version `tag` the source wants, from the project's own list.
pub fn pick_listed_file(
    emulator_id: &str,
    source: &SourceSpec,
    tag: &str,
    list: &FileList,
) -> Result<ResolvedDownload, InstallError> {
    let name = |f: &ListedFile| f.url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
    let Some(file) = list.files.iter().find(|f| source.asset_matches(&name(f))) else {
        return Err(InstallError::NoRelease {
            repo: source.repo.clone().unwrap_or_default(),
            asset: source.asset.clone().unwrap_or_default(),
        });
    };
    if !https_host(&file.url).is_some_and(|h| source.download_hosts.iter().any(|a| a.eq_ignore_ascii_case(h))) {
        return Err(InstallError::Unverifiable(format!("{tag} isn't served from the project's own site: {}", file.url)));
    }
    if file.checksum.len() != 64 || !file.checksum.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(InstallError::Unverifiable(format!("{tag} has no SHA-256 listed, so RUA won't install it")));
    }
    Ok(ResolvedDownload {
        emulator_id: emulator_id.to_string(),
        version: tag.to_string(),
        file_name: name(file),
        url: file.url.clone(),
        sha256: Some(file.checksum.to_ascii_lowercase()),
        size: None,
    })
}

/// GitHub answers only so many checks an hour from one connection.
pub(crate) fn github_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(403 | 429, _) => "it has had too many checks from this connection, try again in an hour".into(),
        e => e.to_string(),
    }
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
                .map_err(|e| gh(github_error(e)))?
                .into_json()
                .map_err(|e| gh(e.to_string()))?;
            pick_release(&emulator.id, source, &releases)
        }
        "github-tag" => {
            let repo = source.repo.clone().unwrap_or_default();
            let gh = |reason: String| InstallError::Github { repo: repo.clone(), reason };
            let releases: Vec<GithubRelease> = agent()
                .get(&format!("https://api.github.com/repos/{repo}/releases?per_page=10"))
                .set("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| gh(github_error(e)))?
                .into_json()
                .map_err(|e| gh(e.to_string()))?;
            let template = source.url.clone().unwrap_or_default();
            // A version can be on GitHub a little before its files are up
            for release in releases.iter().filter(|r| !r.draft && (source.prerelease || !r.prerelease)).take(4) {
                let tag = &release.tag_name;
                if !tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
                    continue;
                }
                match agent().get(&template.replace(crate::manifest::TAG_ARG, tag)).call() {
                    Ok(reply) => {
                        let list: FileList = reply.into_json().map_err(|e| gh(e.to_string()))?;
                        return pick_listed_file(&emulator.id, source, tag, &list);
                    }
                    Err(ureq::Error::Status(403 | 404, _)) => continue,
                    Err(e) => return Err(gh(e.to_string())),
                }
            }
            Err(InstallError::NoRelease { repo: repo.clone(), asset: source.asset.clone().unwrap_or_default() })
        }
        "forgejo-release" => {
            let repo = source.repo.clone().unwrap_or_default();
            let host = source.host.clone().unwrap_or_default();
            let forge = |reason: String| InstallError::Forge { host: host.clone(), repo: repo.clone(), reason };
            let url = format!("https://{host}/api/v1/repos/{repo}/releases?limit=30");
            let releases: Vec<ForgeRelease> = agent()
                .get(&url)
                .set("Accept", "application/json")
                .call()
                .map_err(|e| forge(e.to_string()))?
                .into_json()
                .map_err(|e| forge(e.to_string()))?;
            pick_forge_release(&emulator.id, source, &releases)
        }
        _ => {
            let url = source.url.clone().unwrap_or_default();
            let file_name = url.rsplit('/').next().unwrap_or("download.zip").to_string();
            Ok(ResolvedDownload {
                emulator_id: emulator.id.clone(),
                version: emulator.version.clone(),
                file_name,
                url,
                sha256: source.sha256.as_ref().map(|h| h.to_ascii_lowercase()),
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
/// that already matches. Returns the file and its SHA-256.
pub fn download(
    dl: &ResolvedDownload,
    dir: &Path,
    progress: &dyn Fn(Progress),
) -> Result<(PathBuf, String), InstallError> {
    download_until(dl, dir, progress, &|| false)
}

/// [`download`], stopping when `cancelled` says so.
fn download_until(
    dl: &ResolvedDownload,
    dir: &Path,
    progress: &dyn Fn(Progress),
    cancelled: &dyn Fn() -> bool,
) -> Result<(PathBuf, String), InstallError> {
    fs::create_dir_all(dir).map_err(io_err("couldn't create", dir))?;
    // The name comes from GitHub: keep only what is safe in a file name
    let safe: String = dl
        .file_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' })
        .collect();
    let dest = dir.join(format!("{}-{safe}", dl.emulator_id));
    // Only a file with a known checksum can be reused
    if let Some(expected) = &dl.sha256 {
        if dest.is_file() && sha256_file(&dest).is_ok_and(|h| &h == expected) {
            return Ok((dest, expected.clone()));
        }
    }

    let failed = |reason: String| InstallError::Download { file: dl.file_name.clone(), reason };
    let response = agent().get(&dl.url).call().map_err(|e| failed(e.to_string()))?;
    let total = response
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(dl.size);
    check_space(total.unwrap_or(0), free_space(dir))?;
    let part = dest.with_extension("part");
    let mut out = File::create(&part).map_err(io_err("couldn't create", &part))?;
    let mut body = response.into_reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last_report) = (0u64, 0u64);
    loop {
        if cancelled() {
            drop(out);
            let _ = fs::remove_file(&part);
            return Err(InstallError::Cancelled);
        }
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
    if let Some(expected) = &dl.sha256 {
        if &actual != expected {
            let _ = fs::remove_file(&part);
            return Err(InstallError::Checksum { file: dl.file_name.clone(), expected: expected.clone(), actual });
        }
    }
    if let Some(size) = dl.size {
        if size != done {
            let _ = fs::remove_file(&part);
            return Err(failed(format!("got {done} bytes, the site lists {size}")));
        }
    }
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    fs::rename(&part, &dest).map_err(io_err("couldn't save", &dest))?;
    Ok((dest, actual))
}

// ---- unzip and swap ----

/// Unzips `zip_path` into the empty folder `into`. Refuses entries that would
/// land outside it (`..`, absolute paths).
pub fn unzip(zip_path: &Path, into: &Path) -> Result<usize, InstallError> {
    unzip_until(zip_path, into, &|| false)
}

/// [`unzip`], stopping when `cancelled` says so.
pub(crate) fn unzip_until(zip_path: &Path, into: &Path, cancelled: &dyn Fn() -> bool) -> Result<usize, InstallError> {
    let name = zip_path.display().to_string();
    let bad = |reason: String| InstallError::Unzip { file: name.clone(), reason };
    let file = File::open(zip_path).map_err(io_err("couldn't open", zip_path))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| bad(e.to_string()))?;
    fs::create_dir_all(into).map_err(io_err("couldn't create", into))?;
    let unpacked = archive.decompressed_size().and_then(|n| u64::try_from(n).ok()).unwrap_or(0);
    check_space(unpacked, free_space(into))?;
    let mut files = 0;
    for i in 0..archive.len() {
        if cancelled() {
            return Err(InstallError::Cancelled);
        }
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

/// Renames, trying again for two seconds: a virus scanner can hold files that
/// were only just unzipped.
fn rename_patiently(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..10 {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            done => return done,
        }
    }
    fs::rename(from, to)
}

/// Puts the new program files `new_root` in place at the emulator's folder.
/// An existing folder goes to `backup` (the previous backup of it is dropped),
/// and the `kept` entries in it (the data folder, files that are RetroBat's)
/// move into the new one, so saves, settings and keys stay. Nothing is lost
/// if a step fails: the old folder is put back.
pub fn swap_in(new_root: &Path, target: &Path, kept: &[String], backup: &Path) -> Result<(), InstallError> {
    let mut moved: Vec<&String> = Vec::new();
    let put_back = |moved: &[&String]| {
        for k in moved {
            let _ = rename_patiently(&new_root.join(k), &backup.join(k));
        }
        let _ = rename_patiently(backup, target);
    };
    if target.exists() {
        if backup.exists() {
            fs::remove_dir_all(backup).map_err(io_err("couldn't clear the old backup", backup))?;
        }
        if let Some(parent) = backup.parent() {
            fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
        }
        // Fails here, with nothing changed, if the emulator is running
        fs::rename(target, backup).map_err(io_err("couldn't move aside (is the emulator open?)", target))?;
        for k in kept {
            let old = backup.join(k);
            if !old.exists() {
                continue;
            }
            let new = new_root.join(k);
            let result = (|| {
                if new.is_dir() {
                    fs::remove_dir_all(&new)?;
                } else if new.exists() {
                    fs::remove_file(&new)?;
                }
                rename_patiently(&old, &new)
            })();
            if let Err(e) = result {
                put_back(&moved);
                return Err(io_err("couldn't keep", &old)(e));
            }
            moved.push(k);
        }
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
    }
    if let Err(e) = rename_patiently(new_root, target) {
        if backup.exists() && !target.exists() {
            put_back(&moved);
        }
        return Err(io_err("couldn't put in place", target)(e));
    }
    Ok(())
}

/// The player's own in an emulator's folder: its data folder or files.
fn data_entries(emu: &EmulatorSpec) -> Vec<String> {
    emu.data_dir.iter().map(|d| d.split('/').next().unwrap_or(d).to_string()).chain(emu.data_files.iter().cloned()).collect()
}

/// What stays in an emulator's folder through updates: the player's data and
/// the manifest's `keep` entries.
fn kept_entries(emu: &EmulatorSpec) -> Vec<String> {
    data_entries(emu).into_iter().chain(emu.keep.iter().cloned()).collect()
}

fn backup_dir(paths: &RetroBatPaths, manifest: &AddonManifest, emu: &EmulatorSpec) -> PathBuf {
    paths.user_rua_dir().join("backups").join(&manifest.id).join(&emu.id)
}

/// The folders an emulator was unzipped to (`<emulator>-<unix time>`), the
/// newest first.
fn staging_dirs(paths: &RetroBatPaths, emu: &EmulatorSpec) -> Vec<PathBuf> {
    let prefix = format!("{}-", emu.id);
    let mut found: Vec<(u64, PathBuf)> = fs::read_dir(paths.user_rua_dir().join("tmp"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.strip_prefix(&prefix)?.parse().ok()?, e.path())))
        .collect();
    found.sort();
    found.into_iter().rev().map(|(_, p)| p).collect()
}

/// Whether [`swap_in`] was cut off (RUA was ended, the power went) with the
/// old folder still set aside.
fn swap_cut_off(paths: &RetroBatPaths, manifest: &AddonManifest, emu: &EmulatorSpec) -> bool {
    !paths.emulator_dir(emu).exists() && backup_dir(paths, manifest, emu).exists()
}

/// Puts back what a cut off [`swap_in`] had set aside, with the player's data,
/// which can be in the backup or already in the new copy.
fn recover(paths: &RetroBatPaths, manifest: &AddonManifest) -> Result<(), InstallError> {
    for emu in &manifest.retrobat.emulators {
        if !swap_cut_off(paths, manifest, emu) {
            continue;
        }
        let (target, backup) = (paths.emulator_dir(emu), backup_dir(paths, manifest, emu));
        for staging in staging_dirs(paths, emu) {
            let Some(root) = program_root(&staging, &emu.executable) else { continue };
            for k in kept_entries(emu) {
                let (at, home) = (root.join(&k), backup.join(&k));
                if at.exists() && !home.exists() {
                    rename_patiently(&at, &home).map_err(io_err("couldn't put back", &at))?;
                }
            }
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
        }
        rename_patiently(&backup, &target).map_err(io_err("couldn't put back", &target))?;
    }
    Ok(())
}

/// Removes this add-on's unzipped files, but never while they may hold the
/// player's data.
fn clean_staging(paths: &RetroBatPaths, manifest: &AddonManifest) {
    for emu in &manifest.retrobat.emulators {
        if !swap_cut_off(paths, manifest, emu) {
            for dir in staging_dirs(paths, emu) {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
    // Only goes when it's empty
    let _ = fs::remove_dir(paths.user_rua_dir().join("tmp"));
}

// ---- installed state and system files ----

pub fn installed_state_path(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("installed.json")
}

/// The copy of the record written after each change.
fn installed_copy_path(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("installed.json.bak")
}

/// What's installed, to look at. To change it, use [`load_installed`].
pub fn read_installed(paths: &RetroBatPaths) -> InstalledState {
    load_installed(paths).unwrap_or_default()
}

/// What's installed: nothing without a record, its copy when the record is
/// damaged, and an error when both are. Taking a damaged record for an empty
/// one would remove every other add-on's systems at the next change.
pub fn load_installed(paths: &RetroBatPaths) -> Result<InstalledState, InstallError> {
    let path = installed_state_path(paths);
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(InstalledState::default()),
        Err(e) => return Err(io_err("couldn't read", &path)(e)),
    };
    serde_json::from_slice(&raw).or_else(|e| {
        fs::read(installed_copy_path(paths))
            .ok()
            .and_then(|copy| serde_json::from_slice(&copy).ok())
            .ok_or_else(|| InstallError::Record { path: path.display().to_string(), reason: e.to_string() })
    })
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), InstallError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_err("couldn't create", parent))?;
    }
    let tmp = path.with_extension("rua-tmp");
    fs::write(&tmp, contents).map_err(io_err("couldn't write", &tmp))?;
    fs::rename(&tmp, path).map_err(io_err("couldn't write", path))
}

/// Writes an EmulationStation file of RUA's, never over one it didn't write.
fn write_es_file(path: &Path, contents: &str) -> Result<(), InstallError> {
    if path.exists() && !crate::retrobat::is_rua_file(path) {
        return Err(InstallError::Invalid(format!(
            "{} is already there and isn't RUA's: RUA won't replace it",
            path.display()
        )));
    }
    write_atomic(path, contents)
}

/// The file that puts `m`'s emulators, and those of the other add-ons for the
/// same system, in the choices of one of RetroBat's systems. None if this
/// RetroBat has no list of emulators for it.
fn extended_xml(paths: &RetroBatPaths, state: &InstalledState, m: &AddonManifest) -> Option<String> {
    let system = &m.retrobat.system_id;
    let theirs = paths.builtin_emulators(system)?;
    let mates: Vec<&AddonManifest> = state
        .addons
        .iter()
        .map(|a| &a.manifest)
        .filter(|o| o.retrobat.extends_system && o.retrobat.system_id.eq_ignore_ascii_case(system))
        .collect();
    let extensions = paths.builtin_extensions(system);
    Some(crate::generator::extended_system_cfg(system, &extensions, &theirs, &mates))
}

/// Puts back what a RetroBat update takes away or leaves behind: the Media
/// logos in its theme, and the copy of its emulator list for the systems an
/// add-on extends. RUA does this whenever it starts; it isn't worth an error.
pub fn restore_after_retrobat_update(paths: &RetroBatPaths) {
    crate::apps::restore_theme_logos(paths);
    let Ok(state) = load_installed(paths) else { return };
    for a in state.addons.iter().filter(|a| a.manifest.retrobat.extends_system) {
        let cfg = paths.system_cfg(&a.manifest.retrobat.system_id);
        if let Some(xml) = extended_xml(paths, &state, &a.manifest) {
            if !fs::read_to_string(&cfg).is_ok_and(|have| have == xml) {
                let _ = write_es_file(&cfg, &xml);
            }
        }
    }
}

/// Writes RUA's record and, from it, every installed add-on's launch table,
/// `es_systems_<system>.cfg` and `es_features_<system>.cfg`. RUA's files for
/// systems no longer installed are removed.
pub fn write_system_files(paths: &RetroBatPaths, state: &InstalledState) -> Result<(), InstallError> {
    let mut keep: Vec<PathBuf> = Vec::new();
    for a in &state.addons {
        let m = &crate::generator::with_shared_apps(&a.manifest, state.addons.iter().map(|a| &a.manifest));
        let systems = paths.addon_systems(m);
        for system in &systems {
            let xml = if m.retrobat.extends_system {
                // Without RetroBat's list there's nothing to add to; that
                // mustn't stop the other add-ons
                let xml = extended_xml(paths, state, m);
                if xml.is_none() {
                    keep.push(paths.system_cfg(&system.system_id));
                }
                xml
            } else {
                generate_system_cfg(m, system)?
            };
            let Some(system_xml) = xml else {
                continue;
            };
            write_atomic(&paths.launch_table(&system.system_id), &generate_launch_table(m, system)?)?;
            let cfg = paths.system_cfg(&system.system_id);
            write_es_file(&cfg, &system_xml)?;
            keep.push(cfg);
        }
        // Options go by emulator, so one file does for all its systems
        if let (Some(xml), Some(first)) = (crate::settings::features_cfg(m), systems.first()) {
            let features = paths.features_cfg(&first.system_id);
            write_es_file(&features, &xml)?;
            keep.push(features);
        }
    }
    // What's left of uninstalled systems: ES goes back to RetroBat's own
    if let Ok(dir) = fs::read_dir(paths.es_dir()) {
        for f in dir.flatten().map(|e| e.path()) {
            let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            let ours = (name.starts_with("es_systems_") || name.starts_with("es_features_")) && name.ends_with(".cfg");
            if ours && !keep.contains(&f) && crate::retrobat::is_rua_file(&f) {
                fs::remove_file(&f).map_err(io_err("couldn't remove", &f))?;
            }
        }
    }
    let record = serde_json::to_string_pretty(state).expect("plain data serializes") + "\n";
    write_atomic(&installed_state_path(paths), &record)?;
    let _ = write_atomic(&installed_copy_path(paths), &record);
    // A theme's logo isn't worth failing an install for
    let _ = crate::apps::keep_theme_logos(paths, state);
    Ok(())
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
    install_addon_until(paths, manifest, progress, &|| false)
}

/// [`install_addon`], which `cancelled` can stop until the first emulator is
/// put in place. Nothing has been changed then.
pub fn install_addon_until(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    progress: &dyn Fn(Progress),
    cancelled: &dyn Fn() -> bool,
) -> Result<InstalledAddon, InstallError> {
    let result = install_addon_inner(paths, manifest, progress, cancelled);
    if result.is_err() {
        let _ = recover(paths, manifest);
    }
    clean_staging(paths, manifest);
    result
}

fn install_addon_inner(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    progress: &dyn Fn(Progress),
    cancelled: &dyn Fn() -> bool,
) -> Result<InstalledAddon, InstallError> {
    manifest.validate().map_err(|e| InstallError::Invalid(e.to_string()))?;
    if !RetroBatPaths::is_valid_install(&paths.root) {
        return Err(InstallError::Invalid(format!("no RetroBat in {}", paths.root.display())));
    }
    let system = &manifest.retrobat.system_id;
    let retrobat_has_it = paths.builtin_system_names().iter().any(|n| n.eq_ignore_ascii_case(system));
    let extends = manifest.retrobat.extends_system;
    if (manifest.retrobat.builtin_system || extends) && !retrobat_has_it {
        return Err(InstallError::NoSuchSystem(system.clone()));
    }
    let systems = paths.addon_systems(manifest);
    if extends && paths.builtin_emulators(system).is_none() {
        return Err(GeneratorError::NoEmulatorList { id: manifest.id.clone(), system: system.clone() }.into());
    }
    if !manifest.retrobat.builtin_system && !extends && (systems.is_empty() || (manifest.retrobat.more_systems.is_empty() && retrobat_has_it)) {
        return Err(InstallError::SystemExists(system.clone()));
    }
    let open = crate::running::status(paths, Some(manifest)).emulators;
    if !open.is_empty() {
        return Err(InstallError::Running(open.join(", ")));
    }
    // Fails now, before any download, if it's damaged
    let before = load_installed(paths)?;
    recover(paths, manifest)?;
    clean_staging(paths, manifest);
    let step = |emulator: &str, step: &str, detail: String| {
        progress(Progress::Step { emulator: emulator.to_string(), step: step.to_string(), detail })
    };

    let downloads_dir = paths.user_rua_dir().join("downloads");
    let tmp_dir = paths.user_rua_dir().join("tmp");
    let stamp = now();
    let mut downloaded = Vec::new();
    let mut ready = Vec::new();

    // Get everything first: one site being down then changes nothing
    for emu in &manifest.retrobat.emulators {
        step(&emu.id, "finding", format!("Finding the newest {}", emu.name));
        let dl = resolve(emu)?;

        step(&emu.id, "downloading", format!("{} {} ({})", emu.name, dl.version, dl.file_name));
        let (file, sha256) = download_until(&dl, &downloads_dir, progress, cancelled)?;
        downloaded.push(file.clone());

        step(&emu.id, "unzipping", format!("Unpacking {}", dl.file_name));
        let staging = tmp_dir.join(format!("{}-{stamp}", emu.id));
        let _ = fs::remove_dir_all(&staging);
        crate::unpack::unpack(&file, &staging, cancelled)?;
        let Some(root) = program_root(&staging, &emu.executable) else {
            let _ = fs::remove_dir_all(&staging);
            return Err(InstallError::NoProgram { emulator: emu.name.clone(), exe: emu.executable.clone() });
        };
        let version = InstalledEmulator { id: emu.id.clone(), version: dl.version, file_name: dl.file_name, sha256 };
        ready.push((emu, root, version));
    }

    // The downloads can take long enough to start a game
    let open = crate::running::status(paths, Some(manifest)).emulators;
    if !open.is_empty() {
        return Err(InstallError::Running(open.join(", ")));
    }
    if cancelled() {
        return Err(InstallError::Cancelled);
    }

    let mut installed: Vec<InstalledEmulator> = Vec::new();
    let mut failed = None;
    for (emu, root, version) in ready {
        step(&emu.id, "installing", format!("Putting {} in {}", emu.name, emu.emulator_dir));
        match put_in_place(paths, manifest, emu, &root) {
            Ok(()) => installed.push(version),
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
    }
    if let Some(e) = failed {
        if !installed.is_empty() {
            // Some are in: record them, so they can be updated and uninstalled
            let old = before.addons.iter().find(|a| a.manifest.id == manifest.id);
            for emu in old.into_iter().flat_map(|a| &a.emulators) {
                if !installed.iter().any(|i| i.id == emu.id) {
                    installed.push(emu.clone());
                }
            }
            let _ = finish(paths, manifest, installed, stamp);
        }
        return Err(e);
    }

    if manifest.retrobat.builtin_system {
        step("", "system", "Giving the emulators your keys and firmware".to_string());
    } else if extends {
        step("", "system", format!("Adding it to the emulators of RetroBat's {system} system"));
    } else {
        let what = if systems.len() == 1 { format!("the {} system", systems[0].system_id) } else { format!("{} systems", systems.len()) };
        step("", "system", format!("Adding {what} to EmulationStation"));
    }
    let record = finish(paths, manifest, installed, stamp)?;
    for f in downloaded {
        let _ = fs::remove_file(f);
    }
    Ok(record)
}

/// Swaps one unzipped emulator in, with its data folder and RUA's files.
fn put_in_place(paths: &RetroBatPaths, manifest: &AddonManifest, emu: &EmulatorSpec, root: &Path) -> Result<(), InstallError> {
    let target = paths.emulator_dir(emu);
    swap_in(root, &target, &kept_entries(emu), &backup_dir(paths, manifest, emu))?;
    if let Some(data) = &emu.data_dir {
        // The emulator only runs portable while its data folder exists
        let d = target.join(data);
        fs::create_dir_all(&d).map_err(io_err("couldn't create", &d))?;
        for sub in &emu.data_subdirs {
            let d = target.join(data).join(sub);
            fs::create_dir_all(&d).map_err(io_err("couldn't create", &d))?;
        }
    }
    write_emulator_files(paths, emu)
}

/// The add-on's own small files that aren't there yet.
fn write_emulator_files(paths: &RetroBatPaths, emu: &EmulatorSpec) -> Result<(), InstallError> {
    for f in &emu.files {
        let path = paths.rel(&format!("{}/{}", emu.emulator_dir, f.path));
        if !path.exists() {
            write_atomic(&path, &f.text)?;
        }
    }
    Ok(())
}

/// What comes after the emulators: the ROM and bios folders, keys and
/// firmware, RUA's record and the system files.
fn finish(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
    installed: Vec<InstalledEmulator>,
    stamp: u64,
) -> Result<InstalledAddon, InstallError> {
    let systems = paths.addon_systems(manifest);
    for dir in systems.iter().map(|s| paths.roms_dir(&s.system_id)).chain(
        manifest.retrobat.emulators.iter().flat_map(|e| &e.bios_files).map(|b| paths.rel(&b.from)),
    ) {
        fs::create_dir_all(&dir).map_err(io_err("couldn't create", &dir))?;
    }
    let roms = paths.roms_dir(&manifest.retrobat.system_id);
    crate::apps::add_entries(paths, manifest).map_err(io_err("couldn't write in", &roms))?;
    // RetroBat starts these emulators, not RUA: they get the keys and
    // firmware now (and again with sync_bios_files)
    sync_addon_bios(paths, manifest)?;
    let record = InstalledAddon { manifest: manifest.clone(), installed_at: stamp, emulators: installed };
    let mut state = load_installed(paths)?;
    state.addons.retain(|a| a.manifest.id != manifest.id);
    state.addons.push(record.clone());
    write_system_files(paths, &state)?;
    Ok(record)
}

/// An add-on's RetroBat side without what only names a version or where to
/// download it: when this differs, the installed copy has older settings.
fn setup_of(manifest: &AddonManifest) -> serde_json::Value {
    let mut rb = manifest.retrobat.clone();
    for e in &mut rb.emulators {
        e.version = String::new();
        e.source.url = None;
        e.source.sha256 = None;
    }
    serde_json::to_value(rb).unwrap_or_default()
}

/// Whether the catalog's `manifest` can be applied to the emulators that are
/// there: the same ones, in the same folders.
fn same_programs(record: &InstalledAddon, manifest: &AddonManifest) -> bool {
    let old = &record.manifest.retrobat.emulators;
    old.len() == manifest.retrobat.emulators.len()
        && manifest.retrobat.emulators.iter().all(|e| {
            record.emulators.iter().any(|i| i.id == e.id)
                && old.iter().any(|o| {
                    (&o.id, &o.emulator_dir, &o.executable, &o.data_dir) == (&e.id, &e.emulator_dir, &e.executable, &e.data_dir)
                        && (&o.source.repo, &o.source.host, &o.source.asset) == (&e.source.repo, &e.source.host, &e.source.asset)
                })
        })
}

/// Applies the catalog's newer settings to an installed add-on, without
/// downloading its emulators again.
pub fn refresh_addon(paths: &RetroBatPaths, manifest: &AddonManifest) -> Result<InstalledAddon, InstallError> {
    manifest.validate().map_err(|e| InstallError::Invalid(e.to_string()))?;
    let state = load_installed(paths)?;
    let record = state
        .addons
        .iter()
        .find(|a| a.manifest.id == manifest.id)
        .ok_or_else(|| InstallError::NotInstalled(manifest.id.clone()))?;
    if !same_programs(record, manifest) {
        return Err(InstallError::Invalid(format!("{} has to be installed again for this update", manifest.name)));
    }
    let open = crate::running::status(paths, Some(manifest)).emulators;
    if !open.is_empty() {
        return Err(InstallError::Running(open.join(", ")));
    }
    recover(paths, manifest)?;
    for emu in &manifest.retrobat.emulators {
        if !paths.emulator_dir(emu).is_dir() {
            return Err(InstallError::Invalid(format!("{} is missing: use Reinstall", emu.emulator_dir)));
        }
        write_emulator_files(paths, emu)?;
    }
    finish(paths, manifest, record.emulators.clone(), record.installed_at)
}

// ---- keys and firmware ----

/// Copies every emulator's keys and firmware from RetroBat's bios folder, as
/// `RUA.exe --launch` does before each game. Returns how many files changed.
pub fn sync_addon_bios(paths: &RetroBatPaths, manifest: &AddonManifest) -> Result<usize, InstallError> {
    let mut changed = 0;
    for emu in &manifest.retrobat.emulators {
        if !paths.emulator_dir(emu).is_dir() {
            continue;
        }
        for copy in crate::launch::bios_copies(paths, &emu.emulator_dir, &emu.bios_files) {
            changed += crate::launch::sync_bios(&copy).map_err(io_err("couldn't copy into", &copy.to))?;
        }
    }
    Ok(changed)
}

// ---- updates ----

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorUpdate {
    pub id: String,
    pub installed: Option<String>,
    pub latest: Option<String>,
    /// Why the newest version couldn't be found.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub addon_id: String,
    pub installed: bool,
    /// An emulator has a newer release than the installed one, or an
    /// emulator the add-on now brings isn't installed.
    pub update_available: bool,
    /// The catalog has newer settings for it and no emulator has a newer
    /// release: [`refresh_addon`] does it, without a download.
    pub settings_only: bool,
    pub emulators: Vec<EmulatorUpdate>,
}

/// Asks each emulator's source for its newest release and compares it with
/// what's installed.
pub fn check_updates(paths: &RetroBatPaths, manifest: &AddonManifest) -> UpdateCheck {
    let state = read_installed(paths);
    let record = state.addons.iter().find(|a| a.manifest.id == manifest.id);
    let emulators: Vec<EmulatorUpdate> = manifest
        .retrobat
        .emulators
        .iter()
        .map(|emu| {
            let installed = record
                .and_then(|r| r.emulators.iter().find(|e| e.id == emu.id))
                .map(|e| e.version.clone());
            let (latest, error) = match resolve(emu) {
                Ok(dl) => (Some(dl.version), None),
                Err(e) => (None, Some(e.to_string())),
            };
            EmulatorUpdate { id: emu.id.clone(), installed, latest, error }
        })
        .collect();
    let newer = record.is_some()
        && emulators.iter().any(|e| match (&e.installed, &e.latest) {
            (Some(have), Some(new)) => have != new,
            (None, _) => true,
            _ => false,
        });
    let changed = record.is_some_and(|r| setup_of(&r.manifest) != setup_of(manifest));
    UpdateCheck {
        addon_id: manifest.id.clone(),
        installed: record.is_some(),
        update_available: newer || changed,
        settings_only: changed && !newer && record.is_some_and(|r| same_programs(r, manifest)),
        emulators,
    }
}

// ---- uninstall ----

/// Removes an add-on RUA installed: each emulator's program files (its data
/// folder too with `delete_data`; never the `keep` entries, which are
/// RetroBat's), RUA's backups of it, and its system files. ROMs and the bios
/// folder are the player's and stay. Checks first that no emulator is
/// running, so it doesn't stop halfway.
pub fn uninstall_addon(paths: &RetroBatPaths, addon_id: &str, delete_data: bool) -> Result<(), InstallError> {
    let mut state = load_installed(paths)?;
    let Some(record) = state.addons.iter().find(|a| a.manifest.id == addon_id).cloned() else {
        return Err(InstallError::NotInstalled(addon_id.to_string()));
    };
    let manifest = &record.manifest;
    manifest.validate().map_err(|e| InstallError::Invalid(e.to_string()))?;

    let open = crate::running::status(paths, Some(manifest)).emulators;
    if !open.is_empty() {
        return Err(InstallError::Running(open.join(", ")));
    }
    // The backups go below: not while one holds the player's data
    recover(paths, manifest)?;
    // A folder whose files are open can't be renamed on Windows
    for emu in &manifest.retrobat.emulators {
        let target = paths.emulator_dir(emu);
        if target.exists() {
            let probe = target.with_file_name(format!("{}.rua-check", emu.id));
            fs::rename(&target, &probe).map_err(io_err("couldn't remove (is the emulator open?)", &target))?;
            fs::rename(&probe, &target).map_err(io_err("couldn't put back", &target))?;
        }
    }

    for emu in &manifest.retrobat.emulators {
        let target = paths.emulator_dir(emu);
        let Ok(entries) = fs::read_dir(&target) else { continue };
        let mut stays: Vec<String> = emu.keep.clone();
        if !delete_data {
            stays.extend(data_entries(emu));
        }
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if stays.iter().any(|k| k.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let path = entry.path();
            let removed = if entry.file_type().is_ok_and(|t| t.is_dir()) {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            removed.map_err(io_err("couldn't remove", &path))?;
        }
        // An add-on's own emulator folder goes when nothing is left in it;
        // RetroBat's own folders stay
        if !manifest.retrobat.builtin_system {
            let _ = fs::remove_dir(&target);
        }
    }

    crate::apps::remove_entries(paths, manifest);
    let backups = paths.user_rua_dir().join("backups").join(&manifest.id);
    if backups.exists() {
        fs::remove_dir_all(&backups).map_err(io_err("couldn't remove", &backups))?;
    }
    if !manifest.retrobat.builtin_system {
        for system in manifest.systems() {
            let table = paths.launch_table(&system.system_id);
            if table.exists() {
                fs::remove_file(&table).map_err(io_err("couldn't remove", &table))?;
            }
        }
    }
    state.addons.retain(|a| a.manifest.id != addon_id);
    write_system_files(paths, &state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_file_must_be_the_projects_own_and_have_a_checksum() {
        let stremio: AddonManifest =
            serde_json::from_str(include_str!("../../manifests/stremio.manifest.json")).unwrap();
        stremio.validate().unwrap();
        let source = &stremio.default_emulator().source;
        let list = |url: &str, sum: &str| FileList { files: vec![ListedFile { url: url.into(), checksum: sum.into() }] };
        let url = "https://dl.strem.io/stremio-shell-ng/v5.0.31/StremioSetup-v5.0.31_x64.exe";
        let ok = pick_listed_file("stremio", source, "v5.0.31", &list(url, &"AB".repeat(32))).unwrap();
        assert_eq!((ok.version.as_str(), ok.file_name.as_str()), ("v5.0.31", "StremioSetup-v5.0.31_x64.exe"));
        assert_eq!(ok.sha256, Some("ab".repeat(32)));
        assert!(pick_listed_file("stremio", source, "v5.0.31", &list(url, "")).is_err());
        for bad in ["https://example.com/StremioSetup-v5.0.31_x64.exe", "http://dl.strem.io/StremioSetup-v5.0.31_x64.exe", "https://dl.strem.io/other.exe"] {
            assert!(pick_listed_file("stremio", source, "v5.0.31", &list(bad, &"ab".repeat(32))).is_err(), "{bad}");
        }
    }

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
            host: None,
            download_hosts: Vec::new(),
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
        assert_eq!(stable.sha256, Some("b".repeat(64)), "lowercased");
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
            sha256: Some(sha.clone()),
            size: None,
        };
        fs::write(d.join("emu-emu.zip"), body).unwrap();
        assert_eq!(download(&dl, &d, &|_| {}).unwrap(), (d.join("emu-emu.zip"), sha.clone()));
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

        fs::write(target.join("Configure.bat"), "retrobat's").unwrap();
        swap_in(&new, &target, &["user".into(), "Configure.bat".into(), "portable".into()], &backup).unwrap();
        assert_eq!(fs::read_to_string(target.join("Configure.bat")).unwrap(), "retrobat's");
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
        swap_in(&fresh, &t2, &["user".into()], &d.join("backups").join("other")).unwrap();
        assert!(t2.join("o.exe").is_file());
        fs::remove_dir_all(&d).ok();
    }

    fn forge(tag: &str, url: &str) -> ForgeRelease {
        ForgeRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![ForgeAsset { name: "Eden-Windows-v1-amd64-clang-pgo.zip".into(), size: 0, browser_download_url: url.into() }],
        }
    }

    fn forge_source() -> SourceSpec {
        SourceSpec {
            source_type: "forgejo-release".into(),
            url: None,
            sha256: None,
            repo: Some("eden-emu/eden".into()),
            asset: Some("Eden-Windows-v*-amd64-clang-pgo.zip".into()),
            prerelease: false,
            host: Some("git.eden-emu.dev".into()),
            download_hosts: vec!["stable.eden-emu.dev".into()],
        }
    }

    #[test]
    fn forge_files_only_from_the_projects_own_sites() {
        let ok = pick_forge_release("eden", &forge_source(), &[forge("v1", "https://stable.eden-emu.dev/v1/Eden-Windows-v1-amd64-clang-pgo.zip")]).unwrap();
        assert_eq!((ok.version.as_str(), ok.sha256.clone(), ok.size), ("v1", None, None));
        assert!(pick_forge_release("eden", &forge_source(), &[forge("v1", "https://git.eden-emu.dev/x.zip")]).is_ok());
        for bad in [
            "http://stable.eden-emu.dev/v1/x.zip",
            "https://stable.eden-emu.dev.evil.example/x.zip",
            "https://evil.example/x.zip",
            "https://user@stable.eden-emu.dev/x.zip",
            "https://stable.eden-emu.dev:444/x.zip",
        ] {
            assert!(matches!(pick_forge_release("eden", &forge_source(), &[forge("v1", bad)]), Err(InstallError::Unverifiable(_))), "{bad}");
        }
    }

    fn fake_root(tag: &str) -> RetroBatPaths {
        let d = temp(tag);
        fs::write(d.join("retrobat.exe"), "").unwrap();
        fs::create_dir_all(d.join("emulationstation").join(".emulationstation")).unwrap();
        fs::write(
            d.join("emulationstation").join(".emulationstation").join("es_systems.cfg"),
            "<systemList><system><name>switch</name></system></systemList>",
        )
        .unwrap();
        RetroBatPaths::new(d)
    }

    fn record(paths: &RetroBatPaths, json: &str) -> AddonManifest {
        let m: AddonManifest = serde_json::from_str(json).unwrap();
        let mut state = read_installed(paths);
        state.addons.push(InstalledAddon {
            manifest: m.clone(),
            installed_at: 1,
            emulators: m.retrobat.emulators.iter().map(|e| InstalledEmulator {
                id: e.id.clone(), version: "v1".into(), file_name: "x.zip".into(), sha256: "0".repeat(64),
            }).collect(),
        });
        write_system_files(paths, &state).unwrap();
        m
    }

    #[test]
    fn uninstalling_retrobats_switch_leaves_retrobats_files() {
        let paths = fake_root("uninstall-switch");
        let m = record(&paths, include_str!("../../manifests/switch.manifest.json"));
        assert!(!paths.system_cfg("switch").exists(), "no system of RUA's own");
        let eden = paths.rel("emulators/eden");
        let ryu = paths.rel("emulators/ryujinx");
        fs::create_dir_all(eden.join("user").join("nand")).unwrap();
        fs::write(eden.join("eden.exe"), "").unwrap();
        fs::write(eden.join("user").join("nand").join("save"), "s").unwrap();
        fs::create_dir_all(ryu.join("publish")).unwrap();
        fs::write(ryu.join("Ryujinx.exe"), "").unwrap();
        fs::write(ryu.join("Configure Ryujinx.bat"), "rb").unwrap();
        fs::create_dir_all(paths.user_rua_dir().join("backups").join("switch").join("eden")).unwrap();

        uninstall_addon(&paths, &m.id, false).unwrap();
        assert!(!eden.join("eden.exe").exists() && eden.join("user").join("nand").join("save").exists());
        assert!(!ryu.join("Ryujinx.exe").exists() && !ryu.join("publish").exists());
        assert!(ryu.join("Configure Ryujinx.bat").exists(), "RetroBat's file stays");
        assert!(!paths.user_rua_dir().join("backups").join("switch").exists());
        assert!(read_installed(&paths).addons.is_empty());
        assert!(matches!(uninstall_addon(&paths, &m.id, false), Err(InstallError::NotInstalled(_))));
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn uninstalling_switch2_removes_its_system() {
        let paths = fake_root("uninstall-switch2");
        let m = record(&paths, include_str!("../../manifests/switch2.manifest.json"));
        assert!(paths.system_cfg("switch2").exists() && paths.features_cfg("switch2").exists() && paths.launch_table("switch2").exists());
        // Another build's file of the same kind is left alone
        fs::write(paths.system_cfg("ps5"), "<systemList><system><name>ps5</name></system></systemList>").unwrap();
        // RUA 0.1.3's shared file goes, and isn't read as RetroBat's systems
        fs::write(
            paths.system_cfg("rua"),
            "<?xml version=\"1.0\"?>\n<!-- Generated by RetroBat Unofficial Add-ons (RUA). Do not edit manually. -->\n<systemList><system><name>switch2</name></system></systemList>",
        )
        .unwrap();
        assert!(!paths.builtin_system_names().contains(&"switch2".to_string()));
        let egl = paths.rel("emulators/eglantine");
        fs::create_dir_all(egl.join("user").join("keys")).unwrap();
        fs::write(egl.join("eglantine.exe"), "").unwrap();
        fs::create_dir_all(paths.rel("roms/switch2")).unwrap();
        fs::write(paths.rel("roms/switch2").join("game.xci"), "g").unwrap();

        uninstall_addon(&paths, &m.id, true).unwrap();
        assert!(!egl.exists(), "program and data gone");
        assert!(!paths.system_cfg("switch2").exists() && !paths.features_cfg("switch2").exists() && !paths.launch_table("switch2").exists());
        assert!(paths.system_cfg("ps5").exists(), "not RUA's");
        assert!(!paths.system_cfg("rua").exists(), "0.1.3's es_systems_rua.cfg");
        assert!(paths.builtin_system_names().contains(&"ps5".to_string()));
        assert!(paths.rel("roms/switch2").join("game.xci").exists(), "games stay");
        fs::remove_dir_all(&paths.root).ok();
    }

    fn add_on(json: &str) -> AddonManifest {
        serde_json::from_str(json).unwrap()
    }

    fn ps5() -> AddonManifest {
        add_on(include_str!("../../manifests/ps5.manifest.json"))
    }

    const PSX: &str = "<systemList><system><name>snes</name><emulators><emulator name=\"other\"/></emulators></system>\n<system>\n<name>psx</name><extension>.cue .chd .ZIP</extension><emulators>\n<emulator name=\"libretro\"><cores><core>swanstation</core><!--<core>old</core>--></cores></emulator>\n<emulator name=\"duckstation\"/>\n</emulators></system></systemList>";

    #[test]
    fn riverhorse_joins_retrobats_own_playstation_emulators() {
        let paths = fake_root("extend");
        fs::write(paths.builtin_systems_cfg(), PSX).unwrap();
        let m = record(&paths, include_str!("../../manifests/riverhorse.manifest.json"));
        m.validate().unwrap();
        let xml = fs::read_to_string(paths.system_cfg("psx")).unwrap();
        let at = |s: &str| xml.find(s).unwrap_or_else(|| panic!("{s} in {xml}"));
        assert!(at("\"libretro\"") < at("\"duckstation\"") && at("\"duckstation\"") < at("\"riverhorse\""), "RetroBat's default stays first");
        assert!(xml.contains("--launch -system psx -emulator %EMULATOR%") && xml.contains("incompatible_extensions=\".zip\""));
        assert!(!xml.contains("<command>") && !xml.contains("other") && !xml.contains("<path>") && !xml.contains("old"), "only the choices change");
        assert!(paths.features_cfg("psx").exists() && paths.launch_table("psx").exists());
        assert_eq!(fs::read_to_string(paths.builtin_systems_cfg()).unwrap(), PSX);
        assert!(paths.builtin_system_names().iter().any(|n| n == "psx"));

        // A RetroBat update with another emulator
        fs::write(paths.builtin_systems_cfg(), PSX.replace("\"duckstation\"", "\"newone\"")).unwrap();
        restore_after_retrobat_update(&paths);
        let xml = fs::read_to_string(paths.system_cfg("psx")).unwrap();
        assert!(xml.contains("newone") && xml.contains("riverhorse") && !xml.contains("duckstation"));

        // Another add-on for the same system shares its files
        let second = include_str!("../../manifests/riverhorse.manifest.json").replace("riverhorse", "secondhorse");
        record(&paths, &second);
        let xml = fs::read_to_string(paths.system_cfg("psx")).unwrap();
        assert!(xml.contains("\"riverhorse\"") && xml.contains("\"secondhorse\""));
        uninstall_addon(&paths, "secondhorse", true).unwrap();
        let table = fs::read_to_string(paths.launch_table("psx")).unwrap();
        assert!(table.contains("riverhorse") && !table.contains("secondhorse"));

        // Settings stay unless the player asks; RetroBat's list is back after
        let dir = paths.rel("emulators/riverhorse");
        fs::create_dir_all(dir.join("resources")).unwrap();
        fs::write(dir.join("settings.ini"), "[Main]").unwrap();
        uninstall_addon(&paths, "riverhorse", false).unwrap();
        assert!(dir.join("settings.ini").exists() && !dir.join("resources").exists());
        assert!(!paths.system_cfg("psx").exists() && !paths.features_cfg("psx").exists() && !paths.launch_table("psx").exists());
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn a_system_retrobat_lost_doesnt_stop_other_add_ons() {
        let paths = fake_root("extend-lost");
        fs::write(paths.builtin_systems_cfg(), PSX).unwrap();
        record(&paths, include_str!("../../manifests/riverhorse.manifest.json"));
        fs::write(paths.builtin_systems_cfg(), "<systemList></systemList>").unwrap();
        record(&paths, include_str!("../../manifests/ps5.manifest.json"));
        assert!(paths.system_cfg("ps5").exists());
        fs::remove_dir_all(&paths.root).ok();
    }

    fn installed_as(m: &AddonManifest) -> InstalledAddon {
        let emulators = m.retrobat.emulators.iter().map(|e| InstalledEmulator {
            id: e.id.clone(), version: "v1".into(), file_name: "e.zip".into(), sha256: "a".repeat(64),
        }).collect();
        InstalledAddon { manifest: m.clone(), installed_at: 1, emulators }
    }

    #[test]
    fn an_update_cut_off_anywhere_loses_no_saves() {
        // Cut off with the save still in the backup, then with it moved on
        for moved in [false, true] {
            let paths = RetroBatPaths::new(temp(&format!("cutoff-{moved}")));
            let m = ps5();
            let emu = &m.retrobat.emulators[0];
            let backup = backup_dir(&paths, &m, emu);
            let new = paths.user_rua_dir().join("tmp").join("kytyps5-100");
            fs::create_dir_all(&new).unwrap();
            fs::create_dir_all(&backup).unwrap();
            fs::write(new.join(&emu.executable), "v2").unwrap();
            fs::write(backup.join(&emu.executable), "v1").unwrap();
            let holder = if moved { &new } else { &backup };
            fs::create_dir_all(holder.join("_SaveData")).unwrap();
            fs::write(holder.join("_SaveData").join("s"), "my save").unwrap();

            clean_staging(&paths, &m);
            assert!(new.exists(), "not cleaned while it may hold the save");
            recover(&paths, &m).unwrap();
            clean_staging(&paths, &m);
            let target = paths.emulator_dir(emu);
            assert_eq!(fs::read_to_string(target.join("_SaveData").join("s")).unwrap(), "my save");
            assert_eq!(fs::read_to_string(target.join(&emu.executable)).unwrap(), "v1");
            assert!(!new.exists() && !backup.exists());
            fs::remove_dir_all(&paths.root).ok();
        }
    }

    #[test]
    fn a_damaged_record_is_never_taken_for_an_empty_one() {
        let paths = RetroBatPaths::new(temp("damaged"));
        fs::create_dir_all(paths.es_dir()).unwrap();
        assert!(load_installed(&paths).unwrap().addons.is_empty(), "no record yet");
        write_system_files(&paths, &InstalledState { addons: vec![installed_as(&ps5())] }).unwrap();
        fs::write(installed_state_path(&paths), "{ \"addons\": [").unwrap();
        assert_eq!(load_installed(&paths).unwrap().addons.len(), 1, "from the copy");
        fs::write(installed_copy_path(&paths), "").unwrap();
        assert!(matches!(load_installed(&paths), Err(InstallError::Record { .. })));
        assert!(matches!(uninstall_addon(&paths, "ps5", false), Err(InstallError::Record { .. })));
        assert!(paths.system_cfg("ps5").is_file());
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn newer_settings_are_applied_without_a_download() {
        let paths = RetroBatPaths::new(temp("refresh"));
        fs::create_dir_all(paths.es_dir()).unwrap();
        let old = ps5();
        fs::create_dir_all(paths.emulator_dir(&old.retrobat.emulators[0])).unwrap();
        write_system_files(&paths, &InstalledState { addons: vec![installed_as(&old)] }).unwrap();
        let mut new = old.clone();
        new.retrobat.emulators[0].version = "other".into();
        assert_eq!(setup_of(&old), setup_of(&new), "a version's name isn't a setting");
        new.retrobat.emulators[0].args.push("--new-option".into());
        assert_ne!(setup_of(&old), setup_of(&new));
        let done = refresh_addon(&paths, &new).unwrap();
        assert_eq!(done.emulators[0].version, "v1");
        assert!(fs::read_to_string(paths.launch_table("ps5")).unwrap().contains("--new-option"));
        // Another program in its place needs a real install
        new.retrobat.emulators[0].source.repo = Some("o/other".into());
        assert!(refresh_addon(&paths, &new).is_err());
        fs::remove_dir_all(&paths.root).ok();
    }

    #[test]
    fn stops_when_cancelled_or_out_of_space() {
        let d = temp("stop");
        let zip = d.join("a.zip");
        make_zip(&zip, &[("emu.exe", "x")]);
        assert!(matches!(unzip_until(&zip, &d.join("out"), &|| true), Err(InstallError::Cancelled)));
        assert!(!d.join("out").join("emu.exe").exists());
        assert!(check_space(1 << 30, Some(2 << 30)).is_ok() && check_space(1 << 30, None).is_ok());
        assert!(matches!(check_space(1 << 30, Some(1 << 30)), Err(InstallError::NoSpace { .. })));
        #[cfg(windows)]
        assert!(free_space(&d).is_some_and(|n| n > 0));
        fs::remove_dir_all(&d).ok();
    }
}
