//! Whether a player's keys and firmware are where an add-on needs them, in
//! RetroBat's bios folder, and whether they've been copied into the
//! emulators yet.
//!
//! Required files are the manifest's `biosHints` (`bios/switch/prod.keys`, or
//! `bios/switch/firmware/` for "at least one file"); other files its
//! `biosFiles` rules name (`title.keys`) are optional.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;

use crate::launch::{bios_copies, bios_pending};
use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BiosItem {
    /// As players see it: `bios\switch\prod.keys`, `bios\switch\firmware\*.nca`.
    pub label: String,
    pub required: bool,
    pub found: bool,
    /// How many files a pattern matched.
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosStatus {
    /// Every required file is there.
    pub ready: bool,
    pub items: Vec<BiosItem>,
    /// The bios folders, `/`-separated as in the manifest.
    pub folders: Vec<String>,
    /// Files in the bios folder that differ from the emulators' copies (or
    /// that the emulators have and the folder doesn't, for firmware). Only
    /// counted for emulators that are installed.
    pub pending: usize,
}

fn shown(rel: &str) -> String {
    rel.trim_end_matches('/').replace('/', "\\")
}

/// Files in `dir` (top level) whose names match `pattern` (`*` wildcard).
fn matching(dir: &PathBuf, rule: &crate::manifest::BiosFiles, pattern: &str) -> usize {
    let single = crate::manifest::BiosFiles { files: vec![pattern.to_string()], ..rule.clone() };
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter(|e| single.matches(&e.file_name().to_string_lossy()))
                .count()
        })
        .unwrap_or(0)
}

pub fn status(paths: &RetroBatPaths, manifest: &AddonManifest) -> BiosStatus {
    let hints: Vec<String> = manifest.retrobat.bios_hints.iter().map(|h| h.to_ascii_lowercase()).collect();
    let hinted = |rel: &str| hints.iter().any(|h| h.trim_end_matches('/') == rel.to_ascii_lowercase().trim_end_matches('/'));
    let mut items: Vec<BiosItem> = Vec::new();
    let mut folders: Vec<String> = Vec::new();

    for rule in manifest.retrobat.emulators.iter().flat_map(|e| &e.bios_files) {
        if !folders.contains(&rule.from) {
            folders.push(rule.from.clone());
        }
        for pattern in &rule.files {
            let rel = format!("{}/{pattern}", rule.from);
            let label = shown(&rel);
            if items.iter().any(|i| i.label == label) {
                continue;
            }
            let count = matching(&paths.rel(&rule.from), rule, pattern);
            let required = if pattern.contains('*') { hinted(&rule.from) || hinted(&rel) } else { hinted(&rel) };
            items.push(BiosItem { label, required, found: count > 0, count });
        }
    }
    // Hints no rule covers, such as a single file an emulator reads itself
    for hint in &manifest.retrobat.bios_hints {
        let label = shown(hint);
        let covered = items.iter().any(|i| i.label.eq_ignore_ascii_case(&label))
            || (hint.ends_with('/') && items.iter().any(|i| i.label.to_ascii_lowercase().starts_with(&format!("{}\\", label.to_ascii_lowercase()))));
        if covered {
            continue;
        }
        let path = paths.rel(hint.trim_end_matches('/'));
        let (found, count) = if hint.ends_with('/') {
            let n = fs::read_dir(&path).map(|e| e.flatten().count()).unwrap_or(0);
            (n > 0, n)
        } else {
            (path.is_file(), usize::from(path.is_file()))
        };
        items.push(BiosItem { label, required: true, found, count });
    }
    // Required first
    items.sort_by_key(|i| !i.required);

    let pending = manifest
        .retrobat
        .emulators
        .iter()
        .filter(|e| paths.emulator_dir(e).is_dir())
        .flat_map(|e| bios_copies(paths, &e.emulator_dir, &e.bios_files))
        .map(|c| bios_pending(&c).unwrap_or(0))
        .sum();

    BiosStatus { ready: items.iter().all(|i| !i.required || i.found), items, folders, pending }
}

/// One of the add-on's bios folders, made if it's missing, for opening in
/// Explorer. Refuses any other folder.
pub fn folder_to_open(paths: &RetroBatPaths, manifest: &AddonManifest, folder: &str) -> Result<PathBuf, String> {
    let known = manifest.retrobat.emulators.iter().flat_map(|e| &e.bios_files).any(|b| b.from == folder);
    if !known {
        return Err(format!("{folder} isn't one of {}'s bios folders", manifest.name));
    }
    let dir = paths.rel(folder);
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn switch() -> AddonManifest {
        serde_json::from_str(include_str!("../../manifests/switch.manifest.json")).unwrap()
    }

    #[test]
    fn reports_whats_missing_and_whats_optional() {
        let d = std::env::temp_dir().join(format!("rua-bios-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let paths = RetroBatPaths::new(&d);
        let m = switch();

        let s = status(&paths, &m);
        assert!(!s.ready);
        assert_eq!(s.folders, ["bios/switch", "bios/switch/firmware"]);
        let labels: Vec<_> = s.items.iter().map(|i| (i.label.as_str(), i.required, i.found)).collect();
        assert_eq!(labels, [
            ("bios\\switch\\prod.keys", true, false),
            ("bios\\switch\\firmware\\*.nca", true, false),
            ("bios\\switch\\title.keys", false, false),
        ]);

        fs::create_dir_all(d.join("bios").join("switch").join("firmware")).unwrap();
        fs::write(d.join("bios").join("switch").join("prod.keys"), "k").unwrap();
        for n in ["a.nca", "b.cnmt.nca", "readme.txt"] {
            fs::write(d.join("bios").join("switch").join("firmware").join(n), "f").unwrap();
        }
        let s = status(&paths, &m);
        assert!(s.ready, "title.keys is optional");
        assert_eq!(s.items[1].count, 2);
        assert_eq!(s.pending, 0, "no emulator installed: nothing to copy into");

        // Eden installed: everything still has to be copied in
        fs::create_dir_all(d.join("emulators").join("eden")).unwrap();
        assert_eq!(status(&paths, &m).pending, 3);
        crate::install::sync_addon_bios(&paths, &m).unwrap();
        assert_eq!(status(&paths, &m).pending, 0);

        assert!(folder_to_open(&paths, &m, "bios/switch/firmware").is_ok());
        assert!(folder_to_open(&paths, &m, "bios/../system").is_err());
        fs::remove_dir_all(&d).ok();
    }
}
