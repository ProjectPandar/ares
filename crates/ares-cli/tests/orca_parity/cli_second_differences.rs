#![cfg(target_os = "linux")]
//! Differences from the seed-20270101 random CLI run (TODO 768).

use super::cli_random_differences::harness::{Case, compare};

#[test]
fn obj_fewer_than_two_vertices_reported_before_invalid_index() {
    let _ = compare(Case {
        label: "obj-face-count-before-index",
        fixture: "toolpaths-obj/synthetic/partial-gray.obj",
        args: &[
            "--slice",
            "3",
            "--outputdir",
            "out",
            "--scale",
            "0.5",
            "--curr-bed-type",
            "Engineering Plate",
        ],
        input: true,
    });
}

#[test]
fn orient_scoring_lines_match_native_stdout() {
    let _ = compare(Case {
        label: "orient-scoring-stdout",
        fixture: "mixed-filament-runtime/fixed-split-physical-surfaces.3mf",
        args: &[
            "--orient",
            "1",
            "--load-filaments",
            "presets/filament.json;presets/filament.json",
            "--slice",
            "2",
            "--outputdir",
            "out",
        ],
        input: true,
    });
}

#[test]
fn export_stl_raw_uptodate_variant_misses_match_native() {
    for (fixture, args) in [
        (
            "toolpaths-obj/synthetic/left-turn.obj",
            &["--export-stl", "--uptodate", "--min-save"][..],
        ),
        (
            "inspect-mesh-cube-extended/cube_origin.amf",
            &["--export-stl", "--rotate-y", "30", "--uptodate"],
        ),
        (
            "cli-info/cube10-degenerate.stl",
            &["--export-stl", "--rotate-y", "0", "--uptodate"],
        ),
    ] {
        let _ = compare(Case {
            label: "export-stl-uptodate-variant",
            fixture,
            args,
            input: true,
        });
    }
}

#[test]
fn scale_refusal_export_stl_keeps_vendor_log_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-vendor",
        fixture: "validation/cli-exit/custom-gcode/mk4-ms-zdigits.3mf",
        args: &[
            "--scale",
            "0",
            "--orient",
            "0",
            "--export-stl",
            "--rotate-y",
            "90",
        ],
        input: true,
    });
}

#[test]
fn scale_refusal_passive_export_slicedata_logs_invalid_scale_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-passive",
        fixture: "max-travel-detour/detour-3parts.3mf",
        args: &[
            "--scale",
            "-1",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--export-slicedata",
            "out/slicedata",
            "--orient",
            "0",
        ],
        input: true,
    });
}

#[test]
fn scale_refusal_export_3mf_keeps_palette_log_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-palette",
        fixture: "window-export/brim-ears.3mf",
        args: &[
            "--export-3mf",
            "missing_parent/model.3mf",
            "--scale",
            "-1",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--export-3mf",
            "missing_parent/model.3mf",
        ],
        input: true,
    });
}

#[test]
fn export_3mf_save_failure_keeps_palette_log_like_native() {
    let _ = compare(Case {
        label: "export-3mf-palette-before-save",
        fixture: "tree-ledge.stl",
        args: &[
            "--rotate-y",
            "30",
            "--export-3mf",
            "out/model.3mf",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
        ],
        input: true,
    });
}

#[test]
fn direct_slice_palette_warning_precedes_validation_and_plate_refusal() {
    for (fixture, args) in [
        (
            "export-stl-direct/multi.amf",
            &[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--arrange",
                "0",
                "--debug",
                "2",
                "--logfile",
                "logs/x.log",
            ][..],
        ),
        (
            "inspect-mesh-cube-extended/cube_offset.amf",
            &[
                "--slice",
                "-3",
                "--outputdir",
                "out",
                "--slice",
                "-3",
                "--outputdir",
                "out",
                "--debug",
                "2",
                "--logfile",
                "logs/x.log",
            ],
        ),
    ] {
        let _ = compare(Case {
            label: "direct-slice-palette-before-refusal",
            fixture,
            args,
            input: true,
        });
    }
}

#[test]
fn direct_scale_refusal_precedes_plate_check() {
    for (fixture, args) in [
        (
            "tree-hybrid-bed-expansion/witness.3mf",
            &[
                "--scale",
                "-1",
                "--slice",
                "-3",
                "--outputdir",
                "out",
                "--export-stl",
                "--orient",
                "2",
            ][..],
        ),
        (
            "export-stl-direct/shifted.amf",
            &[
                "--slice",
                "-3",
                "--outputdir",
                "out",
                "--slice",
                "-3",
                "--outputdir",
                "out",
                "--scale",
                "-1",
                "--no-check",
            ],
        ),
    ] {
        let _ = compare(Case {
            label: "direct-scale-before-plate",
            fixture,
            args,
            input: true,
        });
    }
}
