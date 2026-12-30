<div align="center">

<img src="assets/rua-wordmark.png" alt="RetroBat Unofficial Add-ons" width="380">

<h3>The Bats Out Of The Bag!</h3>

[![Latest release](https://img.shields.io/github/v/release/KevoBato/RUA?include_prereleases&sort=semver&label=latest&color=ff5402)](https://github.com/KevoBato/RUA/releases)
[![Downloads](https://img.shields.io/github/downloads/KevoBato/RUA/total?color=ff5402)](https://github.com/KevoBato/RUA/releases)
![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-2a1200)
![RetroBat 8.x](https://img.shields.io/badge/RetroBat-8.x-2a1200)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-2a1200)](LICENSE)
![Built with Tauri and Rust](https://img.shields.io/badge/built%20with-Tauri%20%2B%20Rust-2a1200)

<a href="https://github.com/KevoBato/RUA/releases"><img src="https://img.shields.io/github/v/release/KevoBato/RUA?include_prereleases&sort=semver&style=for-the-badge&logo=windows&logoColor=white&label=Download%20RUA&color=ff5402" alt="Download RUA" height="48"></a>

<sub>Opens the newest release: grab <code>RUA-portable-&lt;version&gt;.zip</code> and unzip it into your RetroBat folder.<br>
Portable, nothing to install, and from 0.1.2 on RUA updates itself.</sub>

[Screenshots](#screenshots) · [Using RUA](#using-rua) · [The add-ons](#the-add-ons) · [Keys and firmware](#keys-and-firmware) · [Building](#building) · [Checked, and not yet](#checked-and-not-yet)

</div>

---

An add-on manager for [RetroBat](https://www.retrobat.org/) on Windows: it installs
emulators RetroBat doesn't ship, from their official releases, into the places
RetroBat expects, and updates and uninstalls them.

| Add-on | What you get | Emulators and apps |
| --- | --- | --- |
| **Switch** | Fills RetroBat's own Switch system | [Eden](https://eden-emu.dev), [Ryujinx](https://ryujinx.app) |
| **Switch 2** | A system of its own | [Eglantine](https://github.com/Eglantine-Community/Eglantine), [Lichii](https://github.com/zortos293/lichii) |
| **PS5** | A system of its own (very early emulation) | [KytyPS5](https://github.com/KytyPS5/KytyPS5) |
| **Riverhorse** | One more emulator to pick in RetroBat's own PlayStation system | [Riverhorse](https://github.com/thenotoriousfox/riverhorse), based on DuckStation |
| **Open Arcade Loader** | 19 arcade systems, for Windows and Linux arcade games | [Open Arcade Loader](https://github.com/openarcadeloader/openarcadeloader) by [aderumier](https://github.com/aderumier) (Team Pixel Nostalgia) |
| **Nuvio** | A streaming app, in the Media system | [Nuvio Desktop](https://github.com/NuvioMedia/NuvioDesktop) |
| **Stremio** | A streaming app, in the Media system | [Stremio](https://github.com/Stremio/stremio-shell-ng) |

> [!NOTE]
> RUA is a pre-release, tested in RetroBat 8.4.1 with a few real games per
> add-on ([what works, and what isn't checked yet](#checked-and-not-yet)). RUA
> never ships BIOS, firmware, keys or games; you supply your own.

## Screenshots

<p align="center">
  <img src="assets/screenshots/rua-home.png" alt="RUA's Home page: an update that's ready, and every add-on with what's installed" width="860">
</p>

| Catalog | An add-on's page | Library |
| :---: | :---: | :---: |
| <img src="assets/screenshots/rua-catalog.png" alt="The Catalog: search, filters and the add-ons by section" width="280"> | <img src="assets/screenshots/rua-switch2.png" alt="The Switch 2 add-on: update, what it needs and its screenshots" width="280"> | <img src="assets/screenshots/rua-library.png" alt="The Library: installed add-ons, their versions and which have an update" width="280"> |

## Using RUA

RUA is portable: nothing to install.

1. Unzip `RUA-portable-<version>.zip` into your RetroBat folder (the one with
   `RetroBat.exe`). `RUA.exe` lands in `RetroBat\emulators\rua\`.
2. Run `RUA.exe` once. It finds RetroBat by itself and adds **RUA** to
   RetroBat's own *RetroBat* system, so from then on you can start it from
   EmulationStation too.

`RUA.exe` isn't code-signed, so Windows SmartScreen may warn about it the first
time. Only download it from this repo's
[releases](https://github.com/KevoBato/RUA/releases); each one lists its zip's
SHA-256.

RUA keeps its data in `emulators\rua\data`. Its only file inside RetroBat's
`system` folder is `system\es_menu\RUA.menu` (the menu entry); a RetroBat
update can remove it, and RUA puts it back each time it starts. To remove RUA,
uninstall its add-ons and turn the Control Center off (if it's on),
then delete `emulators\rua` and that one file.

RUA's window works with a pad too: the d-pad or left stick moves, A chooses, B
goes back, LB and RB change page, the right stick scrolls, and Select + Start
closes RUA. It follows EmulationStation's switched confirm and cancel buttons.

## Layout

| Path | What it is |
| --- | --- |
| `schemas/manifest.schema.json` | JSON Schema (draft 2020-12) for add-on manifests, `schemaVersion: "1.0"` |
| `manifests/` | The add-on manifests: Switch, Switch 2, PS5, Riverhorse, Open Arcade Loader, Nuvio and Stremio |
| `catalog/` | The signed catalog built from them (`catalog.json`, `catalog.json.sig`) |
| `src-tauri/examples/rua-sign.rs` | The maintainer's signing tool (key pair, catalog, release zip) |
| `src-tauri/` | Rust core crate `rua-core` (`rua_core`) |
| `ui/` | Desktop UI (`index.html`, `style.css`, `app.js`), with its logos and the add-ons' screenshots (`shots/`) |

### Core modules (`src-tauri/src`)

- `manifest.rs`: manifest types and `validate()`, which mirrors the schema. Every
  value that ends up in a path, in XML or on an emulator's command line is
  checked, so a manifest can't point outside the RetroBat root or inject commands.
- `retrobat.rs`: the RetroBat 8.x paths RUA uses.
- `generator.rs`: each add-on system's `es_systems_<system>.cfg`, the launch tables
  `user/rua/launch/<system>.json`, and the install plan (dry-run list of what an
  install touches).
- `launch.rs`: `RUA.exe --launch -system <system> -emulator <emulator> <players>
  -rom <game>`, what EmulationStation runs for a game in an add-on system; sets
  up the pads and options and starts the emulator picked for it.
- `controls.rs`, `sdl.rs`: the players' pads, through RetroBat's own SDL3, the
  way RetroBat's emulatorLauncher sets them up; `ini.rs`: the emulators'
  Qt-style settings files; `duckstation.rs`: the settings, pads and shortcuts
  of DuckStation and its forks (Riverhorse).
- `install.rs`: installing, updating and uninstalling add-ons, update checks,
  copying keys and firmware.
- `unpack.rs`: taking the files out of a zip, an MSI or an Inno Setup installer,
  without running it.
- `apps.rs`: apps such as Stremio: their entry in EmulationStation, their own
  data folder, full screen and closing.
- `catalog.rs`: the built-in and online catalogs; `trust.rs`: checking
  signatures against RUA's key; `selfupdate.rs`: RUA updating itself.
- `running.rs`: what's open from the RetroBat folder, and asking
  EmulationStation to reload.
- `verifier.rs`: SHA-256 comparison, RAM/VRAM pre-flight, BIOS hint presence checks.
- `notice.rs`: the message shown when a game can't start, and looking for WinFsp.
- `center/`: the Control Center.
- `commands.rs`: the functions the UI calls (Tauri commands with the
  `tauri-app` feature).

## Rules RUA keeps

- Never writes to RetroBat's `system/` folder, except its one menu entry
  `system/es_menu/RUA.menu`; its own files live in `emulators/rua/`, `user/rua/`
  and, for an add-on system, `es_systems_<system>.cfg` and
  `es_features_<system>.cfg` in `emulationstation/.emulationstation`. Those
  start with RUA's marker; RUA never replaces or removes such a file it didn't
  write (another build's `es_systems_ps5.cfg`), and a system already defined
  in one is taken as RetroBat's.
- Never ships BIOS, firmware, keys or games: users supply their own.
- Every download is checked against the SHA-256 GitHub lists for it before it is
  used. Eden's and Ryujinx's sites list none, so those come only from the
  official sites, over HTTPS.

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
`tauri dev` and `tauri build`.

GitHub runs the tests on every push and pull request (`.github/workflows/test.yml`).

## Add-ons with several emulators

An add-on is one RetroBat system that can bring several emulators. The Switch 2
add-on comes with Eglantine and Lichii. RUA writes the system to its own
`es_systems_switch2.cfg`, the way RetroBat and its builds add systems next to
`es_systems.cfg`, and lists them the way RetroBat lists its own, so EmulationStation's
emulator choice works as usual: the first (Eglantine) runs games unless the
player picks another for the whole system or for one game.

RetroBat's emulatorLauncher only starts the emulators it was written for, and
nothing RetroBat reads can add one, so the command runs RUA instead, with the
same arguments RetroBat's own command has:

```
"%HOME%\..\emulators\rua\RUA.exe" --launch -system switch2 -emulator %EMULATOR% %CONTROLLERSCONFIG% -rom %ROM%
```

RUA reads `user\rua\launch\switch2.json`, which says where each emulator is,
its command line (`args`, with `{rom}` for the game) and its portable data
folder, sets up the players' pads (see below), then starts the emulator picked
and waits for it. `%ROM%` is unquoted on purpose:
EmulationStation quotes it itself. RUA rather than a `.bat`: in RetroBat 8.4.1 a
command that starts with a quoted `.bat` and has more quoted arguments loses its
outer quotes and never runs. A failed launch shows a message that closes by
itself after 15 seconds, and is written to `user\rua\launch\last-error.log`.

## Updates, the catalog and the signing key

RUA updates itself and its add-on list from this repo, and only trusts what's
signed with the project's Ed25519 key. The public half is built into RUA
(`src-tauri/rua-public-key.txt`); the private half stays on the maintainer's PC
(`%USERPROFILE%\.rua-signing\rua-signing.key`) and is never committed. Losing it
means a new key and a RUA that has to be replaced by hand once, so keep a backup
of it somewhere safe and offline.

- **The catalog** is `catalog/catalog.json`, built from `manifests/*.json` and
  signed (`catalog.json.sig`). RUA ships with it and fetches the newest one from
  the repo's main branch when it starts. It uses one only if the signature
  matches and its sequence number isn't lower than one it has seen; the last
  good one is kept in `user\rua\catalog` for offline use. After changing a
  manifest:

  ```
  cd src-tauri
  cargo run --example rua-sign -- catalog %USERPROFILE%\.rua-signing\rua-signing.key
  ```

  then commit both files and push: everyone's RUA picks it up on its next start.
  A test fails if a manifest changed and the catalog wasn't rebuilt.
- **RUA's own updates**: `npm run portable` signs the zip when the key is on the
  PC (`RUA-portable-<version>.zip.sig`). Publish both files in a GitHub release
  tagged `v<version>`. RUA offers **Update RUA** when it finds a newer release
  with a signed zip; it downloads it, checks GitHub's SHA-256 and the signature,
  swaps `RUA.exe` (the running one becomes `RUA.exe.old`, removed when the new
  one starts) and restarts.

## Emulator options in EmulationStation

RetroBat's own systems (Switch) keep RetroBat's options for their emulators.
For RUA's own systems, a manifest lists each emulator's options (`settings`):
RUA writes them to `emulationstation\.emulationstation\es_features_<system>.cfg`,
which EmulationStation loads next to its own `es_features.cfg`, so they show in
a system's **Advanced system options** and in a game's options. ES saves what
the player picks in `es_settings.cfg` (`ps5.kytyps5_hdr`, or
`ps5["Some Game.ps5"].kytyps5_hdr` for one game), and when RUA starts a game it
applies the game's choice, else the system's: extra arguments on the command
line (`"args"` on a choice: KytyPS5) or a key in the emulator's own settings
file (`"ini"`: Eglantine's and Lichii's `user\config\qt-config.ini`, with
`key\default=false` as Qt expects). AUTO changes nothing, so what was set in
the emulator itself stays, unless the option lists the keys that go with AUTO
(`"auto"`: Riverhorse), so that one game's choice doesn't stay for the next.

- PS5 (KytyPS5): resolution, present mode, stretch, HDR, refresh rate,
  performance overlay, PS5 Pro mode, shader cache, trophy notifications, skip
  notice screen, console language, audio output, AMD CPU patches, PSN sign-in,
  hide cursor.
- Switch 2 (Eglantine, Lichii): every option RetroBat gives Eden, with
  its values: resolution, aspect ratio, vsync, docked or handheld, shaders,
  graphics and audio backends, anti-aliasing, scaling filter (FSR 1 and SGSR
  included), GPU and CPU accuracy, anisotropic filtering, ASTC recompression,
  language, region, RAM size, multicore, speed limit, audio channels, and the
  controls (each player's controller type, inverted face buttons, dead zone,
  stick range, motion, raw input, the controller applet), which RUA's pad
  setup reads. Then what these emulators add, with the values from their own
  source: FSR sharpness, frame generation (type, multiplier, target frame
  rate), NVIDIA DLSS and its quality, and fixes for Mario Kart World (30 FPS,
  dynamic FPS) and Hyrule Warriors: Age of Imprisonment. Lichii also has its
  DLSS model preset, the game's own DLSS, AMD FSR 4, HDR output (format, peak
  luminance, reference white), the Switch 2 frame-rate limit, an FPS limit,
  Mario Kart World's 60 FPS mode and Ocarina of Time's upscaling options.
  Eglantine and Lichii number some of these differently, so each has its own
  list. An option that is more than one key (speed limit) lists each
  choice's keys (`"set"`), and the control options are marked `"pads"`.

- PlayStation (Riverhorse): resolution, aspect ratio, widescreen and 60 FPS
  patches, vsync, region, skip BIOS, run-ahead, rewind, disc speed, CPU mode,
  memory card, graphics API, texture filter, PGXP, widescreen hack, true
  color, deinterlacing, crop, scaling, FPS, and each of the first two players'
  controller type and dead zone. They only show when Riverhorse is the
  emulator picked.

## Controllers and the exit hotkey

RetroBat sets up the player's pads in each emulator before every game, so
nothing needs mapping by hand; RUA does the same for the emulators of its
systems. EmulationStation passes which pad is which player
(`%CONTROLLERSCONFIG%`), RUA lists the pads through RetroBat's own
`emulationstation\SDL3.dll` the way RetroBat does for an emulator with that
SDL3 version (read from its exe), pairs each player with a pad the way RetroBat
does (device path, then make and model in order, then name), and writes them
into the emulator's settings from the pad's SDL3 layout.

- Eglantine and Lichii (`"controllers": "eden"`): a port of RetroBat's Eden
  setup for SDL3 builds, into `user\config\qt-config.ini`: each player as a Pro
  Controller (Joy-Con pairs through the emulator's own Joy-Con driver), A on
  the right as on a Switch, dead zone 15%, motion off, and RetroBat's
  shortcuts: **Select + Start (Minus + Plus) quits**, and Esc on the
  keyboard. RetroBat's "automatic controller configuration" switch, off for
  every system, the system or one game, leaves the pads as they are.
- Riverhorse (`"controllers": "duckstation"`): a port of RetroBat's DuckStation
  setup, into its `settings.ini`, with the pads listed by Riverhorse's own SDL3:
  DualShocks, a multitap from three players, and RetroBat's shortcuts, held
  with Select: **Start quits**, A menu, X save state, Y load state, up/down
  slot, left rewind, right fast forward, R1 change disc, L3 pause, R3
  screenshot (Xbox names). Without a pad, the keyboard plays.
- KytyPS5 (`"exitHotkey": true`), which has no exit shortcut of its own: while
  the game runs, RUA watches the pads and closes it when one holds Select +
  Start for half a second.

## Control Center

A panel over the running game, on every RetroBat system: back to the game,
manual and map (if the game has them), screenshot, volume, mute and quit. It's
off until you turn it on, with RetroBat closed: it's in RUA's Catalog under
**Utilities**. Then Select + B, or Ctrl + F12, opens it during a game.

- No game is started through RUA for it, and no RetroBat program or launch
  command is changed. A script in EmulationStation's `scripts\start` starts
  `RUA.exe --control-center`, a hidden helper that waits for the buttons and
  ends when EmulationStation does.
- The game is paused while the panel is open. In an online game the others may
  see you disconnect.
- RetroBat's own in-game panel is turned off with RetroBat's own option, and
  gets its old setting back when you turn RUA's off.
- Emulators run as administrator can't be paused or closed by it.

The code is in `src-tauri/src/center/`.

## RetroBat open or closed

RUA works with RetroBat open. It won't install or uninstall an add-on while one
of its emulators is running (it says which one to close). After adding or
removing a system of its own (Switch 2), it asks a running EmulationStation to
reload through ES's local API (`http://127.0.0.1:1234/reloadgames`), so the
system shows or goes away without restarting RetroBat. Add-ons for RetroBat's
own systems (Switch) need nothing reloaded.

## The add-ons

- **Switch** (`manifests/switch.manifest.json`) fills RetroBat's own `switch`
  system (`"builtinSystem": true`). RetroBat has the system and runs the
  emulators but doesn't ship them, so RUA gets them and puts them where
  RetroBat's emulatorLauncher looks: [Eden](https://eden-emu.dev) in
  `emulators\eden` and [Ryujinx](https://ryujinx.app) in `emulators\ryujinx`,
  from each project's own site (`git.eden-emu.dev`, `git.ryujinx.app`). RUA adds
  no system and no launch table; RetroBat runs them as it always does. Citron,
  Sudachi and yuzu, the system's other emulators, have no official downloads
  left (Citron Neo's GitHub was taken down in November 2026; the others ended).
- **Switch 2** (`manifests/switch2.manifest.json`) adds a `switch2` system of
  RUA's own with Eglantine and Lichii. Games are `.nsp`, `.xci` or `.nsz` files,
  or unpacked folders whose name ends in `.sw2` (`Mario Kart World.sw2\base\
  exefs`, `romfs`): RUA starts the emulator with the folder's `exefs\main`.
- **PS5** (`manifests/ps5.manifest.json`) adds a `ps5` system with
  [KytyPS5](https://github.com/KytyPS5/KytyPS5) from its official GitHub
  releases. KytyPS5 plays dumped PKGs unpacked into a folder ending in `.ps5`
  (as RetroBat's PS4 system uses `.ps4`, and as the Batocera add-on installer
  does); RUA starts `kyty_emulator.exe --game <folder>\eboot.bin --fullscreen`
  (or `sce_module\eboot.bin`). It needs no BIOS. Its `_SaveData`, `_Trophies`
  and `_DownloadData` folders are kept through updates.
- **Riverhorse** (`manifests/riverhorse.manifest.json`) adds
  [Riverhorse](https://github.com/thenotoriousfox/riverhorse) to the emulators of
  RetroBat's own `psx` system (`"extendsSystem": true`), for the whole system or
  one game. EmulationStation merges `es_systems_psx.cfg` into RetroBat's entry,
  so RUA's file holds only the list of emulators: a copy of RetroBat's, then
  Riverhorse with a command of its own. RetroBat's default stays, and its
  emulators run as they always do. RUA renews the copy when RetroBat's list
  changes (when RUA starts, or RetroBat with the Control Center on), and
  several add-ons can extend one system. It's not offered for files it can't
  open (`.zip`, `.7z`...). It needs a PlayStation BIOS in RetroBat's `bios`
  folder. Memory cards and save states are in `saves\psx\riverhorse`, apart from
  DuckStation's, and stay after an uninstall; its settings (`"dataFiles"`) stay
  through updates.
- **Open Arcade Loader** (`manifests/openarcadeloader.manifest.json`) adds a
  system per arcade board (`typex`, `nesicax`, `segarw`, `rawthrills`...; the
  others are in `moreSystems`), leaving out any the RetroBat already has.
  RetroBat's own `lindbergh` keeps its loader. A game is a `.squashfs` image
  (needs [WinFsp](https://winfsp.dev)) or a folder, with a `.windowsloader` or
  `.linuxloader` file naming its program. The options are the small YAML files
  in `files`, given to the loader with `--profile`. The two
  `defender-*-declined.txt` files keep the loader from asking to leave its games
  out of Windows Defender's scans; deleting one brings the question back.
- **Stremio** and **Nuvio** (`manifests/stremio.manifest.json`,
  `manifests/nuvio.manifest.json`) are apps (`"app"` in the manifest), not
  emulators. They share a `medias` system, "Media" in the menu, where each has one
  entry (`roms\medias\stremio.app`) that opens it; uninstalling one leaves the
  other. RetroBat's Carbon theme has no logo for `medias`, so RUA adds its own
  (`src-tauri/art`) to the theme's `art\logos` with the first of these apps and
  removes it with the last. A theme update can remove it: RUA puts it back when
  it starts, when RetroBat starts with the Control Center on, and when one of
  the apps opens. A logo that isn't RUA's is left alone. They only come as installers, so RUA takes the files out and never
  runs them: nothing is installed in Windows. `APPDATA`, `LOCALAPPDATA` and
  WebView2's folder point into the app's `data` folder, which is kept through
  updates. Nuvio is the exception for its sign-in, which it keeps in the Windows
  registry. RUA makes Stremio full screen (Nuvio does it itself), closes either
  on Select + Start, and ends an app that only hid its window. Nuvio is an MSI
  from its GitHub releases. Stremio's GitHub releases have no files, so they
  only give RUA the version (`github-tag`): the installer comes from Stremio's
  own server, `dl.strem.io`, checked against the SHA-256 Stremio lists there.

## Installing, updating, uninstalling

The add-on page's **Install** button installs every emulator of the add-on
(`src-tauri/src/install.rs`):

First it looks for an earlier install that was cut off (a power cut, RUA ended
halfway) and puts that emulator back with its data. Then:

1. Finds the release: the newest release with a file matching `asset`
   (pre-releases only when `prerelease`). For `github-release`, only that repo's
   own release files, and only ones GitHub lists a SHA-256 for. For
   `forgejo-release` (a project's own Forgejo site, which lists no checksums),
   only files served over HTTPS from that site or its `downloadHosts`. For
   `github-tag`, the version comes from GitHub, and the file and its SHA-256
   from the project's own list (`url`).
2. Downloads it to `user\rua\downloads`, checking the SHA-256 as it goes when
   there is one, and the size when the site lists it. A download that matches a
   known SHA-256 is reused, so a retry doesn't fetch it again. The SHA-256 of
   every file installed is recorded either way.
3. Unpacks it to `user\rua\tmp`, refusing entries that point outside the folder.
   Both check for free space first. Every emulator is downloaded and unpacked
   before any is put in place; until then **Cancel** stops it with nothing
   changed.
4. Swaps it in: an existing `emulators\<emulator>` moves to
   `user\rua\backups\<add-on>\<emulator>` (one backup each), and its data
   folder (`user`) and `keep` entries (RetroBat's own `Configure Ryujinx.bat`)
   move into the new copy, so saves, settings and keys stay.
5. Once every emulator is in: the ROM and bios folders, the keys and firmware
   copied in, the launch table, `es_systems_<system>.cfg` and
   `es_features_<system>.cfg` (not for RetroBat's own
   systems), and `user\rua\installed.json` (what's installed, with each file's
   version and SHA-256), with a copy in `installed.json.bak`. Then the downloads
   are deleted. If `installed.json` is damaged RUA uses the copy, and with both
   damaged it changes nothing and says so.

If a step fails, nothing already in place is lost and the temporary files are
removed. If some emulators were already put in place, those are recorded, so
they can be updated and uninstalled.

On an installed add-on's page RUA asks each source for its newest release: the
button says **Update** when one is newer than what's installed, and **Reinstall**
otherwise. RUA also asks for every installed add-on when it starts: the ones with
an update get an **Update** badge, and the sidebar shows how many there are. The
Updates page updates them one at a time or all in a row; if one fails, the others
still go on, and Cancel stops the rest. When only
the catalog's settings for an add-on are newer (its options, arguments or
folders), **Update** applies those without downloading the emulators again.

**Uninstall** (under it) removes each emulator's program files and RUA's
backups and system files. The emulators' data folders stay unless the player
ticks "Also delete saves, settings and keys"; `keep` entries, the ROM folder
and the bios folder always stay. For RetroBat's own systems the emulator
folders go back to how RetroBat had them (`emulators\eden\user`,
`emulators\ryujinx\Configure Ryujinx.bat`). It checks first that no emulator
is open, so it doesn't stop halfway.

## Keys and firmware

Players keep their own keys and firmware in RetroBat's bios folder, one place
for all of an add-on's emulators:

```
RetroBat\bios\switch\prod.keys           (and title.keys)    Switch: Eden, Ryujinx
RetroBat\bios\switch\firmware\*.nca       (the firmware, unzipped)
RetroBat\bios\switch2\prod.keys          (and title.keys)    Switch 2: Eglantine, Lichii
RetroBat\bios\switch2\firmware\*.nca
```

The add-on page shows what's there: each file as found, missing (prod.keys and
the firmware are needed: the manifest's `biosHints`) or optional (title.keys),
with a button that opens each bios folder. It looks again when RUA gets the
focus back, so a player can drop the files in Explorer and switch back. For
Switch it also says when the emulators don't have the newest files yet.

Switch: RetroBat starts Eden and Ryujinx, not RUA, so RUA copies the files in
when it installs them, and again when the player presses **Copy keys and
firmware** on the add-on page. Eden gets them in `emulators\eden\user\keys` and
`user\nand\system\Contents\registered`; Ryujinx in RetroBat's save folder for
it, `saves\switch\ryujinx\portable\system` and
`portable\bis\system\Contents\registered`, laid out as Ryujinx's own firmware
install does (`<id>.nca\00`, `"layout": "nca-folder"`).

Switch 2:
Before each game, `RUA.exe --launch` copies them where the emulator reads them
(each emulator's `biosFiles` in the manifest): the keys to `user\keys`, the
firmware to `user\nand\system\Contents\registered`. A key file is copied
when it's new or changed. The firmware folder is mirrored as the emulators' own
"Install firmware" does: `.nca` files that aren't in the bios folder are
removed. While a bios folder is empty RUA changes nothing, so an emulator keeps
what it has.

## System logos

The posters and backdrops show each system's logo from `ui/logos/<system>.svg`
(the add-on's `systemId`, or an app's own id), drawn in white and centred on the system's own
colours. A system without an entry shows its name on generated colours instead.
To add one, drop the SVG in and add the id with its colours to `SYSTEM_ART` in
`ui/app.js`.

- `switch.svg`, `switch2.svg`: from RetroBat's Carbon theme (es-theme-carbon,
  by f.caruso, based on Carbon by Rookervik and simple by Nils Bonenberger).
- `ps5.svg`: `ps5-w.svg` from Team PixN's Carbon-PixN theme (GPL-3.0).
- `arcade.svg`: drawn for RUA.
- `riverhorse.png`: from Riverhorse (GPL-3.0), in its own colours.
- `stremio.svg`: from Stremio's [brand files](https://github.com/Stremio/stremio-brand);
  `nuvio.png`: from Nuvio Desktop (GPL-3.0). Both keep their own colours
  (`color: true`).
- `src-tauri/art/medias.svg`, `medias-w.svg` (for the Carbon theme, not RUA): drawn
  for RUA, with lettering from the Cabin font (SIL Open Font License).

The logos are trademarks of Nintendo and Sony and are only used to name the
systems. RUA isn't made or endorsed by either.

The sidebar's GitHub link uses GitHub's mark from Octicons (`mark-github`,
MIT licence), only to link to RUA's GitHub page.

## Checked, and not yet

Everything here was in RetroBat 8.4.1. RUA is a pre-release: the full history
of what was tried is in the [release notes](https://github.com/KevoBato/RUA/releases).

**Works**

- Installing the four emulator add-ons from their current releases (2026-12-29: Open
  Arcade Loader v0.51, KytyPS5 2026-12-04, Eden v0.2.1, Ryujinx 1.4.0,
  Eglantine daily-20261228, Lichii build-861), checked in a stand-in RetroBat
  folder without starting games.
- Stremio v5.0.31 and Nuvio 0.1.45-beta: installing and uninstalling, opening
  full screen from EmulationStation, and closing with Select + Start.
- Riverhorse v1.5.1 (2026-12-30, in a stand-in RetroBat folder): installing,
  picking it for the system and for one game with its options, RetroBat's
  own emulators still listed, the missing-BIOS message, starting it, and Esc
  back to RetroBat.
- With a virtual Xbox 360 pad (2026-12-30): RUA's window, installing and
  cancelling in it, Select + Start in Mario Kart World, Pokemon Violet, Crossy
  Road, Groove Coaster 2 and Luigi's Mansion Arcade, and opening and closing
  the Control Center over Mario Kart World.
- The message for a game whose drive isn't connected.
- Uninstalling Switch and Switch 2, which keeps games, and RUA updating itself.
- Games started from EmulationStation, with real keys and firmware where they
  need them: Pokemon Violet (Eden; Ryujinx boots it too), Mario Kart World
  (Eglantine; Lichii reaches the title screen), a PS5 game in KytyPS5, and
  Groove Coaster 2, Crossy Road and Luigi's Mansion Arcade (Open Arcade Loader
  v0.42).
- An Xbox One S pad over Bluetooth in Eglantine and KytyPS5, and Select + Start
  to quit (held for half a second in KytyPS5).
- The Control Center with Ctrl + F12, over Crossy Road, Mario Kart World and
  Pokemon Violet.

**Not checked yet**

- RUA's window with a pad in the hand rather than a virtual one, and an update
  cut off by a real power cut.
- Riverhorse with a real BIOS (so playing a game in it), with a pad, and with
  save states and memory cards.
- The Control Center over other emulators, exclusive fullscreen or a second
  screen.
- Every button in game, the control options (dead zone, controller type...)
  with a pad, and most of Lichii's options.
- Moving around in Stremio and Nuvio with a pad, and playing a video.
- Games in Open Arcade Loader v0.51, and its Linux games beyond a dry run.
- Other pads, wheels and light guns, and RetroBat versions other than 8.4.1.

## Credits

RUA only sets these up in RetroBat; the emulators and loaders are their
developers' work. Thanks to:

- **[aderumier](https://github.com/aderumier)** (Team Pixel Nostalgia), who
  develops [Open Arcade Loader](https://github.com/openarcadeloader/openarcadeloader).
- The teams behind [Eden](https://eden-emu.dev), [Ryujinx](https://ryujinx.app),
  [Eglantine](https://github.com/Eglantine-Community/Eglantine),
  [Lichii](https://github.com/zortos293/lichii),
  [KytyPS5](https://github.com/KytyPS5/KytyPS5) and
  [Riverhorse](https://github.com/thenotoriousfox/riverhorse), and
  [DuckStation](https://github.com/stenzek/duckstation), which it's based on.
- [Stremio](https://www.stremio.com) and [NuvioMedia](https://github.com/NuvioMedia),
  for their media apps.
- The [RetroBat](https://www.retrobat.org) team, for RetroBat itself.

## License

RUA is licensed under the **GNU General Public License v3.0 (GPL-3.0)**. A copy
is in the [LICENSE](LICENSE) file.

- You are free to **use, modify and distribute** RUA.
- If you distribute RUA or a modified version, you must make its source code
  available under the same license.
- It comes with no warranty.
- The emulators and loaders RUA downloads keep their own licenses, and so do
  the [system logos](#system-logos).
