# RetroBat Unofficial Add-ons (RUA)

An add-on manager for [RetroBat](https://www.retrobat.org/) on Windows: it installs
extra emulators and tools from manifests, with SHA-256 checks, update-safe
paths and rollback. Early scaffold: the Rust core is written, and the Tauri desktop
app around it is not wired up yet.

## Using RUA

RUA is portable: nothing to install.

1. Unzip `RUA-portable-<version>.zip` into your RetroBat folder (the one with
   `RetroBat.exe`). `RUA.exe` lands in `RetroBat\emulators\rua\`.
2. Run `RUA.exe` once. It finds RetroBat by itself and adds **RUA** to
   RetroBat's own *RetroBat* system, so from then on you can start it from
   EmulationStation too.

RUA keeps its data in `emulators\rua\data`. Its only file inside RetroBat's
`system` folder is `system\es_menu\RUA.menu` (the menu entry); a RetroBat
update can remove it, and RUA puts it back each time it starts. To remove RUA,
delete `emulators\rua` and that one file.

## Layout

| Path | What it is |
| --- | --- |
| `schemas/manifest.schema.json` | JSON Schema (draft 2020-12) for add-on manifests, `schemaVersion: "1.0"` |
| `manifests/` | Add-on manifests (`switch2.manifest.json`, the Switch 2 add-on, is a sample with a placeholder URL and checksum) |
| `src-tauri/` | Rust core crate `rua-core` (`rua_core`) |
| `ui/` | Desktop UI (`index.html`, `style.css`, `app.js`) |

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

- Never writes to RetroBat's `system/` folder, except its one menu entry
  `system/es_menu/RUA.menu`; its own files live in `emulators/rua/`, `user/rua/`
  and the sidecar `emulationstation/.emulationstation/es_systems_rua.cfg`.
- Never ships BIOS, firmware, keys or games: users supply their own.
- Every download is checked against the manifest's SHA-256 before it is used.

## Building

Needs [Rust](https://rustup.rs/), Node.js and the Visual C++ build tools (Windows x64).

```powershell
npm install
npm run dev      # the desktop app, with reload
npm run portable # dist\RUA-portable-<version>.zip, the release download
```

To start RUA pointed at a particular RetroBat (it is then saved in Settings):

```powershell
$env:RUA_RETROBAT = "C:\Users\you\Desktop\RUIWORK"; npm run dev
```

The core alone, without Tauri:

```powershell
cd src-tauri
cargo test
```

Tauri sits behind the `tauri-app` feature, which `tauri.conf.json` turns on for
`tauri dev` and `tauri build`. The app can list the add-ons, check the RetroBat
folder (Settings), preview an install plan and preview `es_systems_rua.cfg`
(Developer). It doesn't install anything yet.

## Checked, and not yet

- RUA doesn't install add-ons yet: there is no download, extract or file-writing step.
- Tested in RetroBat 8.4.1: portable `RUA.exe` in `emulators\rua` finds RetroBat,
  writes `RUA.menu`, shows up in the RetroBat system (107 entries), and RetroBat's
  own emulatorLauncher starts it from there.
- Checked against RetroBat 8.4.1: `%HOME%` and `~` are its `emulationstation` folder,
  so the generated `~\..\roms\<system>` and `%HOME%\..\emulators\...` paths match
  RetroBat's own es_systems.cfg, and RetroBat's EmulationStation loads
  `es_systems_rua.cfg` next to it: a test system written in RUA's format showed
  up as a visible system with its game (checked through ES's local API,
  `http://127.0.0.1:1234/systems`).
- The original spec this was written to (`UA_Spec.md`, v0.1.1-draft) is not in the repo.
