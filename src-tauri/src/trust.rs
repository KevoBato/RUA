//! The project's signing key. The online catalog and RUA's own updates are
//! signed with its private half, which never leaves the maintainer's PC
//! (`examples/rua-sign.rs`), so a file that doesn't check out against the
//! public half built in here isn't used, wherever it came from.

use ed25519_dalek::{Signature, VerifyingKey};
use thiserror::Error;

/// Ed25519 public key, hex.
pub const PUBLIC_KEY_HEX: &str = include_str!("../rua-public-key.txt");

#[derive(Debug, Error, PartialEq)]
pub enum TrustError {
    #[error("the signature isn't valid hex of the right length")]
    Malformed,
    #[error("the signature doesn't match: this file wasn't signed with RUA's key, or was changed")]
    Mismatch,
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn public_key(hex: &str) -> VerifyingKey {
    let bytes: [u8; 32] = from_hex(hex).and_then(|b| b.try_into().ok()).expect("rua-public-key.txt holds a 32-byte hex key");
    VerifyingKey::from_bytes(&bytes).expect("rua-public-key.txt holds a valid Ed25519 key")
}

/// Checks `data` against a hex signature (the contents of a `.sig` file)
/// with RUA's key.
pub fn verify(data: &[u8], signature_hex: &str) -> Result<(), TrustError> {
    verify_with(PUBLIC_KEY_HEX, data, signature_hex)
}

pub fn verify_with(public_hex: &str, data: &[u8], signature_hex: &str) -> Result<(), TrustError> {
    let sig: [u8; 64] = from_hex(signature_hex).and_then(|b| b.try_into().ok()).ok_or(TrustError::Malformed)?;
    public_key(public_hex)
        .verify_strict(data, &Signature::from_bytes(&sig))
        .map_err(|_| TrustError::Mismatch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_key_is_valid() {
        public_key(PUBLIC_KEY_HEX);
    }

    #[test]
    fn refuses_bad_signatures() {
        assert_eq!(verify(b"x", "zz"), Err(TrustError::Malformed));
        assert_eq!(verify(b"x", &"00".repeat(64)), Err(TrustError::Mismatch));
    }
}
