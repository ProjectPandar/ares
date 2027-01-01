#![cfg(target_os = "linux")]
//! Shortest commands from the 31 Dec random CLI comparison (TODO 768).

#[path = "cli_random_differences/harness.rs"]
pub(crate) mod harness;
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

#[test]
fn obj_load_missing_mtl_and_hull_logs_match_native() {
    let _ = compare(Case {
        label: "obj-load-logs",
        fixture: "toolpaths-obj/synthetic/numbers.obj",
        args: &["--min-save"],
        input: true,
    });
}

#[test]
fn uptodate_variant_miss_logs_match_native() {
    let _ = compare(Case {
        label: "uptodate-variant-miss",
        fixture: "convert-unit-inputs/meter.obj",
        args: &["--uptodate"],
        input: true,
    });
}

#[test]
fn export_failure_logs_match_native() {
    let _ = compare(Case {
        label: "assemble-export-failure-logs",
        fixture: "object-layer-profiles/modifier.3mf",
        args: &[
            "--rotate-y",
            "0",
            "--assemble",
            "--export-3mf",
            "out/model.3mf",
        ],
        input: true,
    });
}

#[test]
fn direct_stl_no_filament_colors_log_matches_native() {
    let _ = compare(Case {
        label: "direct-stl-no-filament-colors",
        fixture: "convert-unit-inputs/cube.obj",
        args: &[
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--export-stl",
            "--scale",
            "1.5",
            "--assemble",
        ],
        input: true,
    });
}

#[test]
fn direct_stl_bed_default_warning_log_matches_native() {
    let _ = compare(Case {
        label: "direct-stl-bed-default-warning",
        fixture: "two-loaded-filament-arrange/repeat-chain.stl",
        args: &[
            "--rotate-x",
            "90",
            "--load-settings",
            "presets/machine.json",
            "--min-save",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
        ],
        input: true,
    });
}

#[test]
fn saved_preset_miss_log_order_matches_native() {
    let _ = compare(Case {
        label: "saved-preset-miss-order",
        fixture: "belt-placement/across.3mf",
        args: &[
            "--uptodate",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--skip-objects",
            "1",
            "--load-settings",
            "presets/machine.json;presets/process.json",
        ],
        input: true,
    });
}

#[test]
fn slicedata_export_error_logs_match_native() {
    let _ = compare(Case {
        label: "slicedata-export-error-logs",
        fixture: "extruded-weight-totals/mk4-diameter185.3mf",
        args: &[
            "--export-slicedata",
            "out/slicedata",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        input: true,
    });
}
