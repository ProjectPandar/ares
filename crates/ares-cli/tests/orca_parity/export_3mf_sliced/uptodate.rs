use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{GCODE, compare_sliced_archives, invoke, read_members, write_saved_input};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

const ARCHIVE: &str = "exported.3mf";
const FLAT: &[&str] = &["--uptodate-filaments", "refresh.json"];

#[path = "uptodate/settings.rs"]
mod settings;

#[test]
fn omission_keeps_saved_settings() {
    run(&[], "1.27", "1");
}

#[test]
fn filament_list_alone_keeps_saved_settings() {
    run(FLAT, "1.27", "1");
}

#[test]
fn uptodate_refreshes_before_slicing_and_export() {
    run(&["--uptodate"], "1.27", "0.98");
}

#[test]
fn uptodate_uses_flat_filament_before_slicing_and_export() {
    run(&[&["--uptodate"], FLAT].concat(), "1.67", "1");
}

fn run(flags: &[&str], density: &str, flow: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let filament = flat_filament(&source);
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        fs::copy(source.join("saved.3mf"), cwd.join("saved.3mf")).unwrap();
        fs::write(cwd.join("refresh.json"), &filament).unwrap();
    }
    let argv = [
        ["--debug", "0", "--slice", "1", "--export-3mf", ARCHIVE].as_slice(),
        flags,
        &["saved.3mf"],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &native, &argv), Some(0), "{root:?}");
    assert_effective_settings(&native.join(ARCHIVE), density, flow);

    assert_eq!(
        invoke(&installed_ares(root), &ares, &argv),
        Some(0),
        "{root:?}"
    );
    assert_effective_settings(&ares.join(ARCHIVE), density, flow);

    assert_eq!(report(&native), report(&ares), "{root:?}");
    compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
}

fn flat_filament(source: &Path) -> Vec<u8> {
    let mut filament: Value =
        serde_json::from_slice(&fs::read(source.join("filament.json")).unwrap()).unwrap();
    assert_eq!(filament["filament_density"], json!(["1.27"]));
    filament["filament_density"] = json!(["1.67"]);
    if filament.get("filament_extruder_variant").is_none() {
        filament["filament_extruder_variant"] = json!(["Direct Drive Standard"]);
    }
    serde_json::to_vec(&filament).unwrap()
}

pub(super) fn installed_ares(root: &Path) -> PathBuf {
    let install = root.join("install");
    fs::create_dir_all(install.join("bin")).unwrap();
    symlink(
        repo_root().join("OrcaSlicer/resources"),
        install.join("resources"),
    )
    .unwrap();
    let binary = install.join("bin/ares");
    fs::copy(env!("CARGO_BIN_EXE_ares"), &binary).unwrap();
    binary
}

pub(super) fn report(cwd: &Path) -> Vec<u8> {
    result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap())
}

fn assert_effective_settings(archive: &Path, density: &str, flow: &str) {
    let members = read_members(archive);
    let member = |name| {
        &members
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .bytes
    };
    let settings: Value =
        serde_json::from_slice(member("Metadata/project_settings.config")).unwrap();
    let gcode = std::str::from_utf8(member(GCODE)).unwrap();
    for (key, expected) in [("filament_density", density), ("filament_flow_ratio", flow)] {
        assert_eq!(settings[key], json!([expected]), "{key} in {archive:?}");
        let line = format!("; {key} = {expected}");
        assert!(
            gcode.lines().any(|actual| actual == line),
            "missing {line:?} in {archive:?}"
        );
    }
}
