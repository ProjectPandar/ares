use std::{fs, path::Path};

use serde_json::Value;

use super::{inventory, saved_template::artifact_dir};
use crate::{
    case_support::invoke_cli,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

struct Refusal {
    project: &'static str,
    options: &'static [&'static str],
    code: i32,
}

const WIDTH: Refusal = Refusal {
    project: "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf",
    options: &["--bridge-line-width", "50%"],
    code: -51,
};
const BED: Refusal = Refusal {
    project: "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
    options: &["--curr-bed-type", "Engineering Plate"],
    code: -61,
};
const MIXED: Refusal = Refusal {
    project: "tests/parity/validation/allow-mix-temp/mixed.3mf",
    options: &[],
    code: -62,
};
const SEQUENTIAL: Refusal = Refusal {
    project: "tests/parity/validation/sequential-clearance/close.3mf",
    options: &[],
    code: -63,
};
const LAYERED: Refusal = Refusal {
    project: BED.project,
    options: &[
        "--bed-exclude-area",
        "90x90,136x90,136x136,90x136",
        "--arrange",
        "0",
    ],
    code: -64,
};

#[test]
fn selected_plate_bridge_width_no_check_report_matches_native() {
    compare(WIDTH, "1", &[]);
}

#[test]
fn all_plates_bridge_width_no_check_report_matches_native() {
    compare(WIDTH, "0", &[]);
}

#[test]
fn selected_plate_bed_type_no_check_report_matches_native() {
    compare(BED, "1", &[]);
}

#[test]
fn all_plates_bed_type_no_check_report_matches_native() {
    compare(BED, "0", &[]);
}

#[test]
fn selected_plate_temperature_no_check_report_matches_native() {
    compare(MIXED, "1", &[]);
}

#[test]
fn all_plates_temperature_no_check_report_matches_native() {
    compare(MIXED, "0", &[]);
}

#[test]
fn selected_plate_sequential_no_check_report_matches_native() {
    compare(SEQUENTIAL, "1", &[]);
}

#[test]
fn all_plates_sequential_no_check_report_matches_native() {
    compare(SEQUENTIAL, "0", &[]);
}

#[test]
fn selected_plate_layered_no_check_report_matches_native() {
    compare(LAYERED, "1", &[]);
}

#[test]
fn all_plates_layered_no_check_report_matches_native() {
    compare(LAYERED, "0", &[]);
}

#[test]
fn sliced_archive_sequential_no_check_report_matches_native() {
    compare(SEQUENTIAL, "1", &["--export-3mf", "stopped.3mf"]);
}

fn compare(case: Refusal, selection: &str, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("no-check-validation-");
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    let project = repo_root().join(case.project);
    let save = ["--export-3mf", "saved.3mf", project.to_str().unwrap()];
    assert_eq!(
        invoke_cli(runner.bin(), &source, &save),
        Some(0),
        "{root:?}"
    );
    let saved = source.join("saved.3mf");
    let input = fs::read(&saved).unwrap();
    let mut argv = vec!["--no-check", "--slice", selection, "--outputdir", "out"];
    argv.extend_from_slice(case.options);
    argv.extend_from_slice(extra);
    argv.push(saved.to_str().unwrap());

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        fs::create_dir(cwd.join("out")).unwrap();
        assert_eq!(
            invoke_cli(bin, cwd, &argv),
            Some(256 + case.code),
            "{cwd:?}"
        );
        assert_eq!(fs::read(&saved).unwrap(), input, "{cwd:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("ares").join(channel)).unwrap(),
            fs::read(root.join("native").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    let native_report_bytes = fs::read(native.join("out/result.json")).unwrap();
    let native_report: Value = serde_json::from_slice(&native_report_bytes).unwrap();
    assert_eq!(native_report["return_code"], case.code, "{root:?}");
    assert_eq!(native_report["plate_index"], 1, "{root:?}");
    let mut expected_stderr = native_report["error_string"]
        .as_str()
        .unwrap()
        .as_bytes()
        .to_vec();
    expected_stderr.push(b'\n');
    assert_eq!(
        fs::read(root.join("native/stderr.log")).unwrap(),
        expected_stderr,
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares.join("out/result.json")).unwrap()),
        result_comparison_bytes(&native_report_bytes),
        "result report: {root:?}"
    );
    assert_eq!(
        fs::read(ares.join("00000.log")).unwrap(),
        fs::read(native.join("00000.log")).unwrap(),
        "validation log: {root:?}"
    );
    let expected: Vec<String> = ["00000.log", "out/", "out/result.json"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(inventory(&native), expected, "Native inventory: {root:?}");
    assert_eq!(inventory(&ares), expected, "Ares inventory: {root:?}");
}
