#![cfg(target_os = "linux")]

//! `SkeletalTrapezoidation.cpp:1129,1165` float transition rest
//! (spec: docs/architecture/arachne-transition-end-float-rest.md).

use std::{ffi::OsString, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

fn run_case(root_prefix: &str, argv: Vec<OsString>, runner: &OrcaRunner) {
    let root = tempfile::Builder::new()
        .prefix(root_prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    compare_cli(Path::new(&root), &argv, runner);
}

#[test]
fn ksr_arachne_transition_widths_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let fixture = repo.join("tests/parity/last-digit-differences");
    let settings = format!(
        "{};{}",
        profiles
            .join("Prusa/machine/Prusa MK4S 0.4 nozzle.json")
            .display(),
        fixture.join("process.json").display()
    );
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        profiles
            .join("Prusa/filament/Generic PLA @Prusa MK4S.json")
            .into_os_string(),
        OsString::from("--arrange"),
        OsString::from("1"),
        fixture.join("ksr_fdmtest_v4.drc").into_os_string(),
    ];
    run_case("sweep-ksr-transition-width-", argv, &runner);
}

#[test]
fn stanford_bunny_arachne_transition_widths_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/last-digit-differences");
    let pc = repo.join("tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        pc.join("machine.json").display(),
        pc.join("process.json").display()
    );
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(settings),
        OsString::from("--load-filaments"),
        pc.join("filament.json").into_os_string(),
        OsString::from("--arrange"),
        OsString::from("1"),
        repo.join("tests/parity/cube10.stl").into_os_string(),
        fixture.join("Stanford_Bunny.drc").into_os_string(),
    ];
    run_case("sweep-bunny-transition-width-", argv, &runner);
}

// `GCode.cpp:10868-10870`: a tool change lifts even when the filament does not retract.
#[test]
fn tool_change_lift_without_retraction_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        super::repo_root()
            .join("tests/parity/last-digit-differences/tower-zero-retraction.3mf")
            .into_os_string(),
    ];
    run_case("sweep-zero-retraction-", argv, &runner);
}
