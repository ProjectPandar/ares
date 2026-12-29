//! Split assembly item updates against the 2.5.5 model probe.

use std::{fs, path::PathBuf, process::Command};

use ares_core::{ConfigOverrides, PlaterSession};

#[path = "../../../../crates/ares-core/tests/split_painting_support.rs"]
mod support;
use support::{assemble_groups, assert_assemblies_match};

const ASSEMBLY: &[u8] =
    include_bytes!("../../../../tests/parity/split-painting/assembly-two-shells.3mf");

#[test]
fn split_assembly_matches_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_SPLIT_PAINTING_BIN").map(PathBuf::from) else {
        eprintln!(
            "SKIPPED: ARES_ORCA_SPLIT_PAINTING_BIN is unset; split assembly probe not executed"
        );
        return;
    };
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::runner::repo_root().join("OrcaSlicer/resources"));
    for (mode, objects) in [("objects", true), ("parts", false)] {
        check_assembly_case(&probe, &resources, mode, objects);
    }
}

fn check_assembly_case(
    probe: &std::path::Path,
    resources: &std::path::Path,
    mode: &str,
    objects: bool,
) {
    let root = tempfile::Builder::new()
        .prefix("split-assembly-probe-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, ASSEMBLY).unwrap();
    let data = root.join("data");
    fs::create_dir_all(&data).unwrap();
    let out = root.join("native.3mf");
    let manifest = root.join("manifest.json");
    let output = Command::new(probe)
        .args([mode, "1"])
        .arg(&input)
        .arg(resources)
        .arg(&data)
        .arg(&out)
        .arg(&manifest)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "assembly {mode}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let native_saved = fs::read(&out).unwrap();
    let mut session = PlaterSession::load(ASSEMBLY.to_vec()).unwrap();
    if objects {
        session
            .split_to_objects_with_painting(0, false, true)
            .unwrap();
    } else {
        session.split_to_parts_with_painting(0, 0, true).unwrap();
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_assemblies_match(
        &assemble_groups(&saved),
        &assemble_groups(&native_saved),
        mode,
    );
}
