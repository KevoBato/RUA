# RetroBat Unofficial Add-ons (RUA)

Phase 1 scaffold aligned with `/agent/UA_Spec.md` (v0.1.1-draft).

## Structure

- `schemas/manifest.schema.json` — JSON Schema (Draft 2020-12) for RUA add-on manifests (`schemaVersion: "1.0"`).
- `manifests/` — Sample add-on manifests (`switch2-eglantine.manifest.json`).
- `src-tauri/` — Rust/Tauri core crate scaffold (`Cargo.toml`, `src/manifest.rs`, `src/retrobat.rs`).
- `ui/` — Starter desktop/Big Picture UI shell (`index.html`).

> **Note:** This workspace cannot compile Windows x64 binaries or run RetroBat 8.x integration tests directly. All files are ready to copy into a local Windows dev environment with Rust + Node/Tauri installed.
