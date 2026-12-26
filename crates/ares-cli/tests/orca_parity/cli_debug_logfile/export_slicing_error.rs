//! Mid-export slicing errors create the missing `--outputdir` folder, log its parent warning,
//! and write `result.json` (`GCode.cpp:2905-2910,8297`, `OrcaSlicer.cpp:7276-7284`).

use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CUSTOM_GCODE: &str = "bbl-type1-tower/support-caps-change-filament-extruder.3mf";
const SHORT_MATRIX: &str = "nozzle-reader-clearance/mixed-short-matrix.3mf";

#[test]
fn custom_gcode_export_error_creates_missing_output_dir_like_native() {
    for slice in ["0", "1"] {
        compare(CUSTOM_GCODE, slice);
    }
}

#[test]
fn flush_matrix_export_error_creates_missing_output_dir_like_native() {
    for slice in ["0", "1"] {
        compare(SHORT_MATRIX, slice);
    }
}

fn compare(fixture: &str, slice: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("export-slicing-error-");
    let input = repo_root().join("tests/parity").join(fixture);
    let args = [
        "--slice",
        slice,
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
        input.to_str().unwrap(),
    ];
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        assert_eq!(
            invoke_cli(bin, cwd, &args),
            Some(156),
            "{fixture} --slice {slice}: {cwd:?}"
        );
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            "{fixture} --slice {slice}: {channel}"
        );
    }
    assert_eq!(
        inventory(&ares),
        inventory(&native),
        "{fixture} --slice {slice}: files"
    );
    let native_log = fs::read_to_string(native.join("00000.log")).unwrap();
    let ares_log = fs::read_to_string(ares.join("00000.log")).unwrap();
    assert!(
        native_log.contains("[WARNING]: the parent path out is not there, create it!"),
        "{fixture} --slice {slice}: native log {native_log:?}"
    );
    assert_eq!(ares_log, native_log, "{fixture} --slice {slice}: 00000.log");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native.join("out/result.json")).unwrap()),
        "{fixture} --slice {slice}: out/result.json"
    );
}
