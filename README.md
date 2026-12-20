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
| `manifests/` | Add-on manifests (`switch2.manifest.json`: the Switch 2 add-on, Eglantine and Lichii) |
| `src-tauri/` | Rust core crate `rua-core` (`rua_core`) |
| `ui/` | Desktop UI (`index.html`, `style.css`, `app.js`) |

### Core modules (`src-tauri/src`)

- `manifest.rs`: manifest types and `validate()`, which mirrors the schema. Every
  value that ends up in a path, in XML or on an emulator's command line is
  checked, so a manifest can't point outside the RetroBat root or inject commands.
- `retrobat.rs`: the RetroBat 8.x paths RUA uses.
- `generator.rs`: the sidecar `es_systems_rua.cfg`, the launch tables
  `user/rua/launch/<system>.json`, and the install plan (dry-run list of what an
  install touches).
- `launch.rs`: `RUA.exe --launch <system> <emulator> <game>`, what EmulationStation
  runs for a game in an add-on system; starts the emulator picked for it.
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

## Add-ons with several emulators

An add-on is one RetroBat system that can bring several emulators. The Switch 2
add-on comes with Eglantine and Lichii. RUA lists them in the system's
`es_systems_rua.cfg` entry the way RetroBat lists its own, so EmulationStation's
emulator choice works as usual: the first (Eglantine) runs games unless the
player picks another for the whole system or for one game.

The entry's command runs RUA itself:

```
"%HOME%\..\emulators\rua\RUA.exe" --launch switch2 %EMULATOR% %ROM%
```

RUA reads `user\rua\launch\switch2.json`, which says where each emulator is,
its command line (`args`, with `{rom}` for the game) and its portable data
folder, then starts the emulator picked and waits for it. `%ROM%` is unquoted on purpose:
EmulationStation quotes it itself. RUA rather than a `.bat`: in RetroBat 8.4.1 a
command that starts with a quoted `.bat` and has more quoted arguments loses its
outer quotes and never runs. A failed launch is written to
`user\rua\launch\last-error.log`.

## Installing

The add-on page's **Install** button installs every emulator of the add-on
(`src-tauri/src/install.rs`):

1. Finds the release: for `github-release` sources, the newest release of the
   repo with a file matching `asset` (pre-releases only when `prerelease`).
   Only that repo's own release files, and only ones GitHub lists a SHA-256 for.
2. Downloads it to `user\rua\downloads`, checking the SHA-256 as it goes. A
   download that already matches is reused, so a retry doesn't fetch it again.
3. Unzips it to `user\rua\tmp`, refusing entries that point outside the folder.
4. Swaps it in: an existing `emulators\<emulator>` moves to
   `user\rua\backups\<add-on>\<emulator>` (one backup each), and its data
   folder (`user`) moves into the new copy, so saves, settings and keys stay.
5. Once every emulator is in: the ROM and bios folders, the launch table,
   `es_systems_rua.cfg`, and `user\rua\installed.json` (what's installed, with
   each file's version and SHA-256). Then the downloads are deleted.

If a step fails, nothing already in place is lost, the system files aren't
touched, and the temporary files are removed. Install again to update.

## Keys and firmware

Players keep their own Switch 2 files in RetroBat's bios folder, in one place
for both emulators:

```
RetroBat\bios\switch2\prod.keys          (and title.keys)
RetroBat\bios\switch2\firmware\*.nca      (the firmware's files, unzipped)
```

Before each game, `RUA.exe --launch` copies them where the emulator reads them
(each emulator's `biosFiles` in the manifest): the keys to `user\keys`, the
firmware to `user\nand\system\Contents\registered`. A key file is copied
when it's new or changed. The firmware folder is mirrored as the emulators' own
"Install firmware" does: `.nca` files that aren't in the bios folder are
removed. While a bios folder is empty RUA changes nothing, so an emulator keeps
what it has.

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
- Installed for real in RetroBat 8.4.1 (RUIWORK): Eglantine `daily-20261218`
  and Lichii `build-715` (2026.12.1) from GitHub, checksums matching GitHub's.
  From EmulationStation, RUA started each with a stand-in game file: both opened
  portable (all their data in `emulators\<emulator>\user`) and reported the
  file's bad header, so they got the game path. Eglantine's first start asked
  to import another Eden install's data; RUA now makes `user\config` at install,
  which is what that prompt checks for (not yet re-tested on a fresh install).
  No real game or keys were used.
- Not built yet: uninstalling, the Updates page (installing again updates),
  and real-game checks of fullscreen and the keys/firmware copy.
- Tested in RetroBat 8.4.1 with stand-in programs for Eglantine and Lichii:
  EmulationStation shows the Switch 2 system (with the theme's own Switch 2 art),
  runs `RUA.exe --launch`, and RUA starts Eglantine by default and Lichii when
  it's picked, each with the game path as one argument, in its own folder.
- The Switch 2 add-on's sources are the projects' own GitHub releases:
  [Eglantine](https://github.com/Eglantine-Community/Eglantine) (newest daily
  build, `eglantine_daily-*_windows-x86_64.zip`) and
  [Lichii](https://github.com/zortos293/lichii) (newest stable release,
  `lichii-windows-x86_64.zip`). RUA checks each download against the SHA-256
  GitHub lists for it. Both zips hold the program at the top level; both take
  `-f -g <game>` (fullscreen, game), and both run portable when a `user` folder
  sits next to the exe, so their saves, settings and keys stay in
  `emulators\<emulator>\user`. Taken from their build scripts and source;
  not yet run with real builds.
- The original spec this was written to (`UA_Spec.md`, v0.1.1-draft) is not in the repo.
