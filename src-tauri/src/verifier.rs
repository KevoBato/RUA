use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::manifest::{AddonManifest, Requirements};
use crate::retrobat::RetroBatPaths;

#[derive(Debug, Error)]
pub enum VerifyError {
    #[error("SHA-256 mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("invalid SHA-256 digest format: {0}")]
    InvalidDigestFormat(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightReport {
    pub meets_ram: bool,
    pub meets_vram: bool,
    pub advisories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosCheckResult {
    pub requires_bios: bool,
    pub checked_paths: Vec<String>,
    pub missing_paths: Vec<String>,
}

/// Validates and compares two 64-character hex SHA-256 digests (case-insensitive).
pub fn verify_sha256_hex(expected: &str, actual: &str) -> Result<(), VerifyError> {
    let is_valid = |s: &str| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit());
    if !is_valid(expected) {
        return Err(VerifyError::InvalidDigestFormat(expected.to_string()));
    }
    if !is_valid(actual) {
        return Err(VerifyError::InvalidDigestFormat(actual.to_string()));
    }
    if !expected.eq_ignore_ascii_case(actual) {
        return Err(VerifyError::ChecksumMismatch {
            expected: expected.to_ascii_lowercase(),
            actual: actual.to_ascii_lowercase(),
        });
    }
    Ok(())
}

/// Evaluates manifest hardware requirements (e.g. Switch 2 baseline: 16 GB RAM / 8 GB VRAM).
pub fn check_requirements(
    req: Option<&Requirements>,
    detected_ram_gb: u32,
    detected_vram_gb: u32,
) -> PreflightReport {
    let mut meets_ram = true;
    let mut meets_vram = true;
    let mut advisories = Vec::new();

    if let Some(r) = req {
        if let Some(min_ram) = r.min_ram_gb {
            if detected_ram_gb < min_ram {
                meets_ram = false;
                advisories.push(format!(
                    "System RAM ({detected_ram_gb} GB) is below recommended minimum ({min_ram} GB)."
                ));
            }
        }
        if let Some(min_vram) = r.min_vram_gb {
            if detected_vram_gb < min_vram {
                meets_vram = false;
                advisories.push(format!(
                    "GPU VRAM ({detected_vram_gb} GB) is below recommended minimum ({min_vram} GB)."
                ));
            }
        }
    }

    PreflightReport {
        meets_ram,
        meets_vram,
        advisories,
    }
}

/// Performs presence-only checks for user-supplied BIOS/firmware hint paths.
pub fn check_bios_hints(paths: &RetroBatPaths, manifest: &AddonManifest) -> BiosCheckResult {
    let mut checked_paths = Vec::new();
    let mut missing_paths = Vec::new();

    for hint in &manifest.retrobat.bios_hints {
        let full = paths.root.join(hint);
        checked_paths.push(hint.clone());
        if !full.exists() {
            missing_paths.push(hint.clone());
        }
    }

    BiosCheckResult {
        requires_bios: manifest.retrobat.requires_bios,
        checked_paths,
        missing_paths,
    }
}
