//! The maintainer's signing tool. The private key stays on the maintainer's
//! PC, never in the repo.
//!
//!   cargo run --example rua-sign -- keygen <private-key-file>
//!       Makes a key pair: the private key goes to the file (refused if it
//!       exists), the public key to src-tauri/rua-public-key.txt.
//!   cargo run --example rua-sign -- catalog <private-key-file>
//!       Builds catalog/catalog.json from manifests/*.json, one sequence
//!       number higher than before, and signs it (catalog.json.sig).
//!   cargo run --example rua-sign -- sign <private-key-file> <file>...
//!       Writes <file>.sig for each file (the release zip).

use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signer, SigningKey};
use rua_core::catalog::Catalog;
use rua_core::manifest::AddonManifest;
use rua_core::trust::{from_hex, to_hex, verify};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn load_key(path: &str) -> SigningKey {
    let text = fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("can't read the key file: {e}")));
    let bytes: [u8; 32] = from_hex(&text).and_then(|b| b.try_into().ok()).unwrap_or_else(|| fail("the key file isn't a 32-byte hex key"));
    let key = SigningKey::from_bytes(&bytes);
    if to_hex(key.verifying_key().as_bytes()) != rua_core::trust::PUBLIC_KEY_HEX.trim() {
        fail("this key isn't the one rua-public-key.txt belongs to");
    }
    key
}

fn sign_file(key: &SigningKey, path: &Path) {
    let data = fs::read(path).unwrap_or_else(|e| fail(&format!("can't read {}: {e}", path.display())));
    let sig = to_hex(&key.sign(&data).to_bytes());
    verify(&data, &sig).unwrap_or_else(|e| fail(&e.to_string()));
    let out = PathBuf::from(format!("{}.sig", path.display()));
    fs::write(&out, format!("{sig}\n")).unwrap();
    println!("signed {}", out.display());
}

fn fail(msg: &str) -> ! {
    eprintln!("rua-sign: {msg}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen", path] => {
            if Path::new(path).exists() {
                fail("the key file exists already: not replacing it");
            }
            let key = SigningKey::generate(&mut rand_core::OsRng);
            if let Some(dir) = Path::new(path).parent() {
                fs::create_dir_all(dir).unwrap();
            }
            fs::write(path, to_hex(key.as_bytes())).unwrap();
            let public = to_hex(key.verifying_key().as_bytes());
            fs::write(repo().join("src-tauri").join("rua-public-key.txt"), format!("{public}\n")).unwrap();
            println!("key pair made; public key written to src-tauri/rua-public-key.txt");
        }
        ["catalog", path] => {
            let key = load_key(path);
            let dir = repo().join("manifests");
            let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
                .filter(|p| p.to_string_lossy().ends_with(".manifest.json")).collect();
            files.sort();
            let mut manifests = Vec::new();
            for f in &files {
                let text = fs::read_to_string(f).unwrap();
                let m: AddonManifest = serde_json::from_str(&text).unwrap_or_else(|e| fail(&format!("{}: {e}", f.display())));
                m.validate().unwrap_or_else(|e| fail(&format!("{}: {e}", f.display())));
                manifests.push(serde_json::from_str::<serde_json::Value>(&text).unwrap());
            }
            let out = repo().join("catalog").join("catalog.json");
            let previous = fs::read_to_string(&out).ok()
                .and_then(|s| serde_json::from_str::<Catalog>(&s).ok()).map(|c| c.sequence).unwrap_or(0);
            let catalog = serde_json::json!({ "schema": rua_core::catalog::SCHEMA, "sequence": previous + 1, "manifests": manifests });
            fs::create_dir_all(out.parent().unwrap()).unwrap();
            fs::write(&out, serde_json::to_string_pretty(&catalog).unwrap() + "\n").unwrap();
            println!("catalog {} with {} add-ons", previous + 1, files.len());
            sign_file(&key, &out);
        }
        ["sign", path, files @ ..] if !files.is_empty() => {
            let key = load_key(path);
            for f in files {
                sign_file(&key, Path::new(f));
            }
        }
        _ => fail("usage: rua-sign keygen <key> | catalog <key> | sign <key> <file>..."),
    }
}
