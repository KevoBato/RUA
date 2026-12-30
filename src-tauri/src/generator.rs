
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::launch::{LaunchEntry, LaunchTable};
use crate::manifest::{AddonManifest, SystemSpec};
use crate::retrobat::RetroBatPaths;

#[derive(Debug, Error)]
pub enum GeneratorError {
    #[error("manifest validation failed for {id}: {reason}")]
    InvalidManifest { id: String, reason: String },
    #[error("RetroBat already has a \"{system}\" system: {id} must use another system id")]
    SystemExists { id: String, system: String },
    #[error("RetroBat has no \"{system}\" system for {id} to fill")]
    NoSuchSystem { id: String, system: String },
    #[error("RetroBat's \"{system}\" system lists no emulators for {id} to go with")]
    NoEmulatorList { id: String, system: String },
    #[error("I/O error writing {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: io::Error,
    },
}

/// Explicit, auditable plan of filesystem touchpoints for an add-on install.
/// Strictly avoids mutating RetroBat's `system/` directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlan {
    pub addon_id: String,
    pub system_id: String,
    pub version: String,
    pub directories_to_create: Vec<PathBuf>,
    pub files_to_write: Vec<PlannedFileWrite>,
    pub backup_required: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFileWrite {
    pub path: PathBuf,
    pub purpose: String,
}

/// Escapes XML special characters for the files RUA writes for EmulationStation.
pub fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// What ES runs for a game in an add-on system: RUA.exe, in its portable
/// home `emulators\rua`, which starts the emulator picked for the game.
/// The arguments are laid out like RetroBat's own emulatorLauncher command:
/// `%EMULATOR%` is ES's pick (the default one unless the player chose another),
/// `%CONTROLLERSCONFIG%` its players and their pads (`-p1index 0 -p1guid ...`),
/// and ES passes `%ROM%` already quoted. RUA.exe rather than a `.bat`: a
/// command that starts with a quoted `.bat` and has more quoted arguments
/// loses its outer quotes in cmd.exe and fails (seen in RetroBat 8.4.1).
pub fn launch_command(system_id: &str) -> String {
    format!(
        r#""%HOME%\..\emulators\{}\RUA.exe" --launch -system {system_id} -emulator %EMULATOR% %CONTROLLERSCONFIG% -rom %ROM%"#,
        crate::portable::RUA_DIR
    )
}

/// Renders an add-on's `<system>` entry.
/// Same conventions as RetroBat 8.4's own es_systems.cfg: `~` and `%HOME%` are
/// the `emulationstation` folder, so `..` from there is the RetroBat root.
/// Each emulator is listed the way RetroBat lists its own, so EmulationStation
/// offers the choice per system and per game; the first is the default.
pub fn render_system_entry(manifest: &AddonManifest, system: &SystemSpec) -> String {
    let sys_id = escape_xml(&system.system_id);
    let name = escape_xml(&system.name);
    let exts = manifest
        .retrobat
        .rom_extensions
        .iter()
        .map(|e| escape_xml(e))
        .collect::<Vec<_>>()
        .join(" ");
    let command = escape_xml(&launch_command(&system.system_id));
    let emulators = manifest
        .retrobat
        .emulators
        .iter()
        .enumerate()
        .map(|(i, emu)| {
            let id = escape_xml(&emu.id);
            let default = if i == 0 { r#" default="true""# } else { "" };
            format!(r#"      <emulator name="{id}"><cores><core{default}>{id}</core></cores></emulator>"#)
        })
        .collect::<Vec<_>>()
        .join("\n");
    // Each app has its own entry: there's nothing to choose
    let emulators = if manifest.is_app() { String::new() } else { format!("\n    <emulators>\n{emulators}\n    </emulators>") };

    // As RetroBat lists KODI: a media app, with nothing to scrape
    let is_app = manifest.is_app();
    let maker = if is_app { "\n    <manufacturer>Medias</manufacturer>" } else { "" };
    let platform = if is_app { "ignore" } else { &sys_id };

    format!(
        r#"  <system>
    <name>{sys_id}</name>
    <fullname>{name}</fullname>{maker}
    <path>~\..\roms\{sys_id}</path>
    <extension>{exts}</extension>
    <command>{command}</command>{emulators}
    <platform>{platform}</platform>
    <theme>{sys_id}</theme>
  </system>"#
    )
}

/// `es_systems_<system>.cfg` for one of RetroBat's own systems with the
/// emulators of `addons` in its choices. EmulationStation puts what's in this
/// file in place of the same parts of RetroBat's entry, so it only holds the
/// list of emulators: RetroBat's (`theirs`), then these. RetroBat's stay
/// first, so its default stays the default, and run as they always do; each
/// of these has a command of its own. Files they can't open aren't offered
/// to them.
pub fn extended_system_cfg(system: &str, extensions: &[String], theirs: &str, addons: &[&AddonManifest]) -> String {
    let command = escape_xml(&launch_command(system));
    let mut ours = String::new();
    for m in addons {
        let cannot: Vec<String> = extensions
            .iter()
            .filter(|e| !m.retrobat.rom_extensions.iter().any(|o| o.eq_ignore_ascii_case(e)))
            .map(|e| escape_xml(e))
            .collect();
        let cannot = if cannot.is_empty() { String::new() } else { format!(r#" incompatible_extensions="{}""#, cannot.join(" ")) };
        for e in &m.retrobat.emulators {
            ours += &format!("\n      <emulator name=\"{}\" command=\"{command}\"{cannot} />", escape_xml(&e.id));
        }
    }
    let names = addons.iter().map(|m| escape_xml(&m.name)).collect::<Vec<_>>().join(", ");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         {} RetroBat's {system} system with {names} in its emulator choices:\n     \
         RUA rewrites it when RetroBat's own list changes, and removes it when\n     \
         the add-on is uninstalled. RetroBat's es_systems.cfg is never edited. -->\n\
         <systemList>\n  <system>\n    <name>{system}</name>\n    <emulators>\n      {theirs}{ours}\n    </emulators>\n  </system>\n</systemList>\n",
        crate::retrobat::RUA_MARKER,
    )
}

/// One of `installed` with the apps of the others that share its system, such
/// as Stremio and Nuvio in `medias`: EmulationStation and `RUA.exe --launch`
/// then see one system with all of them, whichever add-on is written. The
/// same for add-ons that extend the same system of RetroBat's.
pub fn with_shared_apps<'a>(manifest: &AddonManifest, installed: impl Iterator<Item = &'a AddonManifest>) -> AddonManifest {
    let mut merged = manifest.clone();
    let extends = manifest.retrobat.extends_system;
    if !manifest.is_app() && !extends {
        return merged;
    }
    let mates: Vec<&AddonManifest> = installed
        .filter(|m| m.is_app() == manifest.is_app() && m.retrobat.extends_system == extends && m.retrobat.system_id.eq_ignore_ascii_case(&manifest.retrobat.system_id))
        .collect();
    if mates.len() > 1 {
        merged.name = mates.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(" and ");
        merged.retrobat.emulators = mates.iter().flat_map(|m| m.retrobat.emulators.clone()).collect();
    }
    merged
}

/// An add-on system's own `es_systems_<system>.cfg`. None for an add-on that
/// fills or extends one of RetroBat's systems.
pub fn generate_system_cfg(manifest: &AddonManifest, system: &SystemSpec) -> Result<Option<String>, GeneratorError> {
    if let Err(err) = manifest.validate() {
        return Err(GeneratorError::InvalidManifest {
            id: manifest.id.clone(),
            reason: err.to_string(),
        });
    }
    if manifest.retrobat.builtin_system || manifest.retrobat.extends_system {
        return Ok(None);
    }
    Ok(Some(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         {} {}: RUA rewrites it on every install and update, and removes it\n     \
         when the add-on is uninstalled. -->\n\
         <systemList>\n{}\n</systemList>\n",
        crate::retrobat::RUA_MARKER,
        escape_xml(&manifest.name),
        render_system_entry(manifest, system)
    )))
}

/// The launch table for an add-on's system, `user\rua\launch\<system>.json`:
/// what `RUA.exe --launch` reads to start the emulator ES picked.
pub fn generate_launch_table(manifest: &AddonManifest, system: &SystemSpec) -> Result<String, GeneratorError> {
    if let Err(err) = manifest.validate() {
        return Err(GeneratorError::InvalidManifest {
            id: manifest.id.clone(),
            reason: err.to_string(),
        });
    }
    let system_id = &system.system_id;
    let table = LaunchTable {
        addon_id: manifest.id.clone(),
        system_id: system_id.clone(),
        version: manifest.version.clone(),
        emulators: manifest
            .retrobat
            .emulators
            .iter()
            .map(|e| LaunchEntry {
                id: e.id.clone(),
                emulator_dir: e.emulator_dir.clone(),
                executable: e.executable.clone(),
                args: e.args.clone(),
                data_dir: e.data_dir.clone(),
                data_subdirs: e.data_subdirs.clone(),
                bios_files: e.bios_files.clone(),
                settings: e.settings.clone(),
                name: e.name.clone(),
                controllers: e.controllers.clone(),
                exit_hotkey: e.exit_hotkey,
                app: e.app.clone(),
            })
            .collect(),
    };
    Ok(serde_json::to_string_pretty(&table).expect("plain data serializes") + "\n")
}

/// Computes an auditable install plan for a single add-on inside a RetroBat 8.x root.
pub fn generate_addon_install_plan(
    paths: &RetroBatPaths,
    manifest: &AddonManifest,
) -> Result<InstallPlan, GeneratorError> {
    if let Err(err) = manifest.validate() {
        return Err(GeneratorError::InvalidManifest {
            id: manifest.id.clone(),
            reason: err.to_string(),
        });
    }

    let system = &manifest.retrobat.system_id;
    let builtin = manifest.retrobat.builtin_system;
    let extends = manifest.retrobat.extends_system;
    let retrobat_has_it = paths.builtin_system_names().iter().any(|n| n.eq_ignore_ascii_case(system));
    let systems = paths.addon_systems(manifest);
    if !builtin && !extends && (systems.is_empty() || (systems.len() == 1 && manifest.retrobat.more_systems.is_empty() && retrobat_has_it)) {
        return Err(GeneratorError::SystemExists {
            id: manifest.id.clone(),
            system: system.clone(),
        });
    }
    if (builtin || extends) && !retrobat_has_it && !paths.builtin_system_names().is_empty() {
        return Err(GeneratorError::NoSuchSystem {
            id: manifest.id.clone(),
            system: system.clone(),
        });
    }

    let emulators = &manifest.retrobat.emulators;
    let emu_dirs: Vec<PathBuf> = emulators.iter().map(|e| paths.emulator_dir(e)).collect();
    let data_dirs = emulators.iter().filter_map(|e| e.data_path()).map(|d| paths.rel(&d));
    // The bios folders the player fills, made so they're easy to find
    let mut bios_dirs: Vec<PathBuf> = Vec::new();
    for b in emulators.iter().flat_map(|e| &e.bios_files) {
        let dir = paths.rel(&b.from);
        if !bios_dirs.contains(&dir) {
            bios_dirs.push(dir);
        }
    }
    let bios_targets: Vec<PathBuf> = emulators
        .iter()
        .flat_map(|e| crate::launch::bios_copies(paths, &e.emulator_dir, &e.bios_files))
        .map(|c| c.to)
        .collect();
    let launch_dir = paths.launch_dir();
    let backup_required = emu_dirs.iter().any(|d| d.exists());

    let mut warnings = manifest.warnings.clone();
    if manifest.retrobat.requires_bios {
        warnings.push(
            "Add-on requires user-supplied BIOS/firmware/keys (RUA never bundles copyrighted files)."
                .to_string(),
        );
    }

    if builtin {
        // RetroBat runs these itself: the emulators go where it expects them
        return Ok(InstallPlan {
            addon_id: manifest.id.clone(),
            system_id: system.clone(),
            version: manifest.version.clone(),
            directories_to_create: emu_dirs
                .iter()
                .cloned()
                .chain([paths.roms_dir(system)])
                .chain(data_dirs)
                .chain(bios_dirs)
                .chain(bios_targets)
                .collect(),
            files_to_write: vec![PlannedFileWrite {
                path: paths.user_rua_dir().join("installed.json"),
                purpose: "RUA's record of what it installed (for updates and uninstalling)".to_string(),
            }],
            backup_required,
            warnings,
        });
    }

    Ok(InstallPlan {
        addon_id: manifest.id.clone(),
        system_id: manifest.retrobat.system_id.clone(),
        version: manifest.version.clone(),
        directories_to_create: emu_dirs
            .iter()
            .cloned()
            .chain(systems.iter().map(|s| paths.roms_dir(&s.system_id)))
            .chain(data_dirs)
            .chain(bios_dirs)
            .chain([launch_dir])
            .collect(),
        files_to_write: systems
            .iter()
            .flat_map(|s| {
                [
                    PlannedFileWrite {
                        path: paths.launch_table(&s.system_id),
                        purpose: "Which program runs each emulator (read by RUA.exe --launch)".to_string(),
                    },
                    PlannedFileWrite {
                        path: paths.system_cfg(&s.system_id),
                        purpose: if extends {
                            "Its place in the system's emulator choices".to_string()
                        } else {
                            "The system for EmulationStation".to_string()
                        },
                    },
                ]
            })
            .collect(),
        backup_required,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Category, EmulatorSpec, RetroBatSpec, SourceSpec, Status};

    fn emulator(id: &str) -> EmulatorSpec {
        EmulatorSpec {
            id: id.into(),
            name: id.to_uppercase(),
            version: "0.1.0".into(),
            source: SourceSpec {
                source_type: "github-release".into(),
                url: None,
                sha256: None,
                repo: Some(format!("example/{id}")),
                asset: Some(format!("{id}-windows-*.zip")),
                prerelease: false,
                host: None,
                download_hosts: Vec::new(),
            },
            emulator_dir: format!("emulators/{id}"),
            executable: format!("{id}.exe"),
            args: vec!["-g".into(), "{rom}".into()],
            data_dir: Some("user".into()),
            data_subdirs: vec!["config".into()],
            data_files: Vec::new(),
            keep: Vec::new(),
            settings: Vec::new(),
            controllers: Some("eden".into()),
            exit_hotkey: false,
            app: None,
            files: Vec::new(),
            bios_files: vec![crate::manifest::BiosFiles {
                from: "bios/switch2".into(),
                files: vec!["prod.keys".into()],
                to: "user/keys".into(),
                mirror: false,
                to_root: false,
                layout: None,
            }],
        }
    }

    fn sample_manifest() -> AddonManifest {
        AddonManifest {
            schema_version: "1.0".into(),
            id: "switch2".into(),
            name: "Switch 2 & Friends".into(),
            category: Category::Emulators,
            subcategory: "emulator".into(),
            version: "0.1.0-nightly".into(),
            status: Status::Experimental,
            description: None,
            retrobat: RetroBatSpec {
                system_id: "switch2".into(),
                system_name: None,
                more_systems: Vec::new(),
                rom_extensions: vec![".nsp".into(), ".xci".into()],
                requires_bios: true,
                bios_hints: vec!["bios/switch2/".into()],
                extends_system: false,
                builtin_system: false,
                emulators: vec![emulator("eglantine"), emulator("lichii")],
            },
            requirements: None,
            warnings: vec!["Experimental build.".into()],
        }
    }

    #[test]
    fn generates_escaped_system_xml() {
        let m = sample_manifest();
        let xml = generate_system_cfg(&m, &m.systems()[0]).expect("xml").expect("a system of its own");
        assert!(xml.contains(crate::retrobat::RUA_MARKER));
        assert!(xml.contains("<fullname>Switch 2 &amp; Friends</fullname>"));
        assert!(xml.contains("<extension>.nsp .xci</extension>"));
        assert!(xml.contains(r"<path>~\..\roms\switch2</path>"));
        // %ROM% unquoted: ES quotes it itself
        assert!(xml.contains(
            r#"<command>&quot;%HOME%\..\emulators\rua\RUA.exe&quot; --launch -system switch2 -emulator %EMULATOR% %CONTROLLERSCONFIG% -rom %ROM%</command>"#
        ));
    }

    #[test]
    fn lists_every_emulator_with_the_first_as_default() {
        let m = sample_manifest();
        let xml = render_system_entry(&m, &m.systems()[0]);
        assert!(xml.contains(r#"<emulator name="eglantine"><cores><core default="true">eglantine</core></cores></emulator>"#));
        assert!(xml.contains(r#"<emulator name="lichii"><cores><core>lichii</core></cores></emulator>"#));
        assert_eq!(xml.matches("default=").count(), 1);
    }

    #[test]
    fn launch_table_has_each_emulator() {
        let table: LaunchTable = {
            let m = sample_manifest();
            serde_json::from_str(&generate_launch_table(&m, &m.systems()[0]).unwrap()).unwrap()
        };
        assert_eq!(table.system_id, "switch2");
        let lichii = &table.emulators[1];
        assert_eq!(lichii.id, "lichii");
        assert_eq!(lichii.emulator_dir, "emulators/lichii");
        assert_eq!(lichii.executable, "lichii.exe");
        assert_eq!(lichii.args, ["-g", "{rom}"]);
        assert_eq!(lichii.data_dir.as_deref(), Some("user"));
    }

    #[test]
    fn several_systems_leave_out_the_ones_already_there() {
        let root = std::env::temp_dir().join(format!("rua-test-many-{}", std::process::id()));
        let es = root.join("emulationstation").join(".emulationstation");
        std::fs::create_dir_all(&es).unwrap();
        std::fs::write(es.join("es_systems_build.cfg"), "<systemList><system><name>typex</name></system></systemList>").unwrap();
        let mut m = sample_manifest();
        m.retrobat.system_id = "typex".into();
        m.retrobat.system_name = Some("Taito Type X".into());
        m.retrobat.more_systems = vec![SystemSpec { system_id: "nesicax".into(), name: "NESiCAxLive".into() }];
        let paths = RetroBatPaths::new(&root);
        let plan = generate_addon_install_plan(&paths, &m);
        let xml = generate_system_cfg(&m, &m.systems()[1]).unwrap().unwrap();
        std::fs::write(es.join("es_systems_other.cfg"), "<systemList><system><name>nesicax</name></system></systemList>").unwrap();
        let none_left = generate_addon_install_plan(&paths, &m);
        std::fs::remove_dir_all(&root).ok();
        let files: Vec<_> = plan.unwrap().files_to_write.into_iter().map(|f| f.path).collect();
        assert_eq!(files, [paths.launch_table("nesicax"), paths.system_cfg("nesicax")]);
        assert!(xml.contains("<fullname>NESiCAxLive</fullname>") && xml.contains("-system nesicax "));
        assert!(matches!(none_left, Err(GeneratorError::SystemExists { .. })));
        m.retrobat.more_systems[0].system_id = "TYPEX".into();
        assert!(m.validate().is_err(), "the same system twice");
    }

    #[test]
    fn refuses_a_system_retrobat_already_has() {
        let root = std::env::temp_dir().join(format!("rua-test-{}", std::process::id()));
        let es = root.join("emulationstation").join(".emulationstation");
        std::fs::create_dir_all(&es).unwrap();
        std::fs::write(es.join("es_systems.cfg"), "<systemList><system><name>switch2</name></system></systemList>").unwrap();
        let err = generate_addon_install_plan(&RetroBatPaths::new(&root), &sample_manifest());
        std::fs::remove_dir_all(&root).ok();
        assert!(matches!(err, Err(GeneratorError::SystemExists { .. })));
    }

    #[test]
    fn install_plan_covers_both_emulators_and_avoids_system_dir() {
        let paths = RetroBatPaths::new("C:/RetroBat");
        let plan = generate_addon_install_plan(&paths, &sample_manifest()).expect("plan");
        for want in ["emulators/eglantine", "emulators/lichii", "emulators/eglantine/user", "emulators/lichii/user", "bios/switch2", "roms/switch2"] {
            assert!(plan.directories_to_create.contains(&paths.rel(want)), "plan lacks {want}");
        }
        for p in &plan.directories_to_create {
            assert!(!p.to_string_lossy().contains("\\system\\"));
            assert!(!p.to_string_lossy().contains("/system/"));
        }
    }
}
