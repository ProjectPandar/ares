#![cfg(target_os = "linux")]
//! Shortest commands from the 31 Dec random CLI comparison (TODO 768).

#[path = "cli_random_differences/harness.rs"]
mod harness;
use harness::{Case, compare, compare_help};

const TRANSFORM_OPTIONS: [&[&str]; 14] = [
    &["--assemble"],
    &["--orient", "2"],
    &["--rotate", "30"],
    &["--rotate-x", "30"],
    &["--rotate-y", "30"],
    &["--scale", "1.5"],
    &["--arrange", "1"],
    &["--repetitions", "2"],
    &["--ensure-on-bed"],
    &["--convert-unit"],
    &["--repair"],
    &["--ground-largest-face"],
    &["--ground-face-normal", "0,0,1"],
    &["--ground-face-point", "0,0,0"],
];

#[test]
fn transform_options_without_action_print_help_and_exit_one() {
    for args in TRANSFORM_OPTIONS {
        for input in [true, false] {
            compare_help(Case {
                label: "transform-no-action",
                fixture: "backup-id-edges/second-asis.3mf",
                args,
                input,
            });
        }
    }
}

#[test]
fn invalid_plate_id_is_checked_before_export_parent_like_native() {
    let _ = compare(Case {
        label: "invalid-plate-before-export",
        fixture: "toolpaths-obj/synthetic/non-planar.obj",
        args: &[
            "--export-3mf",
            "missing_parent/model.3mf",
            "--load-settings",
            "presets/machine.json",
            "--orient",
            "0",
            "--slice",
            "-3",
            "--outputdir",
            "out",
        ],
        input: true,
    });
}

#[test]
fn scale_refusal_keeps_upward_compatible_machine_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-upward",
        fixture: "filament-group-flush-mechanisms/x2d_pla_auto_map_second_head_height_below_model.3mf",
        args: &[
            "--export-slicedata",
            "slicedata",
            "--scale",
            "0",
            "--uptodate",
            "--export-stl",
        ],
        input: true,
    });
}
