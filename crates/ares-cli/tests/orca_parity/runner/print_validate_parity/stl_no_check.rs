use crate::runner::repo_root;

use super::compare_cli_run;

#[test]
fn stl_no_check_before_slice_all_plates_writes_raw_error_string() {
    let input = repo_root().join("tests/profiles/filament-gcode-slots/sparse-runtime.stl");
    let input = input.to_str().unwrap();
    compare_cli_run(
        "stl-nocheck-s0-",
        &[
            "--no-check",
            "--layer-height",
            "0.5",
            "--slice",
            "0",
            "--outputdir",
            "out",
            input,
        ],
        205,
        true,
    );
}

#[test]
fn stl_no_check_before_slice_single_plate_writes_raw_error_string() {
    let input = repo_root().join("tests/profiles/filament-gcode-slots/sparse-runtime.stl");
    let input = input.to_str().unwrap();
    compare_cli_run(
        "stl-nocheck-s1-",
        &[
            "--no-check",
            "--layer-height",
            "0.5",
            "--slice",
            "1",
            "--outputdir",
            "out",
            input,
        ],
        205,
        true,
    );
}

#[test]
fn stl_no_check_before_slice_export_3mf_writes_raw_error_and_log() {
    let input = repo_root().join("tests/profiles/filament-gcode-slots/sparse-runtime.stl");
    let input = input.to_str().unwrap();
    compare_cli_run(
        "stl-nocheck-export3mf-",
        &[
            "--no-check",
            "--layer-height",
            "0.5",
            "--slice",
            "0",
            "--export-3mf",
            "out.3mf",
            "--outputdir",
            "out",
            input,
        ],
        205,
        true,
    );
}
