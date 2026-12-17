//! `OrcaSlicer.cpp:4157-4259,6335-6423`: print options on STL metadata and
//! model-export routes without slicing
//! (spec: docs/architecture/cli-stl-print-options.md).

use super::direct_stl_print_options_support::{full_presets, run_archive_case, run_case, stl};

#[test]
fn info_with_presets_accepts_print_options() {
    run_case(
        "info-presets",
        &["--info", "--layer-height", "0.3", "--outputdir", "out"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn info_without_presets_accepts_print_options() {
    run_case(
        "info-no-presets",
        &["--info", "--layer-height", "0.3", "--outputdir", "out"],
        &[],
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn inspect_mesh_without_presets_accepts_print_options() {
    run_case(
        "inspect-mesh-no-presets",
        &["--inspect-mesh", "--layer-height", "0.3"],
        &[],
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn inspect_mesh_with_presets_accepts_print_options() {
    run_case(
        "inspect-mesh-presets",
        &["--inspect-mesh", "--layer-height", "0.3"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn inspect_paint_without_presets_accepts_print_options() {
    run_case(
        "inspect-paint-no-presets",
        &["--inspect-paint", "--layer-height", "0.3"],
        &[],
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn export_stl_with_presets_accepts_print_options() {
    run_case(
        "export-stl-presets",
        &[
            "--layer-height",
            "0.3",
            "--export-stl",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn export_stl_without_presets_accepts_print_options() {
    run_case(
        "export-stl-no-presets",
        &[
            "--layer-height",
            "0.3",
            "--export-stl",
            "--outputdir",
            "out",
        ],
        &[],
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn export_stls_with_presets_accepts_print_options() {
    run_case(
        "export-stls-presets",
        &["--layer-height", "0.3", "--export-stls", "outdir"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn unsliced_export_3mf_with_presets_accepts_print_options() {
    run_archive_case(
        "unsliced-export-3mf-presets",
        &["--layer-height", "0.3", "--export-3mf", "out.3mf"],
        &full_presets(),
        &[&stl("clean.stl")],
        (0, "out.3mf"),
    );
}

#[test]
fn unsliced_export_3mf_without_presets_accepts_print_options() {
    run_archive_case(
        "unsliced-export-3mf-no-presets",
        &["--layer-height", "0.3", "--export-3mf", "out.3mf"],
        &[],
        &[&stl("clean.stl")],
        (0, "out.3mf"),
    );
}

#[test]
fn unsliced_export_3mf_accepts_owned_int_vector_override() {
    run_archive_case(
        "unsliced-export-3mf-int-vector",
        &[
            "--filament-map",
            "1",
            "--layer-height",
            "0.3",
            "--export-3mf",
            "out.3mf",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        (0, "out.3mf"),
    );
}

#[test]
fn info_without_print_options_control() {
    run_case(
        "info-control",
        &["--info", "--outputdir", "out"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn inspect_mesh_without_print_options_control() {
    run_case(
        "inspect-mesh-control",
        &["--inspect-mesh"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn inspect_paint_without_print_options_control() {
    run_case(
        "inspect-paint-control",
        &["--inspect-paint"],
        &[],
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn export_stl_without_print_options_control() {
    run_case(
        "export-stl-control",
        &["--export-stl", "--outputdir", "out"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn export_stls_without_print_options_control() {
    run_case(
        "export-stls-control",
        &["--export-stls", "outdir"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn unsliced_export_3mf_without_print_options_control() {
    run_archive_case(
        "unsliced-export-3mf-control",
        &["--export-3mf", "out.3mf"],
        &full_presets(),
        &[&stl("clean.stl")],
        (0, "out.3mf"),
    );
}
