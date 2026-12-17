//! `OrcaSlicer.cpp:4157-4259,6326-6441,6927-6932`: print options on STL slice
//! routes (spec: docs/architecture/cli-stl-print-options.md).

use super::direct_stl_print_options_support::{
    full_presets, incompatible_presets, run_case, saved_project, stl,
};

#[test]
fn loaded_preset_slice_without_arrange_accepts_layer_height() {
    run_case(
        "single-slice0-no-arrange",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_single_plate_slice_accepts_layer_height() {
    run_case(
        "single-slice1-no-arrange",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_slice_with_arrange_accepts_layer_height() {
    run_case(
        "single-slice0-arrange1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--arrange",
            "1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_slice_applies_wall_loops_and_infill_options() {
    run_case(
        "single-wall-infill",
        &[
            "--wall-loops",
            "3",
            "--sparse-infill-density",
            "25%",
            "--filament-density",
            "1.4",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_slice_accepts_boolean_vector_option() {
    run_case(
        "single-bool-vector",
        &[
            "--enable-pressure-advance",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_out_of_range_slice_selector_accepts_options() {
    run_case(
        "single-slice2-arrange0",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "2",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn loaded_preset_negative_slice_selector_reports_setup_error() {
    run_case(
        "single-slice-neg1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "-1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        254,
    );
}

#[test]
fn multiple_stl_slice_with_arrange_applies_options() {
    run_case(
        "multi-slice0-arrange1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--arrange",
            "1",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl"), &stl("repeat-tail.stl")],
        0,
    );
}

#[test]
fn multiple_stl_slice_without_arrange_reports_validation_error() {
    run_case(
        "multi-slice0-arrange0",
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
        &full_presets(),
        &[&stl("clean.stl"), &stl("repeat-tail.stl")],
        155,
    );
}

#[test]
fn export_statistics_with_slice_accepts_print_options() {
    run_case(
        "statistics-slice0-arrange0",
        &[
            "--layer-height",
            "0.3",
            "--export-statistics",
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        154,
    );
}

#[test]
fn clone_objects_with_slice_accepts_print_options() {
    run_case(
        "clone-slice0-arrange0",
        &[
            "--layer-height",
            "0.3",
            "--clone-objects",
            "2",
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        155,
    );
}

#[test]
fn incompatible_process_with_slice_accepts_print_options() {
    run_case(
        "incompatible-slice1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &incompatible_presets(),
        &[&stl("clean.stl")],
        239,
    );
}

#[test]
fn info_with_slice_accepts_print_options() {
    run_case(
        "info-slice0-arrange0",
        &[
            "--info",
            "--layer-height",
            "0.3",
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        154,
    );
}

#[test]
fn saved_project_slice_route_keeps_accepting_print_options() {
    run_case(
        "saved-3mf-slice1",
        &[
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &[],
        &[&saved_project()],
        0,
    );
}
