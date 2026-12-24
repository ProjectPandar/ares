//! Plain 3MF with machine+process presets and no filament files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const TINY: &[u8] = include_bytes!("../../../../../tests/parity/convert-unit-inputs/tiny.3mf");
const SAVED: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const MACHINE: &str =
    include_str!("../../../../../tests/parity/direct-stl-process-compatibility/machine.json");
const PROCESS: &str =
    include_str!("../../../../../tests/parity/direct-stl-process-compatibility/process.json");

fn machine_without_default() -> String {
    let mut value: Value = serde_json::from_str(MACHINE).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .remove("default_filament_profile");
    value.to_string()
}

fn incompatible_process() -> String {
    let mut value: Value = serde_json::from_str(PROCESS).unwrap();
    value["compatible_printers"] = serde_json::json!(["No Such Machine"]);
    value.to_string()
}

fn run_case(
    label: &str,
    flags: &[&str],
    (machine, process): (&str, &str),
    input: (&str, &[u8]),
    compare_settings: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-convert-unit-settings-only-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = root.join("presets");
    fs::create_dir_all(&presets).unwrap();
    let machine_path = presets.join("machine.json");
    let process_path = presets.join("process.json");
    fs::write(&machine_path, machine).unwrap();
    fs::write(&process_path, process).unwrap();
    let load_settings = format!("{};{}", machine_path.display(), process_path.display());
    let mut argv = vec!["--debug".to_owned(), "0".to_owned()];
    argv.extend(flags.iter().map(|flag| (*flag).to_owned()));
    argv.extend([
        "--load-settings".to_owned(),
        load_settings,
        input.0.to_owned(),
    ]);
    let argv_ref: Vec<&str> = argv.iter().map(String::as_str).collect();
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("tiny.3mf"), TINY).unwrap();
        fs::write(cwd.join("saved.3mf"), SAVED).unwrap();
        let _ = crate::case_support::invoke_cli(bin, &cwd, &argv_ref);
        cwd
    };
    let native_cwd = run(runner.bin(), "native");
    let ares_cwd = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(
        fs::read(root.join("ares/exit")).unwrap(),
        fs::read(root.join("native/exit")).unwrap(),
        "exit code: {context}"
    );
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    assert_eq!(
        crate::case_support::cli_inventory(&ares_cwd),
        crate::case_support::cli_inventory(&native_cwd),
        "inventory: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native), Some(ares)) => {
            compare_ordered_bytes_generator_only(&native, &ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
    if compare_settings {
        assert_eq!(
            fs::read(ares_cwd.join("out/s.json")).ok(),
            fs::read(native_cwd.join("out/s.json")).ok(),
            "settings: {context}"
        );
    }
}

#[test]
fn plain_3mf_settings_only_convert_unit_matches_native() {
    run_case(
        "slice-cu",
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--convert-unit",
        ],
        (MACHINE, PROCESS),
        ("tiny.3mf", TINY),
        false,
    );
}

#[test]
fn plain_3mf_settings_only_without_convert_unit_matches_native() {
    run_case(
        "slice-nocu",
        &["--slice", "1", "--arrange", "1", "--outputdir", "out"],
        (MACHINE, PROCESS),
        ("tiny.3mf", TINY),
        false,
    );
}

#[test]
fn plain_3mf_settings_only_export_settings_without_slice_matches_native() {
    run_case(
        "export-settings",
        &["--export-settings", "out/s.json", "--convert-unit"],
        (MACHINE, PROCESS),
        ("tiny.3mf", TINY),
        true,
    );
}

#[test]
fn plain_3mf_settings_only_incompatible_process_matches_native() {
    run_case(
        "incompatible-process",
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--convert-unit",
        ],
        (MACHINE, &incompatible_process()),
        ("tiny.3mf", TINY),
        false,
    );
}

#[test]
fn plain_3mf_settings_only_machine_without_default_filament_matches_native() {
    run_case(
        "machine-no-default",
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--convert-unit",
        ],
        (&machine_without_default(), PROCESS),
        ("tiny.3mf", TINY),
        false,
    );
}

#[test]
fn plain_3mf_settings_only_embedded_filaments_match_native() {
    for (label, flags) in [
        (
            "embedded-cu",
            &[
                "--slice",
                "1",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "--convert-unit",
            ][..],
        ),
        (
            "embedded-nocu",
            &["--slice", "1", "--arrange", "1", "--outputdir", "out"][..],
        ),
    ] {
        run_case(
            label,
            flags,
            (MACHINE, PROCESS),
            ("saved.3mf", SAVED),
            false,
        );
    }
}
