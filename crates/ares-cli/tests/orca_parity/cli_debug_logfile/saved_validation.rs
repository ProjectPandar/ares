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
    vendor_lines: usize,
    native_log_prefix: &'static [u8],
}

const WIDTH: Refusal = Refusal {
    project: "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf",
    options: &["--bridge-line-width", "50%"],
    code: -51,
    vendor_lines: 0,
    native_log_prefix: b"",
};
const BED: Refusal = Refusal {
    project: "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf",
    options: &["--curr-bed-type", "Engineering Plate"],
    code: -61,
    vendor_lines: 0,
    native_log_prefix: b"",
};
const MIXED: Refusal = Refusal {
    project: "tests/parity/validation/allow-mix-temp/mixed.3mf",
    options: &[],
    code: -62,
    vendor_lines: 2,
    native_log_prefix: b"",
};
const SEQUENTIAL: Refusal = Refusal {
    project: "tests/parity/validation/sequential-clearance/close.3mf",
    options: &[],
    code: -63,
    vendor_lines: 1,
    native_log_prefix: b"",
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
    vendor_lines: 0,
    native_log_prefix: b"",
};
const WRAPPING: Refusal = Refusal {
    project: BED.project,
    options: &[
        "--enable-wrapping-detection",
        "--wrapping-exclude-area",
        "90x90,136x90,136x136,90x136",
        "--arrange",
        "0",
    ],
    code: -64,
    vendor_lines: 0,
    native_log_prefix: b"",
};
const TOWER: Refusal = Refusal {
    project: "tests/parity/semm-ramming/R1.3mf",
    options: &["--wipe-tower-no-sparse-layers=1"],
    code: -64,
    vendor_lines: 2,
    native_log_prefix: b"",
};
const ESTIMATED: Refusal = Refusal {
    project: ".generated-fixtures/tests/parity/validation/tiq2-type2-enabled.3mf",
    options: &[],
    code: -64,
    vendor_lines: 0,
    native_log_prefix: b"get_extruder_variant_string, unsupported ExtruderType=21840\n",
};

enum Output {
    MissingDirectory,
    Default,
    Redirected,
    Quiet,
}

#[test]
fn bridge_width_error_is_logged_without_an_output_directory() {
    compare(WIDTH, "1", Output::MissingDirectory);
}

#[test]
fn bed_error_is_logged_without_an_output_directory() {
    compare(BED, "1", Output::MissingDirectory);
}

#[test]
fn selected_plate_logs_bridge_width_error() {
    compare(WIDTH, "1", Output::Default);
}

#[test]
fn all_plates_log_bridge_width_error() {
    compare(WIDTH, "0", Output::Default);
}

#[test]
fn selected_plate_preserves_bed_error_line_feeds() {
    compare(BED, "1", Output::Default);
}

#[test]
fn all_plates_preserve_bed_error_line_feeds() {
    compare(BED, "0", Output::Default);
}

#[test]
fn selected_plate_logs_incompatible_temperatures_after_vendor_errors() {
    compare(MIXED, "1", Output::Default);
}

#[test]
fn all_plates_log_incompatible_temperatures_after_vendor_errors() {
    compare(MIXED, "0", Output::Default);
}

#[test]
fn selected_plate_logs_sequential_collision_after_vendor_error() {
    compare(SEQUENTIAL, "1", Output::Default);
}

#[test]
fn all_plates_log_sequential_collision_after_vendor_error() {
    compare(SEQUENTIAL, "0", Output::Default);
}

#[test]
fn selected_plate_logs_layered_exclusion_collision() {
    compare(LAYERED, "1", Output::Default);
}

#[test]
fn all_plates_log_layered_exclusion_collision() {
    compare(LAYERED, "0", Output::Default);
}

#[test]
fn selected_plate_preserves_layered_wrapping_message() {
    compare(WRAPPING, "1", Output::Default);
}

#[test]
fn all_plates_preserve_layered_wrapping_message() {
    compare(WRAPPING, "0", Output::Default);
}

#[test]
fn selected_plate_preserves_compacted_tower_error_line_feeds() {
    compare(TOWER, "1", Output::Default);
}

#[test]
fn all_plates_preserve_compacted_tower_error_line_feeds() {
    compare(TOWER, "0", Output::Default);
}

#[test]
fn selected_plate_preserves_estimated_tower_validation_record_line_feeds() {
    compare(ESTIMATED, "1", Output::Default);
}

#[test]
fn all_plates_preserve_estimated_tower_validation_record_line_feeds() {
    compare(ESTIMATED, "0", Output::Default);
}

#[test]
fn sliced_archive_redirects_vendor_and_validation_errors_together() {
    let archive = Refusal {
        project: "tests/parity/semm-ramming/R1.3mf",
        options: &["--bridge-line-width", "50%", "--export-3mf", "stopped.3mf"],
        vendor_lines: 2,
        ..WIDTH
    };
    compare(archive, "1", Output::Redirected);
}

#[test]
fn all_plates_redirect_bed_error_to_requested_logfile() {
    compare(BED, "0", Output::Redirected);
}

#[test]
fn debug_zero_suppresses_selected_plate_validation_log() {
    compare(WIDTH, "1", Output::Quiet);
}

#[test]
fn debug_zero_suppresses_all_plates_vendor_and_validation_logs() {
    compare(MIXED, "0", Output::Quiet);
}

fn compare(case: Refusal, selection: &str, output: Output) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("saved-validation-");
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
    let mut argv = vec!["--slice", selection, "--outputdir", "out"];
    let logfile = match output {
        Output::MissingDirectory | Output::Default => Some("00000.log"),
        Output::Redirected => {
            argv.extend(["--debug", "1", "--logfile", "logs/validation.log"]);
            Some("logs/validation.log")
        }
        Output::Quiet => {
            argv.extend(["--debug", "0"]);
            None
        }
    };
    argv.extend_from_slice(case.options);
    argv.push(saved.to_str().unwrap());

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let report = !matches!(output, Output::MissingDirectory);
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        if report {
            fs::create_dir(cwd.join("out")).unwrap();
        }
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
    let mut expected = Vec::new();
    if report {
        expected.extend(["out/", "out/result.json"]);
        let bytes = fs::read(native.join("out/result.json")).unwrap();
        let result: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(result["return_code"], case.code, "{root:?}");
        assert_eq!(result["plate_index"], 1, "{root:?}");
        assert_eq!(
            result_comparison_bytes(&fs::read(ares.join("out/result.json")).unwrap()),
            result_comparison_bytes(&bytes),
            "result report: {root:?}"
        );
    }
    if let Some(path) = logfile {
        if matches!(output, Output::Redirected) {
            expected.push("logs/");
        }
        expected.push(path);
        let bytes = fs::read(native.join(path)).unwrap();
        let vendor = b"find_preset_vendor Could not find vendor for preset Creality Generic PLA\n";
        let vendor_lines = vendor.repeat(case.vendor_lines);
        let native_stderr = fs::read(root.join("native/stderr.log")).unwrap();
        let mut validation = vendor_lines.clone();
        validation.extend_from_slice(b"got error when validate: ");
        validation.extend_from_slice(&native_stderr);
        let mut native_record = vendor_lines;
        native_record.extend_from_slice(case.native_log_prefix);
        native_record.extend_from_slice(b"got error when validate: ");
        native_record.extend_from_slice(&native_stderr);
        assert_eq!(bytes, native_record, "Native log: {root:?}");
        assert_eq!(
            fs::read(ares.join(path)).ok(),
            Some(validation),
            "log: {root:?}"
        );
    }
    expected.sort_unstable();
    assert_eq!(inventory(&native), expected, "Native inventory: {root:?}");
    assert_eq!(inventory(&ares), expected, "Ares inventory: {root:?}");
}
