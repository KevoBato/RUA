# RetroBat Unofficial Add-ons (RUA)

An add-on manager for [RetroBat](https://www.retrobat.org/) on Windows: it installs
extra emulators and tools from manifests, with SHA-256 checks, update-safe
paths and rollback. Early scaffold: the Rust core is written, and the Tauri desktop
app around it is not wired up yet.

## Layout

| Path | What it is |
| --- | --- |
| `schemas/manifest.schema.json` | JSON Schema (draft 2020-12) for add-on manifests, `schemaVersion: "1.0"` |
| `manifests/` | Add-on manifests (`switch2-eglantine.manifest.json` is a sample with a placeholder URL and checksum) |
| `src-tauri/` | Rust core crate `rua-core` (`rua_core`) |
| `ui/` | Starter desktop / Big Picture UI shell (`index.html`, `style.css`, `app.js`) |

### Core modules (`src-tauri/src`)

- `manifest.rs`: manifest types and `validate()`, which mirrors the schema. Every
  value that ends up in a path, in XML or in a `.bat` wrapper is checked, so a
  manifest can't point outside the RetroBat root or inject commands.
- `retrobat.rs`: the RetroBat 8.x paths RUA uses.
- `generator.rs`: the sidecar `es_systems_rua.cfg`, the `user/rua/launch/<id>.bat`
  wrappers, and the install plan (dry-run list of what an install touches).
- `verifier.rs`: SHA-256 comparison, RAM/VRAM pre-flight, BIOS hint presence checks.
- `rollback.rs`: backup and rollback plans under `user/rua/backups/<id>/<timestamp>/`.
- `commands.rs`: the functions the UI will call (Tauri commands with the
  `tauri-app` feature).

## Rules RUA keeps

- Never writes to RetroBat's `system/` folder; its own files live in `user/rua/` and
  in the sidecar `emulationstation/.emulationstation/es_systems_rua.cfg`.
- Never ships BIOS, firmware, keys or games: users supply their own.
- Every download is checked against the manifest's SHA-256 before it is used.

## Building

Needs [Rust](https://rustup.rs/) (Windows x64).

```powershell
cd src-tauri
cargo test
```

The Tauri app itself (`cargo tauri dev`) still needs a `main.rs`, `build.rs` and
icons; that is the next step.

## Not verified yet

- The core compiles and `cargo test` passes, but nothing has run against a real RetroBat 8.x install.
- The `%HOME%\..\roms\<system>` paths in the generated `es_systems_rua.cfg` assume
  RetroBat's `%HOME%` is its `emulationstation` folder: check that on a real install.
- The original spec this was written to (`UA_Spec.md`, v0.1.1-draft) is not in the repo.
