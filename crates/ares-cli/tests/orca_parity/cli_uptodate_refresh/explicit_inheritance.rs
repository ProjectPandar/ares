//! Explicit refresh files resolve inherited system profile values (`OrcaSlicer.cpp:2188-2265,2545-2745`).
use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::artifact_dir;
use crate::{
    load_settings_cli::{banner_normalized, stages_run},
    runner::{OrcaRunner, repo_root},
};

fn ares(root: &Path, dir: &str, resources: &Path, input: &str, argv: &[&str]) -> Output {
    fs::create_dir(root.join(dir)).unwrap();
    Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .arg("slice")
        .arg("--resources-dir")
        .arg(resources)
        .args(argv)
        .arg("-o")
        .arg(root.join(dir).join("plate_1.gcode"))
        .arg(input)
        .output()
        .unwrap()
}

fn native(root: &Path, dir: &str, input: &str, argv: &[&str]) -> Vec<u8> {
    stages_run(
        &OrcaRunner::from_env().unwrap().unwrap(),
        root,
        &[
            ["--slice", "1", "--arrange", "0", "--outputdir", dir].as_slice(),
            argv,
            &[input],
        ]
        .concat(),
    );
    fs::read(root.join(dir).join("plate_1.gcode")).unwrap()
}

fn assert_same_gcode(native: &[u8], actual: &[u8], root: &Path) {
    assert!(
        banner_normalized(native) == banner_normalized(actual),
        "whole G-code differs; {root:?}"
    );
}

#[test]
fn uptodate_settings_resolve_system_profile_inheritance() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let input = "rotated.3mf";
    fs::copy(
        repo_root().join("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"),
        root.join(input),
    )
    .unwrap();
    let resources = repo_root().join("OrcaSlicer/resources");
    let machine = resources.join("profiles/Creality/machine/Creality Ender-3 0.4 nozzle.json");
    let process =
        resources.join("profiles/Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = ["--uptodate", "--uptodate-settings", settings.as_str()];
    let expected = native(root, "native", input, &argv);
    let output = ares(root, "ares", &resources, input, &argv);
    assert!(
        output.status.success(),
        "settings refresh: {}; {root:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_same_gcode(
        &expected,
        &fs::read(root.join("ares/plate_1.gcode")).unwrap(),
        root,
    );
}

#[test]
fn uptodate_filaments_resolve_system_profile_inheritance() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let input = "stock.3mf";
    fs::copy(
        repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"),
        root.join(input),
    )
    .unwrap();
    let resources = repo_root().join("OrcaSlicer/resources");
    let filament = resources.join("profiles/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let argv = [
        "--uptodate",
        "--uptodate-filaments",
        filament.to_str().unwrap(),
    ];
    let expected = native(root, "native-filament", input, &argv);
    let output = ares(root, "ares-filament", &resources, input, &argv);
    assert!(
        output.status.success(),
        "filament refresh: {}; {root:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_same_gcode(
        &expected,
        &fs::read(root.join("ares-filament/plate_1.gcode")).unwrap(),
        root,
    );
}

#[test]
fn uptodate_settings_bbl_thumbnail_and_export_fields() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let input = "bbl-stock.3mf";
    fs::copy(
        repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"),
        root.join(input),
    )
    .unwrap();
    let resources = repo_root().join("OrcaSlicer/resources");
    let machine = resources.join("profiles/BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = resources.join("profiles/BBL/process/0.20mm Standard @BBL X1C.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = ["--uptodate", "--uptodate-settings", settings.as_str()];
    let expected = native(root, "native-bbl", input, &argv);
    let output = ares(root, "ares-bbl", &resources, input, &argv);
    assert!(
        output.status.success(),
        "bbl settings refresh: {}; {root:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_same_gcode(
        &expected,
        &fs::read(root.join("ares-bbl/plate_1.gcode")).unwrap(),
        root,
    );
}

fn staged_ares(root: &Path) -> PathBuf {
    let install = root.join("install");
    fs::create_dir_all(install.join("bin")).unwrap();
    let bin = install.join("bin/ares");
    fs::hard_link(env!("CARGO_BIN_EXE_ares"), &bin).unwrap();
    symlink(
        repo_root().join("OrcaSlicer/resources"),
        install.join("resources"),
    )
    .unwrap();
    bin
}

fn export_settings(root: &Path, bin: &Path, dir: &str, input: &str, argv: &[&str]) -> Value {
    fs::create_dir(root.join(dir)).unwrap();
    let output = Command::new(bin)
        .current_dir(root.join(dir))
        .args(argv)
        .arg("--export-settings")
        .arg("out.json")
        .arg(root.join(input))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "export {dir}: {}; {root:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&fs::read(root.join(dir).join("out.json")).unwrap()).unwrap()
}

#[test]
fn uptodate_explicit_refresh_matches_export_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = &artifact_dir();
    let resources = repo_root().join("OrcaSlicer/resources");
    let ares_bin = staged_ares(root);
    let native_run = |dir: &str, input: &str, argv: &[&str]| {
        fs::create_dir(root.join(dir)).unwrap();
        let out = format!("{dir}/out.json");
        stages_run(
            &runner,
            root,
            &[argv, &["--export-settings", out.as_str(), input]].concat(),
        );
        serde_json::from_slice::<Value>(&fs::read(root.join(dir).join("out.json")).unwrap())
            .unwrap()
    };

    fs::copy(
        repo_root().join("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"),
        root.join("settings.3mf"),
    )
    .unwrap();
    let machine = resources.join("profiles/Creality/machine/Creality Ender-3 0.4 nozzle.json");
    let process =
        resources.join("profiles/Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let settings_argv = ["--uptodate", "--uptodate-settings", settings.as_str()];
    let native_settings = native_run("native-settings-export", "settings.3mf", &settings_argv);
    let ares_settings = export_settings(
        root,
        &ares_bin,
        "ares-settings-export",
        "settings.3mf",
        &settings_argv,
    );
    assert_eq!(native_settings, ares_settings, "settings export; {root:?}");

    fs::copy(
        repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"),
        root.join("filament.3mf"),
    )
    .unwrap();
    let filament = resources.join("profiles/BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let filament_argv = [
        "--uptodate",
        "--uptodate-filaments",
        filament.to_str().unwrap(),
    ];
    let native_filament = native_run("native-filament-export", "filament.3mf", &filament_argv);
    let ares_filament = export_settings(
        root,
        &ares_bin,
        "ares-filament-export",
        "filament.3mf",
        &filament_argv,
    );
    assert_eq!(native_filament, ares_filament, "filament export; {root:?}");
}
