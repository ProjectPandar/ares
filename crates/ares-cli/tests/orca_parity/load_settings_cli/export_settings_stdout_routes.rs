//! ARD-0135: `--export-settings -` conflicts, scale validation and plate routes.
#![cfg(target_os = "linux")]

use super::argv_case_support::{base_args, case, compare, stage};

fn rel(path: &std::path::Path) -> String {
    path.display().to_string()
}

#[test]
fn stdout_settings_rejects_transforms_matches_native() {
    let root = case("stdout-transforms-");
    let input = stage(
        &root,
        "session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf",
    );
    let cases: &[&[&str]] = &[
        &[
            "--scale",
            "2",
            "--export-settings",
            "-",
            "--print-sequence",
            "by object",
        ],
        &["--export-settings", "-", "--orient", "1"],
        &["--export-settings", "-", "--ensure-on-bed=1"],
        &["--export-settings", "-", "--assemble"],
        &[
            "--export-settings",
            "-",
            "--repetitions",
            "3",
            "--arrange",
            "0",
        ],
        &[
            "--export-settings",
            "-",
            "--arrange",
            "0",
            "--repetitions",
            "3",
        ],
    ];
    for options in cases {
        let mut args = base_args(options);
        args.push(rel(&input));
        compare(&root, &args);
    }
}

#[test]
fn slice_above_plate_count_with_export_stl_matches_native() {
    let root = case("slice-export-stl-");
    let first = stage(&root, "support-touching-grid/S-C0.3mf");
    let second = stage(&root, "non-symmetric-wedge.stl");
    let mut args = base_args(&[
        "--export-stl",
        "--slice",
        "3",
        "--sparse-infill-density",
        "15%",
        "--print-sequence",
        "by layer",
    ]);
    args.extend([rel(&first), rel(&second)]);
    compare(&root, &args);
}

/// One input only: with several, the backup thread of the original re-creates `3D/Objects` in the folder that
/// its main thread deletes a few milliseconds later, and the original can abort there
/// (`Model.cpp:1147-1158`, `bbs_3mf.cpp:9474-9483`).
#[test]
fn slice_above_plate_count_with_export_stls_matches_native() {
    let root = case("slice-export-stls-");
    let input = stage(&root, "inspect-paint-tiny/tiny-cube.stl");
    let mut args = base_args(&[
        "--export-slicedata",
        "missing-dir/data",
        "--uptodate",
        "--slice",
        "2",
        "--export-stls",
        "stl_dir",
        "--rotate",
        "90",
        "--print-sequence",
        "by layer",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}

#[test]
fn non_positive_scale_matches_native() {
    let root = case("scale-validation-");
    let input = stage(&root, "counterbore-n-split/n-split.stl");
    for scale in ["-1", "0"] {
        let mut args = base_args(&[
            "--print-sequence",
            "by layer",
            "--uptodate",
            "--export-settings",
            "settings.json",
            "--rotate",
            "15",
            "--scale",
            scale,
            "--export-slicedata",
            "slicedata_dir",
        ]);
        args.push(rel(&input));
        compare(&root, &args);
        // Without `--debug 0` the refusal is written to the log as well.
        compare(&root, &args[2..]);
    }
}

#[test]
fn saved_assemble_export_failure_report_matches_native() {
    let root = case("assemble-export-report-");
    let input = stage(&root, "type1-outgoing-retraction/h2c-equal.3mf");
    let mut args = base_args(&[
        "--export-3mf",
        "out/model.3mf",
        "--rotate-y",
        "90",
        "--sparse-infill-density",
        "15%",
        "--export-stl",
        "--assemble",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}

#[test]
fn swallowed_skip_objects_reports_missing_input_matches_native() {
    let root = case("skip-objects-missing-");
    let input = stage(&root, "stl-closed-import-repair/slice-inward-ascii.stl");
    let mut args = base_args(&[
        "--min-save",
        "--wall-loops",
        "3",
        "--skip-objects",
        "--mstpp",
        "10",
        "--rotate-y",
        "45",
    ]);
    args.push(rel(&input));
    compare(&root, &args);
}
