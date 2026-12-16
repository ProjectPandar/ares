//! Direct print options on the `--load-settings` saved-slice route
//! (specs: docs/architecture/cli-direct-print-config-overrides.md,
//! "Print-option admission on the preset-replacement saved slice route",
//! docs/architecture/cli-read-cli-legacy-split.md).

use std::fs;

use sha2::{Digest, Sha256};

use super::load_settings_3mf_fixture;
use crate::load_settings_cli::{banner_normalized, stages_run};
use crate::runner::stages::{self, Stage};

#[path = "load_settings_3mf_print_options/legacy_scalar.rs"]
mod legacy_scalar;

const INPUT_SHA256: &str = "7950914db476139a458ea87704ee4558a06438689768e47794b78bd4b0838798";

#[test]
fn load_settings_saved_slice_omission_matches_native() {
    run_case(&[], "; layer_height = 0.2");
}

#[test]
fn load_settings_saved_slice_float_print_option_matches_native() {
    run_case(&["--layer-height=0.3"], "; layer_height = 0.3");
}

#[test]
fn load_settings_saved_slice_enum_print_option_matches_native() {
    run_case(&["--extruder-type=Bowden"], "; extruder_type = Bowden");
}

#[test]
fn load_settings_saved_slice_strings_print_option_matches_native() {
    run_case(&["--filament-type=PETG"], "; filament_type = PETG");
}

#[test]
fn load_settings_saved_slice_trailing_comma_percent_print_option_matches_native() {
    run_case(&["--filament-shrink=99.5%,"], "; filament_shrink = 99.5%");
}

#[test]
fn load_settings_saved_slice_point_print_option_matches_native() {
    run_case(
        &["--best-object-pos=0.5x0.5"],
        "; best_object_pos = 0.5,0.5",
    );
}

#[test]
fn load_settings_saved_slice_nullable_float_print_option_matches_native() {
    run_case(&["--bridge-speed=30"], "; bridge_speed = 30");
}

#[test]
fn load_settings_saved_slice_nullable_percent_print_option_matches_native() {
    run_case(
        &["--filament-ironing-flow=85%"],
        "; filament_ironing_flow = 85%",
    );
}

#[test]
fn load_settings_saved_slice_bool_print_option_matches_native() {
    run_case(&["--gcode-comments=1"], "; gcode_comments = 1");
}

#[test]
fn load_settings_saved_slice_obsolete_bool_print_option_matches_native() {
    run_case(
        &["--tree-support-with-infill=1"],
        "; tree_support_with_infill = 1",
    );
}

#[test]
fn load_settings_saved_slice_obsolete_bool_false_print_option_matches_native() {
    run_case(
        &["--tree-support-with-infill=0"],
        "; tree_support_with_infill = 0",
    );
}

#[test]
fn load_settings_saved_slice_obsolete_bool_bare_print_option_matches_native() {
    run_case(
        &["--tree-support-with-infill"],
        "; tree_support_with_infill = 1",
    );
}

#[test]
fn load_settings_saved_slice_obsolete_bool_with_scalar_print_option_matches_native() {
    run_case(
        &["--layer-height=0.25", "--tree-support-with-infill=1"],
        "; tree_support_with_infill = 1",
    );
}

#[test]
fn load_settings_saved_slice_legacy_string_vector_spelling_matches_native() {
    run_case(&["--filament-type=ASA-Aero"], "; filament_type = ASA-Aero");
}

fn run_case(extra: &[&str], expected_footer: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("load-settings-3mf-print-options-")
        .tempdir()
        .unwrap()
        .keep();
    for name in ["machine.json", "process.json", "compatible-filament-0.json"] {
        fs::copy(load_settings_3mf_fixture(name), directory.join(name)).unwrap();
    }
    let input = load_settings_3mf_fixture("compatible-input.3mf");
    let digest = Sha256::digest(fs::read(&input).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        digest,
        INPUT_SHA256,
        "frozen resave source {}",
        input.display()
    );
    fs::copy(&input, directory.join("input.3mf")).unwrap();

    // Native re-saves the tracked input with the same preset files the
    // slice below loads, so both binaries slice the Native-current
    // embedded project (OrcaSlicer.cpp:4168 applies direct options after
    // the loaded presets).
    let load_settings = "machine.json;process.json";
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "saved.3mf",
            "--load-settings",
            load_settings,
            "--load-filaments",
            "compatible-filament-0.json",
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
        "1",
        "--load-settings",
        load_settings,
        "--load-filaments",
        "compatible-filament-0.json",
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
        "1",
        "--load-settings",
        load_settings,
        "--load-filaments",
        "compatible-filament-0.json",
        "--arrange",
        "0",
        "--outputdir",
        "ares-output",
    ];
    ares_argv.extend(extra.iter().copied());
    ares_argv.push("saved.3mf");
    let output = crate::runner::application::cli_command()
        .current_dir(&directory)
        .args(&ares_argv)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ares rejected the load-settings saved-slice argv {extra:?}:\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let ares = fs::read(directory.join("ares-output/plate_1.gcode")).unwrap();
    assert_eq!(
        banner_normalized(&native),
        banner_normalized(&ares),
        "load-settings saved-slice whole-file divergence for {extra:?}; artifacts {}",
        directory.display(),
    );
}
