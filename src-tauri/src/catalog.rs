//! The add-on catalog. RUA ships with one built in, and checks the project's
//! repo for a newer one, so add-ons can be added or fixed without a new RUA.
//! A catalog is used only if its signature checks out against RUA's key
//! (`trust.rs`) and its sequence number isn't lower than one RUA has seen, so
//! an old catalog can't be passed off as new. Each manifest in it is still
//! validated on its own.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::manifest::AddonManifest;
use crate::retrobat::RetroBatPaths;

/// The newest catalog format this RUA reads. 2 added the "emulators"
/// category: RUA 0.1.2 and older only read 1, so they keep the catalog they
/// have instead of dropping add-ons they can't read. 3 added add-ons with
/// several systems: RUA 0.1.6 and older would install only the first one.
pub const SCHEMA: u32 = 3;

pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/KevoBato/RUA/main/catalog/catalog.json";

const BUILT_IN: &str = include_str!("../../catalog/catalog.json");

/// `catalog/catalog.json`. Manifests stay raw JSON here, so one this RUA
/// can't read doesn't spoil the rest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    /// One higher each time the catalog is published.
    pub sequence: u64,
    pub manifests: Vec<serde_json::Value>,
}

/// What the UI gets.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedCatalog {
    pub manifests: Vec<AddonManifest>,
    pub sequence: u64,
    /// `built-in`, `saved` (the last one fetched) or `online`.
    pub source: String,
    /// Why the online catalog wasn't used, if it wasn't.
    pub error: Option<String>,
}

impl Catalog {
    /// Every manifest that parses and validates.
    pub fn valid_manifests(&self) -> Vec<AddonManifest> {
        self.manifests
            .iter()
            .filter_map(|v| serde_json::from_value::<AddonManifest>(v.clone()).ok())
            .filter(|m| m.validate().is_ok())
            .collect()
    }
}

pub fn built_in() -> Catalog {
    serde_json::from_str(BUILT_IN).expect("the built-in catalog parses")
}

/// A catalog from outside: its signature must check out, and it must be
/// one this RUA can read.
pub fn verified(json: &[u8], signature_hex: &str) -> Result<Catalog, String> {
    crate::trust::verify(json, signature_hex).map_err(|e| e.to_string())?;
    let catalog: Catalog = serde_json::from_slice(json).map_err(|e| format!("can't read it: {e}"))?;
    if !(1..=SCHEMA).contains(&catalog.schema) {
        return Err(format!("it's a newer kind of catalog (schema {}): update RUA", catalog.schema));
    }
    Ok(catalog)
}

fn saved_dir(paths: &RetroBatPaths) -> PathBuf {
    paths.user_rua_dir().join("catalog")
}

fn read_saved(paths: &RetroBatPaths) -> Option<Catalog> {
    let dir = saved_dir(paths);
    let json = fs::read(dir.join("catalog.json")).ok()?;
    let sig = fs::read_to_string(dir.join("catalog.json.sig")).ok()?;
    verified(&json, &sig).ok()
}

fn fetch() -> Result<(Vec<u8>, String), String> {
    let agent = ureq::AgentBuilder::new()
        .user_agent(concat!("RUA/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .build();
    let get = |url: &str| -> Result<Vec<u8>, String> {
        let mut body = Vec::new();
        agent
            .get(url)
            .call()
            .map_err(|e| e.to_string())?
            .into_reader()
            .take(4 << 20)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        Ok(body)
    };
    let json = get(CATALOG_URL)?;
    let sig = String::from_utf8(get(&format!("{CATALOG_URL}.sig"))?).map_err(|e| e.to_string())?;
    Ok((json, sig))
}

use std::io::Read;

/// The newest catalog RUA can trust: the built-in one, the one saved last
/// time, or (with `online`) the one in the repo, which is then saved.
pub fn load(paths: Option<&RetroBatPaths>, online: bool) -> LoadedCatalog {
    let mut best = built_in();
    let mut source = "built-in";
    if let Some(saved) = paths.and_then(read_saved) {
        if saved.sequence > best.sequence {
            best = saved;
            source = "saved";
        }
    }
    let mut error = None;
    if online {
        match fetch().and_then(|(json, sig)| verified(&json, &sig).map(|c| (c, json, sig))) {
            Ok((c, json, sig)) if c.sequence >= best.sequence => {
                if let Some(p) = paths {
                    let dir = saved_dir(p);
                    if fs::create_dir_all(&dir).is_ok() {
                        let _ = fs::write(dir.join("catalog.json"), &json);
                        let _ = fs::write(dir.join("catalog.json.sig"), &sig);
                    }
                }
                best = c;
                source = "online";
            }
            Ok((c, ..)) => error = Some(format!("the online catalog ({}) is older than this one ({})", c.sequence, best.sequence)),
            Err(e) => error = Some(e),
        }
    }
    LoadedCatalog { manifests: best.valid_manifests(), sequence: best.sequence, source: source.into(), error }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalog_is_signed_and_matches_the_manifests() {
        let sig = include_str!("../../catalog/catalog.json.sig");
        let c = verified(BUILT_IN.as_bytes(), sig).expect("catalog.json.sig is valid: run rua-sign catalog after changing a manifest");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("manifests");
        let mut files: Vec<_> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(".manifest.json")).collect();
        files.sort();
        assert_eq!(files.len(), c.manifests.len(), "every manifest is in the catalog");
        for (f, in_catalog) in files.iter().zip(&c.manifests) {
            let on_disk: serde_json::Value = serde_json::from_str(&fs::read_to_string(f).unwrap()).unwrap();
            assert_eq!(&on_disk, in_catalog, "{} changed since the catalog was built: run rua-sign catalog", f.display());
        }
        assert_eq!(c.valid_manifests().len(), c.manifests.len());
    }

    #[test]
    fn refuses_unsigned_or_changed_catalogs() {
        let sig = include_str!("../../catalog/catalog.json.sig");
        let changed = BUILT_IN.replace("Switch", "Swatch");
        assert!(verified(changed.as_bytes(), sig).is_err());
        assert!(verified(BUILT_IN.as_bytes(), "").is_err());
    }

    #[test]
    fn a_saved_catalog_only_counts_if_newer_and_signed() {
        let d = std::env::temp_dir().join(format!("rua-catalog-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let paths = RetroBatPaths::new(&d);
        fs::create_dir_all(saved_dir(&paths)).unwrap();
        fs::write(saved_dir(&paths).join("catalog.json"), BUILT_IN.replace("\"sequence\"", "\"sequence\": 999999, \"x\"")).unwrap();
        fs::write(saved_dir(&paths).join("catalog.json.sig"), include_str!("../../catalog/catalog.json.sig")).unwrap();
        let l = load(Some(&paths), false);
        assert_eq!(l.source, "built-in", "a tampered saved catalog is ignored");
        assert!(!l.manifests.is_empty());
        fs::remove_dir_all(&d).ok();
    }
}
