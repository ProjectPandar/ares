//! CLI overrides on a saved multi-variant project keep their typed length:
//! load-time layout runs at load only, the CLI merge replaces the vector,
//! and the slice-time gather reads per-filament slot indices with a
//! first-value fallback (OrcaSlicer.cpp:4168,4226; PrintConfig.cpp:10099,
//! 11836-11855; PrintApply.cpp:1426-1456). Spec:
//! docs/architecture/cli-override-filament-variant-order.md.

use std::fs;

use sha2::{Digest, Sha256};

use crate::load_settings_cli::{banner_normalized, stages_run};
use crate::runner::stages::{self, Stage};

const INPUT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/remaining-filament-variants/distinct.3mf"
));
const INPUT_SHA256: &str = "6160c4189456184da68af273937e448f210a06719ade2059cb92f4e7da133aeb";

#[test]
fn saved_multi_variant_omission_matches_native() {
    run_case(&[], "; filament_flow_ratio = 0.98,0.98");
}

#[test]
fn saved_multi_variant_retraction_single_matches_native() {
    run_case(
        &["--filament-retraction-length=1.9"],
        "; filament_retraction_length = 1.9,1.9",
    );
}

#[test]
fn saved_multi_variant_retraction_list2_matches_native() {
    run_case(
        &["--filament-retraction-length=1.9,2.9"],
        "; filament_retraction_length = 2.9,1.9",
    );
}

#[test]
fn saved_multi_variant_retraction_list3_matches_native() {
    run_case(
        &["--filament-retraction-length=1.9,2.9,3.9"],
        "; filament_retraction_length = 2.9,1.9",
    );
}

#[test]
fn saved_multi_variant_retraction_list4_matches_native() {
    run_case(
        &["--filament-retraction-length=1.9,2.9,3.9,4.9"],
        "; filament_retraction_length = 2.9,4.9",
    );
}

#[test]
fn saved_multi_variant_nozzle_temperature_list2_matches_native() {
    run_case(
        &["--nozzle-temperature=211,222"],
        "; nozzle_temperature = 222,211",
    );
}

#[test]
fn saved_multi_variant_flow_ratio_list2_matches_native() {
    run_case(
        &["--filament-flow-ratio=1.11,1.22"],
        "; filament_flow_ratio = 1.22,1.11",
    );
}

#[test]
fn saved_multi_variant_outer_wall_single_matches_native() {
    run_case(&["--outer-wall-speed=61"], "; outer_wall_speed = 61");
}

#[test]
fn saved_multi_variant_outer_wall_list2_matches_native() {
    run_case(&["--outer-wall-speed=61,72"], "; outer_wall_speed = 72");
}

fn run_case(extra: &[&str], expected_footer: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("saved-multi-variant-override-order-")
        .tempdir()
        .unwrap()
        .keep();
    let digest = Sha256::digest(INPUT)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(digest, INPUT_SHA256, "frozen resave source distinct.3mf");
    fs::write(directory.join("input.3mf"), INPUT).unwrap();

    // Native re-saves the tracked input, so both binaries slice the
    // Native-current embedded project (OrcaSlicer.cpp:4168 applies direct
    // options after the loaded project config).
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "saved.3mf",
            "--arrange",
            "0",
            "input.3mf",
        ]
        .map(str::to_owned),
        Stage::Export,
        &directory,
    )
    .unwrap();

    let mut native_argv: Vec<&str> = vec![
        "--debug",
        "0",
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "native-output",
    ];
    native_argv.extend(extra.iter().copied());
    native_argv.push("saved.3mf");
    stages_run(&runner, &directory, &native_argv);
    let native = fs::read(directory.join("native-output/plate_1.gcode")).unwrap();
    assert!(
        native
            .split(|byte| *byte == b'\n')
            .any(|line| line == expected_footer.as_bytes()),
        "Native did not emit {expected_footer:?}; artifacts {}",
        directory.display(),
    );

    let mut ares_argv: Vec<&str> = vec![
        "--slice",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "ares-output",
    ];
    ares_argv.extend(extra.iter().copied());
    ares_argv.push("saved.3mf");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&directory)
        .args(&ares_argv)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected the saved multi-variant argv {extra:?}:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares-output/plate_1.gcode")).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "saved multi-variant whole-file divergence for {extra:?}; artifacts {}",
        directory.display(),
    );
}
