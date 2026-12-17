//! `OrcaSlicer.cpp:4157-4259,6326-6441,6927-6932`: effective print options and
//! default matrices on STL slice routes
//! (spec: docs/architecture/cli-stl-print-options.md).

use super::direct_stl_print_options_support::{filament_only, run_case, settings_only, stl};

#[test]
fn settings_only_slice_keeps_the_default_flush_matrix() {
    run_case(
        "settings-only-slice1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &settings_only(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn settings_only_all_plates_slice_keeps_the_default_flush_matrix() {
    run_case(
        "settings-only-slice0-arrange0",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &settings_only(),
        &[&stl("clean.stl")],
        154,
    );
}

#[test]
fn filament_only_all_plates_slice_reports_validation_error() {
    run_case(
        "filament-only-slice0-arrange0",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &filament_only(),
        &[&stl("clean.stl")],
        205,
    );
}

#[test]
fn no_preset_slice_report_carries_the_cli_layer_height() {
    run_case(
        "no-presets-slice1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &[],
        &[&stl("clean.stl")],
        205,
    );
}

#[test]
fn no_preset_all_plates_slice_report_carries_the_cli_layer_height() {
    run_case(
        "no-presets-slice0",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &[],
        &[&stl("clean.stl")],
        205,
    );
}
