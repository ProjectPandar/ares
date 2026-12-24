#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:4699,5715-5812` and `PartPlate.cpp:7490-7537,8690`:
//! `plate_data_src` gate, geometric plate reload, and CLI tower sizing
//! (spec: docs/architecture/plain-3mf-plate-membership.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};
use crate::{case_support::cli_run as run, native_wall_clock::result_comparison_bytes};

fn argv(repo: &Path, fixture: &Path, inputs: Vec<OsString>) -> Vec<OsString> {
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let settings = format!(
        "{};{}",
        profiles
            .join("Prusa/machine/Prusa MK4S 0.4 nozzle.json")
            .display(),
        fixture.join("process.json").display()
    );
    let filament = profiles.join("Prusa/filament/Generic PLA @Prusa MK4S.json");
    let filaments = format!("{};{}", filament.display(), filament.display());
    let mut result = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        OsString::from(filaments),
        OsString::from("--arrange"),
        OsString::from("1"),
    ];
    result.extend(inputs);
    result
}

fn run_case(prefix: &str, inputs: Vec<OsString>, runner: &OrcaRunner) {
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/plain-plate-membership");
    compare_cli(Path::new(&root), &argv(&repo, &fixture, inputs), runner);
}

#[test]
fn plain_two_plate_3mf_plate_membership_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/plain-plate-membership");
    let inputs = vec![
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        fixture.join("plain-two-plates.3mf").into_os_string(),
    ];
    run_case("sweep-plain-plate-membership-", inputs, &runner);
}

#[test]
fn plain_two_plate_3mf_alone_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-plain-plate-alone-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let root = Path::new(&root);
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/plain-plate-membership");
    let argv = argv(
        &repo,
        &fixture,
        vec![fixture.join("plain-two-plates.3mf").into_os_string()],
    );
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0));
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(
        result_comparison_bytes(&std::fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&std::fs::read(root.join("native/cwd/out/result.json")).unwrap())
    );
    let tower = |side: &str| {
        std::fs::read_to_string(root.join(side).join("cwd/out/plate_1.gcode"))
            .unwrap()
            .lines()
            .filter(|line| line.starts_with("; wipe_tower_x") || line.starts_with("; wipe_tower_y"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(tower("ares"), tower("native"));
}

#[test]
fn plain_two_plate_3mf_moved_125_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/plain-plate-membership");
    let inputs = vec![
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        fixture
            .join("plain-two-plates-moved-125.3mf")
            .into_os_string(),
    ];
    run_case("sweep-plain-plate-moved-125-", inputs, &runner);
}

#[test]
fn plain_two_plate_3mf_moved_5000_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/plain-plate-membership");
    let inputs = vec![
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        fixture
            .join("plain-two-plates-moved-5000.3mf")
            .into_os_string(),
    ];
    run_case("sweep-plain-plate-moved-5000-", inputs, &runner);
}
