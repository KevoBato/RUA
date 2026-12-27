//! Checks RUA against a real RetroBat install. Read-only: nothing is written.
//! Skipped unless RUA_TEST_RETROBAT names the install folder:
//!
//!   $env:RUA_TEST_RETROBAT = "C:\RetroBat"; cargo test --test real_retrobat -- --nocapture

use std::path::PathBuf;

use rua_core::commands::{detect_retrobat_install, list_bundled_manifests};
use rua_core::generator::{generate_addon_install_plan, generate_system_cfg};
use rua_core::retrobat::RetroBatPaths;

fn root() -> Option<PathBuf> {
    std::env::var_os("RUA_TEST_RETROBAT").map(PathBuf::from)
}

#[test]
fn detects_the_install() {
    let Some(root) = root() else { return };
    assert!(
        detect_retrobat_install(root.display().to_string()),
        "no RetroBat at {}",
        root.display()
    );
}

#[test]
fn plan_stays_out_of_system_and_matches_the_layout() {
    let Some(root) = root() else { return };
    let paths = RetroBatPaths::new(&root);

    // The folders RUA builds on are RetroBat's own
    for dir in ["emulators", "roms", "saves", "bios", "user", "emulationstation/.emulationstation"] {
        assert!(root.join(dir).is_dir(), "RetroBat has no {dir} folder");
    }
    // Its own es_systems.cfg sits where RUA puts each system's file
    let es_dir = paths.es_dir();
    assert!(es_dir.join("es_systems.cfg").is_file(), "no es_systems.cfg in {}", es_dir.display());

    // RUA reads RetroBat's own system names, to never replace one
    let builtin = paths.builtin_system_names();
    assert!(builtin.iter().any(|n| n == "xbox"), "couldn't read RetroBat's systems");
    println!("RetroBat defines {} systems", builtin.len());

    let system = root.join("system");
    for m in list_bundled_manifests() {
        let plan = generate_addon_install_plan(&paths, &m).expect("plan");
        let touched = plan
            .directories_to_create
            .iter()
            .chain(plan.files_to_write.iter().map(|f| &f.path));
        for p in touched {
            assert!(p.starts_with(&root), "{} is outside RetroBat", p.display());
            assert!(!p.starts_with(&system), "{} is inside system\\", p.display());
        }
        println!("{}: {:#?}", m.id, plan);
    }
    for m in list_bundled_manifests() {
        for system in m.systems() {
            if let Some(xml) = generate_system_cfg(&m, &system).expect("xml") {
                println!("{xml}");
            }
        }
    }
}
