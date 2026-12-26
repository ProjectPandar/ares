#![cfg(target_os = "linux")]

//! Last-digit parity cases: `Print::apply` float default `EPSILON` tolerance
//! (`Config.hpp:856-862,985-995`) and Arachne infill wall overlap truncation
//! (`PerimeterGenerator.cpp:3117-3135`).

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

// `Config.hpp:856-862,985-995`: `Print::apply` keeps the default of a scalar or nullable float
// option that differs from it by less than `EPSILON`; `filament_diameter` compares exactly.
#[test]
fn options_near_their_defaults_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let parity = super::repo_root().join("tests/parity");
    let fixture = parity.join("last-digit-differences");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(format!(
            "{};{}",
            parity
                .join("direct-stl-process-compatibility/machine.json")
                .display(),
            fixture.join("near-default-process.json").display()
        )),
        OsString::from("--load-filaments"),
        fixture.join("near-default-filament.json").into_os_string(),
        parity.join("cube10.stl").into_os_string(),
    ];
    run_case("sweep-near-default-options-", argv, &runner);
}

// `PerimeterGenerator.cpp:3117-3135`: the wall overlap truncates after a round trip through
// millimetres, which loses one unit for this spacing.
#[test]
fn infill_wall_overlap_truncates_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let parity = super::repo_root().join("tests/parity");
    let profiles = parity.join("direct-stl-process-compatibility");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        OsString::from(format!(
            "{};{}",
            profiles.join("machine.json").display(),
            parity
                .join("last-digit-differences/overlap-process.json")
                .display()
        )),
        OsString::from("--load-filaments"),
        profiles.join("filament.json").into_os_string(),
        OsString::from("--arrange"),
        OsString::from("1"),
        parity.join("cube10.stl").into_os_string(),
    ];
    run_case("sweep-overlap-truncation-", argv, &runner);
}
