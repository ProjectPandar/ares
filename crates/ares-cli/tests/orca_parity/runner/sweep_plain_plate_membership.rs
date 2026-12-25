#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:4699,5715-5812` and `PartPlate.cpp:7490-7537,8690`:
//! `plate_data_src` gate, geometric plate reload, and CLI tower sizing
//! (spec: docs/architecture/plain-3mf-plate-membership.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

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
    let fixture = super::repo_root().join("tests/parity/plain-plate-membership");
    run_case(
        "sweep-plain-plate-alone-",
        vec![fixture.join("plain-two-plates.3mf").into_os_string()],
        &runner,
    );
}

#[test]
fn plain_two_plate_3mf_then_no_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = super::repo_root().join("tests/parity/plain-plate-membership");
    run_case(
        "sweep-plain-plate-then-no-plate-",
        vec![
            fixture.join("plain-two-plates.3mf").into_os_string(),
            fixture.join("plain-no-plate.3mf").into_os_string(),
        ],
        &runner,
    );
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

// `PartPlate.cpp:3284-3296`: the tower counts printable objects, also those partly outside.
fn compare_tower_count(prefix: &str, file: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let inputs = vec![
        repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl")
            .into_os_string(),
        repo.join("tests/parity/plain-plate-membership")
            .join(file)
            .into_os_string(),
    ];
    run_case(prefix, inputs, &runner);
}

#[test]
fn plain_3mf_object_that_is_not_printable_leaves_the_tower_count() {
    compare_tower_count("sweep-plain-not-printable-", "plain-not-printable.3mf");
}

#[test]
fn plain_3mf_object_partly_outside_stays_in_the_tower_count() {
    compare_tower_count("sweep-plain-partly-outside-", "plain-partly-outside.3mf");
}
